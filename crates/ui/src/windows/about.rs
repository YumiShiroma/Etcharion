//! The About window.

use crate::*;

impl Shell {
    /// The About window: version, adapter and the blank-frame check.
    pub(crate) fn about_window(&mut self, ctx: &egui::Context) {
        if !self.menus.show_about {
            return;
        }
        let mut open = true;
        window_above_chrome(self.localizer.tr("about-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(format!("Etcharion {}", env!("CARGO_PKG_VERSION")));
                ui.label(&self.frame.adapter);
                ui.label(format!(
                    "{} {}x{}",
                    self.localizer.tr("about-verify"),
                    self.frame.lit_pixels.0,
                    self.frame.lit_pixels.1
                ));
            });
        self.menus.show_about = open;
    }
}
