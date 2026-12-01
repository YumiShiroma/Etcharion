//! Painting the 2D section: bands, the section line's holes and a ruler.
//!
//! The pane is a cut through the board at mid-Y drawn in the stackup's own row
//! order. Every band is a row, its fill is the row's material, and a copper row
//! keeps at least two points so the foil stays a line rather than a hairline.
//! Names and kind stand to the left of the strip, thickness and material to the
//! right; the ruler on the far left keeps the pane's scale honest, and the
//! caption above it states the scale in points per millimetre.
//!
//! Gaps in the strip are the drill hits the section line crosses. They are
//! painted over the bands, from the same sampled hits the 2.5D view cuts its
//! plates with, so both views agree on where the board is drilled.

use super::StackupView;
use super::stackup_preview::{
    Band, SECTION_GAP, SlabKind, gap_rects, ruler_marks, section_heights,
};
use crate::*;

/// Height of the section pane, in points.
const PANE_HEIGHT: f32 = 260.0;

/// Room inside the pane's border, in points.
const PAD: f32 = 8.0;

/// Width of the ruler's column, in points.
const RULER_WIDTH: f32 = 54.0;

/// Width of the name and kind column, in points.
const NAME_WIDTH: f32 = 112.0;

/// Width of the thickness and material column, in points.
const VALUE_WIDTH: f32 = 132.0;

/// Distance between the strip and a label column, in points.
const LABEL_GAP: f32 = 6.0;

/// Height of the scale caption above the strip, in points.
const CAPTION_HEIGHT: f32 = 16.0;

/// The pane's background, darker than the window so the strip reads as a cut.
const PAPER: egui::Color32 = egui::Color32::from_rgb(13, 13, 16);

/// The hole behind a drill gap.
const HOLE_FILL: egui::Color32 = egui::Color32::from_rgb(16, 20, 16);

/// The plating on the wall of a drill gap.
const PLATING: egui::Color32 = egui::Color32::from_rgb(185, 114, 60);

/// The ruler and the pane's frame.
const RULE: egui::Color32 = egui::Color32::from_gray(92);

/// The scale caption and the faint row text.
const FAINT: egui::Color32 = egui::Color32::from_gray(126);

/// The row name and the thickness.
const TEXT: egui::Color32 = egui::Color32::from_gray(196);

/// Draws the section pane for the cached stackup.
pub(super) fn draw(ui: &mut egui::Ui, view: &StackupView) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, PANE_HEIGHT), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, PAPER);
    let strip = strip_rect(rect, view.options.names);
    let gap = if view.options.gaps { SECTION_GAP } else { 0.0 };
    let heights = section_heights(&view.bands, strip.height(), view.options.real_heights, gap);
    paint_caption(&painter, rect, strip, view, &heights);
    paint_bands(&painter, strip, view, &heights, gap);
    paint_frame(&painter, strip);
    paint_gaps(&painter, strip, view);
    paint_ruler(&painter, rect, strip, view, &heights, gap);
}

/// The strip the bands occupy, inside the label columns.
fn strip_rect(rect: egui::Rect, names: bool) -> egui::Rect {
    let left = rect.left() + PAD + RULER_WIDTH + if names { NAME_WIDTH } else { 0.0 };
    let right = rect.right() - PAD - if names { VALUE_WIDTH } else { 0.0 };
    egui::Rect::from_min_max(
        egui::pos2(left, rect.top() + PAD + CAPTION_HEIGHT),
        egui::pos2(right.max(left + 24.0), rect.bottom() - PAD),
    )
}

/// The scale and the line the strip is cut on, above the ruler.
fn paint_caption(
    painter: &egui::Painter,
    rect: egui::Rect,
    strip: egui::Rect,
    view: &StackupView,
    heights: &[f32],
) {
    let total: f32 = view.bands.iter().map(|band| band.mm.max(0.0)).sum();
    let drawn: f32 = heights.iter().sum();
    let per_mm = if total > 0.0 { drawn / total } else { 0.0 };
    painter.text(
        egui::pos2(rect.left() + PAD, strip.top() - CAPTION_HEIGHT * 0.75),
        egui::Align2::LEFT_CENTER,
        format!("{} {per_mm:.0} pt/mm", view.view_labels.scale),
        egui::FontId::proportional(8.5),
        FAINT,
    );
    painter.text(
        egui::pos2(rect.right() - PAD, strip.top() - CAPTION_HEIGHT * 0.75),
        egui::Align2::RIGHT_CENTER,
        view.view_labels.line.as_str(),
        egui::FontId::proportional(8.5),
        FAINT,
    );
}

