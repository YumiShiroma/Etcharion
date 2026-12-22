//! Writing a board to disk: the project save, its worker and its result.
//!
//! The archive itself is written by `etcharion-project`; this module only owns
//! the thread that keeps the window alive while a large board is written.

use crate::*;

use super::project_path;

/// A file being written on its own thread.
#[derive(Debug, Default)]
pub(crate) struct Writer {
    /// Where the worker reports, while a write runs.
    pub(crate) rx: Option<crossbeam_channel::Receiver<Result<WriteDone, String>>>,
    /// How far the write has come, when it can say.
    pub(crate) progress: Option<std::sync::Arc<crate::jobs::Progress>>,
    /// What the task card names.
    pub(crate) label: Option<String>,
    /// When the write started, for the elapsed line.
    pub(crate) started: Option<std::time::Instant>,
}

impl Writer {
    /// Forgets the running write on every exit path.
    ///
    /// The card and its spinner read `progress`, and the card repaints every
    /// 100 ms while it is there: a writer that stopped without a result must
    /// clear all four fields or the window keeps a spinner with no cancel for
    /// the rest of the session.
    pub(crate) fn clear(&mut self) {
        self.rx = None;
        self.progress = None;
        self.label = None;
        self.started = None;
    }
}

/// What a finished write wants the shell to do besides saying so.
#[derive(Debug, Default)]
pub(crate) struct WriteDone {
    /// The status line.
    pub(crate) note: String,
    /// A path to remember as recently used.
    pub(crate) recent: Option<std::path::PathBuf>,
    /// The project file this board now has.
    pub(crate) save_path: Option<std::path::PathBuf>,
    /// The close or open this write was the first half of.
    pub(crate) then: Option<crate::unsaved::AfterWrite>,
    /// The undo depth the snapshot was taken at.
    pub(crate) saved_history: Option<usize>,
}

/// Everything one project write needs besides the board snapshot.
struct SavePlan {
    path: std::path::PathBuf,
    title: String,
    sources: Vec<etcharion_project::SourceFile>,
    panel: Option<etcharion_ops::PanelSpec>,
    film: Option<etcharion_ops::FilmNote>,
    panel_board: Option<std::sync::Arc<etcharion_model::Board>>,
    panel_summary: etcharion_ops::PanelSummary,
    panel_metrics: Option<etcharion_ops::PanelMetrics>,
    stencil: Option<std::sync::Arc<etcharion_model::Board>>,
    share: Option<String>,
    unprotected: bool,
    note: String,
    failed: String,
    shown: String,
    then: Option<crate::unsaved::AfterWrite>,
    saved_history: usize,
}

impl SavePlan {
    fn write(self, board: std::sync::Arc<etcharion_model::Board>) -> Result<WriteDone, String> {
        let panel_write = self
            .panel_board
            .as_ref()
            .map(|board| etcharion_project::PanelWrite {
                board,
                summary: self.panel_summary,
                metrics: self.panel_metrics,
            });
        let extras = etcharion_project::Extras {
            panel: self.panel.as_ref(),
            film: self.film.as_ref(),
        };
        let documents = etcharion_project::WriteDocuments {
            extras,
            panel: panel_write,
            stencil: self.stencil.as_deref(),
        };
        if self.unprotected {
            etcharion_project::write_board_with_documents_unprotected(
                &self.path,
                &self.title,
                &self.sources,
                &board,
                documents,
            )
            .map_err(|error| format!("{} ({error})", self.failed))?;
            return Ok(WriteDone {
                note: format!("{}: {}", self.note, self.shown),
                recent: None,
                save_path: None,
                then: None,
                saved_history: None,
            });
        }
        if let Some(password) = self.share.as_deref() {
            etcharion_project::write_board_with_documents_shared(
                &self.path,
                &self.title,
                &self.sources,
                &board,
                documents,
                password,
            )
            .map_err(|error| format!("{} ({error})", self.failed))?;
            return Ok(WriteDone {
                note: format!("{}: {}", self.note, self.shown),
                recent: None,
                save_path: None,
                then: None,
                saved_history: None,
            });
        }
        etcharion_project::write_board_with_documents(
            &self.path,
            &self.title,
            &self.sources,
            &board,
            extras,
            panel_write,
            self.stencil.as_deref(),
        )
        .map_err(|error| format!("{} ({error})", self.failed))?;
        Ok(WriteDone {
            note: format!("{}: {}", self.note, self.shown),
            recent: Some(self.path.clone()),
            save_path: Some(self.path),
            then: self.then,
            saved_history: Some(self.saved_history),
        })
    }
}

