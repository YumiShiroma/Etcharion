//! Painting the 2D section: one continuous strip, its holes and a ruler.
//!
//! The pane is a cut through the boards on the section line, drawn in the
//! stackup's own row order. Every band is a row, its fill is the row's
//! material, and a copper row keeps at least two points so the foil stays a
//! line rather than a hairline. The bands run the whole width of the document,
//! so a panel is one strip and not one column per instance. Names and kind
//! stand once to the left of the strip, thickness and material once to the
//! right; the ruler on the far left keeps the pane's scale honest, and the
//! caption above it states the line's Y, its hit count and the scale in points
//! per millimetre.
//!
//! Gaps in the strip are the drill hits the section line crosses, at the hit's
//! own x in the document. Hits drawn within a few points of each other are one
//! gap, so a row of closely spaced hits is a hole in the board rather than a set
//! of stripes; a merged gap gets one wall on each side, in copper when any hit
//! in it is plated, and the caption says how many hits it covers. The bands
//! touch, and the only thing between two rows is a one-point edge line.

use super::StackupView;
use super::stackup_preview::{
    BAND_EDGE, Band, SectionGap, SectionNote, band_rects, gap_rects, ruler_marks, section_heights,
};
use crate::*;

/// Height of the section pane, in points.
const PANE_HEIGHT: f32 = 420.0;

/// Room inside the pane's border, in points.
const PAD: f32 = 8.0;

/// Width of the ruler's column, in points.
const RULER_WIDTH: f32 = 54.0;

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

/// The section's controls and strip, with the totals below.
pub(super) fn preview(
    ui: &mut egui::Ui,
    view: &mut StackupView,
    _theme: Theme,
    localizer: &Localizer,
) {
    draw(ui, view, localizer);
    footer(ui, view);
}

/// The section keeps only its own height toggle.
pub(super) fn controls(ui: &mut egui::Ui, theme: Theme, view: &mut StackupView) {
    ui.horizontal(|ui| {
        if crate::widgets::toggle_chip(
            ui,
            theme,
            view.options.real_heights,
            &view.view_labels.real_heights,
        )
        .clicked()
        {
            view.options.real_heights = !view.options.real_heights;
        }
    });
}

/// The total and the outline, under the strip.
fn footer(ui: &mut egui::Ui, view: &StackupView) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(view.outline_label.as_str())
                .size(10.5)
                .color(egui::Color32::from_gray(150)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(view.total_label.as_str())
                    .size(10.5)
                    .color(egui::Color32::from_gray(150)),
            );
        });
    });
}

/// Draws the section pane for the cached stackup.
pub(super) fn draw(ui: &mut egui::Ui, view: &mut StackupView, localizer: &Localizer) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, PANE_HEIGHT),
        egui::Sense::click_and_drag(),
    );
    let scroll_hint = localizer.tr("stackup-scroll-hint");
    let response =
        response.on_hover_text(format!("{} · {}", view.view_labels.position, scroll_hint));
    let painter = ui.painter_at(rect);
    let strip = strip_rect(rect);
    if (response.dragged() || response.clicked())
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let t = ((strip.bottom() - pointer.y) / strip.height().max(1.0)).clamp(0.0, 1.0);
        let y = view.section.min_y + t * (view.section.max_y - view.section.min_y);
        view.set_section_y(y);
    }
    // The pointer jumps from one pad to another; a wheel notch moves the line a
    // fraction of a millimetre, and Shift a tenth of that, so a point between
    // two close holes can actually be reached.
    if response.hovered() {
        let (scroll, shift) = ui
            .ctx()
            .input(|input| (input.smooth_scroll_delta.y, input.modifiers.shift));
        if scroll.abs() > 0.01 {
            view.set_section_y(scrolled(view.section.y, scroll, shift));
        }
    }
    painter.rect_filled(rect, 4.0, PAPER);
    let heights = section_heights(&view.bands, strip.height(), view.options.real_heights, 0.0);
    let gaps = gap_rects(view.section.hits(), view.span, strip);
    paint_caption(&painter, rect, strip, view, &heights, &gaps, localizer);
    if view.section.crossed() {
        paint_bands(&painter, strip, view, &heights);
    }
    paint_frame(&painter, strip);
    paint_gaps(&painter, &gaps);
    paint_empty_note(&painter, strip, view);
    paint_ruler(&painter, rect, strip, view, &heights);
}

/// The section line after a wheel step.
///
/// A wheel notch is about fifty points; the ordinary step is two tenths of a
/// millimetre, and Shift makes it twenty micrometres so a line can be placed
/// between two holes that are nearly touching.
pub(super) fn scrolled(y: f32, scroll: f32, shift: bool) -> f32 {
    let step = if shift { 0.000_4 } else { 0.004 };
    y + scroll * step
}

