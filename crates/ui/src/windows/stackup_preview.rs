//! The board-shaped geometry behind the Stackup window's preview.
//!
//! The preview follows the board, not the window: every stackup row is a slice
//! of the board's real outline, extruded to the row's thickness. A dielectric
//! row is a solid plate of laminate. A copper row is the same plate with a solid
//! copper face, and the layer's own artwork (trace bands, aperture flashes, arcs,
//! regions and polygons) laid over that face as one-point outlines in one darker
//! tone: a real plane carries thousands of segments, and filling each of them
//! turns the plate into a dithered field instead of copper with traces on it. The
//! outline is its real ring with its stored cutouts, sampled but never reduced to
//! a convex hull or a bounding box; the fallback rectangle is used only when no
//! outline layer has a contour.
//!
//! The same pass also collects what the 2D section needs: the rows as
//! [`Band`]s in the stacked order, the section line and the drill hits that line
//! crosses. The section painter therefore reads the stackup and the board's own
//! drill layer, never a drawn draft. The section is one strip across the whole
//! document, not a column per body: the bands run the board's full width and a
//! hole is a gap at its own x. Hits the line crosses within a few points of each
//! other are one gap, not one stripe per hit.
//!
//! A document is not necessarily one board. Every top-level outline ring is a
//! body, so a 2×2 panel draws four plates and every plate keeps its own cutouts
//! and drills. The 2.5D view cuts all of them on the same two planes.
//!
//! Drill hits cut every plate. A hit at or above [`HOLE_CUT_MIN_MM`] gets a
//! cylindrical wall and a hole in each slab; a smaller via stays a mark on the
//! top face, because cutting hundreds of 0.1 mm hits through every plate costs
//! more faces than the diagram is worth. All limits are constants below: plates,
//! outline points per contour, cutouts, drill hits and total faces.
//!
//! Heights are screen points, not millimetres: [`THICKNESS_SCALE`] turns a
//! row's thickness into a proportional height, and [`EXPLODE`] is the gap the
//! exploded view inserts between rows. Both are points, so the separation stays
//! visible whatever the board's size is. The plan outline is projected in board
//! millimetres and scaled by the painter; the height is added after that scale.
//!
//! The projection is the mockup's shallow parallelepiped: the plan keeps its x
//! and the depth shears right by [`DEPTH_DX`] and down by [`DEPTH_DY`] for every
//! millimetre of the board's y. A [`Cut`] takes the near-right quadrant off the
//! sheared plan, and the painter exposes both cut faces.
//!
//! The rows are built tight: a slab's elevation is the material above it, and
//! the seam the `Gaps` toggle opens is its own offset, so the diagram's gaps are
//! a choice of the window and never part of the thickness. The height bar and the
//! total label still read the board's own millimetres.

use crate::*;
use etcharion_model::{
    ApertureShape, Board, HoleKind, LayerKind, LayerSide, ObjectKind, Plating, StackupKind,
};

mod artwork;
mod line;
mod outline;
mod section;

use artwork::FaceShape;
pub(crate) use line::{Drill, SectionModel, SectionNote};
use outline::Plate;

pub(super) use section::{
    BAND_EDGE, Band, SECTION_GAP, SectionGap, band_rects, gap_rects, ruler_marks, section_heights,
};
/// The copper floor, one hit and the merge distance are asserted by the section
/// tests only.
#[cfg(test)]
pub(super) use section::{COPPER_MIN, MERGE_GAP, SectionHit};

/// Slabs (stackup rows) the preview builds at most.
///
/// A stackup is two rows per copper layer at most, so a real board never comes
/// near this; a malformed import that carries thousands of rows is cut here so
/// one bad file cannot turn the diagram into thousands of polygons a frame.
pub(super) const MAX_SLABS: usize = 256;

/// Board bodies one document draws at most.
///
/// A panel is a grid of bodies, and a malformed outline layer could carry
/// thousands of rings; the cap keeps one bad file from turning the preview into
/// thousands of plates a frame. A 2×2 panel needs four.
pub(super) const MAX_PLATES: usize = 64;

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

/// Artwork outlines one plate draws as strokes.
///
/// Each trace, pad and region is one outline plus its stored holes; a dense
/// pour carries thousands. Past this count the rest of the plate's artwork is
/// left out and the window's header says `artwork thinned`, so a huge board
/// costs a bounded number of lines a frame instead of crawling.
pub(super) const MAX_ARTWORK_STROKES: usize = 256;

