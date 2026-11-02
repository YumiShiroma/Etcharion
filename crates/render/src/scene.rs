//! Board to GPU geometry.
//!
//! Three primitive kinds cover everything a Gerber file can express:
//!
//! - **traces and arcs** become instanced capsules, one instance per segment;
//! - **flashes** become instanced rounded boxes, one instance per aperture
//!   shape, so a macro flash costs one instance per macro primitive;
//! - **regions** become triangles, triangulated once with their holes.
//!
//! Instances are grouped by layer, and each layer keeps its ranges, so the
//! renderer issues one draw per primitive kind per layer and the compositing
//! order stays predictable.

use std::ops::Range;

use etcharion_model::{ApertureShape, Board, Layer, LayerKind, LayerSide, ObjectKind, Point};

use crate::holes::{HoleIndex, push_cut_flash};

/// Nanometres in one millimetre, as a float for geometry maths.
const NM_PER_MM: f32 = 1_000_000.0;

/// One capsule instance.
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct SegmentInstance {
    /// Segment start, in millimetres.
    pub a: [f32; 2],
    /// Segment end, in millimetres.
    pub b: [f32; 2],
    /// Half stroke width, in millimetres.
    pub half_width: f32,
    /// Padding to keep the stride at 32 bytes.
    pub _pad: f32,
    /// Linear colour.
    pub colour: [f32; 4],
}

impl SegmentInstance {
    /// Bytes of one instance.
    pub const SIZE: u64 = std::mem::size_of::<Self>() as u64;
}

/// One rounded-box instance, used for every flash shape.
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct ShapeInstance {
    /// Centre, in millimetres.
    pub centre: [f32; 2],
    /// Half extent, in millimetres.
    pub half: [f32; 2],
    /// Corner radius, in millimetres.
    pub radius: f32,
    /// Counter-clockwise rotation in radians.
    pub rotation: f32,
    /// Linear colour.
    pub colour: [f32; 4],
}

impl ShapeInstance {
    /// Bytes of one instance.
    pub const SIZE: u64 = std::mem::size_of::<Self>() as u64;
}

/// One region vertex.
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct RegionVertex {
    /// Position in millimetres.
    pub position: [f32; 2],
    /// Linear colour.
    pub colour: [f32; 4],
}

impl RegionVertex {
    /// Bytes of one vertex.
    pub const SIZE: u64 = std::mem::size_of::<Self>() as u64;
}

/// A cut pad and the solid pad that replaces it when the drill is hidden.
///
/// The visibility flags are per board layer, so a copper range can choose
/// between the two at draw time without rebuilding the scene.
#[derive(Clone, Debug, Default)]
pub struct GatedRange {
    /// The drill layer that produced the hole.
    pub gate: usize,
    /// Triangles to draw while the drill layer is visible.
    pub cut: Range<u32>,
    /// Triangles to draw while the drill layer is hidden.
    pub fallback: Range<u32>,
}

/// Draw ranges of one layer.
#[derive(Clone, Debug, Default)]
pub struct LayerRange {
    /// The layer's type, which decides its place in the stack.
    pub ty: etcharion_model::LayerType,
    /// Semantic kind, so the viewer can filter documentation layers.
    pub kind: LayerKind,
    /// Board side, so copper can be drawn bottom to top.
    pub side: LayerSide,
    /// Segment instance range.
    pub segments: Range<u32>,
    /// Shape instance range.
    pub shapes: Range<u32>,
    /// Region vertex range.
    pub triangles: Range<u32>,
    /// Pads whose hole follows a drill layer's visibility.
    pub gated: Vec<GatedRange>,
}

