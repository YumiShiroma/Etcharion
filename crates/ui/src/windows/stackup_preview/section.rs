//! The 2D section of the stackup: one band per row, cut on the section line.
//!
//! A band is a row, not an outline: its height follows the stored thickness
//! scaled to the pane, and a copper row keeps at least [`COPPER_MIN`] points so
//! a 35 µm foil stays visible. The heights are computed here, apart from the
//! painter, so the arrangement can be asserted without a window.
//!
//! The strip is a cut through the board bodies on the line `y = section`. A drill
//! hit the line crosses is a gap through every band it passes, at the hit's own x
//! and width; a hit off the line does not appear, because the section only sees
//! the material the line crosses. The hits come from the same drill sample the
//! 2.5D view cuts its plates with.

use super::SlabKind;
use crate::*;

/// Smallest drawn height of a copper band, in points.
///
/// [`super::THICKNESS_SCALE`] turns a 0.035 mm foil into 1.26 points, which
/// disappears on a thin stack; the floor keeps one foil one visible line.
pub(crate) const COPPER_MIN: f32 = 2.0;

/// Separation the `Gaps` toggle inserts between bands, in points.
///
/// The 2D pane only needs a seam between rows; the 2.5D projection uses its own
/// larger stride, because a plate's edge has to clear the one above it.
pub(crate) const SECTION_GAP: f32 = 4.0;

/// Narrowest drawn hole gap, in points.
///
/// A real 0.3 mm via on a 200 mm board is under a pixel wide; the floor keeps
/// the section's own subject visible without changing the hit's centre.
const MIN_GAP: f32 = 2.4;

/// How close two hits have to be drawn to be one gap, in points.
///
/// A real line crosses several hits within a few points of each other: drawn
/// apart, each is its own thin gap and the strip reads as stripes rather than as
/// a board with holes in it. The drawn gaps are merged at this distance, and the
/// merged gap keeps the count of the hits it covers.
pub(crate) const MERGE_GAP: f32 = 3.0;

/// The one-point edge drawn between two bands.
///
/// The bands touch: the mockup has no gutter between the rows, so the only thing
/// between two of them is this line, not a border around each band.
pub(crate) const BAND_EDGE: f32 = 1.0;

/// One row of the section, with the text the window prints beside it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Band {
    /// The row's name.
    pub(crate) name: String,
    /// The localised kind word: top, inner, bottom, dielectric, mask or silk.
    pub(crate) kind: String,
    /// The row's thickness, as millimetres without the unit.
    pub(crate) thickness: String,
    /// The row's material.
    pub(crate) material: String,
    /// What the row is, which decides its floor and its edge.
    pub(crate) slab: SlabKind,
    /// The row's stored thickness, in millimetres.
    pub(crate) mm: f32,
    /// Fill of the band.
    pub(crate) fill: egui::Color32,
    /// The darker cut line of the band.
    pub(crate) edge: egui::Color32,
}

/// One drill hit the section line crosses, in plate-relative millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SectionHit {
    /// Centre along the board's own x.
    pub(crate) centre: f32,
    /// Hit radius.
    pub(crate) radius: f32,
    /// Whether the wall is a copper barrel, as a via or a plated tool is.
    pub(crate) plated: bool,
}

/// One gap the section line cuts through the strip.
///
/// Hits drawn within [`MERGE_GAP`] of each other are one gap: ten hits a few
/// points apart are a hole in a board, not ten stripes, and the gap still knows
/// how many hits it covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SectionGap {
    /// The gap on the strip, from its first band to its last.
    pub(crate) rect: egui::Rect,
    /// Drill hits merged into this gap.
    pub(crate) hits: usize,
    /// Whether any of those hits has a copper barrel.
    pub(crate) plated: bool,
}

/// One drawn height per band, in points, for a strip of `room` points.
///
/// `real` keeps the stored proportions; without it every row is the same
/// height, so a thin stack still has room for its labels. `gap` is the
/// separation the caller inserts between bands: it is taken out of `room`
/// before the bands are measured, so the strip never overflows the pane.
///
/// A copper row is never shorter than [`COPPER_MIN`]. When the floors push the
/// stack past the pane, the excess is taken from the bands' free part, so the
/// foils stay visible and the laminate gives up the room instead.
pub(crate) fn section_heights(bands: &[Band], room: f32, real: bool, gap: f32) -> Vec<f32> {
    let count = bands.len();
    if count == 0 {
        return Vec::new();
    }
    let room = (room - gap * count.saturating_sub(1) as f32).max(1.0);
    let equal = room / count as f32;
    if !real {
        return vec![equal; count];
    }
    let total: f64 = bands.iter().map(|band| f64::from(band.mm.max(0.0))).sum();
    if total <= f64::EPSILON {
        return vec![equal; count];
    }
    let scale = f64::from(room) / total;
    let floors: Vec<f32> = bands
        .iter()
        .map(|band| {
            if band.slab == SlabKind::Copper {
                COPPER_MIN
            } else {
                0.0
            }
        })
        .collect();
    let mut heights: Vec<f32> = bands
        .iter()
        .map(|band| (f64::from(band.mm.max(0.0)) * scale) as f32)
        .collect();
    for (height, floor) in heights.iter_mut().zip(&floors) {
        *height = height.max(*floor);
    }
    let drawn: f32 = heights.iter().sum();
    if drawn > room {
        let reserved: f32 = floors.iter().sum();
        let free_room = (room - reserved).max(0.0);
        let free: f32 = heights
            .iter()
            .zip(&floors)
            .map(|(height, floor)| (height - floor).max(0.0))
            .sum();
        let factor = if free > f32::EPSILON {
            (free_room / free).clamp(0.0, 1.0)
        } else {
            1.0
        };
        for (height, floor) in heights.iter_mut().zip(&floors) {
            *height = floor + (*height - floor).max(0.0) * factor;
        }
    }
    heights
}

