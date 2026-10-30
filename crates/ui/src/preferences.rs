//! The Preferences window: appearance, view, input and performance.
//!
//! Everything here writes straight into `Layout` or the shell fields; the
//! layout is saved at the end of the frame when it differs from the last saved
//! copy, so a preference needs no Apply button.

use super::*;
use crate::layout::ZoomAnchor;

impl Shell {
    /// Draws the window while `show_preferences` is set.
    pub(crate) fn preferences_window(&mut self, ctx: &egui::Context) {
        if !self.show_preferences {
            return;
        }
        let mut open = self.show_preferences;
        let screen = ctx.content_rect();
        let pos = egui::pos2(
            (screen.center().x - 235.0).max(screen.left() + 20.0),
            (screen.center().y - 330.0).max(screen.top() + 60.0),
        );
        egui::Window::new(self.localizer.tr("prefs-title"))
            .open(&mut open)
            .default_pos(pos)
            .default_width(470.0)
            .min_width(390.0)
            .resizable(true)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(620.0)
                    .show(ui, |ui| self.preferences_body(ui));
            });
        self.show_preferences = open;
    }

    fn preferences_body(&mut self, ui: &mut egui::Ui) {
        ui.strong(self.localizer.tr("prefs-appearance"));
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-theme"));
            for (theme, key) in [
                (Theme::Dark, "theme-dark"),
                (Theme::Midnight, "theme-midnight"),
                (Theme::Light, "theme-light"),
            ] {
                if ui
                    .selectable_label(self.theme == theme, self.localizer.tr(key))
                    .clicked()
                {
                    self.theme = theme;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-density"));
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
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-toolbar"));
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

        ui.add_space(10.0);
        ui.strong(self.localizer.tr("prefs-view"));
        ui.separator();
        ui.checkbox(&mut self.layout.show_hud, self.localizer.tr("camera-hud"));
        ui.checkbox(&mut self.show_labels, self.localizer.tr("action-labels"));
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("zoom-anchor"));
            for (anchor, key) in [
                (ZoomAnchor::Cursor, "zoom-anchor-cursor"),
                (ZoomAnchor::Centre, "zoom-anchor-centre"),
                (ZoomAnchor::Origin, "zoom-anchor-origin"),
            ] {
                if ui
                    .selectable_label(self.layout.zoom_anchor == anchor, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.zoom_anchor = anchor;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-selection-width"));
            ui.add(
                egui::Slider::new(&mut self.layout.selection_px, 0.5..=4.0)
                    .step_by(0.25)
                    .suffix(" px"),
            )
            .on_hover_text(self.localizer.tr("prefs-selection-width-hint"));
        });

        ui.add_space(10.0);
        ui.strong(self.localizer.tr("prefs-input"));
        ui.separator();
        ui.horizontal(|ui| {
            for (profile, key) in [
                (InputProfile::Mouse, "input-mouse"),
                (InputProfile::Touchpad, "input-touchpad"),
            ] {
                if ui
                    .selectable_label(self.layout.input == profile, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.input = profile;
                }
            }
        });

        ui.add_space(10.0);
        ui.strong(self.localizer.tr("prefs-performance"));
        ui.separator();
        ui.checkbox(&mut self.layout.vsync, self.localizer.tr("view-vsync"))
            .on_hover_text(self.localizer.tr("view-vsync-hint"));
        ui.label(
            egui::RichText::new(self.localizer.tr("view-vsync-hint"))
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );

        ui.add_space(12.0);
        ui.separator();
        if ui
            .button(self.localizer.tr("action-reset-layout"))
            .clicked()
        {
            let theme = self.theme;
            self.layout = Layout::default();
            self.theme = theme;
            self.show_labels = false;
        }
    }
}
