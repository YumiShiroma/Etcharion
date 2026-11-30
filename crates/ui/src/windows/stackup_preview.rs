//! The board-shaped geometry behind the Stackup window's preview.
//!
//! The preview follows the board, not the window: a copper row's plate is the
//! copper layer's own artwork (trace bands, aperture flashes, arcs, regions and
//! polygons) and a dielectric row is the outline's plate. The outline is its
//! real ring with its stored cutouts, sampled but never reduced to a convex hull
//! or a bounding box; the fallback rectangle is used only when no outline layer
//! has a contour.
//!
//! Drill hits cut every plate. A hit at or above [`HOLE_CUT_MIN_MM`] gets a
//! cylindrical wall and a hole in each slab; a smaller via stays a mark on the
//! top face, because cutting hundreds of 0.1 mm hits through every plate costs
//! more faces than the diagram is worth. All limits are constants below: plates,
//! outline points per contour, cutouts, drill hits and total faces.
//!
//! Each slab is raised in a cabinet projection and drawn from pre-projected
//! points and precomputed triangle indices, so a frame only scales vertices.
//!
//! The stack is drawn exploded: every row keeps its proportional height, and a
//! fixed pre-scale gap is inserted below it, so the cut shows copper, laminate,
//! copper … with a visible seam. The gaps never enter the thickness: the height
//! bar and the total label still read the board's own millimetres.

use crate::*;
use etcharion_model::{ApertureShape, Board, LayerKind, LayerSide, ObjectKind, StackupKind};

mod artwork;
mod outline;

use artwork::FaceShape;
use outline::Plate;

/// Slabs (stackup rows) the preview builds at most.
///
/// A stackup is two rows per copper layer at most, so a real board never comes
/// near this; a malformed import that carries thousands of rows is cut here so
/// one bad file cannot turn the diagram into thousands of polygons a frame.
pub(super) const MAX_SLABS: usize = 256;

/// Points kept from one outline contour, outer ring or cutout.
pub(super) const MAX_OUTLINE_POINTS: usize = 200;

/// Internal outline cutouts one plate carries.
pub(super) const MAX_CUTOUTS: usize = 32;

/// Drill hits the preview samples, whether cut through the plates or marked on
/// the top face.
pub(super) const MAX_HOLES: usize = 400;

/// Silhouettes the whole stack carries, over every copper row.
///
/// A plane built from thousands of segments would otherwise make the preview
/// heavier than the board it describes; the cap stops the artwork pass across
/// all rows, not per row.
pub(super) const MAX_FACES: usize = 6_000;

/// Smallest drill diameter that is cut through the plates, in millimetres.
///
/// Below it a hit is a top-face mark: cutting 0.1 mm vias through every plate
/// multiplies the hole walls without changing what the diagram says.
pub(super) const HOLE_CUT_MIN_MM: f64 = 0.25;

/// Points in one projected hole ring.
const HOLE_POINTS: usize = 12;

/// Cabinet projection: a slight plan rotation and a flattened depth axis.
const ROTATION: f64 = 0.18;

/// Vertical exaggeration: a 1.6 mm board is a readable slab, but every row
/// still sits at its own depth in proportion to its thickness.
pub(super) const VERTICAL_SCALE: f64 = 12.0;

/// A mask or silk row is a skin, never a full-thickness plate.
const SKIN_MM: f64 = 0.05;

/// Screen-space gap the explosion inserts below each row but the last.
///
/// It lives in pre-scale units, like every height on a slab, so scaling the
/// diagram scales the seam with it and the millimetre label stays true.
pub(super) const EXPLODE: f64 = 3.0;

/// The laminate fill of a dielectric row: a warm grey-green that no copper
/// tone reaches, so the body reads as one material and the foils as another.
const LAMINATE: [u8; 3] = [70, 78, 68];

/// What a slab represents, which decides its fill and its face source.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum SlabKind {
    /// A copper row, drawn from its layer's artwork.
    Copper,
    /// An insulating row, drawn as the outline's plate.
    Dielectric,
    /// A solder-mask or silkscreen row, a thin copy of its layer's artwork.
    Skin,
}

/// One filled silhouette on a slab, in pre-scale screen units.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Face {
    /// Outer ring.
    pub(super) outer: Vec<[f32; 2]>,
    /// Cutouts inside the outer ring.
    pub(super) holes: Vec<Vec<[f32; 2]>>,
    /// Triangles of the outer ring, computed once for concave artwork.
    pub(super) triangles: Vec<[u32; 3]>,
}

