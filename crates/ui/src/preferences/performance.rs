//! Performance: V-Sync and the panel cache.
//!
//! Both change how the renderer keeps up rather than what it draws, so they
//! share a page of their own instead of hiding under a view switch.

use super::{check_row, row};
use crate::*;

impl Shell {
    /// V-Sync and the number of objects a parked panel may keep.
    pub(super) fn preferences_performance(&mut self, ui: &mut egui::Ui) {
        let (vsync, marker) = self.pref_label("view-vsync");
        check_row(ui, &vsync, marker, &mut self.layout.vsync)
            .on_hover_text(self.localizer.tr("view-vsync-hint"));
        self.prefs_hint(ui, "view-vsync-hint");
        let (cache, marker) = self.pref_label("prefs-panel-cache");
        row(ui, &cache, marker, |ui| {
            ui.add(
                egui::DragValue::new(&mut self.layout.panel_scene_limit)
                    .range(10_000..=5_000_000)
                    .speed(10_000),
            );
        });
        self.prefs_hint(ui, "prefs-panel-cache-hint");
    }
}
