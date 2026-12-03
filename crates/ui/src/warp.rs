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
        let before = self.cursor.warp.snapshot();
        let Some(pointer) = ctx.input(|input| input.pointer.hover_pos()) else {
            // A request queued while the window has no pointer still has to
            // reach a frame where it can be settled.
            if before.pending.is_some() {
                ctx.request_repaint();
            }
            self.trace_pointer(ctx, before, pointer::WarpAction::Idle);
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
            warp_off: crate::pointer_trace::no_pointer_warp(),
            scale: ctx.pixels_per_point(),
        };
        let settlement = self.cursor.warp.settle(frame, pointer::warp);
        // A helper lands within a pixel, not on it. Shift the camera by the
        // residual so the figure asked for is exactly under the pointer: at a
        // deep zoom the readout would otherwise say 0.0002 instead of the 0
        // that was typed, and a click would sample that difference.
        if let Some(arrival) = &settlement.arrival
            && arrival.arrived
        {
            let points_per_mm = self.camera.scale / self.editors.ppp;
            if points_per_mm > 0.0 {
                self.camera.centre[0] -= (arrival.pointer[0] - arrival.target[0]) / points_per_mm;
                self.camera.centre[1] += (arrival.pointer[1] - arrival.target[1]) / points_per_mm;
                ctx.request_repaint();
            }
        }
        self.report_warp(&frame, &settlement);
        if let pointer::WarpAction::Viewport(target) = settlement.action
            && !crate::pointer_trace::no_pointer_warp()
        {
            crate::pointer_trace::note_cursor_command(
                "settle_warp: committed coordinate edit",
                target,
            );
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorPosition(egui::pos2(
                target[0], target[1],
            )));
        }
        // A move needs the frame that shows where the pointer landed; a helper
        // needs the two quiet frames before its landing is checked.
        if matches!(
            settlement.action,
            pointer::WarpAction::Viewport(_) | pointer::WarpAction::Helper(_)
        ) || self.cursor.warp.awaiting()
        {
            ctx.request_repaint();
        }
        self.trace_pointer(ctx, before, settlement.action);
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
                self.saved = Some(self.localizer.tr("status-warp-disabled"));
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

    /// Writes one verbose pointer line when `ETCHARION_POINTER_LOG=1`.
    ///
    /// The line carries what the window system reported (position, delta,
    /// buttons, the layer under the pointer), what the gate remembered before
    /// the request was settled and what it decided. It is written for every
    /// frame, not on a sample: a jump has to be visible between two adjacent
    /// frames or the trace cannot say when it happened.
    fn trace_pointer(
        &mut self,
        ctx: &egui::Context,
        before: pointer::WarpSnapshot,
        action: pointer::WarpAction,
    ) {
        if !crate::pointer_trace::pointer_log_enabled() {
            return;
        }
        let pointer = ctx.input(|input| input.pointer.hover_pos());
        let point = pointer.map(|pos| [pos.x, pos.y]);
        let delta = self.cursor.trace.delta(point);
        let over_canvas =
            pointer.is_some_and(|pos| self.cursor.canvas.is_some_and(|rect| rect.contains(pos)));
        let layer = pointer.and_then(|pos| ctx.layer_id_at(pos)).map_or_else(
            || "none".to_owned(),
            |layer| {
                format!(
                    "{:?}/{}",
                    layer.order,
                    crate::pointer_trace::layer_name(layer.id)
                )
            },
        );
        let (down, moves, buttons, wheels) = ctx.input(|input| {
            let mut moves = 0;
            let mut buttons = 0;
            let mut wheels = 0;
            for event in &input.events {
                match event {
                    egui::Event::PointerMoved(_) => moves += 1,
                    egui::Event::PointerButton { .. } => buttons += 1,
                    egui::Event::MouseWheel { .. } => wheels += 1,
                    _ => {}
                }
            }
            (input.pointer.any_down(), moves, buttons, wheels)
        });
        let position = point.map_or_else(
            || "none".to_owned(),
            |point| format!("({:.1}, {:.1})", point[0], point[1]),
        );
        let delta = delta.map_or_else(
            || "none".to_owned(),
            |delta| format!("({:+.1}, {:+.1})", delta[0], delta[1]),
        );
        let pending = before.pending.map_or_else(
            || "none".to_owned(),
            |target| format!("({:.1}, {:.1})", target[0], target[1]),
        );
        startup::note(&format!(
            "pointer: frame {} pos {position} delta {delta} over_canvas {over_canvas} \
             layer {layer} down {down} events move {moves} button {buttons} wheel {wheels} \
             gate armed {} edit {} pending {pending} quiet_until {} misses {} disabled {} \
             action {}",
            self.frame.frames,
            before.armed,
            before.edit,
            before.quiet_until,
            before.misses,
            before.disabled,
            decision_name(action),
        ));
    }

    /// Remembers the figure the coordinate card holds.
    ///
    /// Nothing moves here, neither the camera nor the pointer: a digit typed in
    /// the field used to pan the board on every change, and the card is an
    /// instruction, not a drag. [`Self::commit_goto`] applies the figure once,
    /// when the edit ends.
    pub(crate) fn goto(&mut self, world: [f32; 2]) {
        self.cursor.goto_world = Some(world);
    }

    /// Commits the coordinate edit: one warp for the whole edit, after release.
    ///
    /// The card calls this on Enter, on focus loss and on the release of the
    /// drag. Enter is a direct command to the cursor - the same one `H` is -
    /// and moves the pointer to the figure even with the Input setting off; a
    /// release that ended the edit by itself keeps following the setting. The
    /// gate refuses a warp while a button is down and records that the edit has
    /// asked, so a second call for the same edit cannot queue a second move.
    pub(crate) fn commit_goto(&mut self, ctx: &egui::Context, entered: bool) {
        let Some(world) = self.cursor.goto_world.take() else {
            return;
        };
        // A coordinate asked for is a coordinate looked at: the camera centres
        // on it once, and the pointer has an obvious place to arrive at.
        self.camera.centre = world;
        self.refresh_overlay();
        // The screen point is the canvas centre, not the window's: the canvas
        // is what the camera draws into, and a window centre under the right
        // panel would send the pointer beside the coordinate it asked for.
        let rect = self.cursor.canvas.unwrap_or_else(|| ctx.content_rect());
        let point = crate::view::View::new(*self.camera, rect, self.editors.ppp).screen(world);
        self.cursor.world = Some(world);
        self.cursor.snap = None;
        // The click that follows lands on the figure, not on what snapping
        // finds beside it.
        self.cursor.exact = Some(world);
        if crate::pointer_trace::no_pointer_warp() {
            return;
        }
        let target = [point.x, point.y];
        self.cursor.warp.arm();
        let queued = if entered {
            self.cursor.warp.request_with_helper(target)
        } else {
            self.cursor.warp.request(target)
        };
        if queued {
            // The warp is settled at the end of this frame; the next one shows
            // where the pointer arrived, even when no input follows.
            ctx.request_repaint();
        }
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
