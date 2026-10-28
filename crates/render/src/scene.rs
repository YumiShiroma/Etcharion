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

use etcharion_model::{ApertureShape, Board, LayerKind, LayerSide, MacroShape, ObjectKind, Point};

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

/// Draw ranges of one layer.
#[derive(Clone, Debug, Default)]
pub struct LayerRange {
    /// Semantic kind, so the viewer can filter documentation layers.
    pub kind: LayerKind,
    /// Segment instance range.
    pub segments: Range<u32>,
    /// Shape instance range.
    pub shapes: Range<u32>,
    /// Region vertex range.
    pub triangles: Range<u32>,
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
    /// Builds the scene from a board.
    #[must_use]
    pub fn build(board: &Board) -> Self {
        let mut scene = Self::default();
        let mut bounds: Option<[f32; 4]> = None;

        for layer in &board.layers {
            let colour = layer_colour(layer.kind, layer.side);
            let mut range = LayerRange {
                kind: layer.kind,
                segments: scene.segments.len() as u32..0,
                shapes: scene.shapes.len() as u32..0,
                triangles: scene.triangles.len() as u32..0,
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
                        push_polyline(
                            &mut scene.segments,
                            points,
                            object.width,
                            colour,
                            &mut bounds,
                        );
                    }
                    ObjectKind::Flash => {
                        let aperture = layer.apertures.get(&object.aperture);
                        match aperture.map(|aperture| &aperture.shape) {
                            Some(ApertureShape::Macro { shapes }) => {
                                push_macro(
                                    &mut scene.shapes,
                                    &mut scene.triangles,
                                    points[0],
                                    shapes,
                                    colour,
                                    &mut bounds,
                                );
                            }
                            Some(ApertureShape::Polygon {
                                diameter,
                                vertices,
                                rotation,
                            }) => {
                                let ring = polygon_flash_points(
                                    points[0], *diameter, *vertices, *rotation,
                                );
                                push_polygon_triangles(
                                    &mut scene.triangles,
                                    &ring,
                                    colour,
                                    &mut bounds,
                                );
                            }
                            Some(shape) => {
                                push_flash(
                                    &mut scene.shapes,
                                    points[0],
                                    shape,
                                    colour,
                                    &mut bounds,
                                );
                            }
                            None => {}
                        }
                    }
                    ObjectKind::Region => {
                        let holes = layer.object_holes(object).collect::<Vec<_>>();
                        if !push_region(&mut scene.triangles, points, &holes, colour, &mut bounds) {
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

fn push_flash(
    out: &mut Vec<ShapeInstance>,
    centre: Point,
    shape: &ApertureShape,
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) {
    let x = mm(centre.x.get());
    let y = mm(centre.y.get());

    let (half, radius) = match shape {
        ApertureShape::Circle { diameter } => {
            let r = mm(diameter.get()) * 0.5;
            ([r, r], r)
        }
        ApertureShape::Rectangle { width, height } => {
            ([mm(width.get()) * 0.5, mm(height.get()) * 0.5], 0.0)
        }
        ApertureShape::Obround { width, height } => {
            let half = [mm(width.get()) * 0.5, mm(height.get()) * 0.5];
            (half, half[0].min(half[1]))
        }
        // Polygons are triangulated by the caller; macros are expanded there too.
        ApertureShape::Polygon { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Unsupported => return,
    };

    grow(bounds, x - half[0], y - half[1]);
    grow(bounds, x + half[0], y + half[1]);
    out.push(ShapeInstance {
        centre: [x, y],
        half,
        radius,
        rotation: 0.0,
        colour,
    });
}

fn push_macro(
    out: &mut Vec<ShapeInstance>,
    triangles: &mut Vec<RegionVertex>,
    centre: Point,
    shapes: &[MacroShape],
    colour: [f32; 4],
    bounds: &mut Option<[f32; 4]>,
) {
    let ox = mm(centre.x.get());
    let oy = mm(centre.y.get());

    for shape in shapes {
        match shape {
            MacroShape::Circle {
                centre: offset,
                diameter,
            } => {
                let r = mm(diameter.get()) * 0.5;
                let x = ox + mm(offset.x.get());
                let y = oy + mm(offset.y.get());
                grow(bounds, x - r, y - r);
                grow(bounds, x + r, y + r);
                out.push(ShapeInstance {
                    centre: [x, y],
                    half: [r, r],
                    radius: r,
                    rotation: 0.0,
                    colour,
                });
            }
            MacroShape::Rectangle {
                centre: offset,
                width,
                height,
                rotation,
            } => {
                let half = [mm(width.get()) * 0.5, mm(height.get()) * 0.5];
                let x = ox + mm(offset.x.get());
                let y = oy + mm(offset.y.get());
                let reach = half[0].hypot(half[1]);
                grow(bounds, x - reach, y - reach);
                grow(bounds, x + reach, y + reach);
                out.push(ShapeInstance {
                    centre: [x, y],
                    half,
                    radius: 0.0,
                    rotation: rotation.to_radians() as f32,
                    colour,
                });
            }
            MacroShape::Polygon { points } => {
                if points.len() < 3 {
                    continue;
                }
                let absolute = points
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
    }
}

fn polygon_flash_points(
    centre: Point,
    diameter: etcharion_model::Nm,
    vertices: u32,
    rotation: etcharion_model::Deg,
) -> Vec<Point> {
    let count = vertices.max(3) as usize;
    let radius = diameter.get() as f64 / 2.0;
    let start = rotation.get().to_radians();
    (0..count)
        .map(|index| {
            let angle = start + std::f64::consts::TAU * index as f64 / count as f64;
            Point::new(
                etcharion_model::Nm::new(centre.x.get() + (radius * angle.cos()).round() as i64),
                etcharion_model::Nm::new(centre.y.get() + (radius * angle.sin()).round() as i64),
            )
        })
        .collect()
}

fn push_polygon_triangles(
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

fn push_region(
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

/// Colour for a layer kind and side.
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
