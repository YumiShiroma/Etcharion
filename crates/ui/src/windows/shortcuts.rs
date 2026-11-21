//! The shortcut reference window.
//!
//! The table is `shortcuts::BINDINGS`, the same table the resolver is tested
//! against, so the reference cannot drift from the keys that actually work.

use crate::*;

/// The width the action column may take before the keys get the rest.
const ACTION_WIDTH: f32 = 220.0;

impl Shell {
    /// `Shift+F1`: every binding, grouped and generated from the table.
    pub(crate) fn shortcuts_window(&mut self, ctx: &egui::Context) {
        let mut open = self.menus.show_shortcuts;
        let window = floating_window(
            self.layout.windows.get("shortcuts").copied(),
            "shortcuts",
            self.localizer.tr("help-shortcuts"),
            [470.0, 540.0],
        );
        let shown = window.open(&mut open).show(ctx, |ui| {
            let groups = shortcuts::reference(&self.layout.shortcut_overrides);
            egui::ScrollArea::vertical()
                .id_salt("shortcut-scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for group in &groups {
                        shortcut_group_header(ui, self.theme, &self.localizer, group.group);
                        for row in &group.rows {
                            shortcut_row(ui, self.theme, &self.localizer, row);
                        }
                    }
                });
        });
        if let Some(rect) = window_rect(&shown)
            && self.layout.windows.get("shortcuts") != Some(&rect)
        {
            self.layout.windows.insert("shortcuts".to_owned(), rect);
        }
        self.menus.show_shortcuts = open;
    }
}

/// The repeated heading of one group: name, then a rule.
fn shortcut_group_header(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    group: &'static str,
) {
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(localizer.tr(group).to_uppercase())
            .size(9.0)
            .strong()
            .color(theme.text_tertiary()),
    );
    ui.separator();
}

/// One action and the keys that run it.
///
/// The action takes the left column and the keys hang on the right edge, one
/// plate per alternative, so two rows with different key lengths still end on
/// the same line.
fn shortcut_row(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    row: &shortcuts::ReferenceRow,
) {
    let Some(binding) = shortcuts::BINDINGS.get(row.index) else {
        return;
    };
    ui.horizontal(|ui| {
        ui.add_sized(
            [ACTION_WIDTH, 18.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr(binding.help))
                    .size(10.5)
                    .color(theme.text()),
            )
            .truncate(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for key in row.keys.iter().rev() {
                key_plate(ui, theme, key, theme.text());
                ui.add_space(3.0);
            }
        });
    });
    ui.add_space(2.0);
}

/// A key in its own plate, the small chip the rest of the chrome uses.
fn key_plate(ui: &mut egui::Ui, theme: Theme, text: &str, colour: egui::Color32) {
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_owned(), egui::FontId::monospace(10.5), colour);
    let size = galley.size() + egui::vec2(9.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect(
        rect,
        egui::CornerRadius::same(3),
        theme.field(),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.min + egui::vec2(4.5, 2.0), galley, colour);
}
