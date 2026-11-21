//! The two-column window Help and Preferences share.
//!
//! A list of topics on the left, the chosen page on the right, with one set of
//! metrics: a 170-point list, 11.5-point topic buttons that read as one row
//! when selected, an 8.5-point muted group label, and a pane that scrolls on
//! its own. The two windows differ only in what they put in the columns, so a
//! change to the list geometry or the pane padding belongs here and shows in
//! both.

use crate::*;

/// Width of the topic list, in points.
pub(crate) const TOPIC_WIDTH: f32 = 170.0;

/// A topic button: one type size and one selected treatment in both windows.
pub(crate) fn topic_button(ui: &mut egui::Ui, selected: bool, label: &str) -> bool {
    // A button sized to its label starts on the same edge as the group heading
    // above it; a fixed width would centre the text instead.
    ui.add(
        egui::Button::selectable(selected, egui::RichText::new(label).size(11.5))
            .min_size(egui::vec2(0.0, 22.0)),
    )
    .clicked()
}

/// A muted group label above a run of topics or settings.
pub(crate) fn topic_group_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(8.5)
            .color(egui::Color32::from_gray(120)),
    );
}

/// The left column: a fixed-width topic list that scrolls on its own.
///
/// Called inside the caller's `ui.horizontal_top`, before the separator and
/// [`topic_pane`], so both windows open the same geometry. `height` fixes the
/// viewport for a window with a real size; `None` keeps Help's current
/// content-sized column.
pub(crate) fn topic_list_column(
    ui: &mut egui::Ui,
    id: &str,
    height: Option<f32>,
    add: impl FnOnce(&mut egui::Ui),
) {
    ui.vertical(|ui| {
        ui.set_width(TOPIC_WIDTH);
        column_scroll(ui, id, height, add);
    });
}

/// The right column: the page, scrolling on its own under the same padding.
pub(crate) fn topic_pane(
    ui: &mut egui::Ui,
    id: &str,
    height: Option<f32>,
    add: impl FnOnce(&mut egui::Ui),
) {
    ui.vertical(|ui| column_scroll(ui, id, height, add));
}

/// One column's scroll area, with or without a fixed viewport height.
fn column_scroll(
    ui: &mut egui::Ui,
    id: &str,
    height: Option<f32>,
    add: impl FnOnce(&mut egui::Ui),
) {
    let area = egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false]);
    let area = match height {
        Some(height) => area.max_height(height),
        None => area,
    };
    area.show(ui, add);
}
