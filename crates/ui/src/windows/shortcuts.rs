//! The shortcut reference window.
//!
//! The table is `shortcuts::BINDINGS`, the same table the resolver is tested
//! against, so the reference cannot drift from the keys that actually work.

use crate::*;

impl Shell {
    /// `Shift+F1`: every binding, grouped and generated from the table.
    pub(crate) fn shortcuts_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_shortcuts;
        egui::Window::new(self.localizer.tr("help-shortcuts"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([470.0, 540.0])
            .resizable(true)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("shortcut-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut group = "";
                        for binding in shortcuts::BINDINGS {
                            if binding.group != group {
                                if !group.is_empty() {
                                    ui.add_space(10.0);
                                }
                                group = binding.group;
                                ui.strong(self.localizer.tr(group).to_uppercase());
                                ui.separator();
                            }
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [124.0, 14.0],
                                    egui::Label::new(
                                        egui::RichText::new(binding.keys.join("  /  "))
                                            .monospace()
                                            .size(10.5),
                                    ),
                                );
                                ui.label(self.localizer.tr(binding.help));
                            });
                        }
                    });
            });
        self.show_shortcuts = open;
    }
}
