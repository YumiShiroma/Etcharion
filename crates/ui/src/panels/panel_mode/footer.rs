//! The pinned build footer: the primary button and the Reset question.
//!
//! The footer sits under the steps and never scrolls. The primary button reads
//! `Rebuild panel` once a panel has been built, and the Reset question asks on
//! two rows so both answers fit the panel's width.

use super::*;

impl Shell {
    /// Build and reset, pinned under the steps.
    ///
    /// The Reset question replaces the two buttons instead of growing under
    /// them: the footer is pinned, and a row added below it was clipped by the
    /// dock, so the answer could never be clicked.
    pub(super) fn panel_build_footer(&mut self, ui: &mut egui::Ui) {
        if self.ui.panel_reset.pending() {
            self.panel_reset_row(ui);
            return;
        }
        ui.horizontal(|ui| {
            let label = build_action_key(&self.editors.panel_build);
            let build = crate::widgets::bordered_button(
                ui,
                egui::Button::new(
                    egui::RichText::new(self.localizer.tr(label))
                        .size(11.5)
                        .color(self.theme.accent_strong()),
                )
                .fill(self.theme.accent_soft())
                .min_size(egui::vec2(ui.available_width() - 70.0, 30.0)),
                egui::Stroke::new(1.0, self.theme.accent_line()),
                4,
            );
            if build.clicked() {
                self.build_panel();
            }
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(self.localizer.tr("panel-reset")).size(11.0),
                    )
                    .min_size(egui::vec2(0.0, 30.0)),
                )
                .clicked()
            {
                self.ui.panel_reset.ask();
            }
        });
    }

    /// The Reset question: the layer delete's row idiom, for the panel.
    ///
    /// `Reset` discards the specification, the built panel and both views and
    /// says so afterwards; `Cancel` leaves all of them exactly as they were.
    fn panel_reset_row(&mut self, ui: &mut egui::Ui) {
        if !self.ui.panel_reset.pending() {
            return;
        }
        match reset_question(ui, &self.localizer, self.theme) {
            Some(ResetAnswer::Reset) if self.ui.panel_reset.confirm() => {
                self.reset_panel();
                self.saved = Some(self.localizer.tr("panel-reset-done"));
            }
            Some(ResetAnswer::Cancel) => self.ui.panel_reset.cancel(),
            _ => {}
        }
    }
}

/// The primary button's label: a panel on screen is rebuilt, never built anew.
///
/// The rule is the panel, not the settings: once a build exists the button
/// rebuilds it, whether or not a field moved, because pressing it with a panel
/// in front can only mean "make it again".
fn build_action_key(build: &PanelBuild) -> &'static str {
    if build.summary.is_some() {
        "action-rebuild-panel"
    } else {
        "action-build-panel"
    }
}

/// Which answer the Reset question got.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ResetAnswer {
    /// Throw the specification and the built panel away.
    Reset,
    /// Leave everything as it was.
    Cancel,
}

/// The Reset question: the sentence on its own line, the answers under it.
///
/// The sentence used to share one row with both buttons, so at the panel's
/// width the second button ran past its edge and could not be clicked. The
/// sentence wraps above them, and the answers sit on a row of their own,
/// right-aligned, which fits whatever width the panel has.
fn reset_question(ui: &mut egui::Ui, localizer: &Localizer, theme: Theme) -> Option<ResetAnswer> {
    ui.label(
        egui::RichText::new(localizer.tr("panel-reset-confirm"))
            .size(10.0)
            .color(theme.warn()),
    );
    ui.add_space(2.0);
    let mut answer = None;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        // Right to left: the first added is the rightmost button.
        if ui.small_button(localizer.tr("cancel")).clicked() {
            answer = Some(ResetAnswer::Cancel);
        }
        if ui.small_button(localizer.tr("action-reset")).clicked() {
            answer = Some(ResetAnswer::Reset);
        }
    });
    answer
}
#[cfg(test)]
#[path = "footer_tests.rs"]
mod tests;
