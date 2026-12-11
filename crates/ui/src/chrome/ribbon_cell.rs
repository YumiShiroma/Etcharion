//! One ribbon cell and the tooltip that explains it.
//!
//! The three densities share this painter and differ only in
//! [`RibbonMetrics`]: `Labels` puts the label under the icon, `Icons` and
//! `Compact` leave it in the tooltip and shrink the hit box. The cell owns its
//! exact rectangle, so the measured row and the drawn row cannot disagree about
//! a width the way a text-sized button could between languages.

use crate::icons::{self, Icon};
use crate::layout::RibbonMetrics;
use crate::*;

/// Corner radius of a ribbon cell.
const CORNER: u8 = 5;
/// Space between the cell top and the icon box.
///
/// One point, not four: the icon's artwork already keeps about two points
/// inside its square, so a larger pad reads as air above the picture.
const ICON_PAD: f32 = 1.0;
/// Where the label box starts relative to the icon box's bottom.
///
/// The artwork keeps about two points inside the icon square and the first text
/// row carries an ascender, so the box starts one point inside the icon box:
/// the ink gap is the two to three points a ribbon caption wants. A positive
/// gap here read as five or six points on screen.
const LABEL_GAP: f32 = -1.0;
/// Space either side of a wrapped label.
const LABEL_PAD: f32 = 4.0;
/// Rows a label may take before it is elided.
const LABEL_ROWS: usize = 2;
/// The caption must tuck under the icon box, not float below it.
const _: () = assert!(LABEL_GAP <= 1.0);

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
        Some(_) => egui::pos2(rect.center().x, rect.top() + ICON_PAD + metrics.icon * 0.5),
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
        let pos = egui::pos2(rect.center().x, icon_rect.max.y + LABEL_GAP);
        painter.with_clip_rect(rect).galley(pos, galley, tint);
    }
    let tip = if hint.is_empty() {
        label.to_owned()
    } else {
        format!("{label}\n{hint}")
    };
    response.on_hover_text(tip)
}

/// A label wrapped to the cell and elided after [`LABEL_ROWS`] rows.
///
/// The break is a space, never a letter: `Extract netlist` reads as
/// `Extract` / `netlist` rather than `Extract netli` / `st`. A single word
/// wider than the cell is truncated with `…` on the second row instead of
/// running past the cell, which is why the overflow character is set.
fn label_job(text: &str, size: f32, colour: egui::Color32, width: f32) -> egui::text::LayoutJob {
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
    fn the_labels_cell_is_the_icon_plus_two_caption_rows() {
        let metrics = crate::layout::ribbon_metrics(crate::Density::Labels, 50.0);
        let galley = laid_out("Extract netlist", metrics.cell.x - 2.0 * LABEL_PAD);
        let rows_height: f32 = galley.rows.iter().map(|row| row.rect().height()).sum();
        let label_top = ICON_PAD + metrics.icon + LABEL_GAP;
        let label_bottom = label_top + rows_height;
        assert!(
            label_bottom <= metrics.cell.y,
            "the caption runs past the cell: {label_bottom} > {}",
            metrics.cell.y
        );
        assert!(
            label_bottom + 2.0 >= metrics.cell.y,
            "the cell keeps {} points of empty air under the caption",
            metrics.cell.y - label_bottom
        );
    }
}
