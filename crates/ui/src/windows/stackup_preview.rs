//! The board-shaped geometry behind the Stackup window's preview.
//!
//! The preview is built once per cached key and drawn from pre-projected
//! points. The plate is the outline's own ring when the outline layer carries
//! one simple convex contour without holes, and the outline's bounding
//! rectangle otherwise; every slab is that plate raised in a cabinet projection
//! with a slight plan rotation. Two filled polygons per slab — the foot in the
//! side shade and the top face over it — give the side wall without one quad
//! per sampled edge, so the frame stays cheap however finely the outline is
//! sampled.

use crate::*;
use etcharion_model::{ApertureShape, Board, LayerKind, ObjectKind};

/// Slabs the preview builds at most.
///
/// A stackup is two rows per copper layer at most, so a real board never comes
/// near this; a malformed import that carries thousands of rows is cut here so
/// one bad file cannot turn the diagram into thousands of polygons a frame.
pub(super) const MAX_SLABS: usize = 256;

/// Points the plate keeps from the outline, however many the layer carries.
pub(super) const MAX_OUTLINE_POINTS: usize = 200;

/// Drill hits the top face shows at most.
pub(super) const MAX_HOLES: usize = 400;

/// Points in one projected hole ellipse.
const HOLE_POINTS: usize = 12;

/// Cabinet projection: a slight plan rotation and a flattened depth axis.
const ROTATION: f64 = 0.18;

/// One extruded slab, in pre-scale units.
///
/// `face` is the top polygon; the foot is the same polygon moved down by
/// `drop` in screen units. Storing both shades and the edge colour here means a
/// frame only multiplies points by its scale.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Slab {
    /// The top face.
    pub(super) face: Vec<[f32; 2]>,
    /// Screen-space drop from the top face to the foot.
    pub(super) drop: f32,
    /// Fill of the top face.
    pub(super) top: egui::Color32,
    /// Fill of the foot, which shows through as the side wall.
    pub(super) side: egui::Color32,
    /// Stroke around both faces.
    pub(super) edge: egui::Color32,
}

/// Everything the preview needs, built in one pass.
pub(super) struct Preview {
    /// Slabs, top to bottom.
    pub(super) slabs: Vec<Slab>,
    /// Projected hole ellipses on the top face.
    pub(super) holes: Vec<Vec<[f32; 2]>>,
    /// Projected plan extent, before the height is added.
    pub(super) plan: [f32; 2],
    /// Screen-space height of the whole stack.
    pub(super) lift: f32,
}

/// The plate in board coordinates, relative to its own lower-left corner.
struct Plate {
    /// Outline points, in millimetres.
    points: Vec<[f64; 2]>,
    /// Lower-left corner of the outline, in millimetres.
    origin: [f64; 2],
    /// Width and height of the outline, in millimetres.
    size: [f64; 2],
}

/// Builds the slabs, the hole ellipses and the diagram's extents.
pub(super) fn build(
    rows: &[etcharion_model::StackupRow],
    board: &Board,
    bounds: [f32; 4],
) -> Preview {
    let plate = plate(board, bounds);
    let total = rows
        .iter()
        .take(MAX_SLABS)
        .map(|row| row.row.thickness_nm.max(0))
        .sum::<i64>() as f64
        / 1_000_000.0;
    let heights: Vec<f64> = rows
        .iter()
        .take(MAX_SLABS)
        .map(|row| {
            Nm::new(row.row.thickness_nm.max(0))
                .to_mm()
                .max(total * 0.02)
                * 12.0
        })
        .collect();
    let lift = heights.iter().sum::<f64>();
    let (sin, cos) = ROTATION.sin_cos();
    let project = |point: [f64; 2]| {
        let x = point[0];
        let y = point[1];
        let rx = x * cos - y * sin;
        let ry = x * sin + y * cos;
        [rx + ry * 0.5, ry * 0.45]
    };
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for point in &plate.points {
        let plan = project(*point);
        min[0] = min[0].min(plan[0]);
        min[1] = min[1].min(plan[1]);
        max[0] = max[0].max(plan[0]);
        max[1] = max[1].max(plan[1]);
    }
    let centre = [(min[0] + max[0]) * 0.5, (min[1] + max[1] - lift) * 0.5];
    let screen = |point: [f64; 2], z: f64| {
        let plan = project(point);
        [
            (plan[0] - centre[0]) as f32,
            (plan[1] - z - centre[1]) as f32,
        ]
    };

    let mut slabs = Vec::with_capacity(heights.len());
    let mut elevation = lift;
    for (row, height) in rows.iter().take(MAX_SLABS).zip(&heights) {
        let face = plate
            .points
            .iter()
            .map(|point| screen(*point, elevation))
            .collect();
        let (top, side, edge) = shades(row, board);
        slabs.push(Slab {
            face,
            drop: *height as f32,
            top,
            side,
            edge,
        });
        elevation -= height;
    }

    let holes = hole_rings(&plate, &screen, lift, board);
    Preview {
        slabs,
        holes,
        plan: [(max[0] - min[0]) as f32, (max[1] - min[1]) as f32],
        lift: lift as f32,
    }
}

