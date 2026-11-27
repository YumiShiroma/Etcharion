//! The once-per-event GPU recovery path and its panel.
//!
//! `shell_update.rs` runs the frame loop; this module owns the transitions
//! that loop observes. Keeping it separate matters: the polling code is only
//! allowed to turn a *change* into a rebuild, never a frame into one, and the
//! overlay is the operator's way out when the stage is black.

use super::*;
use crate::recovery::{self, Action, Event};

impl Shell {
    /// Reads the surface, device and window state once per frame.
    ///
    /// Only transitions become recovery events: a frame that finds the same
    /// state as the last one sends nothing, so the rebuild cannot run per
    /// frame. Every transition is written to the startup log with the adapter,
    /// which is the artifact the next suspend is diagnosed from.
    pub(crate) fn poll_gpu(&mut self, ctx: &egui::Context) {
        // Read the idle gap before ticking: the tick is what closes it. A
        // minute without a frame is not a slow frame; it is the machine having
        // slept, whether or not the loop owed one.
        let idle = self.gpu_watch.idle_for();
        self.gpu_watch.tick(ctx);
        if let Some(seconds) = recovery::resume_gap(idle) {
            self.gpu_watch.note(
                "resume",
                &format!("gap {seconds} s (frame {})", self.frame.frames),
            );
            self.recover(Event::Suspend, ctx, "suspend");
            self.recover(Event::Resume, ctx, "resume");
            self.after_resume(ctx);
        }

        let focused = ctx.input(|input| input.viewport().focused).unwrap_or(true);
        if self.focused != Some(focused) {
            self.focused = Some(focused);
            self.gpu_watch.note(
                "window",
                if focused {
                    "focus gained"
                } else {
                    "focus lost"
                },
            );
            self.recover(
                if focused {
                    Event::FocusGained
                } else {
                    Event::FocusLost
                },
                ctx,
                "focus",
            );
        }

        let occluded = ctx
            .input(|input| input.viewport().occluded)
            .unwrap_or(false);
        if self.occluded != Some(occluded) {
            self.occluded = Some(occluded);
            self.gpu_watch.note(
                "window",
                if occluded {
                    "occluded"
                } else {
                    "visible again"
                },
            );
        }

        // The callback wrote the reason when wgpu delivered it; this turns it
        // into an action exactly once.
        if let Some(reason) = self.gpu_watch.take_lost_event() {
            self.recover(Event::DeviceLost(reason), ctx, "device lost");
        }

        match self.gpu_watch.failing_for_seconds() {
            Some(seconds) if seconds >= recovery::PRESENT_GRACE && !self.present_trouble => {
                self.present_trouble = true;
                self.gpu_watch.note(
                    "recovery",
                    &format!("surface acquisitions have failed for {seconds} s"),
                );
                self.recover(Event::PresentFailed { seconds }, ctx, "present failed");
            }
            None => self.present_trouble = false,
            Some(_) => {}
        }
    }

    /// Feeds one event to the pure state machine and performs its action.
    fn recover(&mut self, event: Event, ctx: &egui::Context, why: &str) {
        let action = self.recovery.apply(event);
        match action {
            Action::Nothing => {}
            Action::Repaint => ctx.request_repaint(),
            Action::RecreateSurface => {
                self.gpu_watch.note(
                    "recovery",
                    &format!("{why}: asking egui-wgpu for a new surface"),
                );
                // The policy closure turns this into `RecreateSurface` on the
                // next acquisition; egui-wgpu then drops the old surface,
                // calls `Instance::create_surface(window)` and configures the
                // new one (Wayland: one `wl_surface`, a fresh VkSurfaceKHR).
                self.gpu_watch.request_recreate();
                ctx.request_repaint();
            }
            Action::RecreateResources => self.rebuild_gpu(ctx, why),
            Action::ShowOverlay => {
                self.gpu_watch.note(
                    "recovery",
                    &format!("{why}: drawing the device-lost panel over the stage"),
                );
                ctx.request_repaint();
            }
        }
    }