/// The whole board as GPU-ready buffers.
#[derive(Debug, Default)]
pub struct Scene {
    /// Capsule instances, ordered by layer.
    pub segments: Vec<SegmentInstance>,
    /// Flash instances, ordered by layer.
    pub shapes: Vec<ShapeInstance>,
    /// Region triangles, ordered by layer.
    pub triangles: Vec<RegionVertex>,
    /// One entry per layer, in draw order.
    pub layers: Vec<LayerRange>,
    /// Clear-polarity objects that are parsed but not composited yet.
    pub skipped_clear: usize,
    /// Regions whose triangulation failed.
    pub failed_regions: usize,
    /// World bounds in millimetres: `[min_x, min_y, max_x, max_y]`.
    pub bounds: [f32; 4],
}

impl Scene {
    /// Repaints one layer without touching its geometry.
    ///
    /// The colours live in the vertex data, so changing one used to mean a full
    /// `build`: every region triangulated again for a colour the user was still
    /// choosing. Segments and regions follow the draw colour, flashes the flash
    /// colour.
    pub fn recolour(&mut self, layer: usize, flash: [f32; 4], draw: [f32; 4]) {
        let Some(range) = self.layers.get(layer).cloned() else {
            return;
        };
        for segment in
            &mut self.segments[range.segments.start as usize..range.segments.end as usize]
        {
            segment.colour = draw;
        }
        for shape in &mut self.shapes[range.shapes.start as usize..range.shapes.end as usize] {
            shape.colour = flash;
        }
        for triangle in
            &mut self.triangles[range.triangles.start as usize..range.triangles.end as usize]
        {
            triangle.colour = draw;
        }
        for gated in &range.gated {
            for range in [&gated.cut, &gated.fallback] {
                for triangle in &mut self.triangles[range.start as usize..range.end as usize] {
                    triangle.colour = draw;
                }
            }
        }
    }

    /// Builds the scene from a board.
    #[must_use]
    pub fn build(board: &Board) -> Self {
        let mut scene = Self::default();
        let mut bounds: Option<[f32; 4]> = None;
        // Every drill hit and slot, so a pad can carry a real hole instead of a
        // dark disc painted over it. The drill layer itself still draws under
        // the copper and shows through the cut.
        let holes = HoleIndex::build(board);

        for layer in &board.layers {
            // A pad and the trace that reaches it are both copper; the layer
            // keeps one colour for each so they stay apart on screen.
            let flash = linear(layer.colors.flash);
            let draw = linear(layer.colors.draw);
            let mut range = LayerRange {
                ty: layer.ty,
                kind: layer.kind(),
                side: layer.side,
                segments: scene.segments.len() as u32..0,
                shapes: scene.shapes.len() as u32..0,
                triangles: scene.triangles.len() as u32..0,
                gated: Vec::new(),
            };

            for object in &layer.objects {
                if object.clear {
                    scene.skipped_clear += 1;
                    continue;
                }
                let points = layer.object_points(object);
                if points.is_empty() {
                    continue;
                }

                match object.kind {
                    ObjectKind::Trace | ObjectKind::Arc => {
                        push_polyline(&mut scene.segments, points, object.width, draw, &mut bounds);
                    }
                    ObjectKind::Polygon => {
                        // The ring is stored without a repeated first point.
                        let mut closed = points.to_vec();
                        if let Some(first) = closed.first().copied() {
                            closed.push(first);
                        }
                        push_polyline(
                            &mut scene.segments,
                            &closed,
                            object.width,
                            draw,
                            &mut bounds,
                        );
                    }
                    ObjectKind::Flash => {
                        push_flash_object(
                            &mut scene,
                            &mut range,
                            layer,
                            object,
                            points[0],
                            &holes,
                            flash,
                            &mut bounds,
                        );
                    }
                    ObjectKind::Region => {
                        let holes = layer.object_holes(object).collect::<Vec<_>>();
                        if !push_region(&mut scene.triangles, points, &holes, draw, &mut bounds) {
                            scene.failed_regions += 1;
                        }
                    }
                }
            }

            range.segments.end = scene.segments.len() as u32;
            range.shapes.end = scene.shapes.len() as u32;
            range.triangles.end = scene.triangles.len() as u32;
            scene.layers.push(range);
        }

        scene.bounds = bounds.unwrap_or([0.0, 0.0, 1.0, 1.0]);
        scene
    }

