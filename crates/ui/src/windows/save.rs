//! The save card: destination folder, file name and the overwrite warning.
//!
//! The open dialog can afford one path field, because opening a folder is the
//! action. Saving is two answers — where and what — so the folder is chosen in
//! the table and the name in a field of its own. The card serves a project
//! (`.etchio`) and a report (`.csv`); only the extension and the title change.

use crate::*;

impl Shell {
    /// The save dialog for a project or a report.
    pub(crate) fn save_window(&mut self, ctx: &egui::Context) {
        let report = self.files.dialog == FileDialog::SaveReport;
        let problem = self.files.dialog == FileDialog::SaveProblem;
        let share = self.files.dialog == FileDialog::Share;
        let extension = if report {
            "csv"
        } else if problem {
            "txt"
        } else {
            crate::files::PROJECT_EXTENSION
        };
        let (mut open, mut close, mut save) = (true, false, false);
        let (title_key, subtitle_key) = save_heading(report, problem, share);
        let title = self.localizer.tr(title_key);
        let subtitle = self.localizer.tr(subtitle_key);
        let quiet = self.theme.text_tertiary();
        window_above_chrome(title)
            .open(&mut open)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
            .default_width(660.0)
            .min_width(600.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(subtitle).size(10.5).color(quiet));
                ui.add_space(2.0);
                self.save_folder_row(ui);
                let selected = self.files.save_dir.clone().unwrap_or_default();
                let target = self.files.target_for(extension);
                if let Some(choice) = self.files.browser.show_save(
                    ui,
                    self.theme,
                    crate::browser::Look {
                        localizer: &self.localizer,
                        icons: &self.icons,
                        privacy: &self.privacy,
                    },
                    &selected,
                    &target,
                ) {
                    match choice {
                        crate::browser::SaveChoice::Folder(folder) => {
                            self.files.save_dir = Some(folder);
                        }
                        crate::browser::SaveChoice::Project(project) => {
                            self.files.save_dir =
                                project.parent().map(std::path::Path::to_path_buf);
                            self.files.save_name =
                                project.file_stem().map_or_else(String::new, |stem| {
                                    stem.to_string_lossy().to_string()
                                });
                        }
                        crate::browser::SaveChoice::Navigate(folder) => {
                            self.files.save_dir = Some(folder);
                        }
                    }
                }
                ui.add_space(6.0);
                if self.save_name_row(ui, extension) {
                    save = true;
                }
                if share {
                    self.save_share_rows(ui);
                }
                self.save_recent_row(ui);
                self.save_summary_row(ui, extension);
                ui.add_space(6.0);
                ui.separator();
                let hint = self.localizer.tr("save-hint");
                let cancel = self.localizer.tr("cancel");
                let action = self.localizer.tr("reports-save");
                let protected_share = share && !self.files.share_unprotected;
                let can_save = !self.files.save_name.trim().is_empty()
                    && share_ready(
                        &self.files.share_password,
                        &self.files.share_confirm,
                        protected_share,
                    );
                if !can_save {
                    save = false;
                }
                let theme = self.theme;
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(hint).size(10.5).color(quiet));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::widgets::bordered_enabled(
                            ui,
                            can_save,
                            egui::Button::new(
                                egui::RichText::new(action)
                                    .strong()
                                    .color(theme.accent_strong()),
                            )
                            .fill(theme.accent_soft()),
                            egui::Stroke::new(1.0, theme.accent_line()),
                            4,
                        )
                        .clicked()
                        {
                            save = true;
                        }
                        if ui.button(cancel).clicked() {
                            close = true;
                        }
                    });
                });
            });
        if save {
            self.finish_save_dialog(report, problem, share, extension);
            self.files.dialog = FileDialog::None;
        } else if !open || close {
            self.files.dialog = FileDialog::None;
        }
    }

    /// Runs the save action chosen in the save card.
    fn finish_save_dialog(&mut self, report: bool, problem: bool, share: bool, extension: &str) {
        let path = self.files.target_for(extension);
        if report {
            self.save_report_to(path);
        } else if problem {
            self.save_problem_report(path);
        } else if share && self.files.share_unprotected {
            self.files.share_password.clear();
            self.files.share_confirm.clear();
            self.save_share_unprotected_to(path);
        } else if share {
            let password = std::mem::take(&mut self.files.share_password);
            self.files.share_confirm.clear();
            self.save_share_to(path, password);
        } else {
            self.save_to(path);
        }
    }

    /// Breadcrumb, the new-folder action and its inline name field.
    fn save_folder_row(&mut self, ui: &mut egui::Ui) {
        let Some(dir) = self.files.browser.dir.clone() else {
            return;
        };
        let label = self.localizer.tr("save-new-folder");
        let before = dir.clone();
        if self
            .files
            .browser
            .breadcrumb(ui, self.theme, &self.localizer, &dir, Some(&label))
        {
            self.files.new_folder = Some(String::new());
        }
        // A breadcrumb jump changes the visible folder, so the destination
        // follows it; a single click on a child row leaves the browser where it
        // is and only moves `save_dir`.
        let now = self.files.browser.dir.clone();
        if now.as_ref() != Some(&before) {
            self.files.save_dir = now;
        }
        let Some(mut name) = self.files.new_folder.clone() else {
            return;
        };
        let hint = self.localizer.tr("save-folder-name");
        let create = self.localizer.tr("save-create");
        let cancel = self.localizer.tr("cancel");
        ui.horizontal(|ui| {
            let field = ui.add(
                egui::TextEdit::singleline(&mut name)
                    .hint_text(hint)
                    .desired_width(200.0),
            );
            let entered =
                field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let made = ui.button(create).clicked() || entered;
            let stopped = ui.button(cancel).clicked();
            if stopped {
                self.files.new_folder = None;
            } else if made && !name.trim().is_empty() {
                let Some(folder) = folder_name(&name) else {
                    self.saved = Some(self.localizer.tr("save-folder-invalid"));
                    self.files.new_folder = Some(name.clone());
                    return;
                };
                let target = self
                    .files
                    .browser
                    .dir
                    .clone()
                    .unwrap_or_else(|| dir.clone())
                    .join(folder);
                match std::fs::create_dir_all(&target) {
                    Ok(()) => {
                        self.files.browser.dir = Some(target.clone());
                        self.files.save_dir = Some(target);
                        self.files.new_folder = None;
                    }
                    Err(error) => {
                        self.saved = Some(format!("{}: {error}", target.display()));
                        self.files.new_folder = Some(name.clone());
                    }
                }
            } else {
                self.files.new_folder = Some(name.clone());
            }
        });
    }

    /// The name field, its fixed extension and Enter-to-save.
    fn save_name_row(&mut self, ui: &mut egui::Ui, extension: &str) -> bool {
        let label = self.localizer.tr("save-name");
        let quiet = self.theme.text_tertiary();
        let shown = format!(".{extension}");
        let theme = self.theme;
        let mut save = false;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).size(10.5).color(quiet));
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.files.save_name)
                    .desired_width(330.0)
                    .hint_text(self.localizer.tr("save-name-hint")),
            );
            if std::mem::take(&mut self.files.save_focus) {
                response.request_focus();
            }
            if response.lost_focus()
                && ui.input(|input| input.key_pressed(egui::Key::Enter))
                && !self.files.save_name.trim().is_empty()
            {
                save = true;
            }
            egui::Frame::NONE
                .fill(theme.accent_soft())
                .stroke(egui::Stroke::new(1.0, theme.accent_line()))
                .corner_radius(egui::CornerRadius::same(3))
                .inner_margin(egui::Margin::symmetric(6, 2))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(&shown)
                            .size(10.5)
                            .color(theme.accent_strong()),
                    );
                });
        });
        save
    }

    /// Password and confirmation for a shared copy.
    fn save_share_rows(&mut self, ui: &mut egui::Ui) {
        let quiet = self.theme.text_tertiary();
        let danger = self.theme.danger();
        let label = self.localizer.tr("share-password");
        let confirm = self.localizer.tr("share-confirm");
        let hint = self.localizer.tr("share-password-hint");
        let short = self.localizer.tr("share-too-short");
        let mismatch = self.localizer.tr("share-mismatch");
        let mut focus_password = std::mem::take(&mut self.files.share_focus);
        ui.add_space(4.0);
        let plain = self.localizer.tr("share-unprotected");
        ui.add(egui::Checkbox::new(
            &mut self.files.share_unprotected,
            egui::RichText::new(plain).size(10.5).color(quiet),
        ));
        if self.files.share_unprotected {
            let warning = self.localizer.tr("share-unprotected-hint");
            ui.label(egui::RichText::new(warning).size(10.5).color(danger));
            return;
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&label).size(10.5).color(quiet));
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.files.share_password)
                    .password(true)
                    .desired_width(330.0)
                    .hint_text(&hint),
            );
            if std::mem::take(&mut focus_password) {
                response.request_focus();
            }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&confirm).size(10.5).color(quiet));
            ui.add(
                egui::TextEdit::singleline(&mut self.files.share_confirm)
                    .password(true)
                    .desired_width(330.0),
            );
        });
        if !self.files.share_password.is_empty() && self.files.share_password.chars().count() < 8 {
            ui.label(egui::RichText::new(short).size(10.5).color(danger));
        } else if !self.files.share_confirm.is_empty()
            && self.files.share_password != self.files.share_confirm
        {
            ui.label(egui::RichText::new(mismatch).size(10.5).color(danger));
        }
    }

    /// Recent projects, one click away; a click fills the name and folder.
    fn save_recent_row(&mut self, ui: &mut egui::Ui) {
        let recent = self
            .layout
            .recent
            .iter()
            .filter_map(|entry| {
                let path = std::path::PathBuf::from(entry);
                crate::files::is_project_file(&path).then_some(path)
            })
            .take(4)
            .collect::<Vec<_>>();
        if recent.is_empty() {
            return;
        }
        let quiet = self.theme.text_tertiary();
        let label = self.localizer.tr("save-recent-projects");
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(label).size(10.5).color(quiet));
            for path in recent {
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().to_string(),
                );
                let button = egui::Button::new(egui::RichText::new(name).size(10.5))
                    .frame(false)
                    .corner_radius(egui::CornerRadius::same(10));
                if ui
                    .add(button)
                    .on_hover_text(path.display().to_string())
                    .clicked()
                {
                    self.files.save_dir = path.parent().map(std::path::Path::to_path_buf);
                    self.files.browser.dir = self.files.save_dir.clone();
                    self.files.save_name = path
                        .file_stem()
                        .map_or_else(String::new, |stem| stem.to_string_lossy().to_string());
                }
            }
        });
    }

    /// The full target path and, when it exists, the overwrite warning.
    fn save_summary_row(&mut self, ui: &mut egui::Ui, extension: &str) {
        let target = self.files.target_for(extension);
        let quiet = self.theme.text_tertiary();
        let secondary = self.theme.text_secondary();
        let label = self.localizer.tr("save-target");
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).size(10.5).color(quiet));
            // The full path is already the label's own text: a truncated label
            // shows it on hover, and a second `on_hover_text` would draw the
            // sentence twice.
            ui.add(
                egui::Label::new(
                    egui::RichText::new(target.display().to_string())
                        .size(10.5)
                        .monospace()
                        .color(secondary),
                )
                .truncate(),
            );
        });
        if target.exists() {
            let warning = self.localizer.tr("save-overwrite");
            ui.label(
                egui::RichText::new(warning)
                    .size(10.5)
                    .color(self.theme.danger()),
            );
        }
    }
}

