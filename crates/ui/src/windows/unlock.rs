//! The password prompt for a shared copy that has no device-key slot.

use crate::*;

/// A load waiting for the password of a shared project.
#[derive(Debug)]
pub(crate) struct UnlockPrompt {
    pub(crate) paths: Vec<std::path::PathBuf>,
    pub(crate) merge: bool,
    pub(crate) password: String,
    pub(crate) wrong: bool,
    pub(crate) focus: bool,
}

impl UnlockPrompt {
    pub(crate) fn new(paths: Vec<std::path::PathBuf>, merge: bool, wrong: bool) -> Self {
        Self {
            paths,
            merge,
            password: String::new(),
            wrong,
            focus: true,
        }
    }
}

impl Shell {
    /// Draws the password prompt while a password-protected project waits.
    pub(crate) fn unlock_window(&mut self, ctx: &egui::Context) {
        let Some(mut prompt) = self.files.unlock.take() else {
            return;
        };
        let mut open = true;
        let mut submit = false;
        let mut cancel = false;
        let theme = self.theme;
        let quiet = theme.text_tertiary();
        let title = self.localizer.tr("unlock-title");
        let subtitle = self.localizer.tr("unlock-subtitle");
        let hint = self.localizer.tr("unlock-password-hint");
        let wrong_text = self.localizer.tr("unlock-wrong");
        let action = self.localizer.tr("unlock-open");
        let cancel_text = self.localizer.tr("cancel");
        window_above_chrome(title)
            .open(&mut open)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
            .default_width(440.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(subtitle).size(10.5).color(quiet));
                if prompt.wrong {
                    ui.label(egui::RichText::new(wrong_text).color(theme.danger()));
                }
                let response = ui.add(
                    egui::TextEdit::singleline(&mut prompt.password)
                        .password(true)
                        .desired_width(ui.available_width())
                        .hint_text(hint),
                );
                if std::mem::take(&mut prompt.focus) {
                    response.request_focus();
                }
                let entered =
                    response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if entered && !prompt.password.is_empty() {
                    submit = true;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let can_open = !prompt.password.is_empty();
                        if crate::widgets::bordered_enabled(
                            ui,
                            can_open,
                            egui::Button::new(
                                egui::RichText::new(&action)
                                    .strong()
                                    .color(theme.accent_strong()),
                            )
                            .fill(theme.accent_soft()),
                            egui::Stroke::new(1.0, theme.accent_line()),
                            4,
                        )
                        .clicked()
                        {
                            submit = true;
                        }
                        if ui.button(&cancel_text).clicked() {
                            cancel = true;
                        }
                    });
                });
            });
        if submit {
            self.files.dialog = FileDialog::None;
            self.spawn_load_with_password(
                std::mem::take(&mut prompt.paths),
                prompt.merge,
                Some(std::mem::take(&mut prompt.password)),
            );
        } else if cancel || !open {
            self.files.dialog = FileDialog::None;
            self.saved = Some(self.localizer.tr("status-cancelled"));
        } else {
            self.files.unlock = Some(prompt);
        }
    }
}