    /// Rebuilds what this program owns from a read-only board snapshot.
    ///
    /// This is the once-per-event recovery path: a new `BoardGpu`, new label
    /// buffers, a cleared label cache and a fresh egui glyph atlas. It takes
    /// `SharedBoard::snapshot()`, never `&mut`, so the debug revision test
    /// still sees exactly one bump per edit and none from recovery.
    pub(crate) fn rebuild_gpu(&mut self, ctx: &egui::Context, why: &str) {
        let lost = self.recovery.device_lost().is_some();
        let snapshot = self.board.snapshot();
        let revision = self.board.revision();
        let objects = snapshot.object_count();
        let scene = Scene::build(&snapshot);
        let gpu = BoardGpu::new(
            &self.render_state.device,
            &self.render_state.queue,
            self.render_state.target_format,
            &scene,
        );
        // `verify` renders and maps a buffer. On a lost device the map never
        // completes, so a retry keeps the last known count and leaves the
        // verdict to the log.
        let lit = if lost {
            self.frame.lit_pixels
        } else {
            gpu.verify(&self.render_state.device, &self.render_state.queue)
        };
        self.frame.bounds = gpu.bounds();
        self.frame.drawn_instances = gpu.drawn_instances();
        self.frame.lit_pixels = lit;
        self.buffers = Some(gpu.buffers());
        self.scene = scene;
        self.label_cache.clear();
        let queued = match self.pending_gpu.lock() {
            Ok(mut pending) => {
                *pending = Some(gpu);
                true
            }
            Err(_) => false,
        };
        // The egui atlas lives beside the board pass; rebuilding it makes a
        // stale glyph texture impossible after a driver reset.
        crate::fonts::rebuild(ctx);
        self.gpu_watch.note(
            "recover",
            &format!(
                "rebuilt {why}: {objects} objects at revision {revision}, device lost: {lost}, resources {}",
                if queued {
                    "queued for the callback"
                } else {
                    "dropped (lock poisoned)"
                }
            ),
        );
        ctx.request_repaint();
    }

    /// Whether the window has a board rather than the empty bare launch.
    fn board_open(&self) -> bool {
        self.project_path().is_some() || !self.sources.is_empty() || self.board.object_count() > 0
    }

    /// Decides whether the rebuild is enough or a new process is the answer.
    ///
    /// The frame path cannot see a present, so nothing after the rebuild can
    /// tell whether the compositor got the frame. The decision is therefore
    /// made now, from what is known before the next frame: a board with no
    /// edits reopens from its own file, a dirty board is written beside the
    /// layout first, and a process that is itself a recovery only rebuilds.
    fn after_resume(&mut self, ctx: &egui::Context) {
        let situation = relaunch::Situation {
            open: self.board_open(),
            modified: self.history.depth() > 0,
            path: self.project_path().map(std::path::Path::to_path_buf),
            typing: ctx.egui_wants_keyboard_input(),
            recovered: self.launch.recovered,
            attempted: self.launch.attempted,
        };
        match relaunch::decide(&situation) {
            relaunch::Decision::Rebuild(reason) => {
                self.gpu_watch
                    .note("recover", &format!("staying in process: {reason}"));
                if reason == relaunch::ENTRY_IN_PROGRESS {
                    self.saved = Some(self.localizer.tr("status-renderer-restarted").to_owned());
                }
            }
            relaunch::Decision::Path(path) => {
                self.relaunch_on(&path, "unmodified board at its saved path", ctx);
            }
            relaunch::Decision::Recovery => self.relaunch_on_recovery(ctx),
        }
    }