/// Smallest drill diameter that is cut through the plates, in millimetres.
///
/// Below it a hit is a top-face mark: cutting 0.1 mm vias through every plate
/// multiplies the hole walls without changing what the diagram says.
pub(super) const HOLE_CUT_MIN_MM: f64 = 0.25;

/// Points in one projected hole ring.
const HOLE_POINTS: usize = 12;

/// How far the depth axis moves right per millimetre of the board's y.
///
/// The mockup's `0.62·cos 30°` rounds to `0.54`: with [`DEPTH_DY`] it gives the
/// shallow parallelepiped of the reference, where the plan is about twice as
/// wide as it is deep.
pub(super) const DEPTH_DX: f32 = 0.54;

/// How far the depth axis moves down per millimetre of the board's y.
///
/// The mockup's `0.36` is a third of the width shear, so the near edge of the
/// plan sits low enough for the front cut face to read.
pub(super) const DEPTH_DY: f32 = 0.36;

/// The slope of a constant-board-x cut in the projection.
///
/// A plane `x = k` is drawn as the line `screen_x - SHEAR·screen_y = k'`; the
/// constant comes from the projection, the slope is the ratio of the two depth
/// steps, exactly `0.54 / 0.36`.
pub(super) const SHEAR: f32 = 1.5;

/// The near-right quadrant the 2.5D view removes, as a fraction of the board.
const CUT_X: f64 = 0.55;
const CUT_Y: f64 = 0.45;

/// Screen points per millimetre of stackup thickness.
///
/// The height stays proportional to the stored rows, so a thicker core is a
/// thicker plate and the height bar's millimetres are the board's own. A real
/// 0.740 mm stack is about 74 points here: enough for the cut face to carry its
/// foils and names, and inside the mockup's 60–80 point band.
pub(super) const THICKNESS_SCALE: f64 = 100.0;

/// A mask or silk row is a skin, never a full-thickness plate.
const SKIN_MM: f64 = 0.05;

/// Screen-space gap the explosion inserts below each row but the last.
///
/// It is applied after the plan projection, so it does not shrink with a large
/// board or vanish in a small window: every layer is pulled apart by the same
/// readable distance. The `Gaps` toggle decides whether the diagram shows it.
pub(super) const EXPLODE: f64 = 12.0;

/// The two cut planes of the 2.5D view, in projected millimetres.
///
/// The near-right quadrant is `x` past the first plane and `y` past the second.
/// The x plane is sheared with the depth, so in screen points it satisfies
/// `x - SHEAR·y = x`; the y plane is the horizontal line `y = y`.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub(crate) struct Cut {
    /// The constant of the board-x cut plane.
    pub(crate) x: f32,
    /// The screen y of the board-y cut plane.
    pub(crate) y: f32,
}

/// The three candidate stack views.
///
/// [`Section`](StackView::Section) is the default: the stack as a 2D cut, one
/// band per row. [`Cutaway`](StackView::Cutaway) is the same stack in the
/// cabinet projection with its near-right quadrant taken off, so the laminate
/// faces and the copper rows are read in the round; [`Exploded`](StackView::Exploded)
/// fans the projected rows apart instead.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum StackView {
    /// The exploded deck, fanned horizontally and in depth.
    Exploded,
    /// The stack with its near-right quadrant cut away.
    Cutaway,
    /// The vertical section through the boards on the chosen line.
    #[default]
    Section,
}

/// Thinnest projected plate, in points.
///
/// A 0.035 mm foil is 1.26 points at [`THICKNESS_SCALE`]; the floor only stops
/// a zero-thickness row from collapsing its wall to nothing.
const MIN_DROP: f32 = 0.8;

/// The laminate fill of a dielectric row: a warm grey-green that no copper
/// tone reaches, so the body reads as one material and the foils as another.
const LAMINATE: [u8; 3] = [70, 78, 68];

/// The cut edge of the laminate, a near-black green.
const LAMINATE_EDGE: [u8; 3] = [24, 30, 24];

/// The side wall of a laminate plate, darker than its face.
const LAMINATE_WALL: [u8; 3] = [44, 50, 42];

/// The top copper tone.
const COPPER: [u8; 3] = [214, 148, 58];

/// The cut edge of a copper inlay and of the foil slice it sits in.
const COPPER_EDGE: [u8; 3] = [92, 63, 26];

