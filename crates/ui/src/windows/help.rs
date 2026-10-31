//! The Help window and the shortcut table.

use crate::*;

impl Shell {
    /// The help window: shortcuts and what each mode is for.
    pub(crate) fn help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_help;
        egui::Window::new(self.localizer.tr("action-help"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([560.0, 560.0])
            .show(ctx, |ui| {
                ui.strong(self.localizer.tr("help-shortcuts"));
                ui.separator();
                egui::Grid::new("help-keys")
                    .num_columns(2)
                    .striped(true)
                    .spacing([12.0, 3.0])
                    .show(ui, |ui| {
                        for (key, description) in [
                            ("V", "help-select"),
                            ("H", "help-pan"),
                            ("F", "help-fit"),
                            ("Shift+F", "help-fit-window"),
                            ("Ctrl+P", "help-palette"),
                            ("Ctrl+O", "help-open"),
                            ("Ctrl+S", "help-save"),
                            ("F1", "help-help"),
                            ("Ctrl+,", "help-preferences"),
                            ("Ctrl+Z", "help-undo"),
                            ("Ctrl+U", "help-redo"),
                            ("Ctrl+F", "help-find"),
                            ("Tab / Shift+Tab", "help-cycle"),
                            ("Delete", "help-delete"),
                            ("M / C", "help-move-copy"),
                            ("Ctrl+R / Shift+Ctrl+R", "help-rotate"),
                            ("Ctrl+T / Shift+Ctrl+T", "help-mirror"),
                            ("Arrows", "help-nudge"),
                            ("+ / −", "help-widen"),
                            ("M", "help-measure"),
                            ("L", "help-labels"),
                            ("[ / ]", "help-collapse"),
                            ("Esc", "help-escape"),
                        ] {
                            ui.label(egui::RichText::new(key).monospace().size(10.5));
                            ui.label(self.localizer.tr(description));
                            ui.end_row();
                        }
                    });

                ui.add_space(10.0);
                ui.strong(self.localizer.tr("help-pointer"));
                ui.label(format!(
                    "{}: {}",
                    self.localizer.tr("input-profile"),
                    self.localizer.tr(match self.layout.input {
                        InputProfile::Mouse => "input-mouse",
                        InputProfile::Touchpad => "input-touchpad",
                    })
                ));
                ui.separator();
                let rows: [(&str, &str); 7] = match self.layout.input {
                    InputProfile::Mouse => [
                        ("Wheel", "help-pointer-wheel"),
                        ("Shift + wheel", "help-pointer-wheel-shift"),
                        ("Ctrl + wheel", "help-pointer-wheel-ctrl"),
                        ("Right click", "help-pointer-click"),
                        ("Click again", "help-pointer-cycle"),
                        ("Left drag", "help-pointer-box"),
                        ("Middle drag / Space+drag", "help-pointer-pan"),
                    ],
                    InputProfile::Touchpad => [
                        ("Two-finger scroll", "help-pointer-scroll"),
                        ("Pinch", "help-pointer-pinch"),
                        ("Right click", "help-pointer-click"),
                        ("Click again", "help-pointer-cycle"),
                        ("Shift + two-finger scroll", "help-pointer-wheel-shift"),
                        ("Left drag", "help-pointer-box"),
                        ("Space + drag", "help-pointer-pan"),
                    ],
                };
                egui::Grid::new("help-pointer-rows")
                    .num_columns(2)
                    .striped(true)
                    .spacing([12.0, 3.0])
                    .show(ui, |ui| {
                        for (key, description) in rows {
                            ui.label(egui::RichText::new(key).monospace().size(10.5));
                            ui.label(self.localizer.tr(description));
                            ui.end_row();
                        }
                    });

                ui.add_space(10.0);
                ui.strong(self.localizer.tr("help-modes"));
                ui.separator();
                for mode in Mode::ALL {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(self.localizer.tr(mode.key())).strong());
                        ui.weak(self.localizer.tr(match mode {
                            Mode::Cam => "mode-cam-desc",
                            Mode::Panelize => "mode-panelize-desc",
                            Mode::Analysis => "mode-analysis-desc",
                            Mode::Aperture => "mode-aperture-desc",
                            Mode::Component => "mode-component-desc",
                            Mode::Stencil => "mode-stencil-desc",
                        }));
                    });
                }
            });
        self.show_help = open;
    }
}
