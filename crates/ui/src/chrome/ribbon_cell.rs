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
/// Space between the cell edge and the icon.
const ICON_PAD: f32 = 4.0;
/// Space either side of a wrapped label.
const LABEL_PAD: f32 = 4.0;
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
        let pos = egui::pos2(rect.center().x, icon_rect.max.y + 1.0);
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
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    job.halign = egui::Align::Center;
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_wraps_to_two_rows_and_elides_the_rest() {
        let job = label_job(
            "Начало координат сборочной единицы",
            10.0,
            egui::Color32::WHITE,
            56.0,
        );
        assert_eq!(job.text, "Начало координат сборочной единицы");
        assert_eq!(job.wrap.max_width, 56.0);
        assert_eq!(job.wrap.max_rows, 2);
        assert_eq!(job.wrap.overflow_character, Some('…'));
        assert!(job.wrap.break_anywhere);
        assert_eq!(job.halign, egui::Align::Center);
        assert_eq!(job.sections.len(), 1, "the label is one run of text");
    }
}