/// How much darker than its face a copper row's artwork is drawn.
///
/// The face is already copper, so the artwork is texture on a layer, not a
/// second material: one flat tone, dark enough to read against the face and
/// light enough that a dense plane stays copper rather than turning into a
/// black smear.
const ARTWORK: f32 = 0.62;

/// What a slab represents, which decides its fill and its face source.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum SlabKind {
    /// A copper row, a laminate slice with the layer's artwork inlaid.
    Copper,
    /// An insulating row, a plain laminate slice.
    Dielectric,
    /// A solder-mask or silkscreen row, a thin copy of its layer's artwork.
    Skin,
}

/// One filled silhouette, projected into plan coordinates (millimetres).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Face {
    /// Outer ring.
    pub(super) outer: Vec<[f32; 2]>,
    /// Cutouts inside the outer ring.
    pub(super) holes: Vec<Vec<[f32; 2]>>,
    /// Triangles of the outer ring, computed once for concave artwork.
    pub(super) triangles: Vec<[u32; 3]>,
    /// Outer edge pairs, joined by a vertical wall when the slab is drawn.
    /// Empty for a flat inlay.
    pub(super) walls: Vec<(u32, u32)>,
    /// The body the face belongs to; an inlay is clipped to that plate.
    pub(super) plate: usize,
}

/// One cut drill hit on a slab: the ring its wall descends from.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Hole {
    /// The hole's ring in plan coordinates.
    pub(super) ring: Vec<[f32; 2]>,
    /// The body the hole is drilled through.
    pub(super) plate: usize,
}

/// One extruded slab, in plan millimetres and screen points.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Slab {
    /// The board bodies: one outline per instance, walled.
    pub(super) bodies: Vec<Face>,
    /// The copper or mask/silk artwork lying on the plates' top faces.
    pub(super) inlays: Vec<Face>,
    /// Drill hits cut through the plates.
    pub(super) holes: Vec<Hole>,
    /// Thickness in screen points.
    pub(super) drop: f32,
    /// Depth of the top face from the stack's top, in points, without seams.
    pub(super) elevation: f32,
    /// The seam below the stack's top this row would sit at with `Gaps` on.
    pub(super) offset: f32,
    /// Whether this is copper, dielectric or a mask/silk skin.
    pub(super) kind: SlabKind,
    /// Fill of the plate's top face.
    pub(super) top: egui::Color32,
    /// Fill of the foot, which shows through as the side wall.
    pub(super) side: egui::Color32,
    /// One-point cut line around the plate and its inlays.
    pub(super) edge: egui::Color32,
    /// Fill of the artwork on the top face: a copper row's darker copper,
    /// a mask or silk skin's own muted tone.
    pub(super) inlay: egui::Color32,
}

/// Everything the preview needs, built in one pass.
pub(super) struct Preview {
    /// Slabs, top to bottom.
    pub(super) slabs: Vec<Slab>,
    /// Projected small-via marks on the top face, in plan coordinates.
    pub(super) holes: Vec<Vec<[f32; 2]>>,
    /// Projected plan extent, in millimetres.
    pub(super) plan: [f32; 2],
    /// Screen-point height of the stacked material, without the gaps.
    pub(super) lift: f32,
    /// Screen-point height of the exploded stack, gaps included.
    pub(super) stack: f32,
    /// The rows as section bands, in the stackup's own order.
    pub(super) bands: Vec<Band>,
    /// The document's x span in board millimetres.
    pub(super) span: [f32; 2],
    /// The two planes the 2.5D view cuts on.
    pub(super) cut: Cut,
    /// The section line and the hits it crosses.
    pub(super) section: SectionModel,
    /// Whether a copper plate carried more artwork than its stroke cap.
    pub(super) thinned: bool,
}

