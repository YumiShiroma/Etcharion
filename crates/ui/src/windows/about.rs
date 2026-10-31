//! The About window.

use crate::*;

impl Shell {
    /// The About window: version, adapter and the blank-frame check.
    pub(crate) fn about_window(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let mut open = true;
        egui::Window::new(self.localizer.tr("about-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(format!("Etcharion {}", env!("CARGO_PKG_VERSION")));
                ui.label(&self.adapter);
                ui.label(format!(
                    "{} {}x{}",
                    self.localizer.tr("about-verify"),
                    self.lit_pixels.0,
                    self.lit_pixels.1
                ));
            });
        self.show_about = open;
    }
}
