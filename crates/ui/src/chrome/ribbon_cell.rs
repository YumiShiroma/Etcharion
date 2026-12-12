//! One ribbon cell and the tooltip that explains it.
//!
//! The three densities share this painter and differ only in
//! [`RibbonMetrics`]: `Labels` puts the label under the icon, `Icons` and
//! `Compact` leave it in the tooltip and shrink the hit box. The cell owns its
//! exact rectangle, so the measured row and the drawn row cannot disagree about
//! a width the way a text-sized button could between languages.

use crate::icons::{self, Icon};
use crate::layout::{RIBBON_LABEL_PAD as LABEL_PAD, RibbonMetrics};
use crate::*;

/// Corner radius of a ribbon cell.
const CORNER: u8 = 5;
/// Rows a label may take before it is elided.
const LABEL_ROWS: usize = 2;

/// The state a cell paints besides its icon and name.
#[derive(Copy, Clone, Debug)]
pub(crate) struct CellState {
    /// Drawn with the accent border: the tool or command is armed.
    pub(crate) active: bool,
    /// A command that cannot run now stays visible but dim.
    pub(crate) enabled: bool,
    /// The size the chosen density gives every cell.
    pub(crate) metrics: RibbonMetrics,
}

/// Paints one cell and returns its response, tooltip included.
///
/// The caller owns the meaning of a click; the cell only reports it and paints
/// the resting, hovered, pressed, disabled and active states the ribbon has.
pub(crate) fn cell(
    ui: &mut egui::Ui,
    theme: Theme,
    icons: &icons::IconPack,
    icon: Icon,
    label: &str,
    hint: &str,
    state: CellState,
) -> egui::Response {
    let CellState {
        active,
        enabled,
        metrics,
    } = state;
    let (rect, response) = ui.allocate_exact_size(metrics.cell, egui::Sense::click());
    // The measuring pass draws nothing: a tooltip or a border here would add a
    // second widget under the same id and shift the real row.
    if ui.is_sizing_pass() {
        return response;
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label.to_owned())
    });
    let tint = if !enabled {
        theme.text_tertiary()
    } else if active {
        theme.accent_strong()
    } else {
        theme.text_secondary()
    };
    let painter = ui.painter();
    if active {
        painter.rect_filled(rect, CORNER, theme.accent_soft());
        painter.rect_stroke(
            rect,
            CORNER,
            egui::Stroke::new(1.0, theme.accent_line()),
            egui::StrokeKind::Inside,
        );
    } else if enabled && response.is_pointer_button_down_on() {
        painter.rect_filled(rect, CORNER, theme.press());
    } else if enabled && response.hovered() {
        painter.rect_filled(rect, CORNER, theme.hover());
    }
    let icon_size = egui::Vec2::splat(metrics.icon);
    let icon_centre = match metrics.label {
        Some(_) => egui::pos2(
            rect.center().x,
            rect.top() + metrics.icon_top + metrics.icon * 0.5,
        ),
        None => rect.center(),
    };
    let icon_rect = egui::Rect::from_center_size(icon_centre, icon_size);
    icons
        .image(ui.ctx(), icon)
        .fit_to_exact_size(icon_size)
        .tint(tint)
        .paint_at(ui, icon_rect);
    if let Some(size) = metrics.label {
        let job = label_job(label, size, tint, metrics.cell.x - 2.0 * LABEL_PAD);
        let galley = painter.layout_job(job);
        let pos = egui::pos2(
            rect.center().x,
            caption_top(rect, rect.top() + metrics.caption_top, galley.size().y),
        );
        painter.with_clip_rect(rect).galley(pos, galley, tint);
    }
    let tip = if hint.is_empty() {
        label.to_owned()
    } else {
        format!("{label}\n{hint}")
    };
    response.on_hover_text(tip)
}

/// The top of the caption block inside its cell.
///
/// The block is centred in the two rows the cell reserves for it, so a one-line
/// name sits in the middle of the same space a two-line name fills: the row
/// reads as buttons of one height, not tall and short ones.
fn caption_top(rect: egui::Rect, area_top: f32, height: f32) -> f32 {
    let area = (rect.bottom() - area_top).max(0.0);
    area_top + ((area - height) * 0.5).max(0.0)
}