/// One cut drill hit as it meets a slab: the ring on the top face and the
/// projected wall through the slab's own height.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Hole {
    /// The hole on this slab's top face.
    pub(super) ring: Vec<[f32; 2]>,
    /// The cylindrical wall, a ring around the top and the foot.
    pub(super) wall: Vec<[f32; 2]>,
}

/// One extruded slab, in pre-scale units.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Slab {
    /// The silhouettes that make the plate's face.
    pub(super) faces: Vec<Face>,
    /// Drill hits cut through this plate.
    pub(super) holes: Vec<Hole>,
    /// Screen-space drop from the top face to the foot.
    pub(super) drop: f32,
    /// Top-face height above the board's bottom, in screen units.
    pub(super) elevation: f32,
    /// How far the explosion pushed this row down, in screen units.
    pub(super) offset: f32,
    /// Whether this is copper, dielectric or a mask/silk skin.
    pub(super) kind: SlabKind,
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
    /// Projected small-via marks on the top face.
    pub(super) holes: Vec<Vec<[f32; 2]>>,
    /// Projected plan extent, before the height is added.
    pub(super) plan: [f32; 2],
    /// Screen-space height of the stacked material, without the gaps.
    pub(super) lift: f32,
    /// Screen-space height of the exploded stack, gaps included.
    pub(super) stack: f32,
}

/// Builds the slabs, the hole rings and the diagram's extents.
pub(super) fn build(
    rows: &[etcharion_model::StackupRow],
    board: &Board,
    bounds: [f32; 4],
) -> Preview {
    let plate = outline::plate(board, size(board, bounds), bounds);
    let rows = &rows[..rows.len().min(MAX_SLABS)];
    let heights: Vec<f64> = rows
        .iter()
        .map(|row| slab_height(&row.row, board))
        .collect();
    let lift = heights.iter().sum::<f64>();
    let gaps = EXPLODE * rows.len().saturating_sub(1) as f64;
    let stack = lift + gaps;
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
    for point in &plate.outer {
        let plan = project(*point);
        min[0] = min[0].min(plan[0]);
        min[1] = min[1].min(plan[1]);
        max[0] = max[0].max(plan[0]);
        max[1] = max[1].max(plan[1]);
    }
    // The top row keeps its proportional elevation; each row below sits a gap
    // lower than its stored thickness alone would place it.
    let centre = [
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1] - lift + gaps) * 0.5,
    ];
    let screen = |point: [f64; 2], z: f64| {
        let plan = project(point);
        [
            (plan[0] - centre[0]) as f32,
            (plan[1] - z - centre[1]) as f32,
        ]
    };

    let drills = drill_holes(board, &plate);
    let marks = drills
        .iter()
        .filter(|drill| !drill.cut)
        .map(|drill| hole_ring(drill, &screen, lift))
        .collect();
    let mut slabs = Vec::with_capacity(rows.len());
    let mut elevation = lift;
    let mut offset = 0.0;
    let mut budget = MAX_FACES;
    let mut copper = 0usize;
    for (row, height) in rows.iter().zip(&heights) {
        let kind = slab_kind(&row.row, board);
        let shades = shades(&row.row, board, kind, copper);
        if kind == SlabKind::Copper {
            copper += 1;
        }
        let shapes = faces_for(&row.row, board, &plate, kind, budget);
        let mut faces = Vec::with_capacity(shapes.len());
        for shape in shapes {
            if faces.len() >= budget {
                break;
            }
            faces.push(project_face(
                &shape,
                plate.origin,
                &screen,
                elevation - offset,
            ));
        }
        budget = budget.saturating_sub(faces.len());
        let holes = drills
            .iter()
            .filter(|drill| drill.cut)
            .map(|drill| cut_hole(drill, &screen, elevation - offset, *height))
            .collect();
        slabs.push(Slab {
            faces,
            holes,
            drop: *height as f32,
            elevation: (elevation - offset) as f32,
            offset: offset as f32,
            kind,
            top: shades.0,
            side: shades.1,
            edge: shades.2,
        });
        elevation -= height;
        offset += EXPLODE;
    }

    Preview {
        slabs,
        holes: marks,
        plan: [(max[0] - min[0]) as f32, (max[1] - min[1]) as f32],
        lift: lift as f32,
        stack: stack as f32,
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

/// The silhouettes one row contributes.
fn faces_for(
    row: &etcharion_model::StackupLayer,
    board: &Board,
    plate: &Plate,
    kind: SlabKind,
    budget: usize,
) -> Vec<FaceShape> {
    match kind {
        SlabKind::Dielectric => vec![FaceShape {
            outer: plate.outer.clone(),
            holes: plate.holes.clone(),
        }],
        SlabKind::Copper | SlabKind::Skin => row
            .layer_index
            .and_then(|index| board.layers.get(index))
            .map_or_else(Vec::new, |layer| artwork::faces(layer, budget)),
    }
}

/// Projects one board-space silhouette onto a slab at `z`.
fn project_face(
    shape: &FaceShape,
    origin: [f64; 2],
    screen: &impl Fn([f64; 2], f64) -> [f32; 2],
    z: f64,
) -> Face {
    let relative = |point: &[f64; 2]| [point[0] - origin[0], point[1] - origin[1]];
    let outer: Vec<[f32; 2]> = shape
        .outer
        .iter()
        .map(|point| screen(relative(point), z))
        .collect();
    let holes = shape
        .holes
        .iter()
        .map(|hole| {
            hole.iter()
                .map(|point| screen(relative(point), z))
                .collect()
        })
        .collect();
    let triangles = triangulate(&outer);
    Face {
        outer,
        holes,
        triangles,
    }
}

/// Keeps at most `limit` points, evenly spaced, in their original order.
pub(super) fn sampled(points: &[[f64; 2]], limit: usize) -> Vec<[f64; 2]> {
    if points.len() <= limit {
        return points.to_vec();
    }
    (0..limit)
        .map(|index| points[index * points.len() / limit])
        .collect()
}

/// Twice the signed area of a ring.
pub(super) fn signed_area(ring: &[[f64; 2]]) -> f64 {
    let mut area = 0.0;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        area += a[0] * b[1] - b[0] * a[1];
    }
    area
}