/// The gaps one hit list cuts through the strip, in screen points.
///
/// The hit's x and diameter are mapped from the board's own span onto the strip,
/// and a gap runs the strip's whole height: a through-hole drill passes every
/// row. Hits too narrow to draw at this scale, and hits outside the span, are
/// left out. The drawn gaps are then merged: two of them closer than
/// [`MERGE_GAP`] are one hole at this scale, and the merged gap carries the count
/// of the hits inside it.
pub(crate) fn gap_rects(hits: &[SectionHit], span: [f32; 2], strip: egui::Rect) -> Vec<SectionGap> {
    let width = (span[1] - span[0]).max(1e-3);
    let mut drawn: Vec<(egui::Rect, bool)> = hits
        .iter()
        .filter_map(|hit| {
            let left = ((hit.centre - hit.radius - span[0]) / width).clamp(0.0, 1.0);
            let right = ((hit.centre + hit.radius - span[0]) / width).clamp(0.0, 1.0);
            (right - left > 0.0005).then(|| {
                let mut a = strip.left() + left * strip.width();
                let mut b = strip.left() + right * strip.width();
                // A 0.3 mm tool on a 200 mm board is under a pixel wide at the
                // pane's scale. The strip keeps the hit's centre but gives it
                // two points, or a hole would be invisible exactly where the
                // section exists to show it.
                if b - a < MIN_GAP {
                    let middle = (a + b) * 0.5;
                    a = middle - MIN_GAP * 0.5;
                    b = middle + MIN_GAP * 0.5;
                }
                let a = a.clamp(strip.left(), strip.right());
                let b = b.clamp(strip.left(), strip.right());
                let rect = egui::Rect::from_min_max(
                    egui::pos2(a, strip.top()),
                    egui::pos2(b, strip.bottom()),
                );
                (rect, hit.plated)
            })
        })
        .collect();
    drawn.sort_by(|a, b| a.0.left().total_cmp(&b.0.left()));
    let mut gaps: Vec<SectionGap> = Vec::with_capacity(drawn.len());
    for (rect, plated) in drawn {
        if let Some(last) = gaps.last_mut()
            && rect.left() - last.rect.right() <= MERGE_GAP
        {
            last.rect = last.rect.union(rect);
            last.hits += 1;
            last.plated |= plated;
            continue;
        }
        gaps.push(SectionGap {
            rect,
            hits: 1,
            plated,
        });
    }
    gaps
}

/// One rectangle per band, from the top of the strip down.
///
/// `gap` is the separation the caller opens between the rows: with it at zero
/// the bands touch, and the edge the painter draws between them is the only thing
/// in the seam. `section_heights` takes the same `gap` out of the room, so the
/// strip never overflows the pane.
pub(crate) fn band_rects(strip: egui::Rect, heights: &[f32], gap: f32) -> Vec<egui::Rect> {
    let mut top = strip.top();
    heights
        .iter()
        .map(|height| {
            let rect = egui::Rect::from_min_max(
                egui::pos2(strip.left(), top),
                egui::pos2(strip.right(), top + height),
            );
            top += height + gap;
            rect
        })
        .collect()
}

/// The ruler's labelled marks: the start, the boundary nearest the middle, and
/// the total, each as a screen y and the millimetres it stands for.
///
/// The middle mark lands on a row boundary rather than halfway down the pane,
/// because a label between two bands would name a thickness the stack has no
/// boundary at. The total is the stackup's own sum, not the drawn height.
pub(crate) fn ruler_marks(
    bands: &[Band],
    heights: &[f32],
    gap: f32,
    strip: egui::Rect,
) -> Vec<(f32, f32)> {
    let total: f32 = bands.iter().map(|band| band.mm.max(0.0)).sum();
    if heights.is_empty() || total <= f32::EPSILON {
        return Vec::new();
    }
    let middle = strip.center().y;
    let mut y = strip.top();
    let mut mm = 0.0;
    let mut nearest = (strip.top(), 0.0);
    let mut nearest_distance = f32::INFINITY;
    for (band, height) in bands.iter().zip(heights) {
        let distance = (y - middle).abs();
        if distance < nearest_distance {
            nearest_distance = distance;
            nearest = (y, mm);
        }
        y += height + gap;
        mm += band.mm.max(0.0);
    }
    let bottom = y - gap;
    vec![(strip.top(), 0.0), nearest, (bottom, total)]
}
