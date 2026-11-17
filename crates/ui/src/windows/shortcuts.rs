//! The shortcut reference window.
//!
//! The table is `shortcuts::BINDINGS`, the same table the resolver is tested
//! against, so the reference cannot drift from the keys that actually work.

use crate::*;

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
        if let Some(rect) = window_rect(&shown)
            && self.layout.windows.get("shortcuts") != Some(&rect)
        {
            self.layout.windows.insert("shortcuts".to_owned(), rect);
        }
        self.menus.show_shortcuts = open;
    }
}
