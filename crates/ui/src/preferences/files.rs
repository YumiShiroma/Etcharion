//! Files: how many recent paths the File menu keeps, and where projects open.
//!
//! Both settings are about the file side of the work, not about the stage or
//! the tools, so they share the Files page.

use crate::*;

fn files_card<R>(
    ui: &mut egui::Ui,
    title: &str,
    theme: Theme,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let frame = egui::Frame::NONE
        .fill(super::cards::card_fill(theme))
        .stroke(egui::Stroke::new(1.0, super::cards::card_line(theme)))
        .corner_radius(7)
        .inner_margin(egui::Margin::same(12));
    frame
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(11.0)
                    .strong()
                    .color(theme.text()),
            );
            ui.add_space(4.0);
            body(ui)
        })
        .inner
}

impl Shell {
    /// Recent projects, the three folders, the recent count and export defaults.
    pub(super) fn preferences_common(&mut self, ui: &mut egui::Ui) {
        let gap = 12.0;
        let available = ui.available_width();
        if available < 720.0 {
            self.files_recent_card(ui);
            ui.add_space(gap);
            self.files_autosave_card(ui);
            ui.add_space(gap);
            self.files_folders_card(ui);
            ui.add_space(gap);
            self.files_export_card(ui);
            return;
        }
        let width = ((available - gap) * 0.5).max(240.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(width);
                self.files_recent_card(ui);
                ui.add_space(gap);
                self.files_autosave_card(ui);
            });
            ui.add_space(gap);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width().max(240.0));
                self.files_folders_card(ui);
                ui.add_space(gap);
                self.files_export_card(ui);
            });
        });
    }

    fn files_recent_card(&mut self, ui: &mut egui::Ui) {
        let recent = self.layout.recent.clone();
        let mut open = None;
        let mut remove = None;
        let title = self.localizer.tr("prefs-recent-projects").to_owned();
        files_card(ui, &title, self.theme, |ui| {
            if recent.is_empty() {
                ui.weak(self.localizer.tr("prefs-no-recent"));
            }
            for (index, path) in recent.iter().enumerate() {
                let path = std::path::PathBuf::from(path);
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                let folder = path
                    .parent()
                    .map_or_else(String::new, |folder| folder.display().to_string());
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Label::new(
                                egui::RichText::new(&name)
                                    .size(10.5)
                                    .color(self.theme.text()),
                            )
                            .sense(egui::Sense::click())
                            .truncate(),
                        )
                        .on_hover_text(&folder)
                        .clicked()
                    {
                        open = Some(path.clone());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("×")
                            .on_hover_text(self.localizer.tr("prefs-remove-recent"))
                            .clicked()
                        {
                            remove = Some(index);
                        }
                    });
                });
                ui.label(
                    egui::RichText::new(folder)
                        .size(8.5)
                        .color(self.theme.text_tertiary()),
                );
            }
            if !recent.is_empty()
                && ui
                    .small_button(self.localizer.tr("prefs-clear-recent"))
                    .clicked()
            {
                self.layout.recent.clear();
            }
            ui.add_space(4.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("prefs-recent-count"))
                        .size(9.5)
                        .color(self.theme.text_tertiary()),
                );
                ui.add(egui::DragValue::new(&mut self.layout.recent_count).range(3..=20));
            });
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-recent-count-hint"))
                    .size(8.5)
                    .color(self.theme.text_tertiary()),
            );
        });
        if let Some(index) = remove {
            if index < self.layout.recent.len() {
                self.layout.recent.remove(index);
            }
        } else if let Some(path) = open {
            self.open_board(path);
        }
    }

    fn files_autosave_card(&mut self, ui: &mut egui::Ui) {
        let title = self.localizer.tr("prefs-autosave").to_owned();
        let latest = self.latest_autosave();
        let mut restore = false;
        files_card(ui, &title, self.theme, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("prefs-autosave-every"))
                        .size(9.5)
                        .color(self.theme.text_tertiary()),
                );
                ui.add(
                    egui::DragValue::new(&mut self.layout.autosave_minutes)
                        .range(0..=120)
                        .suffix(" min"),
                );
            });
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("prefs-autosave-keep"))
                        .size(9.5)
                        .color(self.theme.text_tertiary()),
                );
                ui.add(egui::DragValue::new(&mut self.layout.autosave_keep).range(1..=20));
            });
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-autosave-hint"))
                    .size(8.5)
                    .color(self.theme.text_tertiary()),
            );
            match &latest {
                Some(path) => {
                    let name = path
                        .file_name()
                        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(self.localizer.tr("prefs-autosave-latest"))
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(name)
                            .size(9.0)
                            .monospace()
                            .color(self.theme.text_secondary()),
                    );
                    if ui
                        .button(self.localizer.tr("prefs-autosave-restore"))
                        .clicked()
                    {
                        restore = true;
                    }
                }
                None => {
                    ui.add_space(4.0);
                    ui.weak(self.localizer.tr("prefs-autosave-none"));
                }
            }
        });
        if restore && let Some(path) = latest {
            self.open_board(path);
        }
    }

    fn files_folders_card(&mut self, ui: &mut egui::Ui) {
        let title = self.localizer.tr("prefs-folders").to_owned();
        let imports = self
            .layout
            .import_folders
            .first()
            .cloned()
            .unwrap_or_default();
        files_card(ui, &title, self.theme, |ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-project-folder"))
                    .size(9.0)
                    .color(self.theme.text_tertiary()),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.layout.project_folder)
                    .desired_width(f32::INFINITY)
                    .hint_text(self.localizer.tr("prefs-project-folder-default")),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-export-folder"))
                    .size(9.0)
                    .color(self.theme.text_tertiary()),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.layout.export_folder)
                    .desired_width(f32::INFINITY)
                    .hint_text(self.localizer.tr("prefs-project-folder-default")),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-import-folder"))
                    .size(9.0)
                    .color(self.theme.text_tertiary()),
            );
            if imports.is_empty() {
                ui.weak(self.localizer.tr("prefs-no-import-folder"));
            } else {
                ui.label(
                    egui::RichText::new(&imports)
                        .size(9.5)
                        .monospace()
                        .color(self.theme.text_secondary()),
                )
                .on_hover_text(&imports);
            }
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-project-folder-hint"))
                    .size(8.5)
                    .color(self.theme.text_tertiary()),
            );
        });
    }

    fn files_export_card(&mut self, ui: &mut egui::Ui) {
        let title = self.localizer.tr("prefs-export-defaults").to_owned();
        let options = self.layout.export_options;
        let names = match options.gerber_names {
            crate::GerberNames::AsIs => "as-is",
            crate::GerberNames::Protel => "Protel",
            crate::GerberNames::Kicad => "KiCad",
        };
        let units = match options.gerber_units {
            crate::ExportUnits::Mm => "mm",
            crate::ExportUnits::Mil => "mil",
        };
        let precision = match options.gerber_precision {
            crate::GerberPrecision::Four => "4:4",
            crate::GerberPrecision::Five => "4:5",
            crate::GerberPrecision::Six => "4:6",
        };
        files_card(ui, &title, self.theme, |ui| {
            ui.label(
                egui::RichText::new(format!("Gerber: {names} · {units} · {precision}"))
                    .size(10.0)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-export-defaults-hint"))
                    .size(9.0)
                    .color(self.theme.text_tertiary()),
            );
        });
    }
}