/// Builds the slabs, the hole rings, the section bands and the diagram's extents.
pub(super) fn build(
    rows: &[etcharion_model::StackupRow],
    board: &Board,
    bounds: [f32; 4],
    localizer: &Localizer,
) -> Preview {
    let plates = outline::plates(board, size(board, bounds), bounds);
    let rows = &rows[..rows.len().min(MAX_SLABS)];
    let heights: Vec<f64> = rows
        .iter()
        .map(|row| slab_height(&row.row, board))
        .collect();
    let lift = heights.iter().sum::<f64>();
    let gaps = EXPLODE * rows.len().saturating_sub(1) as f64;
    let stack = lift + gaps;
    let (min, max) = plan_extent(&plates);
    let centre = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5];
    let plan = |point: [f64; 2]| project(point, centre);
    let span = board_extent(&plates);
    let depth = board_depth(&plates);
    let cut = cut_planes(span, depth, centre);

    let drills = drill_holes(board, &plates);
    let marks = drills
        .iter()
        .filter(|drill| !drill.cut)
        .map(|drill| hole_ring(drill, &plan))
        .collect();
    let rings: Vec<Vec<[f64; 2]>> = plates.iter().map(|plate| plate.outer.clone()).collect();
    let section = SectionModel::new(drills.clone(), &rings);
    let body_shapes: Vec<FaceShape> = plates
        .iter()
        .map(|plate| FaceShape {
            outer: plate.outer.clone(),
            holes: plate.holes.clone(),
        })
        .collect();
    let mut slabs = Vec::with_capacity(rows.len());
    let mut bands = Vec::with_capacity(rows.len());
    let mut above = 0.0;
    let mut budget = MAX_FACES;
    let mut copper = 0usize;
    let mut thinned = false;
    for (index, (row, height)) in rows.iter().zip(&heights).enumerate() {
        let kind = slab_kind(&row.row, board);
        let shades = shades(&row.row, board, kind, copper);
        if kind == SlabKind::Copper {
            copper += 1;
        }
        let bodies = body_shapes
            .iter()
            .enumerate()
            .map(|(plate, shape)| project_face(shape, &plan, true, plate))
            .collect();
        let mut inlays = Vec::new();
        for shape in faces_for(&row.row, board, kind, budget) {
            if inlays.len() >= budget {
                break;
            }
            let Some(plate) = shape
                .outer
                .first()
                .and_then(|point| outline::plate_at(&plates, *point))
            else {
                continue;
            };
            inlays.push(project_face(&shape, &plan, false, plate));
        }
        budget = budget.saturating_sub(inlays.len());
        thinned |= kind == SlabKind::Copper && over_stroke_cap(&inlays);
        let holes = drills
            .iter()
            .filter(|drill| drill.cut)
            .map(|drill| Hole {
                ring: hole_ring(drill, &plan),
                plate: drill.plate,
            })
            .collect();
        slabs.push(Slab {
            bodies,
            inlays,
            holes,
            drop: (*height as f32).max(MIN_DROP),
            elevation: above as f32,
            offset: (EXPLODE * index as f64) as f32,
            kind,
            top: shades.0,
            side: shades.1,
            edge: shades.2,
            inlay: shades.3,
        });
        bands.push(Band {
            name: row.row.name.clone(),
            kind: kind_word(&row.row, board, kind, localizer),
            thickness: format!("{:.3}", Nm::new(row.row.thickness_nm.max(0)).to_mm()),
            material: row.row.material.clone(),
            slab: kind,
            mm: Nm::new(row.row.thickness_nm.max(0)).to_mm() as f32,
            fill: match kind {
                SlabKind::Skin => shades.3,
                SlabKind::Copper | SlabKind::Dielectric => shades.0,
            },
            edge: shades.2,
        });
        above += height;
    }

    Preview {
        slabs,
        holes: marks,
        plan: [(max[0] - min[0]) as f32, (max[1] - min[1]) as f32],
        lift: lift as f32,
        stack: stack as f32,
        bands,
        span,
        cut,
        section,
        thinned,
    }
}

/// Reports whether any one plate carries more artwork outlines than the cap.
fn over_stroke_cap(inlays: &[Face]) -> bool {
    let mut counts = [0usize; MAX_PLATES];
    for face in inlays {
        let plate = face.plate.min(MAX_PLATES - 1);
        counts[plate] += 1 + face.holes.len();
        if counts[plate] > MAX_ARTWORK_STROKES {
            return true;
        }
    }
    false
}

/// The document's x span in board millimetres.
fn board_extent(plates: &[Plate]) -> [f32; 2] {
    let mut x = [f64::INFINITY, f64::NEG_INFINITY];
    for point in plates.iter().flat_map(|plate| &plate.outer) {
        x[0] = x[0].min(point[0]);
        x[1] = x[1].max(point[0]);
    }
    [x[0] as f32, x[1] as f32]
}

