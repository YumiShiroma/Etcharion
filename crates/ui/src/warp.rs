//! The coordinate card and the one pointer warp it may ask for.
//!
//! A typed or dragged coordinate is the only edit that moves the pointer. The
//! camera follows the figure while the operator holds it, the crosshair lands
//! on it, and the pointer moves once, on commit: Enter, focus loss or the
//! release of the drag. A warp is never sent while a button is down, and the
//! readout that the pointer itself feeds cannot ask for one.
//!
//! On Wayland a compositor forbids a client moving the pointer. The helper that
//! works around it is opt-in in Preferences → Input; with the setting off the
//! camera and the crosshair still go, and the pointer stays put. Every decision,
//! the helper's answer and whether the pointer arrived are written to the
//! startup log, so the owner's machine can confirm the sequence.

use super::*;
use crate::pointer;

impl Shell {
    /// Arms the pointer warp for the rest of the session after a gesture.
    ///
    /// Only a button or the wheel counts. A pointer move does not: a
    /// compositor delivers one when it maps the window and puts the pointer
    /// inside it, and arming on that would arm the warp before the owner has
    /// touched anything.
    pub(crate) fn note_pointer_gesture(&mut self, ctx: &egui::Context) {
        if ctx.input(|input| pointer::arms_warp(&input.events, self.frame.frames)) {
            self.cursor.warp.arm();
        }
    }

    /// Forgets a pending warp and waits for the next gesture after a load.
    ///
    /// A board that arrives replaces everything the previous one put on screen,
    /// and a warp asked for there must not follow the pointer onto the new one.
    pub(crate) fn disarm_warp(&mut self) {
        self.cursor.warp.disarm();
    }

    /// Settles this frame's warp request and reports every decision.
    ///
    /// The pointer is measured once, here, and the whole decision is the gate's.
    /// A request that fails a guard is dropped by the gate, so a refusal costs
    /// the edit nothing and cannot come back on a later frame.
    pub(crate) fn settle_warp(&mut self, ctx: &egui::Context) {
        let Some(pointer) = ctx.input(|input| input.pointer.hover_pos()) else {
            return;
        };
        let target = self.cursor.warp.pending_target();
        let over_canvas = target.is_some_and(|target| {
            self.cursor
                .canvas
                .is_some_and(|rect| rect.contains(egui::pos2(target[0], target[1])))
        });
        let frame = pointer::WarpFrame {
            index: self.frame.frames,
            held: ctx.input(|input| input.pointer.any_down()) || ctx.dragged_id().is_some(),
            in_stage: self.frame.fit_target.contains(pointer),
            over_canvas,
            pointer: [pointer.x, pointer.y],
            wayland: pointer::is_wayland(),
            helper: self.layout.pointer_helper,
            scale: ctx.pixels_per_point(),
        };
        let settlement = self.cursor.warp.settle(frame, pointer::warp);
        self.report_warp(&frame, &settlement);
        if let pointer::WarpAction::Viewport(target) = settlement.action {
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorPosition(egui::pos2(
                target[0], target[1],
            )));
        }
    }

    /// Writes one warp frame to the startup log, and the outcome to the status.
    ///
    /// The log carries the timestamp (`startup::note` prefixes it), the target,
    /// where the pointer was, whether the helper ran and its answer. The landing
    /// is checked two frames later and logged then, so the owner can read the
    /// sequence instead of guessing from a twitching cursor.
    fn report_warp(&mut self, frame: &pointer::WarpFrame, settlement: &pointer::WarpSettlement) {
        if let Some(arrival) = &settlement.arrival {
            startup::note(&format!(
                "warp: landing target ({:.1}, {:.1}) pointer ({:.1}, {:.1}) helper {} miss {} {} {}",
                arrival.target[0],
                arrival.target[1],
                arrival.pointer[0],
                arrival.pointer[1],
                arrival.tool.unwrap_or("none"),
                arrival.misses,
                pointer::WARP_MISSES,
                if arrival.arrived {
                    "arrived"
                } else {
                    "did not arrive"
                },
            ));
            if arrival.disabled_now {
                startup::note(
                    "warp: helper disabled for the session after two moves that did not land",
                );
                self.saved = Some(self.localizer.tr("status-warp-disabled").to_owned());
            }
        }
        let Some(target) = settlement.target else {
            return;
        };
        let helper_state = if self.cursor.warp.disabled() {
            "off"
        } else if settlement.helper.is_some() {
            "ran"
        } else {
            "not run"
        };
        startup::note(&format!(
            "warp: target ({:.1}, {:.1}) pointer ({:.1}, {:.1}) held {} helper {} -> {}",
            target[0],
            target[1],
            frame.pointer[0],
            frame.pointer[1],
            frame.held,
            helper_state,
            decision_name(settlement.action),
        ));
        let Some(helper) = &settlement.helper else {
            return;
        };
        match &helper.outcome {
            Ok(tool) => {
                startup::note(&format!(
                    "warp: helper {tool} answered moved, delta ({:.1}, {:.1}) for ({:.1}, {:.1})",
                    helper.delta[0], helper.delta[1], helper.target[0], helper.target[1],
                ));
                self.saved = Some(format!(
                    "{}: {tool}",
                    self.localizer.tr("status-warp-helper")
                ));
            }
            Err(reason) => {
                startup::note(&format!("warp: helper answered refused: {reason}"));
                self.saved = Some(format!(
                    "{}: {reason}",
                    self.localizer.tr("status-warp-blocked")
                ));
            }
        }
    }

    /// Puts the cursor on a world point and follows it with the camera.
    ///
    /// Nothing is sent from here: the card asks for a warp on commit, and
    /// `settle_warp` reads that request at the end of the frame. Following the
    /// pointer's own position therefore cannot ask for anything, which is what
    /// broke the loop that moved the cursor while a finger was down.
    pub(crate) fn goto(&mut self, world: [f32; 2], ctx: &egui::Context) {
        // A coordinate asked for is a coordinate looked at: the camera centres on
        // it, so the point lands in the middle of the view and the pointer has an
        // obvious place to arrive at. Keeping the view still would leave the
        // target somewhere at the edge, or off screen.
        self.camera.centre = world;
        self.refresh_overlay();
        let rect = ctx.content_rect();
        let view = crate::view::View::new(*self.camera, rect, self.editors.ppp);
        let point = view.screen(world);
        self.cursor.world = Some(world);
        self.cursor.snap = None;
        self.cursor.goto_screen = Some([point.x, point.y]);
    }

    /// Commits the coordinate edit: one warp for the whole edit, after release.
    ///
    /// The card calls this on Enter, on focus loss and on the release of the
    /// drag. The gate refuses it while a button is down and records that the
    /// edit has asked, so a second call for the same edit cannot queue a second
    /// move.
    pub(crate) fn commit_goto(&mut self) {
        let Some(target) = self.cursor.goto_screen else {
            return;
        };
        self.cursor.warp.arm();
        self.cursor.warp.request(target);
    }
}

/// The decision as one word for the log.
fn decision_name(action: pointer::WarpAction) -> &'static str {
    match action {
        pointer::WarpAction::Idle => "idle",
        pointer::WarpAction::Dropped(refusal) => refusal.as_str(),
        pointer::WarpAction::Arrived => "already there",
        pointer::WarpAction::Viewport(_) => "viewport",
        pointer::WarpAction::Helper(_) => "helper",
    }
}
