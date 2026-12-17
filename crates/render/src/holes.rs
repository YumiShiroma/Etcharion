//! Drill holes, and the pads they cut.
//!
//! The drill pass draws above the inner copper and below the top copper, so a
//! top pad must carry a real hole for the drill to show. Flashes near a drill
//! are triangulated with the hole as an inner ring; everything else stays on
//! the cheaper instanced path. A hole as large as the opening removes it
//! outright, which is what an NPTH mask opening needs.

use etcharion_model::{
    ApertureShape, Board, GraphicObject, Layer, LayerKind, Nm, ObjectKind, Point,
};

use crate::scene::{GatedShapeRange, LayerRange, RegionVertex, Scene, ShapeInstance, push_region};

const NM_PER_MM: f32 = 1_000_000.0;

fn mm(value: i64) -> f32 {
    value as f32 / NM_PER_MM
}

fn grow(bounds: &mut Option<[f32; 4]>, x: f32, y: f32) {
    match bounds {
        Some(current) => {
            current[0] = current[0].min(x);
            current[1] = current[1].min(y);
            current[2] = current[2].max(x);
            current[3] = current[3].max(y);
        }
        None => *bounds = Some([x, y, x, y]),
    }
}

/// Triangulates one closed polygon and appends its vertices.
pub(crate) fn push_polygon_triangles(
    out: &mut Vec<RegionVertex>,
    points: &[Point],
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) {
    if points.len() < 3 {
        return;
    }
    let mut flat = Vec::with_capacity(points.len() * 2);
    for point in points {
        flat.push(point.x.get() as f64 / f64::from(NM_PER_MM));
        flat.push(point.y.get() as f64 / f64::from(NM_PER_MM));
        grow(bounds, mm(point.x.get()), mm(point.y.get()));
    }
    let Ok(indices) = earcutr::earcut(&flat, &[], 2) else {
        return;
    };
    for index in indices {
        let offset = index * 2;
        let Some(x) = flat.get(offset) else {
            return;
        };
        let Some(y) = flat.get(offset + 1) else {
            return;
        };
        out.push(RegionVertex {
            position: [*x as f32, *y as f32],
            colour,
        });
    }
}

/// A hole with the millimetre box used to find it and the ring it cuts.
#[derive(Clone, Debug)]
pub(crate) struct DrillHole {
    /// Board layer that carries the drill.
    pub(crate) layer: usize,
    /// Lower corner of the box, in millimetres.
    min: [f32; 2],
    /// Upper corner of the box, in millimetres.
    max: [f32; 2],
    /// The boundary to subtract from a pad, built once when the hole is
    /// indexed: it does not depend on the pad that covers it.
    ring: Vec<Point>,
    /// Centre and radius of a round hit, in millimetres; `None` for a slot.
    circle: Option<([f32; 2], f32)>,
}

impl DrillHole {
    /// A round hit.
    fn circle(layer: usize, centre: Point, diameter: etcharion_model::Nm) -> Self {
        let radius = mm(diameter.get()) * 0.5;
        let x = mm(centre.x.get());
        let y = mm(centre.y.get());
        Self {
            layer,
            min: [x - radius, y - radius],
            max: [x + radius, y + radius],
            ring: circle_ring(centre, diameter.get()),
            circle: Some(([x, y], radius)),
        }
    }

    /// A routed slot.
    fn slot(layer: usize, a: Point, b: Point, diameter: etcharion_model::Nm) -> Self {
        let radius = mm(diameter.get()) * 0.5;
        let ax = mm(a.x.get());
        let ay = mm(a.y.get());
        let bx = mm(b.x.get());
        let by = mm(b.y.get());
        Self {
            layer,
            min: [ax.min(bx) - radius, ay.min(by) - radius],
            max: [ax.max(bx) + radius, ay.max(by) + radius],
            ring: slot_ring(a, b, diameter.get()),
            circle: None,
        }
    }

    /// The boundary to subtract from a pad.
    fn ring(&self) -> &[Point] {
        &self.ring
    }
}

/// The boundary of a round hole.
fn circle_ring(centre: Point, diameter: i64) -> Vec<Point> {
    let radius = diameter as f64 / 2.0;
    // The number of sides follows the hole's size: a pour carries hundreds of
    // drills, and earcut is quadratic in the trade's total point count, so a
    // 0.3 mm hole is not worth a 32-gon whose sides are a few micrometres. Even
    // eight sides stay within a hundredth of a millimetre of the circle, well
    // under a pixel at any working zoom.
    let sides = (8.0 + Nm::new(diameter).to_mm() * 4.0)
        .round()
        .clamp(8.0, 32.0) as usize;
    (0..sides)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / sides as f64;
            Point::new(
                etcharion_model::Nm::new(centre.x.get() + (radius * angle.cos()).round() as i64),
                etcharion_model::Nm::new(centre.y.get() + (radius * angle.sin()).round() as i64),
            )
        })
        .collect()
}

