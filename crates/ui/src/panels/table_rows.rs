//! Row metrics and fixed-width cells for the data dock's tables.
//!
//! A table cell has to be able to say "this wide, no wider". `Ui::add_sized`
//! cannot: it lays the widget out with a justified layout, so the frame it hands
//! back is the available width rather than the requested one, and a `TextEdit`
//! takes its own `text_edit_width` (280 points) inside it. That is how typing a
//! part name used to widen the grid, the grid the dock's content-sized area, and
//! with it every row on the way. The cells here are allocated exactly, and the
//! widget is placed inside that box, so a long value stays in its column.

use eframe::egui;

/// One row's height, from the theme's control height rather than a number per
/// table: a text cell, a `TextEdit` and a drag value all fit it.
pub(crate) fn row_height(ui: &egui::Ui) -> f32 {
    ui.spacing().interact_size.y
}

/// A caption row's height, from the theme's small text.
pub(crate) fn header_height(ui: &egui::Ui) -> f32 {
    ui.text_style_height(&egui::TextStyle::Small) + 3.0
}

/// An empty box of exactly `width` by `height` for one cell.
///
/// The returned ui has that box as its whole available space, so the widget
/// added to it cannot ask for more.
pub(crate) fn cell(ui: &mut egui::Ui, width: f32, height: f32) -> egui::Ui {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;

    #[test]
    fn a_long_value_cannot_widen_its_cell() {
        // The reported defect: the name cell grew with the text, the grid with
        // the cell, the dock with the grid, and every keystroke relayed out the
        // whole table.
        let mut harness = Harness::new_ui_state(
            |ui, width: &mut f32| {
                crate::Theme::Dark.apply(ui.ctx());
                let mut text =
                    String::from("a component name long enough to overflow a hundred points");
                let mut cell = cell(ui, 100.0, row_height(ui));
                let response = cell.add(
                    egui::TextEdit::singleline(&mut text)
                        .desired_width(100.0)
                        .clip_text(true),
                );
                *width = response.rect.width();
            },
            f32::NAN,
        );
        harness.run();
        let width = *harness.state();
        assert!(
            width <= 100.5,
            "the cell asked for 100 points and drew {width:.1}"
        );
    }
}
