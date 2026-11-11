//! Drill holes, and the pads they cut.
//!
//! The drill pass draws above the inner copper and below the top copper, so a
//! top pad must carry a real hole for the drill to show. Flashes near a drill
//! are triangulated with the hole as an inner ring; everything else stays on
//! the cheaper instanced path. A hole as large as the opening removes it
//! outright, which is what an NPTH mask opening needs.

use etcharion_model::{ApertureShape, Board, GraphicObject, Layer, LayerKind, ObjectKind, Point};

use crate::scene::{RegionVertex, push_polygon_triangles, push_region};

const NM_PER_MM: f32 = 1_000_000.0;

fn mm(value: i64) -> f32 {
    value as f32 / NM_PER_MM
}

/// One drill hit or routed slot.
#[derive(Clone, Copy, Debug)]
enum HoleShape {
    /// A round hit.
    Circle {
        /// Centre.
        centre: Point,
        /// Diameter.
        diameter: etcharion_model::Nm,
    },
    /// A routed slot between two points.
    Slot {
        /// First end.
        a: Point,
        /// Second end.
        b: Point,
        /// Tool diameter.
        diameter: etcharion_model::Nm,
    },
}

/// A hole with the millimetre box used to find it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrillHole {
    /// Board layer that carries the drill.
    pub(crate) layer: usize,
    /// Geometry.
    shape: HoleShape,
    /// Lower corner of the box, in millimetres.
    min: [f32; 2],
    /// Upper corner of the box, in millimetres.
    max: [f32; 2],
}

impl DrillHole {
    /// A round hit.
    fn circle(layer: usize, centre: Point, diameter: etcharion_model::Nm) -> Self {
        let radius = mm(diameter.get()) * 0.5;
        let x = mm(centre.x.get());
        let y = mm(centre.y.get());
        Self {
            layer,
            shape: HoleShape::Circle { centre, diameter },
            min: [x - radius, y - radius],
            max: [x + radius, y + radius],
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
            shape: HoleShape::Slot { a, b, diameter },
            min: [ax.min(bx) - radius, ay.min(by) - radius],
            max: [ax.max(bx) + radius, ay.max(by) + radius],
        }
    }