/// One sampled drill hit, in plate-relative millimetres.
struct Drill {
    point: [f64; 2],
    radius: f64,
    /// Whether it is large enough to cut through every plate.
    cut: bool,
}

/// Samples the drill layer's round hits inside the plate.
fn drill_holes(board: &Board, plate: &Plate) -> Vec<Drill> {
    let total: usize = board
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Drill)
        .map(|layer| layer.objects.len())
        .sum();
    let step = total.div_ceil(MAX_HOLES * 8).max(1);
    let mut drills = Vec::new();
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
            if !outline::inside(&plate.outer, point)
                || plate.holes.iter().any(|hole| outline::inside(hole, point))
            {
                continue;
            }
            let diameter = Nm::new(diameter.get().max(0)).to_mm();
            if diameter <= 0.0 {
                continue;
            }
            drills.push(Drill {
                point,
                radius: diameter * 0.5,
                cut: diameter >= HOLE_CUT_MIN_MM,
            });
            if drills.len() == MAX_HOLES {
                break 'layers;
            }
        }
    }
    drills
}

/// The projected ring of one drill hit at height `z`.
fn hole_ring(drill: &Drill, screen: &impl Fn([f64; 2], f64) -> [f32; 2], z: f64) -> Vec<[f32; 2]> {
    let centre = screen(drill.point, z);
    let (sin, cos) = ROTATION.sin_cos();
    (0..HOLE_POINTS)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / HOLE_POINTS as f64;
            let (sin_a, cos_a) = angle.sin_cos();
            let local = [drill.radius * cos_a, drill.radius * sin_a];
            let rx = local[0] * cos - local[1] * sin;
            let ry = local[0] * sin + local[1] * cos;
            [
                centre[0] + (rx + ry * 0.5) as f32,
                centre[1] + (ry * 0.45) as f32,
            ]
        })
        .collect()
}

/// A cut hole's ring and wall through one slab's height.
fn cut_hole(
    drill: &Drill,
    screen: &impl Fn([f64; 2], f64) -> [f32; 2],
    z: f64,
    height: f64,
) -> Hole {
    let ring = hole_ring(drill, screen, z);
    let mut wall = ring.clone();
    wall.extend(
        ring.iter()
            .rev()
            .map(|point| [point[0], point[1] + height as f32]),
    );
    Hole { ring, wall }
}

/// The three precomputed shades of one slab: face, side wall and edge.
fn shades(
    row: &etcharion_model::StackupLayer,
    board: &Board,
    kind: SlabKind,
    copper_depth: usize,
) -> (egui::Color32, egui::Color32, egui::Color32) {
    let base = match kind {
        SlabKind::Copper => copper_colour(row, board, copper_depth),
        SlabKind::Dielectric => LAMINATE,
        SlabKind::Skin => skin_colour(row, board),
    };
    // Copper keeps its two depth tones and brightens at the cut; the laminate
    // takes a darker wall and a lighter green-grey edge, so the two material
    // edges never read as the same line.
    let (wall, edge) = match kind {
        SlabKind::Copper => (0.55, 1.45),
        SlabKind::Dielectric => (0.52, 1.78),
        SlabKind::Skin => (0.60, 1.40),
    };
    (shade(base, 1.0), shade(base, wall), shade(base, edge))
}

