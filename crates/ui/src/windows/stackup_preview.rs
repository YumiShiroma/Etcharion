//! The board-shaped geometry behind the Stackup window's 2D section.
//!
//! The section follows the board, not the window: a stackup row is a slice of
//! the board's real outline, and the strip runs across the whole document. Every
//! top-level outline ring is a body, so a 2×2 panel is one strip with four
//! boards' holes in it, not four strips side by side. Each contour is sampled to
//! [`MAX_OUTLINE_POINTS`], the cutout list to [`MAX_CUTOUTS`] and the body list
//! to [`MAX_PLATES`]; the fallback rectangle is used only when no outline layer
//! has a contour.
//!
//! The pass collects the rows as [`Band`]s in the stacked order, the section line
//! and the drill hits that line crosses. The section painter therefore reads the
//! stackup and the board's own drill layer, never a drawn draft. A hole is a gap
//! at its own x; hits the line crosses within a few points of each other are one
//! gap, not one stripe per hit.
//!
//! Every drill flash counts, whatever tool it uses: a via is a plated hit and a
//! component hole is not, and the section needs both. The tool's plating and
//! hole class are what mark the wall; a board that carries no tool table keeps
//! the wall unplated rather than inventing a barrel.
//!
//! All limits are constants below: plates, outline points per contour, cutouts
//! and drill hits.

use crate::*;
use etcharion_model::{
    ApertureShape, Board, HoleKind, LayerKind, LayerSide, ObjectKind, Plating, StackupKind,
};

mod line;
mod outline;
mod section;

use line::Drill;
pub(crate) use line::{SectionModel, SectionNote};
pub(super) use section::{
    BAND_EDGE, Band, SectionGap, band_rects, gap_rects, ruler_marks, section_heights,
};
/// The copper floor and the merge distance are asserted by the section tests.
#[cfg(test)]
pub(super) use section::{COPPER_MIN, MERGE_GAP, SectionHit};

/// Slabs (stackup rows) the section builds at most.
///
/// A stackup is two rows per copper layer at most, so a real board never comes
/// near this; a malformed import that carries thousands of rows is cut here so
/// one bad file cannot turn the strip into thousands of bands a frame.
pub(super) const MAX_SLABS: usize = 256;

/// Board bodies one document draws at most.
///
/// A panel is a grid of bodies, and a malformed outline layer could carry
/// thousands of rings; the cap keeps one bad file from turning the section into
/// thousands of plates a frame. A 2×2 panel needs four.
pub(super) const MAX_PLATES: usize = 64;

/// Points kept from one outline contour, outer ring or cutout.
pub(super) const MAX_OUTLINE_POINTS: usize = 200;

/// Internal outline cutouts one plate carries.
pub(super) const MAX_CUTOUTS: usize = 32;

/// Drill hits the section samples.
pub(super) const MAX_HOLES: usize = 400;

/// What a band represents, which decides its fill and its edge.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum SlabKind {
    /// A copper row.
    Copper,
    /// An insulating row.
    Dielectric,
    /// A solder-mask or silkscreen row, a thin skin.
    Skin,
}

/// Everything the section needs, built in one pass.
pub(super) struct Preview {
    /// The rows as section bands, in the stackup's own order.
    pub(super) bands: Vec<Band>,
    /// The document's x span in board millimetres.
    pub(super) span: [f32; 2],
    /// The section line and the hits it crosses.
    pub(super) section: SectionModel,
}

/// Builds the bands, the hole sample and the section line.
pub(super) fn build(
    rows: &[etcharion_model::StackupRow],
    board: &Board,
    bounds: [f32; 4],
    localizer: &Localizer,
) -> Preview {
    let plates = outline::plates(board, size(board, bounds), bounds);
    let rows = &rows[..rows.len().min(MAX_SLABS)];
    let span = board_extent(&plates);
    let drills = drill_holes(board, &plates);
    let rings: Vec<Vec<[f64; 2]>> = plates.iter().map(|plate| plate.outer.clone()).collect();
    let section = SectionModel::new(drills, &rings);
    let mut bands = Vec::with_capacity(rows.len());
    let mut copper = 0usize;
    for row in rows {
        let kind = slab_kind(&row.row, board);
        let (fill, edge) = band_colours(&row.row, board, kind, copper);
        if kind == SlabKind::Copper {
            copper += 1;
        }
        bands.push(Band {
            name: row.row.name.clone(),
            kind: kind_word(&row.row, board, kind, localizer),
            thickness: format!("{:.3}", Nm::new(row.row.thickness_nm.max(0)).to_mm()),
            material: row.row.material.clone(),
            slab: kind,
            mm: Nm::new(row.row.thickness_nm.max(0)).to_mm() as f32,
            fill,
            edge,
        });
    }

    Preview {
        bands,
        span,
        section,
    }
}

/// The document's x span in board millimetres.
fn board_extent(plates: &[outline::Plate]) -> [f32; 2] {
    let mut x = [f64::INFINITY, f64::NEG_INFINITY];
    for point in plates.iter().flat_map(|plate| &plate.outer) {
        x[0] = x[0].min(point[0]);
        x[1] = x[1].max(point[0]);
    }
    [x[0] as f32, x[1] as f32]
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
/// component hole is not, and the section needs both. A hit outside every body
/// is left out, because the line cannot cross what is not board.
fn drill_holes(board: &Board, plates: &[outline::Plate]) -> Vec<Drill> {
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
            if outline::plate_at(plates, point).is_none() {
                continue;
            }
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
                plated: tool.plating == Plating::Plated || tool.hole == HoleKind::Via,
            });
            if drills.len() == MAX_HOLES {
                break 'layers;
            }
        }
    }
    drills
}

/// The laminate fill of a dielectric row: a warm grey-green that no copper
/// tone reaches, so the body reads as one material.
const LAMINATE: [u8; 3] = [70, 78, 68];

/// The cut edge of the laminate, a near-black green.
const LAMINATE_EDGE: [u8; 3] = [24, 30, 24];

/// The top copper tone.
const COPPER: [u8; 3] = [214, 148, 58];

/// The cut edge of a copper band.
const COPPER_EDGE: [u8; 3] = [92, 63, 26];

/// The fill and the darker cut line of one band.
///
/// A copper row's face is copper; a laminate row keeps the body tone, and a
/// mask or silk skin keeps its own muted tone.
fn band_colours(
    row: &etcharion_model::StackupLayer,
    board: &Board,
    kind: SlabKind,
    copper_depth: usize,
) -> (egui::Color32, egui::Color32) {
    match kind {
        SlabKind::Dielectric => (shade(LAMINATE, 1.0), shade(LAMINATE_EDGE, 1.0)),
        SlabKind::Copper => (
            shade(copper_colour(row, board, copper_depth), 1.0),
            shade(COPPER_EDGE, 1.0),
        ),
        SlabKind::Skin => {
            let muted = mute(skin_colour(row, board));
            (shade(muted, 1.0), shade(muted, 0.45))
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

/// The kind of band a row makes.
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