/// The document's y span in board millimetres.
fn board_depth(plates: &[Plate]) -> [f32; 2] {
    let mut y = [f64::INFINITY, f64::NEG_INFINITY];
    for point in plates.iter().flat_map(|plate| &plate.outer) {
        y[0] = y[0].min(point[1]);
        y[1] = y[1].max(point[1]);
    }
    [y[0] as f32, y[1] as f32]
}

/// The two cut planes, mapped into the centred projected space.
///
/// The x cut is the plane `x = k`; its projection satisfies
/// `x' - SHEAR·y' = k - centre_x + SHEAR·centre_y`. The y cut is the horizontal
/// line `y' = DEPTH_DY·k - centre_y`.
fn cut_planes(span: [f32; 2], depth: [f32; 2], centre: [f64; 2]) -> Cut {
    let x = f64::from(span[0]) + f64::from(span[1] - span[0]) * CUT_X;
    let y = f64::from(depth[0]) + f64::from(depth[1] - depth[0]) * CUT_Y;
    Cut {
        x: (x - centre[0] + f64::from(SHEAR) * centre[1]) as f32,
        y: (y * f64::from(DEPTH_DY) - centre[1]) as f32,
    }
}

/// The localised kind word the section prints under a row's name.
fn kind_word(
    row: &etcharion_model::StackupLayer,
    board: &Board,
    kind: SlabKind,
    localizer: &Localizer,
) -> String {
    let layer = row.layer_index.and_then(|index| board.layers.get(index));
    let key = match kind {
        SlabKind::Dielectric => "stackup-kind-dielectric",
        SlabKind::Skin => match layer.map(|layer| layer.kind()) {
            Some(LayerKind::SolderMask) => "stackup-kind-mask",
            _ => "stackup-kind-silk",
        },
        SlabKind::Copper => match layer.map(|layer| layer.side) {
            Some(LayerSide::Top) => "stackup-kind-top",
            Some(LayerSide::Bottom) => "stackup-kind-bottom",
            _ => "stackup-kind-inner",
        },
    };
    localizer.tr(key)
}

/// Applies the sheared plan projection, centred on `centre`.
fn project(point: [f64; 2], centre: [f64; 2]) -> [f32; 2] {
    let (x, y) = (point[0], point[1]);
    [
        (x + y * f64::from(DEPTH_DX) - centre[0]) as f32,
        (y * f64::from(DEPTH_DY) - centre[1]) as f32,
    ]
}

/// The projected plan bounds of every body's outer ring.
fn plan_extent(plates: &[Plate]) -> ([f64; 2], [f64; 2]) {
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for point in plates.iter().flat_map(|plate| &plate.outer) {
        let x = point[0] + point[1] * f64::from(DEPTH_DX);
        let y = point[1] * f64::from(DEPTH_DY);
        min[0] = min[0].min(x);
        min[1] = min[1].min(y);
        max[0] = max[0].max(x);
        max[1] = max[1].max(y);
    }
    (min, max)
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

/// The artwork one row contributes, in board millimetres.
fn faces_for(
    row: &etcharion_model::StackupLayer,
    board: &Board,
    kind: SlabKind,
    budget: usize,
) -> Vec<FaceShape> {
    match kind {
        SlabKind::Dielectric => Vec::new(),
        SlabKind::Copper | SlabKind::Skin => row
            .layer_index
            .and_then(|index| board.layers.get(index))
            .map_or_else(Vec::new, |layer| artwork::faces(layer, budget)),
    }
}

/// Projects one board-space silhouette into plan coordinates.
fn project_face(
    shape: &FaceShape,
    plan: &impl Fn([f64; 2]) -> [f32; 2],
    walled: bool,
    plate: usize,
) -> Face {
    let outer: Vec<[f32; 2]> = shape.outer.iter().map(|point| plan(*point)).collect();
    let holes = shape
        .holes
        .iter()
        .map(|hole| hole.iter().map(|point| plan(*point)).collect())
        .collect();
    let triangles = triangulate(&outer);
    let walls = if walled {
        (0..outer.len())
            .map(|index| (index as u32, ((index + 1) % outer.len()) as u32))
            .collect()
    } else {
        Vec::new()
    };
    Face {
        outer,
        holes,
        triangles,
        walls,
        plate,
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

/// Samples the drill layers' round hits inside any body.
///
/// Every drill flash counts, whatever tool it uses: a via is a plated hit and a
/// component hole is not, and the section needs both. The tool's plating and
/// hole class are what mark the wall; a board that carries no tool table keeps
/// the wall unplated rather than inventing a barrel.
fn drill_holes(board: &Board, plates: &[Plate]) -> Vec<Drill> {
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
                centre.x.get() as f64 / 1_000_000.0,
                centre.y.get() as f64 / 1_000_000.0,
            ];
            let Some(plate) = outline::plate_at(plates, point) else {
                continue;
            };
            let diameter = Nm::new(diameter.get().max(0)).to_mm();
            if diameter <= 0.0 {
                continue;
            }
            let tool = layer
                .drill_tools
                .get(&object.aperture)
                .copied()
                .unwrap_or_default();
            drills.push(Drill {
                point,
                radius: diameter * 0.5,
                cut: diameter >= HOLE_CUT_MIN_MM,
                plated: tool.plating == Plating::Plated || tool.hole == HoleKind::Via,
                plate,
            });
            if drills.len() == MAX_HOLES {
                break 'layers;
            }
        }
    }
    drills
}

