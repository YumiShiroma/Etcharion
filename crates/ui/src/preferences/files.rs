//! Files: how many recent paths the File menu keeps, and where projects open.
//!
//! Both settings are about the file side of the work, not about the stage or
//! the tools, so they share the Files page.

use crate::windows::{names_group, precision_group, units_group};
use crate::*;

fn files_card<R>(
    ui: &mut egui::Ui,
    title: &str,
    theme: Theme,
    height: f32,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let frame = egui::Frame::NONE
        .fill(super::cards::card_fill(theme))
        .stroke(egui::Stroke::new(1.0, super::cards::card_line(theme)))
        .corner_radius(7)
        .inner_margin(egui::Margin::same(12));
    frame
        .show(ui, |ui| {
            ui.set_min_height(height);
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
            self.files_recent_card(ui, 300.0);
            ui.add_space(gap);
            self.files_autosave_card(ui, 210.0);
            ui.add_space(gap);
            self.files_folders_card(ui, 300.0);
            ui.add_space(gap);
            self.files_export_card(ui, 210.0);
            return;
        }
        ui.columns(2, |columns| {
            self.files_recent_card(&mut columns[0], 300.0);
            columns[0].add_space(gap);
            self.files_autosave_card(&mut columns[0], 210.0);
            self.files_folders_card(&mut columns[1], 300.0);
            columns[1].add_space(gap);
            self.files_export_card(&mut columns[1], 210.0);
        });
    }

    fn files_recent_card(&mut self, ui: &mut egui::Ui, height: f32) {
        let recent = self.layout.recent.clone();
        let mut open = None;
        let mut remove = None;
        let title = self.localizer.tr("prefs-recent-projects").to_owned();
        files_card(ui, &title, self.theme, height, |ui| {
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
                        .size(10.5)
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
                        .size(10.5)
                        .color(self.theme.text_tertiary()),
                );
                ui.add(egui::DragValue::new(&mut self.layout.recent_count).range(3..=20));
            });
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-recent-count-hint"))
                    .size(10.5)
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

    fn files_autosave_card(&mut self, ui: &mut egui::Ui, height: f32) {
        let title = self.localizer.tr("prefs-autosave").to_owned();
        let latest = self.latest_autosave();
        let mut restore = false;
        files_card(ui, &title, self.theme, height, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("prefs-autosave-every"))
                        .size(10.5)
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
                        .size(10.5)
                        .color(self.theme.text_tertiary()),
                );
                ui.add(egui::DragValue::new(&mut self.layout.autosave_keep).range(1..=20));
            });
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-autosave-hint"))
                    .size(10.5)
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
                            .size(10.5)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(name)
                            .size(10.5)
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

    fn files_folders_card(&mut self, ui: &mut egui::Ui, height: f32) {
        let title = self.localizer.tr("prefs-folders").to_owned();
        let imports = self
            .layout
            .import_folders
            .first()
            .cloned()
            .unwrap_or_default();
        files_card(ui, &title, self.theme, height, |ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-project-folder"))
                    .size(10.5)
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
                    .size(10.5)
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
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            if imports.is_empty() {
                ui.weak(self.localizer.tr("prefs-no-import-folder"));
            } else {
                ui.label(
                    egui::RichText::new(&imports)
                        .size(10.5)
                        .monospace()
                        .color(self.theme.text_secondary()),
                )
                .on_hover_text(&imports);
            }
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-project-folder-hint"))
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
        });
    }

    fn files_export_card(&mut self, ui: &mut egui::Ui, height: f32) {
        let title = self.localizer.tr("prefs-export-defaults").to_owned();
        let mut options = self.layout.export_options;
        let quiet = self.theme.text_tertiary();
        files_card(ui, &title, self.theme, height, |ui| {
            ui.horizontal(|ui| {
                units_group(ui, &self.localizer, quiet, &mut options.gerber_units);
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                precision_group(ui, &self.localizer, quiet, &mut options.gerber_precision);
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                names_group(ui, &self.localizer, quiet, &mut options.gerber_names);
            });
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-export-defaults-hint"))
                    .size(10.5)
                    .color(quiet),
            );
        });
        self.layout.export_options = options;
    }
}