/// The boundary of a routed slot: two sides and two semicircular caps.
fn slot_ring(a: Point, b: Point, diameter: i64) -> Vec<Point> {
    let radius = diameter as f64 / 2.0;
    let (ax, ay) = (a.x.get() as f64, a.y.get() as f64);
    let (bx, by) = (b.x.get() as f64, b.y.get() as f64);
    let (dx, dy) = (bx - ax, by - ay);
    let length = dx.hypot(dy);
    if length < 1.0 {
        return circle_ring(a, diameter);
    }
    let (ux, uy) = (dx / length, dy / length);
    let (nx, ny) = (-uy, ux);
    let mut ring = Vec::with_capacity(40);
    let mut push = |x: f64, y: f64| {
        ring.push(Point::new(
            etcharion_model::Nm::new(x.round() as i64),
            etcharion_model::Nm::new(y.round() as i64),
        ));
    };
    push(ax + nx * radius, ay + ny * radius);
    push(bx + nx * radius, by + ny * radius);
    for index in 1..16 {
        let angle = std::f64::consts::PI * f64::from(index) / 16.0;
        let (sin, cos) = angle.sin_cos();
        let dir_x = nx * cos + ux * sin;
        let dir_y = ny * cos + uy * sin;
        push(bx + dir_x * radius, by + dir_y * radius);
    }
    push(bx - nx * radius, by - ny * radius);
    push(ax - nx * radius, ay - ny * radius);
    for index in 1..16 {
        let angle = std::f64::consts::PI * f64::from(index) / 16.0;
        let (sin, cos) = angle.sin_cos();
        let dir_x = -nx * cos - ux * sin;
        let dir_y = -ny * cos - uy * sin;
        push(ax + dir_x * radius, ay + dir_y * radius);
    }
    ring
}

/// Drill holes bucketed by a coarse grid, so a pad asks about its own cells.
#[derive(Debug)]
pub(crate) struct HoleIndex {
    /// Cell size, in millimetres.
    cell: f32,
    /// Hole indices by cell.
    cells: std::collections::BTreeMap<(i32, i32), Vec<usize>>,
    /// Every hole.
    holes: Vec<DrillHole>,
}

impl HoleIndex {
    /// Collects the hits and slots of every drill layer.
    pub(crate) fn build(board: &Board) -> Self {
        let mut index = Self {
            cell: 2.0,
            cells: std::collections::BTreeMap::new(),
            holes: Vec::new(),
        };
        for (layer_index, layer) in board.layers.iter().enumerate() {
            if layer.kind() != LayerKind::Drill {
                continue;
            }
            for object in &layer.objects {
                match object.kind {
                    ObjectKind::Flash => {
                        let Some(ApertureShape::Circle { diameter }) =
                            layer.apertures.get(&object.aperture).map(|a| &a.shape)
                        else {
                            continue;
                        };
                        let Some(centre) = layer.object_points(object).first() else {
                            continue;
                        };
                        index.insert(DrillHole::circle(layer_index, *centre, *diameter));
                    }
                    ObjectKind::Trace | ObjectKind::Arc => {
                        let points = layer.object_points(object);
                        for pair in points.windows(2) {
                            index.insert(DrillHole::slot(
                                layer_index,
                                pair[0],
                                pair[1],
                                object.width,
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }
        index
    }

    /// Adds one hole to every cell its box touches.
    fn insert(&mut self, hole: DrillHole) {
        let index = self.holes.len();
        let cell = self.cell;
        let min_x = (hole.min[0] / cell).floor() as i32;
        let max_x = (hole.max[0] / cell).floor() as i32;
        let min_y = (hole.min[1] / cell).floor() as i32;
        let max_y = (hole.max[1] / cell).floor() as i32;
        self.holes.push(hole);
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                self.cells.entry((x, y)).or_default().push(index);
            }
        }
    }

    /// Holes whose box can meet `min..max`, in millimetres.
    fn query<'a>(&'a self, min: [f32; 2], max: [f32; 2], scratch: &mut HoleQuery<'a>) {
        let cell = self.cell;
        let min_x = ((min[0] - cell) / cell).floor() as i32;
        let max_x = ((max[0] + cell) / cell).floor() as i32;
        let min_y = ((min[1] - cell) / cell).floor() as i32;
        let max_y = ((max[1] + cell) / cell).floor() as i32;
        scratch.indices.clear();
        scratch.hits.clear();
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                if let Some(bucket) = self.cells.get(&(x, y)) {
                    scratch.indices.extend_from_slice(bucket);
                }
            }
        }
        scratch.indices.sort_unstable();
        scratch.indices.dedup();
        scratch.hits.extend(
            scratch
                .indices
                .iter()
                .filter_map(|index| self.holes.get(*index)),
        );
    }

    /// The holes that can meet a flash's aperture box, in `scratch.hits`.
    pub(crate) fn query_object<'a>(
        &'a self,
        layer: &Layer,
        object: &GraphicObject,
        scratch: &mut HoleQuery<'a>,
    ) {
        scratch.hits.clear();
        let Some(bounds) = layer.object_bounds_geometry(object) else {
            return;
        };
        self.query(
            [mm(bounds.min().x.get()), mm(bounds.min().y.get())],
            [mm(bounds.max().x.get()), mm(bounds.max().y.get())],
            scratch,
        );
    }
}