    /// The boundary to subtract from a pad.
    fn ring(&self) -> Vec<Point> {
        match self.shape {
            HoleShape::Circle { centre, diameter } => circle_ring(centre, diameter.get()),
            HoleShape::Slot { a, b, diameter } => slot_ring(a, b, diameter.get()),
        }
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
    let sides = (8.0 + diameter as f64 / 1_000_000.0 * 4.0)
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
        self.holes.push(hole);
        let cell = self.cell;
        let min_x = (hole.min[0] / cell).floor() as i32;
        let max_x = (hole.max[0] / cell).floor() as i32;
        let min_y = (hole.min[1] / cell).floor() as i32;
        let max_y = (hole.max[1] / cell).floor() as i32;
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                self.cells.entry((x, y)).or_default().push(index);
            }
        }
    }

    /// Holes whose box can meet `min..max`, in millimetres.
    fn query(&self, min: [f32; 2], max: [f32; 2]) -> Vec<&DrillHole> {
        let cell = self.cell;
        let min_x = ((min[0] - cell) / cell).floor() as i32;
        let max_x = ((max[0] + cell) / cell).floor() as i32;
        let min_y = ((min[1] - cell) / cell).floor() as i32;
        let max_y = ((max[1] + cell) / cell).floor() as i32;
        let mut indices = Vec::new();
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                if let Some(bucket) = self.cells.get(&(x, y)) {
                    indices.extend_from_slice(bucket);
                }
            }
        }
        indices.sort_unstable();
        indices.dedup();
        indices
            .into_iter()
            .filter_map(|index| self.holes.get(index))
            .collect()
    }

    /// The drill holes to subtract from a pour, and whether one covers it
    /// whole.
    ///
    /// A pour is one outer boundary, so a hole that crosses the edge is a defect
    /// rather than an inner ring and is left alone, exactly as a flash leaves it
    /// alone. A hole as large as the pour removes the pour outright, which is
    /// what an NPTH under a copper island needs.
    pub(crate) fn cut_region(
        &self,
        layer: &Layer,
        object: &GraphicObject,
        ring: &[Point],
    ) -> (Vec<Vec<Point>>, bool) {
        // A pour can carry thousands of points and meet thousands of drills, so
        // both halves of the test are indexed: the ring once, then each hole's
        // box against the ring's box, and each hole's boundary point against the
        // ring's sides near that height. Testing every hole point against every
        // ring point made one pour cost tens of milliseconds.
        let index = RingIndex::new(ring);
        let boxed = index.bounds();
        let mut inside = Vec::new();
        for hole in self.query_object(layer, object) {
            if hole_covers_bounds(hole, boxed) {
                return (Vec::new(), true);
            }
            let boundary = hole.ring();
            if boundary.iter().all(|point| index.contains(*point)) {
                inside.push(boundary);
            }
        }
        (inside, false)
    }

    /// The holes that can meet a flash's aperture box.
    pub(crate) fn query_object<'a>(
        &'a self,
        layer: &Layer,
        object: &GraphicObject,
    ) -> Vec<&'a DrillHole> {
        let Some(bounds) = layer.object_bounds_geometry(object) else {
            return Vec::new();
        };
        self.query(
            [mm(bounds.min().x.get()), mm(bounds.min().y.get())],
            [mm(bounds.max().x.get()), mm(bounds.max().y.get())],
        )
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
        let covered = holes
            .iter()
            .copied()
            .any(|hole| hole_covers(hole, &absolute));
        let inside = holes
            .iter()
            .copied()
            .filter_map(|hole| {
                let hole_ring = hole.ring();
                hole_ring
                    .iter()
                    .all(|point| point_in_ring(&absolute, *point))
                    .then_some(hole_ring)
            })
            .collect::<Vec<Vec<Point>>>();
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
        let refs = inside.iter().map(Vec::as_slice).collect::<Vec<_>>();
        if !push_region(triangles, &absolute, &refs, colour, bounds) {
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

/// A ring with its sides bucketed by height, for repeated point tests.
///
/// Ray casting walks every side of the ring; a pour has tens of thousands, and a
/// drill boundary asks thirty-two times per hole. Bucketing the sides by height
/// leaves only the few that can cross the ray.
struct RingIndex {
    /// Sides as `(min_y, max_y, x1, y1, x2, y2)`, in nanometres widened to f64.
    sides: Vec<[f64; 6]>,
    /// Side indices per height band.
    bands: Vec<Vec<u32>>,
    /// Height of the lowest band.
    min_y: f64,
    /// Height of one band.
    band: f64,
    /// Ring box in millimetres: `[min_x, min_y, max_x, max_y]`.
    bounds: [f32; 4],
}

impl RingIndex {
    fn new(ring: &[Point]) -> Self {
        let mut sides = Vec::with_capacity(ring.len());
        let mut bounds = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for index in 0..ring.len().max(1) {
            let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
            let (x1, y1) = (a.x.get() as f64, a.y.get() as f64);
            let (x2, y2) = (b.x.get() as f64, b.y.get() as f64);
            min_y = min_y.min(y1).min(y2);
            max_y = max_y.max(y1).max(y2);
            bounds[0] = bounds[0].min(mm(a.x.get())).min(mm(b.x.get()));
            bounds[1] = bounds[1].min(mm(a.y.get())).min(mm(b.y.get()));
            bounds[2] = bounds[2].max(mm(a.x.get())).max(mm(b.x.get()));
            bounds[3] = bounds[3].max(mm(a.y.get())).max(mm(b.y.get()));
            sides.push([y1.min(y2), y1.max(y2), x1, y1, x2, y2]);
        }
        let span = (max_y - min_y).max(1.0);
        let count = (sides.len() / 8).clamp(1, 256);
        let band = span / count as f64;
        let mut bands = vec![Vec::new(); count];
        for (index, side) in sides.iter().enumerate() {
            let first = (((side[0] - min_y) / band) as usize).min(count - 1);
            let last = (((side[1] - min_y) / band) as usize).min(count - 1);
            for bucket in &mut bands[first..=last] {
                bucket.push(index as u32);
            }
        }
        Self {
            sides,
            bands,
            min_y,
            band,
            bounds,
        }
    }

    /// The ring box in millimetres.
    fn bounds(&self) -> [f32; 4] {
        self.bounds
    }

    /// Whether `point` lies inside the ring.
    fn contains(&self, point: Point) -> bool {
        if self.sides.len() < 3 {
            return false;
        }
        let x = point.x.get() as f64;
        let y = point.y.get() as f64;
        let index = ((y - self.min_y) / self.band) as isize;
        let Some(bucket) = usize::try_from(index)
            .ok()
            .and_then(|index| self.bands.get(index))
        else {
            return false;
        };
        let mut inside = false;
        for side in bucket {
            let [_min_y, _max_y, x1, y1, x2, y2] = self.sides[*side as usize];
            if (y1 > y) != (y2 > y) && x < (x2 - x1) * (y - y1) / (y2 - y1) + x1 {
                inside = !inside;
            }
        }
        inside
    }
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