/// Width and height the caption states, in millimetres.
pub(super) fn size(board: &Board, bounds: [f32; 4]) -> [f64; 2] {
    if let Some(outline) = board.outline_bounds() {
        return [outline.width().to_mm(), outline.height().to_mm()];
    }
    [
        f64::from((bounds[2] - bounds[0]).max(0.1)),
        f64::from((bounds[3] - bounds[1]).max(0.1)),
    ]
}

/// The plate: the outline ring when it is one convex contour, else its box.
fn plate(board: &Board, bounds: [f32; 4]) -> Plate {
    if let Some((mut points, origin)) = outline_ring(board) {
        if signed_area(&points) < 0.0 {
            points.reverse();
        }
        let points = sampled(&points, MAX_OUTLINE_POINTS);
        let size = size(board, bounds);
        return Plate {
            points,
            origin,
            size,
        };
    }
    let size = size(board, bounds);
    let [width, height] = size;
    Plate {
        points: vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]],
        origin: [bounds[0] as f64, bounds[1] as f64],
        size,
    }
}

/// The largest convex, hole-free outline contour, in millimetres.
fn outline_ring(board: &Board) -> Option<(Vec<[f64; 2]>, [f64; 2])> {
    let mut best: Option<(f64, Vec<[f64; 2]>, [f64; 2])> = None;
    for layer in board
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Outline)
    {
        for object in &layer.objects {
            if object.kind == ObjectKind::Flash || object.hole_count != 0 {
                continue;
            }
            let points = layer.object_points(object);
            if points.len() < 3 {
                continue;
            }
            let mut ring: Vec<[f64; 2]> = points
                .iter()
                .map(|point| {
                    [
                        point.x.get() as f64 / 1_000_000.0,
                        point.y.get() as f64 / 1_000_000.0,
                    ]
                })
                .collect();
            if ring.len() > 1 && ring.first() == ring.last() {
                ring.pop();
            }
            if ring.len() < 3 || !convex(&ring) {
                continue;
            }
            let area = signed_area(&ring).abs();
            let min = ring.iter().fold([f64::INFINITY; 2], |min, point| {
                [min[0].min(point[0]), min[1].min(point[1])]
            });
            if best.as_ref().is_none_or(|(best, _, _)| area > *best) {
                best = Some((area, ring, min));
            }
        }
    }
    best.map(|(_, ring, origin)| (ring, origin))
}

/// Keeps at most `limit` points, evenly spaced, in their original order.
fn sampled(points: &[[f64; 2]], limit: usize) -> Vec<[f64; 2]> {
    if points.len() <= limit {
        return points.to_vec();
    }
    (0..limit)
        .map(|index| points[index * points.len() / limit])
        .collect()
}