impl Shell {
    pub(crate) fn save_to(&mut self, path: std::path::PathBuf) {
        let _ = self.save_to_with(path, None);
    }

    /// The save a quit or an open asked for, with the step that follows it.
    ///
    /// Returns whether the write started; a refused or empty save leaves the
    /// caller's question open so `Cancel` is still offered.
    pub(crate) fn save_to_with(
        &mut self,
        path: std::path::PathBuf,
        then: Option<crate::unsaved::AfterWrite>,
    ) -> bool {
        self.save_with(path, then, None, false)
    }

    /// Writes a shareable copy protected by `password`; the open project keeps
    /// its own path and unsaved state.
    pub(crate) fn save_share_to(&mut self, path: std::path::PathBuf, password: String) {
        let _ = self.save_with(path, None, Some(password), false);
    }

    /// Writes a plain v6 ZIP copy without encryption; the open project keeps
    /// its own path and unsaved state.
    pub(crate) fn save_share_unprotected_to(&mut self, path: std::path::PathBuf) {
        let _ = self.save_with(path, None, None, true);
    }

    fn save_with(
        &mut self,
        path: std::path::PathBuf,
        then: Option<crate::unsaved::AfterWrite>,
        share: Option<String>,
        unprotected: bool,
    ) -> bool {
        let sharing = share.is_some() || unprotected;
        let path = project_path(&path);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // The archive on a large board is hundreds of megabytes of geometry; a
        // window that freezes while it is written reads as a crash. Save the
        // source board even when the derived panel is in front.
        let source = if crate::documents::derived_in_front(self.ui.documents.active) {
            self.ui
                .documents
                .source
                .as_ref()
                .map(shared::SharedBoard::snapshot)
        } else {
            Some(self.board.snapshot())
        };
        let Some(source) = source else {
            return false;
        };
        let title = self.document_name();
        let sources = self.sources.clone();
        let panel = self.ui.documents.built_spec.clone();
        let film = self.ui.documents.film.clone();
        // The panel travels as the board it was last built into; its numbers
        // are frozen with it so the reopened settings card says the same.
        let panel_board = self
            .board_of(crate::documents::DocumentId::Panel)
            .map(shared::SharedBoard::snapshot);
        let panel_summary = self.editors.panel_build.summary.unwrap_or_default();
        let panel_metrics = self.editors.panel_build.metrics;
        // Whichever document is parked, the stencil copy is the one this save
        // writes; while Stencil is in front it is the active board.
        let stencil = self
            .board_of(crate::documents::DocumentId::Stencil)
            .map(shared::SharedBoard::snapshot);
        let note = self.localizer.tr(if unprotected {
            "share-plain-saved"
        } else if sharing {
            "share-saved"
        } else {
            "status-saved"
        });
        let failed = self.localizer.tr(if unprotected {
            "share-plain-failed"
        } else if sharing {
            "share-save-failed"
        } else {
            "status-save-failed"
        });
        let shown = self.status_path(&path);
        // The board snapshot and the undo depth travel together: an edit made
        // while the worker runs is deeper than this number and must stay dirty.
        let saved_history = self.history.depth();
        // A save that never starts must say so: the dialog closes on the way
        // out and the old `status-busy` sentence does not say the file was
        // left alone.
        if self.files.busy() {
            self.saved = Some(self.localizer.tr("status-save-refused"));
            return false;
        }
        let plan = SavePlan {
            path,
            title,
            sources,
            panel,
            film,
            panel_board,
            panel_summary,
            panel_metrics,
            stencil,
            share,
            unprotected,
            note,
            failed,
            shown,
            then,
            saved_history,
        };
        let started = self.write_board_in_background(source, move |board| plan.write(board));
        if !started {
            self.saved = Some(self.localizer.tr("status-save-refused"));
        }
        started
    }

    /// Writes a file on its own thread; false when another job holds the slot.
    pub(crate) fn write_in_background(
        &mut self,
        work: impl FnOnce(std::sync::Arc<etcharion_model::Board>) -> Result<WriteDone, String>
        + Send
        + 'static,
    ) -> bool {
        let board = self.board.snapshot();
        self.write_board_in_background(board, work)
    }