/// Scratch buffers for the holes one flash covers, reused across a scene build.
#[derive(Debug, Default)]
pub(crate) struct HoleQuery<'a> {
    /// Hole indices that met the box.
    indices: Vec<usize>,
    /// Those holes, in order.
    pub(crate) hits: Vec<&'a DrillHole>,
}

/// How a box pad with drills under it can be drawn.
///
/// A single round hole can be cut analytically by the shape shader, so a
/// drilled pad stays one instanced quad instead of a full triangulated ring.
/// Everything else keeps the triangle path.
pub(crate) enum ShapeCut {
    /// No drill lies fully inside the pad: draw the normal solid flash.
    None,
    /// One round hole (or a hole covering the pad) is cut in the shader.
    Instanced {
        /// Drill layer whose visibility decides whether the hole is shown.
        gate: usize,
        /// Hole centre in millimetres on the board and its radius; `None`
        /// means the hole removes the flash outright.
        hole: Option<([f32; 2], f32)>,
    },
    /// Several holes, a slot, or a shape the shader cannot draw.
    Triangulate,
}

/// Classifies the drills under a box flash for the instanced hole path.
pub(crate) fn planar_cut(shape: &ApertureShape, centre: Point, holes: &[&DrillHole]) -> ShapeCut {
    let Some(rings) = shape.outline() else {
        return ShapeCut::Triangulate;
    };
    if rings.len() != 1 {
        return ShapeCut::Triangulate;
    }
    let absolute = rings[0]
        .iter()
        .map(|point| {
            Point::new(
                etcharion_model::Nm::new(centre.x.get() + point.x.get()),
                etcharion_model::Nm::new(centre.y.get() + point.y.get()),
            )
        })
        .collect::<Vec<_>>();
    if let Some(hole) = holes.iter().find(|hole| hole_covers(hole, &absolute)) {
        return ShapeCut::Instanced {
            gate: hole.layer,
            hole: None,
        };
    }
    let mut unique: Vec<&DrillHole> = Vec::new();
    for hole in holes.iter().copied() {
        if !hole
            .ring()
            .iter()
            .all(|point| point_in_ring(&absolute, *point))
        {
            continue;
        }
        // Two drill layers can report the same hit under one pad; it still
        // cuts one hole.
        if unique.iter().any(|other| other.ring() == hole.ring()) {
            continue;
        }
        unique.push(hole);
    }
    match unique.as_slice() {
        [] => ShapeCut::None,
        [hole] => match hole.circle {
            Some((centre, radius)) => ShapeCut::Instanced {
                gate: hole.layer,
                hole: Some((centre, radius)),
            },
            None => ShapeCut::Triangulate,
        },
        _ => ShapeCut::Triangulate,
    }
}

/// What a cut-flash pass decided for one flash.
pub(crate) enum FlashCut {
    /// No hole was inside: draw the normal flash.
    Keep,
    /// The cut flash was recorded; do not draw the normal one.
    Handled,
    /// The hole needs the triangulated path.
    Triangulate,
}

/// One instanced pad waiting to be grouped into the gated shape buffer.
pub(crate) struct GatedShapeJob {
    /// Drill layer whose visibility chooses between cut and fallback.
    gate: usize,
    /// Instanced pad with its hole, or `None` when the hole covers it whole.
    cut: Option<ShapeInstance>,
    /// Solid pad shown while the drill layer is hidden.
    fallback: ShapeInstance,
}

