//! Painting the 2D section: one column per body, its holes and a ruler.
//!
//! The pane is a cut through the boards on the section line, drawn in the
//! stackup's own row order. Every band is a row, its fill is the row's
//! material, and a copper row keeps at least two points so the foil stays a
//! line rather than a hairline. Names and kind stand to the left of the strip,
//! thickness and material to the right; the ruler on the far left keeps the
//! pane's scale honest, and the caption above it states the line's Y, its hit
//! count and the scale in points per millimetre.
//!
//! A document can hold more than one board. Each plate gets a column of its
//! own, so a 2×2 panel shows four sections side by side instead of one
//! anonymous stack. Gaps in a column are the drill hits that column's line
//! crosses; a plated hit (a via or a plated tool) gets copper walls, a
//! non-plated one gets a bare laminate edge.

use super::StackupView;
use super::stackup_preview::{
    Band, SECTION_GAP, SectionColumn, SectionNote, SlabKind, gap_rects, ruler_marks,
    section_heights,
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

/// Separation between two bodies' columns, in points.
const COLUMN_GAP: f32 = 6.0;

/// The pane's background, darker than the window so the strip reads as a cut.
const PAPER: egui::Color32 = egui::Color32::from_rgb(13, 13, 16);

/// The hole behind a drill gap.
const HOLE_FILL: egui::Color32 = egui::Color32::from_rgb(16, 20, 16);

/// The plating on the wall of a plated drill gap.
const PLATING: egui::Color32 = egui::Color32::from_rgb(185, 114, 60);

/// The bare wall of a non-plated hole.
const BARE_WALL: egui::Color32 = egui::Color32::from_rgb(70, 64, 54);

/// The ruler and the pane's frame.
const RULE: egui::Color32 = egui::Color32::from_gray(92);

/// The scale caption and the faint row text.
const FAINT: egui::Color32 = egui::Color32::from_gray(126);

/// The row name and the thickness.
const TEXT: egui::Color32 = egui::Color32::from_gray(196);

/// Draws the section pane for the cached stackup.
pub(super) fn draw(ui: &mut egui::Ui, view: &mut StackupView, localizer: &Localizer) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, PANE_HEIGHT),
        egui::Sense::click_and_drag(),
    );
    let response = response.on_hover_text(view.view_labels.position.as_str());
    let painter = ui.painter_at(rect);
    let strip = strip_rect(rect, view.options.names);
    if (response.dragged() || response.clicked())
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let t = ((strip.bottom() - pointer.y) / strip.height().max(1.0)).clamp(0.0, 1.0);
        let y = view.section.min_y + t * (view.section.max_y - view.section.min_y);
        view.set_section_y(y);
    }
    painter.rect_filled(rect, 4.0, PAPER);
    let gap = if view.options.gaps { SECTION_GAP } else { 0.0 };
    let heights = section_heights(&view.bands, strip.height(), view.options.real_heights, gap);
    paint_caption(&painter, rect, strip, view, &heights, localizer);
    let columns = column_rects(strip, view.section.columns.len());
    for (index, (column, column_rect)) in view.section.columns.iter().zip(&columns).enumerate() {
        if column.crossed {
            paint_bands(&painter, *column_rect, view, &heights, gap, index == 0);
        }
        paint_frame(&painter, *column_rect);
        paint_gaps(&painter, *column_rect, column);
    }
    paint_empty_note(&painter, strip, view);
    paint_ruler(&painter, rect, strip, view, &heights, gap);
}

/// Splits the strip into one column per body.
fn column_rects(strip: egui::Rect, count: usize) -> Vec<egui::Rect> {
    if count == 0 {
        return Vec::new();
    }
    let seams = COLUMN_GAP * count.saturating_sub(1) as f32;
    let width = ((strip.width() - seams) / count as f32).max(1.0);
    (0..count)
        .map(|index| {
            let left = strip.left() + index as f32 * (width + COLUMN_GAP);
            egui::Rect::from_min_size(
                egui::pos2(left, strip.top()),
                egui::vec2(width, strip.height()),
            )
        })
        .collect()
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
    localizer: &Localizer,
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
    let line = localizer.tr_args(
        "stackup-section-at",
        &[
            ("y", format!("{:.1}", view.section.y)),
            ("hits", view.section.count().to_string()),
        ],
    );
    painter.text(
        egui::pos2(rect.right() - PAD, strip.top() - CAPTION_HEIGHT * 0.75),
        egui::Align2::RIGHT_CENTER,
        line,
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
    labels: bool,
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
        if view.options.names && labels {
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

/// The drill hits of one column, as gaps through every band.
fn paint_gaps(painter: &egui::Painter, strip: egui::Rect, column: &SectionColumn) {
    for hit in &column.hits {
        let wall = if hit.plated { PLATING } else { BARE_WALL };
        for gap in gap_rects(std::slice::from_ref(hit), column.span, strip) {
            painter.rect_filled(gap, 0.0, HOLE_FILL);
            for x in [gap.left(), gap.right()] {
                painter.line_segment(
                    [egui::pos2(x, gap.top()), egui::pos2(x, gap.bottom())],
                    egui::Stroke::new(1.0, wall),
                );
            }
        }
    }
}

/// The note a line with no material or no holes shows in the strip.
fn paint_empty_note(painter: &egui::Painter, strip: egui::Rect, view: &StackupView) {
    let note = match view.section.note() {
        SectionNote::None => return,
        SectionNote::Empty => view.view_labels.empty.as_str(),
        SectionNote::NoHoles => view.view_labels.no_holes.as_str(),
    };
    painter.text(
        strip.center(),
        egui::Align2::CENTER_CENTER,
        note,
        egui::FontId::proportional(10.5),
        FAINT,
    );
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