/// Whether the share-card password fields are filled and agree.
fn share_ready(password: &str, confirm: &str, share: bool) -> bool {
    !share || (password.chars().count() >= 8 && password == confirm)
}

/// The save card's title and subtitle keys for the file it writes.
fn save_heading(report: bool, problem: bool, share: bool) -> (&'static str, &'static str) {
    if report {
        ("save-report-title", "save-report-subtitle")
    } else if problem {
        ("report-save-title", "report-save-subtitle")
    } else if share {
        ("share-title", "share-subtitle")
    } else {
        ("save-title", "save-subtitle")
    }
}

/// A folder name that cannot leave the folder it was typed in.
///
/// A name is one component: no separator and no `..`. The caller keeps the
/// field open and says why instead of creating something outside the view.
pub(super) fn folder_name(raw: &str) -> Option<&str> {
    let name = raw.trim();
    if name.is_empty() || name == "." || name == ".." {
        return None;
    }
    if name.contains('/') || name.contains('\\') {
        return None;
    }
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_share_does_not_need_a_password() {
        assert!(share_ready("", "", false));
        assert!(!share_ready("", "", true));
        assert!(share_ready("correct horse", "correct horse", true));
        assert!(!share_ready("short", "short", true));
        assert!(!share_ready("correct horse", "wrong horse", true));
    }

    #[test]
    fn a_folder_name_is_one_component() {
        assert_eq!(folder_name("panel"), Some("panel"));
        assert_eq!(folder_name("  panel  "), Some("panel"));
        assert_eq!(folder_name(".."), None);
        assert_eq!(folder_name("../escape"), None);
        assert_eq!(folder_name("a/b"), None);
        assert_eq!(folder_name("a\\b"), None);
        assert_eq!(folder_name("   "), None);
    }
}
