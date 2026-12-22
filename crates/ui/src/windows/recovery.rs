//! The recovery-password card: adds a second key slot to normal saves.
//!
//! The password itself is never stored. The project crate keeps only an
//! Argon2id-derived wrapping key and its salt in the user's configuration
//! folder; the card changes or removes that material and re-saves the open
//! project so the current file carries the same protection.

use crate::*;

impl Shell {
    /// Draws the recovery-password card.
    pub(crate) fn recovery_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut close = false;
        let mut apply = false;
        let mut remove = false;
        let theme = self.theme;
        let quiet = theme.text_tertiary();
        let title = self.localizer.tr("recovery-title");
        let subtitle = self.localizer.tr("recovery-subtitle");
        let status = self.localizer.tr(if self.files.recovery_set {
            "recovery-status-set"
        } else {
            "recovery-status-unset"
        });
        let label = self.localizer.tr("share-password");
        let confirm = self.localizer.tr("share-confirm");
        let hint = self.localizer.tr("share-password-hint");
        let action = self.localizer.tr(if self.files.recovery_set {
            "recovery-change"
        } else {
            "recovery-set"
        });
        let remove_text = self.localizer.tr("recovery-remove");
        let cancel_text = self.localizer.tr("cancel");
        window_above_chrome(title)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(520.0)
            .min_width(460.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(subtitle).size(10.5).color(quiet));
                ui.add_space(4.0);
                ui.label(egui::RichText::new(status).size(10.5).color(quiet));
                ui.add_space(6.0);
                self.recovery_fields(ui, &label, &confirm, &hint, quiet);
                ui.add_space(8.0);
                ui.separator();
                let can_apply = self.files.recovery_password.chars().count() >= 8
                    && self.files.recovery_password == self.files.recovery_confirm;
                ui.horizontal(|ui| {
                    if ui.button(cancel_text).clicked() {
                        close = true;
                    }
                    if self.files.recovery_set && ui.button(remove_text).clicked() {
                        remove = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::widgets::bordered_enabled(
                            ui,
                            can_apply,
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
                            apply = true;
                        }
                    });
                });
            });
        if apply {
            self.finish_recovery_set();
        } else if remove {
            self.finish_recovery_clear();
        } else if !open || close {
            self.files.recovery_password.clear();
            self.files.recovery_confirm.clear();
            self.files.dialog = FileDialog::None;
        }
    }

    /// The password and confirmation fields with their validation lines.
    fn recovery_fields(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        confirm: &str,
        hint: &str,
        quiet: egui::Color32,
    ) {
        let danger = self.theme.danger();
        let mut focus = std::mem::take(&mut self.files.recovery_focus);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).size(10.5).color(quiet));
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.files.recovery_password)
                    .password(true)
                    .desired_width(330.0)
                    .hint_text(hint),
            );
            if focus {
                response.request_focus();
                focus = false;
            }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(confirm).size(10.5).color(quiet));
            ui.add(
                egui::TextEdit::singleline(&mut self.files.recovery_confirm)
                    .password(true)
                    .desired_width(330.0),
            );
        });
        if !self.files.recovery_password.is_empty()
            && self.files.recovery_password.chars().count() < 8
        {
            let short = self.localizer.tr("share-too-short");
            ui.label(egui::RichText::new(short).size(10.5).color(danger));
        } else if !self.files.recovery_confirm.is_empty()
            && self.files.recovery_password != self.files.recovery_confirm
        {
            let mismatch = self.localizer.tr("share-mismatch");
            ui.label(egui::RichText::new(mismatch).size(10.5).color(danger));
        }
    }

    /// Stores a newly typed recovery password and re-saves the open project.
    fn finish_recovery_set(&mut self) {
        let password = std::mem::take(&mut self.files.recovery_password);
        self.files.recovery_confirm.clear();
        match etcharion_project::set_recovery_password(&password) {
            Ok(()) => {
                self.files.recovery_set = true;
                self.files.dialog = FileDialog::None;
                self.saved = Some(self.localizer.tr("recovery-saved"));
                if let Some(path) = self.project_path().map(std::path::Path::to_path_buf) {
                    self.save_to(path);
                }
            }
            Err(error) => {
                self.saved = Some(format!("{}: {error}", self.localizer.tr("recovery-failed")));
                self.files.recovery_password = password;
            }
        }
    }

    /// Removes the recovery password and re-saves the open project.
    fn finish_recovery_clear(&mut self) {
        match etcharion_project::clear_recovery_password() {
            Ok(()) => {
                self.files.recovery_set = false;
                self.files.recovery_password.clear();
                self.files.recovery_confirm.clear();
                self.files.dialog = FileDialog::None;
                self.saved = Some(self.localizer.tr("recovery-removed"));
                if let Some(path) = self.project_path().map(std::path::Path::to_path_buf) {
                    self.save_to(path);
                }
            }
            Err(error) => {
                self.saved = Some(format!("{}: {error}", self.localizer.tr("recovery-failed")));
            }
        }
    }
}
