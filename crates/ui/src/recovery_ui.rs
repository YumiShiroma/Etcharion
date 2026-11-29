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
        // Read both gaps before ticking: the tick is what closes them. A long
        // gap in both clocks is a background window that owed no frame; only
        // the wall clock running ahead of the monotonic one is a suspend.
        let gap = self.gpu_watch.gap();
        self.gpu_watch.tick(ctx);
        if let Some((wall, monotonic)) = recovery::resume_gap(gap.wall, gap.monotonic) {
            self.gpu_watch.note(
                "resume",
                &format!(
                    "gap {wall} s (monotonic {monotonic} s) (frame {})",
                    self.frame.frames
                ),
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

        // The resume wait and the delayed second attempt advance with the
        // frame clock; this is the last thing a frame does with them.
        self.poll_relaunch(ctx);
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

    /// Decides whether the rebuild is enough and prepares a delayed relaunch.
    ///
    /// The frame path cannot see a present, so nothing after the rebuild can
    /// tell whether the compositor got the frame. The decision is made now,
    /// but the spawn waits for [`relaunch::SETTLE`] and for focus: the first
    /// relaunch happened before the compositor was ready after wake and
    /// produced a second black window. A process started by that relaunch may
    /// make one more attempt of its own after [`relaunch::NO_FOCUS`].
    fn after_resume(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|input| input.viewport().focused).unwrap_or(false);
        let visible = !ctx
            .input(|input| input.viewport().occluded)
            .unwrap_or(false);
        let stamp = relaunch::now_stamp();
        self.launch.wait = Some(relaunch::Wait {
            stamp,
            at: std::time::Instant::now(),
            focus_seen: focused && visible,
        });
        let situation = relaunch::Situation {
            open: self.board_open(),
            modified: self.history.depth() > 0,
            path: self.project_path().map(std::path::Path::to_path_buf),
            typing: ctx.egui_wants_keyboard_input(),
        };
        let decision = relaunch::decide(&situation);
        let (reason, target) = match decision {
            relaunch::Decision::Rebuild(reason) => {
                self.launch.wait = None;
                self.blocked(reason);
                return;
            }
            relaunch::Decision::Path(path) => ("resumed with an unmodified board", Some(path)),
            relaunch::Decision::Recovery => ("resumed from a recovery copy", None),
        };
        if !self.auto_allowed(stamp) {
            self.launch.wait = None;
            return;
        }
        let path = target.or_else(|| self.write_recovery_copy(stamp));
        let Some(path) = path else {
            self.launch.wait = None;
            return;
        };
        self.launch.pending = Some(relaunch::Pending {
            path: Some(path),
            reason,
        });
        self.gpu_watch
            .note("relaunch", "waiting for the compositor");
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }

    /// Advances the resume wait and the no-focus rule with the frame clock.
    fn poll_relaunch(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|input| input.viewport().focused).unwrap_or(false);
        let visible = !ctx
            .input(|input| input.viewport().occluded)
            .unwrap_or(false);
        if focused {
            self.launch.saw_focus = true;
        }
        if let Some(wait) = self.launch.wait.as_mut() {
            wait.focus_seen |= focused && visible;
            if !relaunch::settled(wait.at.elapsed(), wait.focus_seen, visible) {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
                return;
            }
        } else if self.launch.pending.is_none() && !self.launch.child_checked {
            let Some(stamp) = self.launch.recovered else {
                return;
            };
            if self.launch.saw_focus {
                // A focused window is a working presentation; the no-focus
                // rule must not fire later if focus moves away.
                self.launch.child_checked = true;
                return;
            }
            if !relaunch::child_stuck(
                Some(stamp),
                self.launch.saw_focus,
                self.launch.started.elapsed(),
            ) {
                if !self.launch.saw_focus {
                    ctx.request_repaint_after(std::time::Duration::from_millis(500));
                }
                return;
            }
            self.launch.child_checked = true;
            if !self.auto_allowed(stamp) {
                return;
            }
            let pending = relaunch::Pending {
                path: self.launch.options.original_path.clone(),
                reason: "no focus within 10 s",
            };
            let delay = self.launch.started.elapsed();
            self.spawn_auto(&pending, stamp, delay, ctx);
            return;
        }
        let Some(pending) = self.launch.pending.take() else {
            // A wait without a target cannot spawn; clear it so a later
            // resume is not blocked by a stale one.
            self.launch.wait = None;
            return;
        };
        let wait = self.launch.wait.take();
        let Some(stamp) = wait
            .as_ref()
            .map_or(self.launch.recovered, |wait| Some(wait.stamp))
        else {
            return;
        };
        let delay = wait
            .as_ref()
            .map_or(std::time::Duration::ZERO, |wait| wait.at.elapsed());
        self.spawn_auto(&pending, stamp, delay, ctx);
    }

    /// Whether the automatic chain may produce another process for `stamp`.
    fn auto_allowed(&mut self, stamp: u64) -> bool {
        let Some(ledger) = relaunch::ledger_path() else {
            self.blocked("no state folder for the relaunch ledger");
            return false;
        };
        if !relaunch::allowed(relaunch::Trigger::Auto, &ledger, stamp) {
            self.blocked(relaunch::AT_CAP);
            return false;
        }
        true
    }

    /// Writes `recovery-<stamp>.etchio` and logs its path.
    fn write_recovery_copy(&mut self, stamp: u64) -> Option<std::path::PathBuf> {
        let Some(path) = relaunch::recovery_path(stamp) else {
            self.blocked("no state folder for a recovery copy");
            return None;
        };
        if let Err(error) = self.write_recovery(&path) {
            self.blocked(&format!("recovery file: {error}"));
            return None;
        }
        self.gpu_watch
            .note("recovery file", &relaunch::shown(&path, &self.privacy));
        Some(path)
    }

    /// Spawns the automatic child and records it in the ledger.
    fn spawn_auto(
        &mut self,
        pending: &relaunch::Pending,
        stamp: u64,
        delay: std::time::Duration,
        ctx: &egui::Context,
    ) {
        if !self.auto_allowed(stamp) {
            return;
        }
        let shown = pending.path.as_deref().map_or_else(
            || "the empty window".to_owned(),
            |path| relaunch::shown(path, &self.privacy),
        );
        self.save_layout_now();
        match relaunch::command(pending.path.as_deref(), &self.launch.options, stamp).spawn() {
            Ok(_child) => {
                if let Some(ledger) = relaunch::ledger_path() {
                    relaunch::record(&ledger, stamp);
                }
                self.gpu_watch.note(
                    "relaunch",
                    &format!(
                        "{} after {:.1} s: {shown}",
                        pending.reason,
                        delay.as_secs_f64()
                    ),
                );
                self.frame.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(error) => self.blocked(&format!("spawn failed: {error}")),
        }
    }

    /// The operator's escape hatch: always spawns, never consults the cap.
    ///
    /// It still writes the unsaved board beside the layout first, so a click
    /// cannot lose an edit; an empty window restarts on the arguments this
    /// process was launched with.
    pub(crate) fn manual_restart(&mut self, ctx: &egui::Context) {
        let stamp = relaunch::now_stamp();
        let target = if self.board_open() {
            if self.history.depth() > 0 || self.project_path().is_none() {
                let Some(path) = self.write_recovery_copy(stamp) else {
                    // A failed copy must not become an empty window: the
                    // operator can save and press the action again.
                    return;
                };
                Some(path)
            } else {
                self.project_path().map(std::path::Path::to_path_buf)
            }
        } else {
            self.launch.options.original_path.clone()
        };
        let shown = target.as_deref().map_or_else(
            || "the empty window".to_owned(),
            |path| relaunch::shown(path, &self.privacy),
        );
        self.save_layout_now();
        match relaunch::command(target.as_deref(), &self.launch.options, stamp).spawn() {
            Ok(_child) => {
                self.gpu_watch.note("relaunch", &format!("manual: {shown}"));
                self.frame.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(error) => self.blocked(&format!("manual spawn failed: {error}")),
        }
    }

    /// One blocked line, with the status note the modal exclusion promises.
    fn blocked(&mut self, reason: &str) {
        self.gpu_watch
            .note("relaunch", &format!("blocked {reason}"));
        if reason == relaunch::ENTRY_IN_PROGRESS {
            self.saved = Some(self.localizer.tr("status-renderer-restarted").to_owned());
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