    /// Total instance and vertex count.
    #[must_use]
    pub fn primitive_count(&self) -> usize {
        self.segments.len() + self.shapes.len() + self.triangles.len()
    }
}

/// Top copper and top mask draw after the drill pass, so their flashes must be
/// cut; everything else is covered by the disc.
fn is_cut_layer(layer: &Layer) -> bool {
    matches!(
        layer.ty,
        etcharion_model::LayerType::Top | etcharion_model::LayerType::SoldermaskTop
    )
}

/// Adds one flash, cutting the drills out of it when it covers a hole.
#[allow(clippy::too_many_arguments)]
fn push_flash_object(
    scene: &mut Scene,
    range: &mut LayerRange,
    layer: &Layer,
    object: &etcharion_model::GraphicObject,
    point: Point,
    holes: &HoleIndex,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) {
    let Some(shape) = layer
        .apertures
        .get(&object.aperture)
        .map(|aperture| &aperture.shape)
    else {
        return;
    };
    // A drill under a top pad is cut out of the pad, so the copper reads as a
    // ring. Other copper and mask layers are drawn before the drill pass and
    // are covered by its disc; cutting them would multiply the geometry of a
    // million-object board for no visible gain.
    if is_cut_layer(layer) {
        let candidates = holes.query_object(layer, object);
        if !candidates.is_empty() {
            let cut_start = scene.triangles.len() as u32;
            if push_cut_flash(
                &mut scene.triangles,
                point,
                shape,
                colour,
                bounds,
                &candidates,
            ) {
                let cut_end = scene.triangles.len() as u32;
                let fallback_start = scene.triangles.len() as u32;
                push_outline_flash(&mut scene.triangles, point, shape, colour, bounds);
                let fallback_end = scene.triangles.len() as u32;
                range.gated.push(GatedRange {
                    gate: candidates[0].layer,
                    cut: cut_start..cut_end,
                    fallback: fallback_start..fallback_end,
                });
                return;
            }
        }
    }
    if is_box(shape) {
        push_flash(&mut scene.shapes, point, shape, colour, bounds);
    } else {
        push_outline_flash(&mut scene.triangles, point, shape, colour, bounds);
    }
}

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

fn push_polyline(
    out: &mut Vec<SegmentInstance>,
    points: &[Point],
    width: etcharion_model::Nm,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) {
    let half_width = (mm(width.get()) * 0.5).max(0.000_5);
    for pair in points.windows(2) {
        let a = [mm(pair[0].x.get()), mm(pair[0].y.get())];
        let b = [mm(pair[1].x.get()), mm(pair[1].y.get())];
        grow(bounds, a[0] - half_width, a[1] - half_width);
        grow(bounds, a[0] + half_width, a[1] + half_width);
        grow(bounds, b[0] - half_width, b[1] - half_width);
        grow(bounds, b[0] + half_width, b[1] + half_width);
        out.push(SegmentInstance {
            a,
            b,
            half_width,
            _pad: 0.0,
            colour,
        });
    }
}

/// True for shapes the rounded-box shader can draw directly.
fn is_box(shape: &ApertureShape) -> bool {
    match shape {
        ApertureShape::Circle { .. }
        | ApertureShape::Obround { .. }
        | ApertureShape::RoundedRectangle { .. } => true,
        // A chamfered or mirrored rectangle is not a rounded box; the outline
        // triangles carry it exactly.
        ApertureShape::Rectangle { corner, mirror, .. } => {
            *corner == etcharion_model::CornerStyle::Square
                && *mirror == etcharion_model::Mirror::None
        }
        _ => false,
    }
}