    /// The same job with a chosen board snapshot.
    fn write_board_in_background(
        &mut self,
        board: std::sync::Arc<etcharion_model::Board>,
        work: impl FnOnce(std::sync::Arc<etcharion_model::Board>) -> Result<WriteDone, String>
        + Send
        + 'static,
    ) -> bool {
        self.write_with_progress(
            board,
            std::sync::Arc::new(crate::jobs::Progress::new(0)),
            String::new(),
            move |board, _| work(board),
        )
    }

    /// Writes a board and reports how far it has come.
    pub(crate) fn write_with_progress(
        &mut self,
        board: std::sync::Arc<etcharion_model::Board>,
        progress: std::sync::Arc<crate::jobs::Progress>,
        label: String,
        work: impl FnOnce(
            std::sync::Arc<etcharion_model::Board>,
            std::sync::Arc<crate::jobs::Progress>,
        ) -> Result<WriteDone, String>
        + Send
        + 'static,
    ) -> bool {
        if self.files.writer.rx.is_some() || self.files.loader.rx.is_some() {
            self.saved = Some(self.localizer.tr("status-busy"));
            return false;
        }
        self.files.writer.progress = Some(std::sync::Arc::clone(&progress));
        self.files.writer.label = Some(label);
        self.files.writer.started = Some(std::time::Instant::now());
        let (tx, rx) = crossbeam_channel::bounded(1);
        let worker = std::sync::Arc::clone(&progress);
        let spawned = std::thread::Builder::new()
            .name("write".to_owned())
            .spawn(move || {
                let result = crate::panic_guard::guard("write", move || work(board, worker));
                let _ = tx.send(match result {
                    Ok(done) => done,
                    Err(error) => Err(error),
                });
            });
        match spawned {
            Ok(_) => {
                self.files.writer.rx = Some(rx);
                self.saved = Some(self.localizer.tr("status-writing"));
                true
            }
            Err(error) => {
                self.files.writer.progress = None;
                self.files.writer.label = None;
                self.files.writer.started = None;
                self.saved = Some(format!("write: {error}"));
                false
            }
        }
    }

    /// Installs a finished write, or reports why it failed.
    pub(crate) fn poll_write(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.files.writer.rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(done)) => {
                let WriteDone {
                    note,
                    recent,
                    save_path,
                    then,
                    saved_history,
                } = done;
                self.files.writer.clear();
                self.note_action(if save_path.is_some() {
                    "saved the project"
                } else {
                    "exported a package"
                });
                self.saved = Some(note);
                if let Some(path) = recent
                    && self.privacy.may_remember(&path)
                {
                    let limit = self.layout.recent_count;
                    crate::layout::remember(
                        &mut self.layout.recent,
                        &path.display().to_string(),
                        limit,
                    );
                }
                if let Some(path) = save_path {
                    self.files.save_path = Some(path);
                }
                // The board now matches the file, so a close or an open that
                // follows this write must not ask about these edits again.
                // The marker is the depth the snapshot was taken at; an edit
                // made while the worker ran is deeper and stays unsaved.
                if let Some(depth) = saved_history {
                    self.files.saved_history = depth;
                    // The panel and stencil were written by the same save; a
                    // parked document cannot change while it is parked, so its
                    // depth is current.
                    for (slot, history) in self.ui.documents.parked_histories.iter().enumerate() {
                        self.ui.documents.parked_saved[slot] =
                            history.as_ref().map_or(0, etcharion_ops::History::depth);
                    }
                }
                match crate::unsaved::write_finished(Ok(()), then) {
                    Ok(crate::unsaved::Next::Close) => self.close_now(ctx),
                    Ok(crate::unsaved::Next::Open(paths)) => self.spawn_load(paths),
                    Ok(crate::unsaved::Next::New) => self.new_project(),
                    Ok(crate::unsaved::Next::Import(paths)) => self.spawn_load(paths),
                    Ok(crate::unsaved::Next::Stay) | Err(_) => {}
                }
            }
            Ok(Err(message)) => {
                let message = self.privacy.redact(&message);
                self.saved = Some(if message == "cancelled" {
                    self.localizer.tr("status-cancelled")
                } else {
                    message
                });
                self.files.writer.clear();
            }
            Err(crossbeam_channel::TryRecvError::Empty) => {
                self.files.writer.rx = Some(receiver);
            }
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                // The worker is gone with no result: clear the card too, or its
                // spinner and 100 ms repaint outlive the write for the session.
                self.files.writer.clear();
                self.saved = Some(self.localizer.tr("status-write-lost"));
            }
        }
    }
}