/// A label wrapped to the cell and elided after [`LABEL_ROWS`] rows.
///
/// The break is a space, never a letter: `Extract netlist` reads as
/// `Extract` / `netlist` rather than `Extract netli` / `st`. A single word
/// wider than the cell is truncated with `…` on the second row instead of
/// running past the cell, which is why the overflow character is set.
pub(crate) fn label_job(
    text: &str,
    size: f32,
    colour: egui::Color32,
    width: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::proportional(size),
            color: colour,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: width.max(1.0),
        max_rows: LABEL_ROWS,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    job.halign = egui::Align::Center;
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lays a label out with the real font face, which the bare test context
    /// leaves empty to save time.
    fn laid_out(text: &str, width: f32) -> std::sync::Arc<egui::Galley> {
        let ctx = egui::Context::default();
        let mut galley = None;
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            galley =
                Some(
                    ui.painter()
                        .layout_job(label_job(text, 10.0, egui::Color32::WHITE, width)),
                );
        });
        output.drop_without_applying_deltas();
        galley.expect("the label was laid out")
    }

    /// The characters of every row, trailing whitespace removed.
    fn rows(galley: &egui::Galley) -> Vec<String> {
        galley
            .rows
            .iter()
            .map(|row| {
                row.row
                    .glyphs
                    .iter()
                    .map(|glyph| glyph.chr)
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }

    fn widest_row(galley: &egui::Galley) -> f32 {
        galley
            .rows
            .iter()
            .map(|row| row.rect().width())
            .fold(0.0, f32::max)
    }

    #[test]
    fn a_label_wraps_at_spaces_and_elides_a_word_that_cannot_fit() {
        let width = 56.0;
        let wrapped = laid_out("Extract netlist", width);
        assert_eq!(rows(&wrapped), ["Extract", "netlist"], "a word was split");
        assert!(!wrapped.elided, "a label that fits two rows was elided");
        assert!(
            widest_row(&wrapped) <= width + 0.5,
            "the wrapped label ran past its cell"
        );

        let long = laid_out("Supercalifragilisticexpialidocious", width);
        assert!(long.elided, "an unbreakable word was not elided");
        assert!(
            rows(&long).len() <= LABEL_ROWS,
            "an unbreakable word took more than two rows"
        );
        assert!(
            widest_row(&long) <= width + 0.5,
            "an unbreakable word overflowed its cell"
        );
        assert!(
            rows(&long).last().is_some_and(|row| row.ends_with('…')),
            "the elided word does not end with an ellipsis: {:?}",
            rows(&long)
        );
    }

    #[test]
    fn the_labels_cell_holds_two_caption_rows_at_the_measured_width() {
        let metrics = crate::layout::ribbon_metrics(
            crate::Density::Labels,
            50.0,
            crate::layout::NORMAL_ICON_SCALE,
        )
        .with_cell_width(88.0);
        let galley = laid_out("Oversize / Undersize", metrics.cell.x - 2.0 * LABEL_PAD);
        assert_eq!(rows(&galley).len(), 2, "the long caption did not wrap");
        let rows_height: f32 = galley.rows.iter().map(|row| row.rect().height()).sum();
        let cell = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), metrics.cell);
        let top = caption_top(cell, metrics.caption_top, galley.size().y);
        let bottom = top + rows_height;
        assert!(
            bottom <= metrics.cell.y,
            "the caption runs past the cell: {bottom} > {}",
            metrics.cell.y
        );
        assert!(
            bottom + 2.0 >= metrics.cell.y,
            "the cell keeps {} points of empty air under the caption",
            metrics.cell.y - bottom
        );
    }

    #[test]
    fn a_one_line_caption_is_centred_in_the_two_line_block() {
        let cell = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(88.0, 40.0));
        let area_top = 16.0;
        let area = cell.bottom() - area_top;
        let one = caption_top(cell, area_top, 11.0);
        let two = caption_top(cell, area_top, 22.0);
        assert!(
            (one - (area_top + (area - 11.0) * 0.5)).abs() <= 0.01,
            "a one-line caption is not centred in the block"
        );
        assert!(
            (two - (area_top + (area - 22.0) * 0.5)).abs() <= 0.01,
            "a two-line caption is not centred in the block"
        );
        assert!(one > two, "the one-line caption did not move down");
        assert!(
            one + 11.0 <= cell.bottom() + 0.01 && two + 22.0 <= cell.bottom() + 0.01,
            "a centred caption runs past its cell"
        );
        // A caption taller than the block starts at the block's top instead of
        // climbing into the icon.
        assert_eq!(caption_top(cell, area_top, area + 4.0), area_top);
    }

    #[test]
    fn a_small_label_cell_still_holds_its_two_caption_rows() {
        let metrics = crate::layout::ribbon_metrics(
            crate::Density::Labels,
            50.0,
            crate::layout::ICON_SCALES[0],
        );
        let galley = laid_out("Oversize / Undersize", metrics.cell.x - 2.0 * LABEL_PAD);
        assert_eq!(rows(&galley).len(), 2, "the long caption did not wrap");
        let cell = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), metrics.cell);
        let top = caption_top(cell, metrics.caption_top, galley.size().y);
        assert!(
            top + galley.size().y <= metrics.cell.y + 0.01,
            "Small clips the caption: {} + {} > {}",
            top,
            galley.size().y,
            metrics.cell.y
        );
        assert_eq!(
            metrics.label,
            Some(10.0),
            "the caption's font size moved with the icon"
        );
    }
}
