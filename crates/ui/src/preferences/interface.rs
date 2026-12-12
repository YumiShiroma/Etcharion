//! Interface: the toolbar, its density, the HUD and the stage labels.
//!
//! These are the switches that change the chrome around the board and what the
//! stage paints over it, not how an edit behaves. The toolbar's placement and
//! density sit beside the view overlays because both decide how much of the
//! screen the interface takes.

use super::{check_row, row, subheading};
use crate::*;

impl Shell {
    /// Toolbar placement and density, the HUD and the D-code labels.
    pub(super) fn preferences_interface(&mut self, ui: &mut egui::Ui) {
        let (toolbar, marker) = self.pref_label("prefs-toolbar");
        row(ui, &toolbar, marker, |ui| {
            for (width, key) in [
                (ToolbarWidth::Full, "toolbar-full"),
                (ToolbarWidth::Left, "toolbar-left"),
                (ToolbarWidth::Centered, "toolbar-centred"),
            ] {
                if ui
                    .selectable_label(self.layout.toolbar_width == width, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.toolbar_width = width;
                }
            }
        });
        let (density, marker) = self.pref_label("prefs-density");
        row(ui, &density, marker, |ui| {
            for (density, key) in [
                (Density::Labels, "density-labels"),
                (Density::Icons, "density-icons"),
                (Density::Compact, "density-compact"),
            ] {
                if ui
                    .selectable_label(self.layout.density == density, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.density = density;
                }
            }
        });
        let (icons, marker) = self.pref_label("prefs-icon-size");
        row(ui, &icons, marker, |ui| {
            for (scale, key) in [
                (layout::ICON_SCALES[0], "icon-size-small"),
                (layout::ICON_SCALES[1], "icon-size-normal"),
                (layout::ICON_SCALES[2], "icon-size-large"),
            ] {
                if ui
                    .selectable_label(
                        (self.layout.icon_scale - scale).abs() < 0.01,
                        self.localizer.tr(key),
                    )
                    .clicked()
                {
                    self.layout.icon_scale = scale;
                }
            }
        });

        let (view, _) = self.pref_label("prefs-view");
        subheading(ui, &view, self.theme.text_tertiary());
        if crate::dev_build() {
            let (hud, marker) = self.pref_label("camera-hud");
            check_row(ui, &hud, marker, &mut self.layout.show_hud);
        }
        let (labels, marker) = self.pref_label("action-labels");
        check_row(ui, &labels, marker, &mut self.layout.show_labels);
    }
}