/// Builds the rounded-box instance of a flash, or `None` for a shape the shader
/// cannot draw.
pub(crate) fn flash_shape_instance(
    centre: Point,
    shape: &ApertureShape,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) -> Option<ShapeInstance> {
    let x = mm(centre.x.get());
    let y = mm(centre.y.get());

    let (half, radius, rotation) = match shape {
        ApertureShape::Circle { diameter } => {
            let r = mm(diameter.get()) * 0.5;
            ([r, r], r, 0.0)
        }
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            ..
        } => (
            [mm(width.get()) * 0.5, mm(height.get()) * 0.5],
            0.0,
            rotation.to_radians() as f32,
        ),
        ApertureShape::Obround {
            width,
            height,
            rotation,
        } => {
            let half = [mm(width.get()) * 0.5, mm(height.get()) * 0.5];
            (half, half[0].min(half[1]), rotation.to_radians() as f32)
        }
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } => (
            [mm(width.get()) * 0.5, mm(height.get()) * 0.5],
            mm(radius.get()),
            rotation.to_radians() as f32,
        ),
        // Everything else is triangulated by the caller.
        ApertureShape::Polygon { .. }
        | ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => return None,
    };

    // The shader turns the box, so the bounds must turn with it: a 10×2 pad
    // rotated by 90° reaches 1 mm in x and 5 mm in y, not 5 and 1. The outer
    // rectangle of the rounded box has the same half extents as the box.
    let cos = rotation.cos().abs();
    let sin = rotation.sin().abs();
    let extent = [half[0] * cos + half[1] * sin, half[0] * sin + half[1] * cos];
    grow(bounds, x - extent[0], y - extent[1]);
    grow(bounds, x + extent[0], y + extent[1]);
    Some(ShapeInstance {
        centre: [x, y],
        half,
        radius,
        rotation,
        colour,
        hole_centre: [0.0; 2],
        hole_radius: 0.0,
        _pad: 0.0,
    })
}

/// Turns a box flash with one round drill into a shape-shader hole.
pub(crate) fn cut_flash_shape(
    shape: &ApertureShape,
    point: Point,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
    holes: &[&DrillHole],
    jobs: &mut Vec<GatedShapeJob>,
) -> FlashCut {
    match planar_cut(shape, point, holes) {
        ShapeCut::None => FlashCut::Keep,
        ShapeCut::Triangulate => FlashCut::Triangulate,
        ShapeCut::Instanced { gate, hole } => {
            let Some(fallback) = flash_shape_instance(point, shape, colour, bounds) else {
                return FlashCut::Keep;
            };
            let cut = hole.map(|(centre, radius)| {
                let dx = centre[0] - mm(point.x.get());
                let dy = centre[1] - mm(point.y.get());
                let (sin, cos) = fallback.rotation.sin_cos();
                let mut cut = fallback;
                cut.hole_centre = [dx * cos + dy * sin, -dx * sin + dy * cos];
                cut.hole_radius = radius;
                cut
            });
            jobs.push(GatedShapeJob {
                gate,
                cut,
                fallback,
            });
            FlashCut::Handled
        }
    }
}

/// Groups the instanced cut pads of a layer by drill layer and appends them to
/// the gated shape buffer, so each drill layer costs two draw calls rather than
/// one per pad.
pub(crate) fn flush_gated_shapes(
    scene: &mut Scene,
    range: &mut LayerRange,
    mut jobs: Vec<GatedShapeJob>,
) {
    if jobs.is_empty() {
        return;
    }
    jobs.sort_by_key(|job| job.gate);
    let mut first = 0;
    while first < jobs.len() {
        let gate = jobs[first].gate;
        let mut end = first + 1;
        while end < jobs.len() && jobs[end].gate == gate {
            end += 1;
        }
        let cut_start = scene.gated_shapes.len() as u32;
        for job in &jobs[first..end] {
            if let Some(cut) = job.cut {
                scene.gated_shapes.push(cut);
            }
        }
        let cut_end = scene.gated_shapes.len() as u32;
        let fallback_start = scene.gated_shapes.len() as u32;
        for job in &jobs[first..end] {
            scene.gated_shapes.push(job.fallback);
        }
        let fallback_end = scene.gated_shapes.len() as u32;
        range.gated_shapes.push(GatedShapeRange {
            gate,
            cut: cut_start..cut_end,
            fallback: fallback_start..fallback_end,
        });
        first = end;
    }
}