/// The projected plan ring of one drill hit.
fn hole_ring(drill: &Drill, plan: &impl Fn([f64; 2]) -> [f32; 2]) -> Vec<[f32; 2]> {
    (0..HOLE_POINTS)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / HOLE_POINTS as f64;
            let (sin_a, cos_a) = angle.sin_cos();
            let local = [drill.radius * cos_a, drill.radius * sin_a];
            let point = plan(drill.point);
            [
                point[0] + (local[0] + local[1] * f64::from(DEPTH_DX)) as f32,
                point[1] + (local[1] * f64::from(DEPTH_DY)) as f32,
            ]
        })
        .collect()
}

/// The four precomputed shades of one slab: face, wall, edge and inlay.
///
/// A copper row's face is copper and its inlay is one darker copper, so the
/// plate reads as a metal layer and its artwork as texture; a laminate row keeps
/// the body tone on both, and a mask or silk skin keeps its own muted tone.
fn shades(
    row: &etcharion_model::StackupLayer,
    board: &Board,
    kind: SlabKind,
    copper_depth: usize,
) -> (egui::Color32, egui::Color32, egui::Color32, egui::Color32) {
    let laminate = shade(LAMINATE, 1.0);
    let wall = shade(LAMINATE_WALL, 1.0);
    match kind {
        SlabKind::Dielectric => (
            laminate,
            wall,
            shade(LAMINATE_EDGE, 1.0),
            shade(LAMINATE, 1.0),
        ),
        SlabKind::Copper => {
            let face = copper_colour(row, board, copper_depth);
            (
                shade(face, 1.0),
                wall,
                shade(COPPER_EDGE, 1.0),
                shade(face, ARTWORK),
            )
        }
        SlabKind::Skin => {
            let muted = mute(skin_colour(row, board));
            (laminate, wall, shade(muted, 0.45), shade(muted, 1.0))
        }
    }
}

/// A metal fill: top copper forward, each inner layer a little darker.
fn copper_colour(row: &etcharion_model::StackupLayer, board: &Board, depth: usize) -> [u8; 3] {
    let side = row
        .layer_index
        .and_then(|index| board.layers.get(index))
        .map_or(LayerSide::Top, |layer| layer.side);
    let base = match side {
        LayerSide::Bottom => [198.0, 126.0, 52.0],
        _ => [
            f32::from(COPPER[0]),
            f32::from(COPPER[1]),
            f32::from(COPPER[2]),
        ],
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

/// Pulls a skin colour toward the laminate so no mask or silk plate shouts.
fn mute(base: [u8; 3]) -> [u8; 3] {
    let mix = |value: u8, target: u8| (f32::from(value) * 0.7 + f32::from(target) * 0.3) as u8;
    [
        mix(base[0], LAMINATE[0]),
        mix(base[1], LAMINATE[1]),
        mix(base[2], LAMINATE[2]),
    ]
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
    millimetres * THICKNESS_SCALE
}

/// Splits a projected ring into triangles by ear clipping.
///
/// `egui::Shape::convex_polygon` fills across a notch, and the artwork carries
/// concave flashes, so the indices are computed once here rather than every
/// frame. The ring itself keeps every point in order.
pub(super) fn triangulate(points: &[[f32; 2]]) -> Vec<[u32; 3]> {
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