/// Triangulates every ring of an aperture outline around a flash centre.
fn push_outline_flash(
    triangles: &mut Vec<RegionVertex>,
    centre: Point,
    shape: &ApertureShape,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) {
    let Some(rings) = shape.outline() else {
        return;
    };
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
        push_polygon_triangles(triangles, &absolute, colour, bounds);
    }
}

fn push_flash(
    out: &mut Vec<ShapeInstance>,
    centre: Point,
    shape: &ApertureShape,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) {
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
        | ApertureShape::Unsupported => return,
    };

    grow(bounds, x - half[0], y - half[1]);
    grow(bounds, x + half[0], y + half[1]);
    out.push(ShapeInstance {
        centre: [x, y],
        half,
        radius,
        rotation,
        colour,
    });
}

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

pub(crate) fn push_region(
    out: &mut Vec<RegionVertex>,
    points: &[Point],
    holes: &[&[Point]],
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) -> bool {
    if points.len() < 3 {
        return false;
    }

    let mut flat: Vec<f64> = Vec::with_capacity((points.len() + 8) * 2);
    let mut hole_indices = Vec::with_capacity(holes.len());

    for point in points {
        flat.push(point.x.get() as f64 / f64::from(NM_PER_MM));
        flat.push(point.y.get() as f64 / f64::from(NM_PER_MM));
        grow(bounds, mm(point.x.get()), mm(point.y.get()));
    }
    for hole in holes {
        if hole.len() < 3 {
            continue;
        }
        hole_indices.push(flat.len() / 2);
        for point in *hole {
            flat.push(point.x.get() as f64 / f64::from(NM_PER_MM));
            flat.push(point.y.get() as f64 / f64::from(NM_PER_MM));
            grow(bounds, mm(point.x.get()), mm(point.y.get()));
        }
    }

    let Ok(indices) = earcutr::earcut(&flat, &hole_indices, 2) else {
        return false;
    };
    if indices.is_empty() {
        return false;
    }

    for index in indices {
        let offset = index * 2;
        let Some(x) = flat.get(offset) else {
            return false;
        };
        let Some(y) = flat.get(offset + 1) else {
            return false;
        };
        out.push(RegionVertex {
            position: [*x as f32, *y as f32],
            colour,
        });
    }
    true
}

/// Converts an 8-bit layer colour to the floats the renderer stores.
#[must_use]
pub fn linear(colour: [u8; 4]) -> [f32; 4] {
    [
        f32::from(colour[0]) / 255.0,
        f32::from(colour[1]) / 255.0,
        f32::from(colour[2]) / 255.0,
        f32::from(colour[3]) / 255.0,
    ]
}