/// Triangulates a pad with the drill holes inside it.
///
/// Returns false when no hole lies fully inside a ring, which leaves the pad to
/// the instanced path. A hole that pokes out of the pad is a defect, not a ring,
/// so it is left alone rather than fed to earcut.
pub(crate) fn push_cut_flash(
    triangles: &mut Vec<RegionVertex>,
    centre: Point,
    shape: &ApertureShape,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
    holes: &[&DrillHole],
) -> bool {
    let Some(rings) = shape.outline() else {
        return false;
    };
    // Every hole's ring is the same for each ring of the aperture, so it is
    // taken once here instead of once per ring.
    let boundaries = holes
        .iter()
        .map(|hole| (*hole, hole.ring()))
        .collect::<Vec<(&DrillHole, &[Point])>>();
    let mut prepared = Vec::with_capacity(rings.len());
    for ring in rings {
        let absolute = ring
            .iter()
            .map(|point| {
                Point::new(
                    etcharion_model::Nm::new(centre.x.get() + point.x.get()),
                    etcharion_model::Nm::new(centre.y.get() + point.y.get()),
                )
            })
            .collect::<Vec<_>>();
        let covered = boundaries
            .iter()
            .any(|(hole, _)| hole_covers(hole, &absolute));
        let inside = boundaries
            .iter()
            .filter_map(|(_, hole_ring)| {
                hole_ring
                    .iter()
                    .all(|point| point_in_ring(&absolute, *point))
                    .then_some(*hole_ring)
            })
            .collect::<Vec<&[Point]>>();
        prepared.push((absolute, inside, covered));
    }
    if prepared
        .iter()
        .all(|(_, inside, covered)| inside.is_empty() && !covered)
    {
        return false;
    }
    for (absolute, inside, covered) in prepared {
        if covered {
            // A hole as large as the opening removes it outright: an NPTH mask
            // opening is the drill itself and must not paint over the hole.
            continue;
        }
        if inside.is_empty() {
            push_polygon_triangles(triangles, &absolute, colour, bounds);
            continue;
        }
        if !push_region(triangles, &absolute, &inside, colour, bounds) {
            push_polygon_triangles(triangles, &absolute, colour, bounds);
        }
    }
    true
}

/// True when the hole's box swallows the whole ring.
///
/// The comparison is a box, not the exact boundary: a round hole and a mask
/// opening of the same diameter sample their circles differently, and an NPTH
/// opening must disappear rather than leave a green crescent behind.
fn hole_covers(hole: &DrillHole, ring: &[Point]) -> bool {
    hole_covers_bounds(hole, ring_bounds(ring))
}

/// The box of a ring, in millimetres.
fn ring_bounds(ring: &[Point]) -> [f32; 4] {
    let mut bounds = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for point in ring {
        let (x, y) = (mm(point.x.get()), mm(point.y.get()));
        bounds[0] = bounds[0].min(x);
        bounds[1] = bounds[1].min(y);
        bounds[2] = bounds[2].max(x);
        bounds[3] = bounds[3].max(y);
    }
    bounds
}

/// Whether `bounds` sits inside the hole, which removes the object whole.
fn hole_covers_bounds(hole: &DrillHole, bounds: [f32; 4]) -> bool {
    let [min_x, min_y, max_x, max_y] = bounds;
    let tolerance = 0.000_1;
    hole.min[0] <= min_x + tolerance
        && hole.min[1] <= min_y + tolerance
        && hole.max[0] >= max_x - tolerance
        && hole.max[1] >= max_y - tolerance
}

/// Ray casting with integer nanometres widened to f64.
fn point_in_ring(ring: &[Point], point: Point) -> bool {
    if ring.len() < 3 {
        return false;
    }
    let x = point.x.get() as f64;
    let y = point.y.get() as f64;
    let mut inside = false;
    let mut previous = ring.len() - 1;
    for current in 0..ring.len() {
        let (xi, yi) = (ring[current].x.get() as f64, ring[current].y.get() as f64);
        let (xj, yj) = (ring[previous].x.get() as f64, ring[previous].y.get() as f64);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::Nm;

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn a_hole_ring_belongs_to_the_pad_only_when_it_fits() {
        let ring = vec![
            point(-1_000_000, -1_000_000),
            point(1_000_000, -1_000_000),
            point(1_000_000, 1_000_000),
            point(-1_000_000, 1_000_000),
        ];
        assert!(point_in_ring(&ring, point(0, 0)));
        assert!(!point_in_ring(&ring, point(2_000_000, 0)));
        assert!(!point_in_ring(&ring, point(1_000_000, 1_000_000)));
    }
}
