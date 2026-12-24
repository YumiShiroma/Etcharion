//! The question a close or an open asks before an edited board is replaced.
//!
//! The state is a pending action and nothing else: the window decides, the
//! shell writes, closes or loads. A clean board never sees this module.

use super::*;

/// What the window asked to do when it found unsaved edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PendingAction {
    /// Close the window.
    Quit,
    /// Replace the board with these paths.
    Open(Vec<std::path::PathBuf>),
    /// Start an empty project.
    New,
    /// Import these paths as a replacement board.
    Import(Vec<std::path::PathBuf>),
}

/// What the question's buttons mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// Write the board, then continue the pending action.
    Save,
    /// Continue the pending action without a write.
    Discard,
    /// Keep the board and the window.
    Cancel,
}

/// The step that follows a successful write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AfterWrite {
    /// Close the window.
    Quit,
    /// Load these paths.
    Open(Vec<std::path::PathBuf>),
    /// Start an empty project.
    New,
    /// Import these paths as a replacement board.
    Import(Vec<std::path::PathBuf>),
}

/// What a finished write means for the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    /// Nothing follows.
    Stay,
    /// Close the window.
    Close,
    /// Load these paths.
    Open(Vec<std::path::PathBuf>),
    /// Start an empty project.
    New,
    /// Import these paths as a replacement board.
    Import(Vec<std::path::PathBuf>),
}

/// The step a choice asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    /// Keep the window as it is.
    Stay,
    /// Close the window now.
    Close,
    /// Replace the board now.
    Open(Vec<std::path::PathBuf>),
    /// Start an empty project now.
    New,
    /// Import as a replacement now.
    Import(Vec<std::path::PathBuf>),
    /// Write first, then continue with the wrapped action.
    Save(AfterWrite),
}

/// Whether a close request may proceed or has to ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CloseStep {
    /// The board is clean; let the window close.
    Allow,
    /// The board is edited; ask and cancel this close.
    Ask,
}

/// Whether an open may start or has to ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenStep {
    /// The board is clean; start the load.
    Start,
    /// The board is edited; ask first.
    Ask,
}

/// The pending action, while its question is on screen.
#[derive(Debug, Default)]
pub(crate) struct UnsavedPrompt {
    pending: Option<PendingAction>,
}

impl UnsavedPrompt {
    /// The action the question is about.
    pub(crate) fn pending(&self) -> Option<&PendingAction> {
        self.pending.as_ref()
    }

    /// Puts a question on screen.
    pub(crate) fn ask(&mut self, action: PendingAction) {
        self.pending = Some(action);
    }

    /// Drops the question without doing anything.
    pub(crate) fn cancel(&mut self) {
        self.pending = None;
    }
}

/// Whether the board has edits the last save did not write.
pub(crate) fn board_is_dirty(depth: usize, saved: usize) -> bool {
    depth != saved
}

/// Whether the close request has to ask first.
pub(crate) fn close_step(dirty: bool) -> CloseStep {
    if dirty {
        CloseStep::Ask
    } else {
        CloseStep::Allow
    }
}

/// Whether the open has to ask first.
pub(crate) fn open_step(dirty: bool) -> OpenStep {
    if dirty {
        OpenStep::Ask
    } else {
        OpenStep::Start
    }
}

/// The step a button asks for.
pub(crate) fn choice(answer: Answer, action: &PendingAction) -> Choice {
    match answer {
        Answer::Cancel => Choice::Stay,
        Answer::Discard => match action {
            PendingAction::Quit => Choice::Close,
            PendingAction::Open(paths) => Choice::Open(paths.clone()),
            PendingAction::New => Choice::New,
            PendingAction::Import(paths) => Choice::Import(paths.clone()),
        },
        Answer::Save => Choice::Save(match action {
            PendingAction::Quit => AfterWrite::Quit,
            PendingAction::Open(paths) => AfterWrite::Open(paths.clone()),
            PendingAction::New => AfterWrite::New,
            PendingAction::Import(paths) => AfterWrite::Import(paths.clone()),
        }),
    }
}

/// What follows a finished write; a failed write has no next step.
///
/// # Errors
///
/// Returns the write's error, which the caller reports while the window stays
/// open.
pub(crate) fn write_finished(
    result: Result<(), String>,
    then: Option<AfterWrite>,
) -> Result<Next, String> {
    result?;
    Ok(match then {
        None => Next::Stay,
        Some(AfterWrite::Quit) => Next::Close,
        Some(AfterWrite::Open(paths)) => Next::Open(paths),
        Some(AfterWrite::New) => Next::New,
        Some(AfterWrite::Import(paths)) => Next::Import(paths),
    })
}

/// Writes a replacement's recovery copy through `write`.
///
/// # Errors
///
/// Returns the writer's error and leaves the board where it was.
pub(crate) fn write_replacement_copy(
    path: &std::path::Path,
    write: impl FnOnce(&std::path::Path) -> Result<(), String>,
) -> Result<(), String> {
    write(path)
}