/// The strip the bands occupy, inside the label columns.
fn strip_rect(rect: egui::Rect) -> egui::Rect {
    let left = rect.left() + PAD + RULER_WIDTH;
    let right = rect.right() - PAD - VALUE_WIDTH;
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
    gaps: &[SectionGap],
    localizer: &Localizer,
) {
    let total: f32 = view.bands.iter().map(|band| band.mm.max(0.0)).sum();
    let drawn: f32 = heights.iter().sum();
    let per_mm = if total > 0.0 { drawn / total } else { 0.0 };
    painter.text(
        egui::pos2(rect.left() + PAD, strip.top() - CAPTION_HEIGHT * 0.75),
        egui::Align2::LEFT_CENTER,
        format!("{} {per_mm:.0} pt/mm", view.view_labels.scale),
        egui::FontId::proportional(10.5),
        FAINT,
    );
    let line = localizer.tr_args(
        "stackup-section-at",
        &[
            ("y", format!("{:.1}", view.section.y)),
            ("hits", view.section.count().to_string()),
        ],
    );
    // A gap that merged several hits says how many it covers, so the count the
    // caption states is still readable at the scale the gap was drawn at.
    let merged: Vec<String> = gaps
        .iter()
        .filter(|gap| gap.hits > 1)
        .map(|gap| format!("×{}", gap.hits))
        .collect();
    let line = if merged.is_empty() {
        line
    } else {
        format!("{line} · {}", merged.join(" "))
    };
    painter.text(
        egui::pos2(rect.right() - PAD, strip.top() - CAPTION_HEIGHT * 0.75),
        egui::Align2::RIGHT_CENTER,
        line,
        egui::FontId::proportional(10.5),
        FAINT,
    );
}

/// One filled band per row, with its labels and the edge between the rows.
///
/// The fills go into one mesh so two rows share their boundary: two abutting
/// rectangles feather into the background and the strip reads as stripes with a
/// gutter after all. Nothing is stroked around a band; only the seam between two
/// bands gets a line, one point wide.
fn paint_bands(painter: &egui::Painter, strip: egui::Rect, view: &StackupView, heights: &[f32]) {
    let rects = band_rects(strip, heights, 0.0);
    let mut mesh = egui::Mesh::default();
    for (rect, band) in rects.iter().zip(&view.bands) {
        let base = mesh.vertices.len() as u32;
        for point in [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ] {
            mesh.colored_vertex(point, band.fill);
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
    for (index, pair) in rects.windows(2).enumerate() {
        let y = pair[0].bottom();
        painter.line_segment(
            [egui::pos2(strip.left(), y), egui::pos2(strip.right(), y)],
            egui::Stroke::new(BAND_EDGE, view.bands[index].edge),
        );
    }
    // A 0.035 mm band is a few points tall, so labels at the band centres
    // overlap each other and the header. They are laid out as a column with a
    // minimum spacing and joined to their band by a short leader instead.
    let centres: Vec<f32> = rects.iter().map(|rect| rect.center().y).collect::<Vec<_>>();
    let positions = label_positions(&centres, strip.top(), strip.bottom());
    for ((band_rect, band), y) in rects.iter().zip(&view.bands).zip(positions) {
        paint_labels(painter, strip, *band_rect, band, y);
    }
}

/// Where each label goes: its band centre when there is room, pushed down (and
/// then up) so that no two labels are closer than [`LABEL_SPACING`].
pub(super) fn label_positions(centres: &[f32], top: f32, bottom: f32) -> Vec<f32> {
    const LABEL_SPACING: f32 = 11.0;
    let mut positions = Vec::with_capacity(centres.len());
    let mut previous = f32::NEG_INFINITY;
    for centre in centres {
        let y = centre.max(previous + LABEL_SPACING).max(top + 6.0);
        positions.push(y);
        previous = y;
    }
    // A dense stack can push the last label past the strip; the backward pass
    // pulls the column up without breaking the spacing.
    let mut ceiling = bottom - 6.0;
    for y in positions.iter_mut().rev() {
        *y = y.min(ceiling);
        ceiling = *y - LABEL_SPACING;
    }
    positions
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

/// One band's thickness and material on the right edge.
fn paint_labels(
    painter: &egui::Painter,
    strip: egui::Rect,
    band_rect: egui::Rect,
    band: &Band,
    y: f32,
) {
    let right = egui::pos2(strip.right() + LABEL_GAP, y);
    // Only the thickness is printed on a dense stack; the material is repeated
    // on every second row and stays in the table, where it is readable.
    painter.text(
        right,
        egui::Align2::LEFT_CENTER,
        band.thickness.as_str(),
        egui::FontId::monospace(10.5),
        TEXT,
    );
    // A short leader keeps the label tied to its band when the column had to
    // move away from the band centre.
    let middle = band_rect.center().y;
    if (middle - y).abs() > 1.5 {
        painter.line_segment(
            [
                egui::pos2(strip.right(), middle),
                egui::pos2(strip.right() + LABEL_GAP - 2.0, y),
            ],
            egui::Stroke::new(0.5, FAINT),
        );
    }
}

/// The merged gaps on the line: one fill and one wall on each side.
///
/// A gap is one hole, whatever the number of hits merged into it, so nothing is
/// drawn inside it: no wall per hit and no separator between them. The wall is
/// copper when any of the hits that made the gap is plated, and bare otherwise.
fn paint_gaps(painter: &egui::Painter, gaps: &[SectionGap]) {
    for gap in gaps {
        painter.rect_filled(gap.rect, 0.0, HOLE_FILL);
        let wall = if gap.plated { PLATING } else { BARE_WALL };
        for x in [gap.rect.left(), gap.rect.right()] {
            painter.line_segment(
                [
                    egui::pos2(x, gap.rect.top()),
                    egui::pos2(x, gap.rect.bottom()),
                ],
                egui::Stroke::new(BAND_EDGE, wall),
            );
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
        top += height;
    }
    for (y, mm) in ruler_marks(&view.bands, heights, 0.0, strip) {
        let label = if mm.abs() < 1e-6 {
            "0".to_owned()
        } else {
            format!("{mm:.3}")
        };
        painter.text(
            egui::pos2(x - 6.0, y),
            egui::Align2::RIGHT_CENTER,
            label,
            egui::FontId::monospace(10.5),
            FAINT,
        );
    }
}
