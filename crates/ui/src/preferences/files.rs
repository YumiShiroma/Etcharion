//! Files: how many recent paths the File menu keeps, and where projects open.
//!
//! Both settings are about the file side of the work, not about the stage or
//! the tools, so they share the Files page.

use super::{row, subheading};
use crate::*;

impl Shell {
    /// Recent count and the default project folder.
    pub(super) fn preferences_common(&mut self, ui: &mut egui::Ui) {
        let (title, _) = self.pref_label("prefs-common");
        subheading(ui, &title, self.theme.text_tertiary());
        let (recent, marker) = self.pref_label("prefs-recent-count");
        row(ui, &recent, marker, |ui| {
            ui.add(egui::DragValue::new(&mut self.layout.recent_count).range(3..=20));
        });
        self.prefs_hint(ui, "prefs-recent-count-hint");
        let (folder, marker) = self.pref_label("prefs-project-folder");
        row(ui, &folder, marker, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.layout.project_folder)
                    .desired_width(250.0)
                    .hint_text(self.localizer.tr("prefs-project-folder-default")),
            );
            if ui
                .button(self.localizer.tr("prefs-project-folder-default"))
                .clicked()
            {
                self.layout.project_folder.clear();
            }
        });
        self.prefs_hint(ui, "prefs-project-folder-hint");
    }
}