/// Colour for a layer kind and side.
///
/// The board carries its own two colours per layer; this stays for callers
/// without a board layer at hand, such as the stackup view.
#[must_use]
pub fn layer_colour(kind: LayerKind, side: LayerSide) -> [f32; 4] {
    match kind {
        LayerKind::Copper => match side {
            LayerSide::Top => [0.85, 0.18, 0.14, 1.0],
            LayerSide::Bottom => [0.16, 0.38, 0.88, 1.0],
            LayerSide::Inner => [0.55, 0.50, 0.16, 1.0],
            LayerSide::None => [0.40, 0.70, 0.30, 1.0],
        },
        LayerKind::SolderMask => [0.35, 0.55, 0.30, 0.30],
        LayerKind::Silkscreen => [0.95, 0.95, 0.92, 1.0],
        LayerKind::Paste => [0.75, 0.75, 0.75, 0.55],
        LayerKind::Drill => [0.15, 0.15, 0.15, 1.0],
        LayerKind::Outline => [1.0, 0.85, 0.20, 1.0],
        LayerKind::Mechanical => [0.55, 0.55, 0.60, 1.0],
        LayerKind::Other => [0.60, 0.60, 0.65, 1.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use etcharion_model::{Aperture, ApertureShape, Layer, Nm, ObjectKind, Point};

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn recolouring_changes_colours_and_nothing_else() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.colors.flash = [255, 0, 0, 255];
        layer.colors.draw = [0, 255, 0, 255];
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(100_000),
            &[point(0, 0), point(1_000_000, 0)],
            &[],
        );
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(500_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::new(0),
            &[point(2_000_000, 0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut scene = Scene::build(&board);
        let (segments, shapes, triangles) = (
            scene.segments.len(),
            scene.shapes.len(),
            scene.triangles.len(),
        );

        scene.recolour(0, [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 0.0, 1.0]);

        assert_eq!(scene.segments[0].colour, [1.0, 1.0, 0.0, 1.0]);
        assert_eq!(scene.shapes[0].colour, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(
            (
                scene.segments.len(),
                scene.shapes.len(),
                scene.triangles.len()
            ),
            (segments, shapes, triangles),
            "recolouring must not build geometry"
        );
    }

    #[test]
    fn a_rotated_pad_reaches_the_instance() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Obround {
                    width: Nm::new(2_000_000),
                    height: Nm::new(500_000),
                    rotation: etcharion_model::Deg::new(90.0),
                },
            },
        );
        layer.add_object(ObjectKind::Flash, 10, Nm::new(0), &[point(0, 0)], &[]);
        let mut board = Board::new();
        board.push(layer);
        let scene = Scene::build(&board);
        let expected = 90.0_f32.to_radians();
        assert!(
            (scene.shapes[0].rotation - expected).abs() < 1e-4,
            "the obround's rotation must reach the shader"
        );
    }

    #[test]
    fn flashes_and_draws_take_their_own_colour() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.colors.flash = [255, 0, 0, 255];
        layer.colors.draw = [0, 255, 0, 255];
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(100_000),
            &[point(0, 0), point(1_000_000, 0)],
            &[],
        );
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(500_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::new(0),
            &[point(2_000_000, 0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let scene = Scene::build(&board);
        assert_eq!(scene.segments[0].colour, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(scene.shapes[0].colour, [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn traces_become_capsules() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(200_000),
            &[
                point(0, 0),
                point(1_000_000, 0),
                point(1_000_000, 1_000_000),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        let scene = Scene::build(&board);
        assert_eq!(scene.segments.len(), 2);
        assert_eq!(board.object_count(), 1);
        assert_eq!(scene.bounds, [-0.1, -0.1, 1.1, 1.1]);
    }

    #[test]
    fn circles_become_rounded_boxes() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[point(5_000_000, 5_000_000)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        let scene = Scene::build(&board);
        assert_eq!(scene.shapes.len(), 1);
        let shape = scene.shapes[0];
        assert_eq!(shape.half, [0.5, 0.5]);
        assert_eq!(shape.radius, 0.5);
        assert_eq!(shape.centre, [5.0, 5.0]);
    }

    #[test]
    fn regions_triangulate() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                point(0, 0),
                point(10_000_000, 0),
                point(10_000_000, 10_000_000),
                point(0, 10_000_000),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        let scene = Scene::build(&board);
        assert_eq!(scene.triangles.len(), 6);
        assert_eq!(scene.failed_regions, 0);
    }

    #[test]
    fn a_drilled_pad_becomes_a_ring() {
        let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(2_000_000),
                },
            },
        );
        copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
        let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(800_000),
                },
            },
        );
        drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(0, 0)], &[]);
        let mut board = Board::new();
        board.push(copper);
        board.push(drill);

        let scene = Scene::build(&board);
        let copper = scene
            .layers
            .iter()
            .find(|layer| layer.kind == LayerKind::Copper)
            .expect("copper range");
        assert!(
            copper.shapes.is_empty(),
            "a drilled pad is triangulated, not instanced"
        );
        let triangles =
            &scene.triangles[copper.triangles.start as usize..copper.triangles.end as usize];
        assert!(!triangles.is_empty());
        let has_hole_vertex = triangles.iter().any(|vertex| {
            let radius = vertex.position[0].hypot(vertex.position[1]);
            (radius - 0.4).abs() < 0.02
        });
        assert!(has_hole_vertex, "the drill boundary must be in the pad");
        let drill = scene
            .layers
            .iter()
            .find(|layer| layer.kind == LayerKind::Drill)
            .expect("drill range");
        assert_eq!(drill.shapes.len(), 1, "the drill still draws its disc");
    }

    #[test]
    fn a_slotted_pad_gets_a_capsule_hole() {
        let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Rectangle {
                    width: Nm::new(3_000_000),
                    height: Nm::new(1_200_000),
                    rotation: etcharion_model::Deg::new(0.0),
                    corner: etcharion_model::CornerStyle::Square,
                    mirror: etcharion_model::Mirror::None,
                    corner_size: Nm::ZERO,
                },
            },
        );
        copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
        let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(600_000),
                },
            },
        );
        drill.add_object(
            ObjectKind::Trace,
            1,
            Nm::new(600_000),
            &[point(-800_000, 0), point(800_000, 0)],
            &[],
        );
        let mut board = Board::new();
        board.push(copper);
        board.push(drill);

        let scene = Scene::build(&board);
        let copper = scene
            .layers
            .iter()
            .find(|layer| layer.kind == LayerKind::Copper)
            .expect("copper range");
        assert!(copper.shapes.is_empty());
        let triangles =
            &scene.triangles[copper.triangles.start as usize..copper.triangles.end as usize];
        let slot_end = triangles
            .iter()
            .any(|vertex| vertex.position[0] > 1.0 && vertex.position[1].abs() < 0.32);
        assert!(slot_end, "the slot's cap must be cut from the pad");
    }

    #[test]
    fn an_npth_opening_disappears_under_the_hole() {
        let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
        mask.apertures.insert(
            12,
            Aperture {
                code: 12,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(3_200_000),
                },
            },
        );
        mask.add_object(ObjectKind::Flash, 12, Nm::ZERO, &[point(0, 0)], &[]);
        let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            2,
            Aperture {
                code: 2,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(3_200_000),
                },
            },
        );
        drill.add_object(ObjectKind::Flash, 2, Nm::ZERO, &[point(0, 0)], &[]);
        let mut board = Board::new();
        board.push(mask);
        board.push(drill);

        let scene = Scene::build(&board);
        let mask = scene
            .layers
            .iter()
            .find(|layer| layer.kind == LayerKind::SolderMask)
            .expect("mask range");
        assert!(mask.shapes.is_empty());
        assert_eq!(mask.gated.len(), 1);
        assert!(mask.gated[0].cut.is_empty(), "the opening is the hole");
        assert!(!mask.gated[0].fallback.is_empty());
        let drill = scene
            .layers
            .iter()
            .find(|layer| layer.kind == LayerKind::Drill)
            .expect("drill range");
        assert_eq!(drill.shapes.len(), 1);
    }

    #[test]
    fn a_pad_without_a_drill_stays_instanced() {
        let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(2_000_000),
                },
            },
        );
        copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
        let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(800_000),
                },
            },
        );
        drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(8_000_000, 0)], &[]);
        let mut board = Board::new();
        board.push(copper);
        board.push(drill);

        let scene = Scene::build(&board);
        let copper = scene
            .layers
            .iter()
            .find(|layer| layer.kind == LayerKind::Copper)
            .expect("copper range");
        assert_eq!(copper.shapes.len(), 1);
        assert!(copper.gated.is_empty());
    }

    #[test]
    fn clear_objects_are_counted_not_drawn() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.add_object_with_polarity(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[], true);
        let mut board = Board::new();
        board.push(layer);

        let scene = Scene::build(&board);
        assert_eq!(scene.skipped_clear, 1);
        assert!(scene.shapes.is_empty());
    }
}