/// A metal fill: top copper forward, each inner layer a little darker.
fn copper_colour(row: &etcharion_model::StackupLayer, board: &Board, depth: usize) -> [u8; 3] {
    let side = row
        .layer_index
        .and_then(|index| board.layers.get(index))
        .map_or(LayerSide::Top, |layer| layer.side);
    let base = match side {
        LayerSide::Bottom => [198.0, 126.0, 52.0],
        _ => [214.0, 148.0, 58.0],
    };
    let fade = 0.9_f32.powi(depth as i32);
    [
        (base[0] * fade) as u8,
        (base[1] * fade) as u8,
        (base[2] * fade) as u8,
    ]
}

/// A mask or silk fill from the layer's own colour set.
fn skin_colour(row: &etcharion_model::StackupLayer, board: &Board) -> [u8; 3] {
    let Some(layer) = row.layer_index.and_then(|index| board.layers.get(index)) else {
        return [170, 170, 160];
    };
    let [r, g, b, _] = layer_colour(layer.kind(), layer.side);
    [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
}

/// Multiplies a base colour by `factor`, clamped to the channel range.
fn shade(base: [u8; 3], factor: f32) -> egui::Color32 {
    let channel = |value: u8| (f32::from(value) * factor).clamp(0.0, 255.0) as u8;
    egui::Color32::from_rgb(channel(base[0]), channel(base[1]), channel(base[2]))
}

/// The kind of plate a row makes.
fn slab_kind(row: &etcharion_model::StackupLayer, board: &Board) -> SlabKind {
    if row.kind == StackupKind::Dielectric {
        return SlabKind::Dielectric;
    }
    match row
        .layer_index
        .and_then(|index| board.layers.get(index))
        .map(|layer| layer.kind())
    {
        Some(LayerKind::SolderMask | LayerKind::Silkscreen) => SlabKind::Skin,
        _ => SlabKind::Copper,
    }
}

/// One row's screen height, following its stored thickness.
fn slab_height(row: &etcharion_model::StackupLayer, board: &Board) -> f64 {
    let millimetres = Nm::new(row.thickness_nm.max(0)).to_mm();
    let millimetres = if slab_kind(row, board) == SlabKind::Skin {
        millimetres.min(SKIN_MM)
    } else {
        millimetres
    };
    millimetres * VERTICAL_SCALE
}

/// Splits a projected ring into triangles by ear clipping.
///
/// `egui::Shape::convex_polygon` fills across a notch, and the artwork carries
/// concave flashes, so the indices are computed once here rather than every
/// frame. The ring itself keeps every point in order.
fn triangulate(points: &[[f32; 2]]) -> Vec<[u32; 3]> {
    if points.len() < 3 {
        return Vec::new();
    }
    let mut ring: Vec<usize> = (0..points.len()).collect();
    if signed_area_f32(points) < 0.0 {
        ring.reverse();
    }
    let mut triangles = Vec::new();
    let mut guard = ring.len() * ring.len();
    while ring.len() > 3 && guard > 0 {
        guard -= 1;
        let mut clipped = false;
        for position in 0..ring.len() {
            let previous = ring[(position + ring.len() - 1) % ring.len()];
            let current = ring[position];
            let next = ring[(position + 1) % ring.len()];
            let ear = [points[previous], points[current], points[next]];
            if cross(ear[0], ear[1], ear[2]) <= f32::EPSILON {
                continue;
            }
            let blocked = ring.iter().any(|other| {
                *other != previous
                    && *other != current
                    && *other != next
                    && in_triangle(points[*other], ear)
            });
            if blocked {
                continue;
            }
            triangles.push([previous as u32, current as u32, next as u32]);
            ring.remove(position);
            clipped = true;
            break;
        }
        if !clipped {
            break;
        }
    }
    if ring.len() == 3 {
        triangles.push([ring[0] as u32, ring[1] as u32, ring[2] as u32]);
    }
    triangles
}

/// Twice the signed area of a projected ring.
fn signed_area_f32(points: &[[f32; 2]]) -> f32 {
    let mut sum = 0.0;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum
}

/// The turn at `b`: positive, zero or negative for left, straight and right.
fn cross(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Reports whether `point` is inside the triangle `ear`.
fn in_triangle(point: [f32; 2], ear: [[f32; 2]; 3]) -> bool {
    let a = cross(ear[0], ear[1], point);
    let b = cross(ear[1], ear[2], point);
    let c = cross(ear[2], ear[0], point);
    a >= 0.0 && b >= 0.0 && c >= 0.0
}