/// Reports whether a ring is convex and encloses an area.
fn convex(ring: &[[f64; 2]]) -> bool {
    if signed_area(ring).abs() < 1e-9 {
        return false;
    }
    let mut sign = 0.0;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        let c = ring[(index + 2) % ring.len()];
        let cross = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        if cross.abs() < 1e-12 {
            continue;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    sign != 0.0
}

/// Twice the signed area of a ring.
fn signed_area(ring: &[[f64; 2]]) -> f64 {
    let mut area = 0.0;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        area += a[0] * b[1] - b[0] * a[1];
    }
    area
}

/// Projects the drill layer's round hits onto the top face.
fn hole_rings(
    plate: &Plate,
    screen: &impl Fn([f64; 2], f64) -> [f32; 2],
    lift: f64,
    board: &Board,
) -> Vec<Vec<[f32; 2]>> {
    let total: usize = board
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Drill)
        .map(|layer| layer.objects.len())
        .sum();
    let step = total.div_ceil(MAX_HOLES * 8).max(1);
    let mut holes = Vec::new();
    let (sin, cos) = ROTATION.sin_cos();
    'layers: for layer in board
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Drill)
    {
        for object in layer.objects.iter().step_by(step) {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(ApertureShape::Circle { diameter }) =
                layer.apertures.get(&object.aperture).map(|a| &a.shape)
            else {
                continue;
            };
            let Some(centre) = layer.object_points(object).first() else {
                continue;
            };
            let point = [
                centre.x.get() as f64 / 1_000_000.0 - plate.origin[0],
                centre.y.get() as f64 / 1_000_000.0 - plate.origin[1],
            ];
            if point[0] < 0.0
                || point[1] < 0.0
                || point[0] > plate.size[0]
                || point[1] > plate.size[1]
                || !inside(&plate.points, point)
            {
                continue;
            }
            let radius = Nm::new(diameter.get().max(0)).to_mm() * 0.5;
            let centre = screen(point, lift);
            let mut ring = Vec::with_capacity(HOLE_POINTS);
            for index in 0..HOLE_POINTS {
                let angle = std::f64::consts::TAU * index as f64 / HOLE_POINTS as f64;
                let (sin_a, cos_a) = angle.sin_cos();
                let local = [radius * cos_a, radius * sin_a];
                let rx = local[0] * cos - local[1] * sin;
                let ry = local[0] * sin + local[1] * cos;
                ring.push([
                    centre[0] + (rx + ry * 0.5) as f32,
                    centre[1] + (ry * 0.45) as f32,
                ]);
            }
            holes.push(ring);
            if holes.len() == MAX_HOLES {
                break 'layers;
            }
        }
    }
    holes
}

/// Ray-casts a point against the plate.
fn inside(ring: &[[f64; 2]], point: [f64; 2]) -> bool {
    let mut inside = false;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        if (a[1] > point[1]) != (b[1] > point[1])
            && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

/// The three precomputed shades of one slab.
fn shades(
    row: &etcharion_model::StackupRow,
    board: &Board,
) -> (egui::Color32, egui::Color32, egui::Color32) {
    let base = slab_colour(&row.row, board);
    match row.row.kind {
        // Copper keeps a warm edge, so adjacent copper reads as metal.
        etcharion_model::StackupKind::Copper => (
            base.gamma_multiply(1.22),
            base.gamma_multiply(0.68),
            base.gamma_multiply(0.42),
        ),
        // Dielectric stays grey and matte, with a softer edge.
        etcharion_model::StackupKind::Dielectric => (
            base.gamma_multiply(1.18),
            base.gamma_multiply(0.82),
            base.gamma_multiply(0.58),
        ),
    }
}

/// The fill of one slab: the copper layer's colour, or the dielectric's grey.
fn slab_colour(row: &etcharion_model::StackupLayer, board: &Board) -> egui::Color32 {
    match row.kind {
        etcharion_model::StackupKind::Copper => row
            .layer_index
            .and_then(|index| board.layers.get(index))
            .map_or_else(
                || egui::Color32::from_rgb(200, 140, 40),
                |layer| {
                    let [r, g, b, _] = layer_colour(layer.kind(), layer.side);
                    egui::Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
                },
            ),
        etcharion_model::StackupKind::Dielectric => egui::Color32::from_rgb(70, 74, 82),
    }
}