    /// Writes the unsaved board and starts the child on the copy.
    fn relaunch_on_recovery(&mut self, ctx: &egui::Context) {
        let Some(path) = relaunch::recovery_path(relaunch::now_stamp()) else {
            self.gpu_watch.note(
                "recover",
                "staying in process: no state folder for a recovery copy",
            );
            return;
        };
        if let Err(error) = self.write_recovery(&path) {
            self.gpu_watch.note(
                "recover",
                &format!("staying in process: recovery file: {error}"),
            );
            self.saved = Some(format!(
                "{}: {error}",
                self.localizer.tr("status-renderer-restarted")
            ));
            return;
        }
        self.gpu_watch
            .note("recovery file", &relaunch::shown(&path, &self.privacy));
        self.relaunch_on(&path, "modified board written to a recovery file", ctx);
    }

    /// Spawns one child on `path` and asks this window to close.
    fn relaunch_on(&mut self, path: &std::path::Path, reason: &str, ctx: &egui::Context) {
        if !self.launch.take_attempt() {
            self.gpu_watch.note(
                "recover",
                &format!("staying in process: {}", relaunch::ALREADY_ATTEMPTED),
            );
            return;
        }
        // The layout is saved by `on_exit`, but the child starts before this
        // process leaves; writing it here means the new window never sees an
        // older one.
        self.layout.save();
        let shown = relaunch::shown(path, &self.privacy);
        match relaunch::command(path, &self.launch.options).spawn() {
            Ok(_child) => {
                self.gpu_watch
                    .note("relaunch", &format!("{reason}: {shown}"));
                self.saved = Some(self.localizer.tr("status-renderer-restarted").to_owned());
                self.frame.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(error) => {
                self.gpu_watch
                    .note("recover", &format!("relaunch failed: {error}"));
                self.saved = Some(format!(
                    "{}: {error}",
                    self.localizer.tr("status-renderer-restarted")
                ));
            }
        }
    }

    /// The panel that says the GPU is gone, drawn over the board only.
    ///
    /// The panels, menus and dialogs stay live, so a project can still be
    /// saved. If the device loss also prevents the egui pass from being
    /// presented, this panel is invisible too; the log is then the only
    /// artifact, and `docs/render.md` says so instead of promising a window
    /// that cannot exist.
    pub(crate) fn draw_recovery_overlay(&mut self, ctx: &egui::Context, stage: egui::Rect) {
        let Some(reason) = self.recovery.device_lost().map(str::to_owned) else {
            return;
        };
        if stage.width() < 1.0 || stage.height() < 1.0 {
            return;
        }
        let mut retry = false;
        egui::Area::new(egui::Id::new("gpu-lost"))
            .order(egui::Order::Foreground)
            .fixed_pos(stage.min)
            .show(ctx, |ui| {
                ui.set_clip_rect(stage);
                ui.set_width(stage.width());
                ui.set_height(stage.height());
                egui::Frame::NONE
                    .fill(self.theme.panel())
                    .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
                    .inner_margin(egui::Margin::same(24))
                    .show(ui, |ui| {
                        ui.set_min_size(stage.size());
                        ui.vertical_centered(|ui| {
                            ui.add_space(24.0);
                            ui.heading(self.localizer.tr("gpu-lost-title"));
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(&reason)
                                    .monospace()
                                    .color(self.theme.text_secondary()),
                            );
                            ui.add_space(10.0);
                            ui.label(self.localizer.tr_args(
                                "gpu-lost-body",
                                &[("attempts", self.recovery.rebuilds().to_string())],
                            ));
                            ui.add_space(12.0);
                            retry = ui.button(self.localizer.tr("gpu-lost-retry")).clicked();
                            ui.add_space(6.0);
                            ui.label(self.localizer.tr("gpu-lost-log"));
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(startup::path().display().to_string())
                                    .monospace()
                                    .small()
                                    .color(self.theme.text_tertiary()),
                            );
                        });
                    });
            });
        if retry {
            self.recover(Event::Rebuild, ctx, "overlay");
        }
    }
}
