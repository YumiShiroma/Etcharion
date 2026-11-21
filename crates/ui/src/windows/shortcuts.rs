//! The shortcut reference window.
//!
//! The table is `shortcuts::BINDINGS`, the same table the resolver is tested
//! against, so the reference cannot drift from the keys that actually work.

use crate::*;

/// The width the action column may take before the keys get the rest.
const ACTION_WIDTH: f32 = 220.0;

impl Shell {
    /// `Shift+F1`: every binding, grouped, searchable and generated from the table.
    pub(crate) fn shortcuts_window(&mut self, ctx: &egui::Context) {
        let mut open = self.menus.show_shortcuts;
        let window = floating_window(
            self.layout.windows.get("shortcuts").copied(),
            "shortcuts",
            self.localizer.tr("help-shortcuts"),
            [470.0, 540.0],
        );
        let shown = window.open(&mut open).show(ctx, |ui| {
            let hint = self.localizer.tr("shortcut-search");
            crate::panels::search_row(ui, &mut self.filters.shortcuts, &hint);
            let mut reset_all = false;
            if !self.layout.shortcut_overrides.is_empty() {
                reset_all = ui.button(self.localizer.tr("shortcut-reset-all")).clicked();
            }
            ui.add_space(4.0);
            let groups = shortcuts::reference(
                &self.filters.shortcuts,
                &self.layout.shortcut_overrides,
                |help| self.localizer.tr(help),
            );
            let reset = self.shortcut_groups(ui, &groups);
            if reset_all {
                self.layout.shortcut_overrides.clear();
            } else if let Some(index) = reset
                && let Some(binding) = shortcuts::BINDINGS.get(index)
            {
                self.layout
                    .shortcut_overrides
                    .remove(binding.shortcut.key());
            }
        });
        if let Some(rect) = window_rect(&shown)
            && self.layout.windows.get("shortcuts") != Some(&rect)
        {
            self.layout.windows.insert("shortcuts".to_owned(), rect);
        }
        self.menus.show_shortcuts = open;
    }

    /// Draws the filtered groups and reports the row whose reset was clicked.
    fn shortcut_groups(
        &self,
        ui: &mut egui::Ui,
        groups: &[shortcuts::ReferenceGroup],
    ) -> Option<usize> {
        let mut reset = None;
        egui::ScrollArea::vertical()
            .id_salt("shortcut-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if groups.is_empty() {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(self.localizer.tr("shortcut-no-match"))
                            .size(10.5)
                            .color(self.theme.text_tertiary()),
                    );
                    return;
                }
                for group in groups {
                    shortcut_group_header(ui, self.theme, &self.localizer, group.group);
                    for row in &group.rows {
                        if shortcut_row(ui, self.theme, &self.localizer, row) {
                            reset = Some(row.index);
                        }
                    }
                }
            });
        reset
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
/// the same line. A rebound row prints its default beside the current keys and
/// carries its own reset; a conflict turns the current keys to the warning
/// colour and names the other action below the name.
fn shortcut_row(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    row: &shortcuts::ReferenceRow,
) -> bool {
    let Some(binding) = shortcuts::BINDINGS.get(row.index) else {
        return false;
    };
    let colour = if row.conflict.is_some() {
        theme.warn()
    } else {
        theme.text()
    };
    let name_colour = if row.conflict.is_some() {
        theme.warn()
    } else if row.rebound {
        theme.accent()
    } else {
        theme.text()
    };
    let mut reset = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            let name = egui::RichText::new(localizer.tr(binding.help))
                .size(10.5)
                .color(name_colour);
            ui.add_sized([ACTION_WIDTH, 18.0], egui::Label::new(name).truncate());
            if let Some(partner) = row.conflict {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {}",
                        localizer.tr("shortcut-conflict"),
                        localizer.tr(shortcuts::help_key(partner))
                    ))
                    .size(9.0)
                    .color(theme.warn()),
                );
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if row.rebound {
                reset = ui
                    .small_button("↺")
                    .on_hover_text(localizer.tr("shortcut-reset-one"))
                    .clicked();
                ui.add_space(4.0);
            }
            for key in row.current.iter().rev() {
                key_plate(ui, theme, key, colour);
                ui.add_space(3.0);
            }
            if row.rebound {
                ui.add_space(4.0);
                let default = format!(
                    "{}: {}",
                    localizer.tr("shortcut-default"),
                    row.default.join(" / ")
                );
                ui.label(
                    egui::RichText::new(default)
                        .monospace()
                        .size(9.0)
                        .color(theme.text_tertiary()),
                );
            }
        });
    });
    ui.add_space(2.0);
    reset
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
