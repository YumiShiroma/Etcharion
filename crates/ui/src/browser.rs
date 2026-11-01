//! The directory browser shared by the open and import dialogs.
//!
//! A native picker would mean another dependency and a different look per
//! platform. The list is small, predictable and enough for choosing a folder of
//! Gerbers or a handful of files.

use super::*;

/// Browsing state for one dialog.
#[derive(Debug, Default)]
pub(crate) struct Browser {
    /// Directory on screen.
    pub(crate) dir: Option<std::path::PathBuf>,
    /// Files selected in multi-select mode.
    pub(crate) selection: Vec<std::path::PathBuf>,
}

impl Browser {
    /// Points at the home directory.
    pub(crate) fn home(&mut self) {
        self.dir = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(std::path::PathBuf::from);
    }

    /// Points at the folder of `path`, or at home when it is empty.
    pub(crate) fn point_at(&mut self, path: &str) {
        let path = std::path::PathBuf::from(path);
        self.dir = Some(path.clone())
            .filter(|path| path.is_dir())
            .or_else(|| path.parent().map(std::path::Path::to_path_buf))
            .filter(|path| path.is_dir())
            .or_else(|| std::env::var_os("HOME").map(std::path::PathBuf::from));
        self.selection.clear();
    }

    /// Shows the list.
    ///
    /// In single mode a click on a file is returned and the caller closes; in
    /// multi mode the click toggles `selection` and the caller keeps the dialog
    /// open. Folders are always entered, so a folder itself is chosen with the
    /// separate "use this folder" button.
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        theme: Theme,
        localizer: &etcharion_i18n::Localizer,
        multi: bool,
    ) -> Option<std::path::PathBuf> {
        let dir = self.dir.clone()?;
        ui.horizontal(|ui| {
            let arrow = crate::fonts::arrow_up();
            let up = if arrow.is_empty() {
                localizer.tr("browser-up")
            } else {
                format!("{arrow} {}", localizer.tr("browser-up"))
            };
            if ui
                .button(up)
                .on_hover_text(localizer.tr("browser-parent"))
                .clicked()
                && let Some(parent) = dir.parent()
            {
                self.dir = Some(parent.to_path_buf());
            }
            ui.label(
                egui::RichText::new(dir.display().to_string())
                    .size(9.5)
                    .color(theme.text_tertiary()),
            );
        });

        let mut dirs = Vec::new();
        let mut files = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten().take(2_000) {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    dirs.push((name, entry.path()));
                } else {
                    files.push((name, entry.path()));
                }
            }
        }
        dirs.sort_by(|a, b| a.0.cmp(&b.0));
        files.sort_by(|a, b| a.0.cmp(&b.0));

        let toggle = ui.input(|input| input.modifiers.command);
        let mut picked = None;
        // The list takes the room the caller gives it: a fixed height left a
        // blank panel under nine folders.
        egui::ScrollArea::vertical()
            .id_salt("browser-list")
            .max_height((ui.available_height() - 4.0).clamp(80.0, 260.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (name, path) in dirs {
                    if ui.selectable_label(false, format!("{name}/")).clicked() {
                        self.dir = Some(path);
                    }
                }
                for (name, path) in files {
                    let selected = self.selection.contains(&path);
                    if ui.selectable_label(selected, name).clicked() {
                        if multi {
                            if toggle {
                                if selected {
                                    self.selection.retain(|entry| entry != &path);
                                } else {
                                    self.selection.push(path);
                                }
                            } else {
                                self.selection = vec![path];
                            }
                        } else {
                            picked = Some(path);
                        }
                    }
                }
            });
        picked
    }
}