impl Shell {
    /// Whether the board has edits the last save did not write.
    pub(crate) fn board_dirty(&self) -> bool {
        let current =
            crate::unsaved::board_is_dirty(self.history.depth(), self.files.saved_history);
        // The panel and the stencil travel in the same project, so their
        // unsaved edits keep it dirty even while another document is in front.
        let parked =
            self.ui
                .documents
                .parked_histories
                .iter()
                .enumerate()
                .any(|(slot, history)| {
                    history.as_ref().is_some_and(|history| {
                        crate::unsaved::board_is_dirty(
                            history.depth(),
                            self.ui.documents.parked_saved[slot],
                        )
                    })
                });
        current || parked
    }

    /// Handles the window manager's close button.
    pub(crate) fn handle_close_request(&mut self, ctx: &egui::Context) {
        if !ctx.input(|input| input.viewport().close_requested()) {
            return;
        }
        if close_step(self.board_dirty()) == CloseStep::Allow {
            return;
        }
        // The window would close this frame; cancel and ask instead.
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        if self.ui.unsaved.pending().is_none() {
            self.ui.unsaved.ask(PendingAction::Quit);
        }
        ctx.request_repaint();
    }

    /// The `Quit` menu row, which takes the same path as the close button.
    pub(crate) fn request_close(&mut self, ctx: &egui::Context) {
        if self.ui.unsaved.pending().is_some() {
            return;
        }
        if close_step(self.board_dirty()) == CloseStep::Ask {
            self.ui.unsaved.ask(PendingAction::Quit);
            ctx.request_repaint();
        } else {
            self.close_now(ctx);
        }
    }

    /// Closes the window without another question.
    pub(crate) fn close_now(&mut self, ctx: &egui::Context) {
        self.ui.unsaved.cancel();
        self.frame.closing = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Draws the question, when one is pending, and applies the answer.
    pub(crate) fn draw_unsaved_prompt(&mut self, ctx: &egui::Context) {
        let Some(action) = self.ui.unsaved.pending().cloned() else {
            return;
        };
        let (question, save, discard) = match &action {
            PendingAction::Quit => (
                self.localizer.tr("unsaved-close-question"),
                self.localizer.tr("action-save-and-quit"),
                self.localizer.tr("action-quit-without-saving"),
            ),
            PendingAction::Open(_) => (
                self.localizer.tr("unsaved-open-question"),
                self.localizer.tr("action-save-and-open"),
                self.localizer.tr("action-open-without-saving"),
            ),
            PendingAction::New => (
                self.localizer.tr("unsaved-new-question"),
                self.localizer.tr("action-save-and-new"),
                self.localizer.tr("action-new-without-saving"),
            ),
            PendingAction::Import(_) => (
                self.localizer.tr("unsaved-import-question"),
                self.localizer.tr("action-save-and-import"),
                self.localizer.tr("action-import-without-saving"),
            ),
        };
        let mut answer = None;
        window_above_chrome(self.localizer.tr("unsaved-title"))
            .collapsible(false)
            .resizable(false)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
            .show(ctx, |ui| {
                ui.set_max_width(380.0);
                ui.label(
                    egui::RichText::new(question)
                        .size(12.0)
                        .color(self.theme.warn()),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(save).clicked() {
                        answer = Some(Answer::Save);
                    }
                    if ui.button(discard).clicked() {
                        answer = Some(Answer::Discard);
                    }
                    if ui.button(self.localizer.tr("cancel")).clicked() {
                        answer = Some(Answer::Cancel);
                    }
                });
            });
        let Some(answer) = answer else {
            return;
        };
        self.apply_unsaved_answer(answer, &action, ctx);
    }

    /// Carries out the button the question got.
    fn apply_unsaved_answer(
        &mut self,
        answer: Answer,
        action: &PendingAction,
        ctx: &egui::Context,
    ) {
        match choice(answer, action) {
            Choice::Stay => self.ui.unsaved.cancel(),
            Choice::Close => self.close_now(ctx),
            Choice::Open(paths) => self.open_replacing(paths),
            Choice::New => {
                self.ui.unsaved.cancel();
                self.new_project();
            }
            Choice::Import(paths) => self.open_replacing(paths),
            Choice::Save(then) => {
                let path = self
                    .project_path()
                    .map(std::path::Path::to_path_buf)
                    .unwrap_or_else(|| self.current_save_path());
                if self.save_to_with(path, Some(then)) {
                    self.ui.unsaved.cancel();
                }
            }
        }
    }

    /// Writes the recovery copy, then replaces the board.
    fn open_replacing(&mut self, paths: Vec<std::path::PathBuf>) {
        let stamp = crate::relaunch::now_stamp();
        let Some(path) = crate::relaunch::recovery_path(stamp) else {
            self.saved = Some(
                self.localizer
                    .tr("status-recovery-failed-no-folder")
                    .to_owned(),
            );
            return;
        };
        match write_replacement_copy(&path, |path| self.write_recovery(path)) {
            Ok(()) => {
                self.ui.unsaved.cancel();
                self.spawn_load(paths);
            }
            Err(error) => {
                self.saved = Some(
                    self.localizer
                        .tr_args("status-recovery-failed", &[("error", error)]),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