/// One filled band per row, with its labels and its cut line.
fn paint_bands(
    painter: &egui::Painter,
    strip: egui::Rect,
    view: &StackupView,
    heights: &[f32],
    gap: f32,
) {
    let mut top = strip.top();
    for (band, height) in view.bands.iter().zip(heights) {
        let band_rect = egui::Rect::from_min_size(
            egui::pos2(strip.left(), top),
            egui::vec2(strip.width(), *height),
        );
        painter.rect_filled(band_rect, 0.0, band.fill);
        if band.slab != SlabKind::Dielectric {
            painter.rect_stroke(
                band_rect,
                0.0,
                egui::Stroke::new(1.0, band.edge),
                egui::StrokeKind::Inside,
            );
        }
        if view.options.names {
            paint_labels(painter, band_rect, band);
        }
        top += height + gap;
    }
}

/// The strip's frame, drawn over the bands so a thin row still ends cleanly.
fn paint_frame(painter: &egui::Painter, strip: egui::Rect) {
    painter.rect_stroke(
        strip,
        0.0,
        egui::Stroke::new(1.0, RULE),
        egui::StrokeKind::Inside,
    );
}

/// One band's name and kind on the left, thickness and material on the right.
fn paint_labels(painter: &egui::Painter, band_rect: egui::Rect, band: &Band) {
    let middle = band_rect.center().y;
    let left = egui::pos2(band_rect.left() - LABEL_GAP, middle);
    let right = egui::pos2(band_rect.right() + LABEL_GAP, middle);
    painter.text(
        left - egui::vec2(0.0, 4.5),
        egui::Align2::RIGHT_CENTER,
        band.name.as_str(),
        egui::FontId::proportional(9.5),
        TEXT,
    );
    painter.text(
        left + egui::vec2(0.0, 5.5),
        egui::Align2::RIGHT_CENTER,
        band.kind.as_str(),
        egui::FontId::proportional(8.0),
        FAINT,
    );
    painter.text(
        right - egui::vec2(0.0, 4.5),
        egui::Align2::LEFT_CENTER,
        band.thickness.as_str(),
        egui::FontId::monospace(9.5),
        TEXT,
    );
    painter.text(
        right + egui::vec2(0.0, 5.5),
        egui::Align2::LEFT_CENTER,
        band.material.as_str(),
        egui::FontId::proportional(8.0),
        FAINT,
    );
}

/// The drill hits the section line crosses, as gaps through every band.
fn paint_gaps(painter: &egui::Painter, strip: egui::Rect, view: &StackupView) {
    for gap in gap_rects(&view.hits, view.span, strip) {
        painter.rect_filled(gap, 0.0, HOLE_FILL);
        for x in [gap.left(), gap.right()] {
            painter.line_segment(
                [egui::pos2(x, gap.top()), egui::pos2(x, gap.bottom())],
                egui::Stroke::new(1.0, PLATING),
            );
        }
    }
}

/// The ruler on the pane's left: a tick per band boundary, a label at the start,
/// the middle and the total.
fn paint_ruler(
    painter: &egui::Painter,
    rect: egui::Rect,
    strip: egui::Rect,
    view: &StackupView,
    heights: &[f32],
    gap: f32,
) {
    let x = rect.left() + PAD + RULER_WIDTH - 14.0;
    painter.line_segment(
        [egui::pos2(x, strip.top()), egui::pos2(x, strip.bottom())],
        egui::Stroke::new(1.0, RULE),
    );
    let mut top = strip.top();
    for height in heights {
        painter.line_segment(
            [egui::pos2(x - 4.0, top), egui::pos2(x + 3.0, top)],
            egui::Stroke::new(1.0, RULE),
        );
        top += height + gap;
    }
    for (y, mm) in ruler_marks(&view.bands, heights, gap, strip) {
        let label = if mm.abs() < 1e-6 {
            "0".to_owned()
        } else {
            format!("{mm:.3}")
        };
        painter.text(
            egui::pos2(x - 6.0, y),
            egui::Align2::RIGHT_CENTER,
            label,
            egui::FontId::monospace(8.0),
            FAINT,
        );
    }
}
