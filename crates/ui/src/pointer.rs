//! Moving the pointer on compositors that refuse the built-in warp.
//!
//! `ViewportCommand::CursorPosition` is the portable way to ask for a pointer
//! warp: Windows, macOS and X11 honour it, and a Wayland compositor answers with
//! its protocol rule that a client may not move the pointer. A wlroots-family
//! compositor — niri, sway, Hyprland — does offer another door: a *virtual
//! pointer* device, which is what `wlrctl` and `ydotool` drive. The application
//! tries the built-in request first and, when the pointer demonstrably stayed
//! put, asks one of those helpers to do it.
//!
//! The helpers are optional: without them the crosshair and the Info panel still
//! land on the coordinate. A package may list them as optional dependencies; a
//! hard one would drag a Wayland-only tool onto Windows and macOS.

use std::process::Command;

use eframe::egui;

/// The helper commands that move the pointer by `delta`, in the order tried.
///
/// `wlrctl pointer move` takes a *displacement*, not a position — the manual is
/// explicit — so the caller passes the difference between where the pointer is
/// and where it should be. A relative move also sidesteps the window origin: the
/// compositor's global space never enters the arithmetic.
///
/// The units are output pixels: the entry is in points, so a fractional display
/// scale multiplies the displacement.
#[must_use]
pub(crate) fn helpers(delta: [f32; 2]) -> Vec<(&'static str, Vec<String>)> {
    let x = format!("{:.0}", delta[0]);
    let y = format!("{:.0}", delta[1]);
    vec![
        // wlrctl speaks the compositor's own protocol: no daemon, no root.
        (
            "wlrctl",
            vec![
                "pointer".to_owned(),
                "move".to_owned(),
                x.clone(),
                y.clone(),
            ],
        ),
        // ydotool goes through uinput, so it needs its daemon and access to it.
        (
            "ydotool",
            vec!["mousemove".to_owned(), "-a".to_owned(), x, y],
        ),
    ]
}

/// Runs the first helper that works, returning its name.
///
/// # Errors
///
/// Returns the reason as text: no helper installed, or all of them refused.
pub(crate) fn warp(delta: [f32; 2]) -> Result<&'static str, String> {
    let mut tried = Vec::new();
    for (program, args) in helpers(delta) {
        match Command::new(program).args(&args).status() {
            Ok(status) if status.success() => return Ok(program),
            Ok(_) => tried.push(program),
            // A missing program is the ordinary case, not an error to report.
            Err(_) => continue,
        }
    }
    if tried.is_empty() {
        Err("no pointer helper: install wlrctl or ydotool".to_owned())
    } else {
        Err(format!("pointer helper refused: {}", tried.join(", ")))
    }
}

/// Frames a warp waits for after the window opens.
///
/// The first frames are the compositor's: it places the window, the board is
/// fitted and the pointer is mapped, so a warp there has no gesture behind it
/// and reads as the cursor twitching on its own.
pub(crate) const WARP_WARMUP_FRAMES: u64 = 3;

/// Whether this frame carries a real gesture that may arm a warp.
///
/// Only a press that arrives in this frame, or a wheel notch, counts. A button
/// already down when the window maps came from the launcher, not from a gesture
/// in this window; `PointerState::any_down` is true for it and would arm a warp
/// before the owner has touched anything. The warm-up frames are also the
/// compositor's, so an arriving press there is not a gesture either.
#[must_use]
pub(crate) fn arms_warp(events: &[egui::Event], frame_index: u64) -> bool {
    frame_index >= WARP_WARMUP_FRAMES
        && events.iter().any(|event| {
            matches!(
                event,
                egui::Event::PointerButton { pressed: true, .. } | egui::Event::MouseWheel { .. }
            )
        })
}

/// How close the pointer has to be to the target to count as arrived, in points.
pub(crate) const WARP_ARRIVAL: f32 = 4.0;

/// Frames after a warp in which pointer movement is not read as a new signal.
///
/// A helper moves the pointer behind the compositor's back; the position the
/// next frames report is the new one, and the readout has to settle before its
/// changes mean anything again.
pub(crate) const WARP_QUIET_FRAMES: u64 = 2;

/// Consecutive helper warps that may fail to land before the helper is off.
pub(crate) const WARP_MISSES: u8 = 2;

/// Why a warp request was refused.
///
/// Every variant is a decision the startup log prints, so a refusal has one
/// name instead of a silent return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WarpRefusal {
    /// No button or wheel has asked for a warp since the last load.
    NotArmed,
    /// A button is down or a drag is in progress: the owner has the pointer.
    Held,
    /// Inside the two frames a helper's own movement is still arriving.
    Quiet,
    /// The pointer is over the canvas and no coordinate field holds the edit.
    CanvasHover,
    /// The window is still settling.
    Warmup,
    /// The point the request aims at is not on the canvas.
    OffCanvas,
}

impl WarpRefusal {
    /// The name the startup log prints for this decision.
    #[must_use]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::NotArmed => "not armed",
            Self::Held => "button down",
            Self::Quiet => "quiet after a warp",
            Self::CanvasHover => "canvas hover without an edit",
            Self::Warmup => "warm-up",
            Self::OffCanvas => "target off canvas",
        }
    }
}

/// What a warp decision read this frame, apart from the gate's own memory.
///
/// `operator` is the load-bearing field: only a committed coordinate edit may
/// ask for the pointer, so a request that arrived from the pointer itself is
/// refused while that pointer is over the canvas.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WarpView {
    /// The request came from a committed coordinate edit, not from the pointer.
    pub(crate) operator: bool,
    /// A button is down or a drag is in progress.
    pub(crate) held: bool,
    /// The quiet frames after a warp are still running.
    pub(crate) quiet: bool,
    /// The target point is on the canvas.
    pub(crate) over_canvas: bool,
    /// The pointer itself is over the canvas.
    pub(crate) in_stage: bool,
    /// The frame number, for the warm-up.
    pub(crate) index: u64,
}

impl Default for WarpView {
    fn default() -> Self {
        Self {
            operator: true,
            held: false,
            quiet: false,
            over_canvas: true,
            in_stage: false,
            index: WARP_WARMUP_FRAMES,
        }
    }
}

/// Everything the shell measured for one frame's warp decision.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WarpFrame {
    /// The frame number, for the warm-up and the quiet frames.
    pub(crate) index: u64,
    /// A button is down or a drag is in progress.
    pub(crate) held: bool,
    /// The pointer is over the canvas.
    pub(crate) in_stage: bool,
    /// The target point is on the canvas.
    pub(crate) over_canvas: bool,
    /// Where the pointer was before the warp, in points.
    pub(crate) pointer: [f32; 2],
    /// This session is Wayland.
    pub(crate) wayland: bool,
    /// The Preferences setting allows a helper to move the pointer.
    pub(crate) helper: bool,
    /// Points per pixel, for the helper's displacement.
    pub(crate) scale: f32,
}

impl Default for WarpFrame {
    fn default() -> Self {
        Self {
            index: WARP_WARMUP_FRAMES,
            held: false,
            in_stage: false,
            over_canvas: true,
            pointer: [0.0, 0.0],
            wayland: true,
            helper: true,
            scale: 1.0,
        }
    }
}

/// What the gate decided to do about this frame's request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum WarpAction {
    /// Nothing was pending.
    Idle,
    /// The request was dropped, for good, with the reason.
    Dropped(WarpRefusal),
    /// The pointer was already at the target.
    Arrived,
    /// The portable viewport request is the move.
    Viewport([f32; 2]),
    /// A helper ran and its answer is in `WarpSettlement::helper`.
    Helper([f32; 2]),
}

/// The helper's answer, kept for the log and the status line.
#[derive(Clone, Debug)]
pub(crate) struct HelperReport {
    pub(crate) target: [f32; 2],
    pub(crate) delta: [f32; 2],
    pub(crate) outcome: Result<&'static str, String>,
}

/// A helper warp whose landing the gate is still checking.
#[derive(Clone, Copy, Debug)]
struct Awaiting {
    target: [f32; 2],
    due: u64,
    tool: Option<&'static str>,
}

/// What the arrival check found, so the caller can log it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WarpArrival {
    pub(crate) target: [f32; 2],
    pub(crate) pointer: [f32; 2],
    pub(crate) arrived: bool,
    pub(crate) misses: u8,
    /// This check switched the helper off for the rest of the session.
    pub(crate) disabled_now: bool,
    /// The helper whose move was checked, once one ran successfully.
    pub(crate) tool: Option<&'static str>,
}

/// The result of one settle: what happened and what the shell must do.
#[derive(Clone, Debug)]
pub(crate) struct WarpSettlement {
    /// The target this frame's request aimed at, for the log.
    pub(crate) target: Option<[f32; 2]>,
    /// A helper move whose landing was checked this frame.
    pub(crate) arrival: Option<WarpArrival>,
    pub(crate) action: WarpAction,
    /// The helper that ran, with its answer.
    pub(crate) helper: Option<HelperReport>,
}

/// One committed coordinate edit: it may ask for exactly one warp.
#[derive(Clone, Copy, Debug)]
struct WarpRequest {
    edit: u64,
    target: [f32; 2],
}

/// The warp state machine: what may move the pointer, once, and when to stop.
///
/// The owner's pointer belongs to the owner. The gate remembers the one edit
/// that asked for a warp, refuses a request while a button is down or during
/// the two frames a helper's movement is arriving, and drops a request instead
/// of queueing it: the owner let go, so the intent is gone. Two helper moves
/// that did not land switch the helper off for the session.
#[derive(Clone, Debug, Default)]
pub(crate) struct WarpGate {
    armed: bool,
    edit: u64,
    decided: Option<u64>,
    pending: Option<WarpRequest>,
    quiet_until: u64,
    awaiting: Option<Awaiting>,
    misses: u8,
    disabled: bool,
}

impl WarpGate {
    /// Allows a gesture to ask for a warp.
    pub(crate) fn arm(&mut self) {
        self.armed = true;
    }

    /// Forgets a pending warp and waits for the next gesture after a load.
    pub(crate) fn disarm(&mut self) {
        self.armed = false;
        self.pending = None;
    }

    /// Starts one operator edit; every edit may have exactly one warp.
    pub(crate) fn begin_edit(&mut self) {
        self.edit = self.edit.wrapping_add(1);
        self.pending = None;
    }

    /// Queues the one warp this edit may ask for.
    ///
    /// Returns false when the edit already asked, whether the earlier request
    /// was sent or dropped. That is what keeps one release to one move.
    pub(crate) fn request(&mut self, target: [f32; 2]) -> bool {
        if self.decided == Some(self.edit)
            || self
                .pending
                .is_some_and(|pending| pending.edit == self.edit)
        {
            return false;
        }
        self.pending = Some(WarpRequest {
            edit: self.edit,
            target,
        });
        true
    }

    /// The target waiting to be settled, for the log and the canvas check.
    #[must_use]
    pub(crate) fn pending_target(&self) -> Option<[f32; 2]> {
        self.pending.map(|pending| pending.target)
    }

    /// Whether the helper is off for the rest of the session.
    #[must_use]
    pub(crate) fn disabled(&self) -> bool {
        self.disabled
    }

    /// Settles this frame's request and checks a helper move that is due.
    ///
    /// `run` is the helper itself. It is called at most once, only when the
    /// session is Wayland, the setting is on, the helper is not disabled and
    /// the pointer did not arrive; a test passes a stub and counts the calls.
    pub(crate) fn settle<F>(&mut self, frame: WarpFrame, run: F) -> WarpSettlement
    where
        F: FnOnce([f32; 2]) -> Result<&'static str, String>,
    {
        let mut result = WarpSettlement {
            target: None,
            arrival: self.observe(&frame),
            action: WarpAction::Idle,
            helper: None,
        };
        let Some(request) = self.pending.take() else {
            return result;
        };
        result.target = Some(request.target);
        self.decided = Some(request.edit);
        let view = WarpView {
            operator: true,
            held: frame.held,
            quiet: frame.index < self.quiet_until,
            over_canvas: frame.over_canvas,
            in_stage: frame.in_stage,
            index: frame.index,
        };
        if !should_warp(self.armed, true, &view) {
            result.action =
                WarpAction::Dropped(refusal(self.armed, &view).unwrap_or(WarpRefusal::NotArmed));
            return result;
        }
        if arrived(frame.pointer, request.target) {
            result.action = WarpAction::Arrived;
            return result;
        }
        if frame.wayland && frame.helper && !self.disabled {
            let delta = [
                (request.target[0] - frame.pointer[0]) * frame.scale,
                (request.target[1] - frame.pointer[1]) * frame.scale,
            ];
            let outcome = run(delta);
            self.quiet_until = frame.index.wrapping_add(WARP_QUIET_FRAMES);
            self.awaiting = Some(Awaiting {
                target: request.target,
                due: self.quiet_until,
                tool: outcome.as_ref().ok().copied(),
            });
            result.action = WarpAction::Helper(request.target);
            result.helper = Some(HelperReport {
                target: request.target,
                delta,
                outcome,
            });
            return result;
        }
        // No helper is configured, or it is off: ask the viewport. On Wayland
        // the compositor refuses and the pointer stays where it was, which is
        // the documented behaviour when the setting is off.
        result.action = WarpAction::Viewport(request.target);
        result
    }

    /// Checks a helper move whose two quiet frames have run out.
    fn observe(&mut self, frame: &WarpFrame) -> Option<WarpArrival> {
        let awaiting = self.awaiting?;
        if frame.index < awaiting.due {
            return None;
        }
        self.awaiting = None;
        let arrived = arrived(frame.pointer, awaiting.target);
        if arrived {
            self.misses = 0;
        } else {
            self.misses = self.misses.saturating_add(1);
        }
        let disabled_now = !arrived && self.misses >= WARP_MISSES && !self.disabled;
        if disabled_now {
            self.disabled = true;
        }
        Some(WarpArrival {
            target: awaiting.target,
            pointer: frame.pointer,
            arrived,
            misses: self.misses,
            disabled_now,
            tool: awaiting.tool,
        })
    }
}

/// Whether two points are within the arrival tolerance of each other.
#[must_use]
fn arrived(pointer: [f32; 2], target: [f32; 2]) -> bool {
    (pointer[0] - target[0]).abs() <= WARP_ARRIVAL && (pointer[1] - target[1]).abs() <= WARP_ARRIVAL
}

/// Why a warp request may not be issued, or `None` when it may.
///
/// The order is the reason that wins when several hold. `held` comes before
/// the canvas rule: a press is the owner's, whatever the request was.
#[must_use]
pub(crate) fn refusal(armed: bool, view: &WarpView) -> Option<WarpRefusal> {
    if !armed {
        Some(WarpRefusal::NotArmed)
    } else if view.held {
        Some(WarpRefusal::Held)
    } else if view.quiet {
        Some(WarpRefusal::Quiet)
    } else if view.index < WARP_WARMUP_FRAMES {
        Some(WarpRefusal::Warmup)
    } else if !view.over_canvas {
        Some(WarpRefusal::OffCanvas)
    } else if view.in_stage && !view.operator {
        // The belt to the card's braces: a request that did not come from an
        // operator edit must not move a pointer that is over the canvas, or
        // the readout could move the pointer that feeds it.
        Some(WarpRefusal::CanvasHover)
    } else {
        None
    }
}

/// Whether a requested pointer warp may be issued.
///
/// A gesture has to arm it, a request has to be pending, and [`refusal`] has
/// to find no reason against it. Nothing here asks the window system anything,
/// so the decision is testable without a viewport.
#[must_use]
pub(crate) fn should_warp(armed: bool, pending: bool, view: &WarpView) -> bool {
    pending && refusal(armed, view).is_none()
}

/// The coordinate card's edit state: the camera follows, the pointer moves once.
///
/// The card writes its figures from the pointer before it draws them, so a
/// `DragValue` change can be the pointer's own movement rather than an edit.
/// Only a change the operator made — a drag, a typed figure — counts; the
/// write from the pointer never does. The edit commits on Enter, on the release
/// of the drag and on focus loss, and one commit asks for one warp.
#[derive(Clone, Debug, Default)]
pub(crate) struct GotoEdit {
    dirty: bool,
    focused: bool,
    dragged: bool,
}

/// What one frame of the coordinate card asks the shell to do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GotoAction {
    /// The operator started a new edit: the gate gets a new edit number.
    pub(crate) begin: bool,
    /// The camera follows the value; no pointer movement.
    pub(crate) follow: bool,
    /// The edit ended: it may ask for its one warp.
    pub(crate) commit: bool,
}

impl GotoEdit {
    /// Whether the card held the pointer or the keyboard on the previous frame.
    ///
    /// While it did, the figures are the operator's and the readout must not
    /// overwrite them with the pointer's position.
    #[must_use]
    pub(crate) fn interactive(&self) -> bool {
        self.focused || self.dragged
    }

    /// Feeds one frame of the card, after its two fields were drawn.
    ///
    /// `operator` is true only for a change the operator made; a figure the
    /// card itself wrote from the pointer passes false even if egui reports it
    /// as changed.
    pub(crate) fn step(
        &mut self,
        operator: bool,
        focused: bool,
        dragged: bool,
        released: bool,
        entered: bool,
    ) -> GotoAction {
        let begin = operator && !self.dirty;
        self.dirty |= operator;
        let commit = self.dirty && (entered || released || (self.focused && !focused));
        if commit {
            self.dirty = false;
        }
        self.focused = focused;
        self.dragged = dragged;
        GotoAction {
            begin,
            follow: operator,
            commit,
        }
    }
}

/// Whether a divider may take the pointer for a splitter drag.
///
/// The strip owns the pointer only while the layer stack says so: its own
/// layer, or — once a drag holds the pointer — a layer under it, which is the
/// board and the panels the divider borders. A window, menu or tooltip above
/// the strip wants the pointer itself, so a drag that crosses one is dropped
/// rather than resizing the panel behind it. Nothing here reads a rectangle or
/// asks egui for a hit test, so the decision is testable without a viewport.
#[must_use]
pub(crate) fn splitter_may_drag(
    under: Option<egui::LayerId>,
    splitter: egui::LayerId,
    dragging: bool,
) -> bool {
    match under {
        Some(layer) => layer == splitter || (dragging && layer.order < splitter.order),
        None => dragging,
    }
}

/// Whether this session is Wayland.
#[must_use]
pub(crate) fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|kind| kind.eq_ignore_ascii_case("wayland"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_helpers_get_a_displacement_in_pixels() {
        // A negative displacement is how the pointer comes back left and up.
        let commands = helpers([-40.4, 88.6]);
        assert_eq!(commands[0].0, "wlrctl");
        assert_eq!(commands[0].1, ["pointer", "move", "-40", "89"]);
    }

    #[test]
    fn no_input_means_no_warp_in_the_first_frames() {
        // The owner starts the programme and does nothing: every frame asks for
        // a warp, and every frame must leave the pointer where it was.
        for frame in 0..WARP_WARMUP_FRAMES {
            let view = WarpView {
                index: frame,
                ..WarpView::default()
            };
            assert!(
                !should_warp(false, true, &view),
                "frame {frame} warped without a gesture"
            );
        }
        assert!(!should_warp(
            false,
            true,
            &WarpView {
                index: 10_000,
                ..WarpView::default()
            }
        ));
    }

    #[test]
    fn a_button_held_at_startup_does_not_arm_a_warp() {
        let press = egui::Event::PointerButton {
            pos: egui::pos2(5.0, 5.0),
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        };
        assert!(!arms_warp(&[], WARP_WARMUP_FRAMES));
        assert!(
            !arms_warp(std::slice::from_ref(&press), 0),
            "a launch click is not a gesture"
        );
        assert!(arms_warp(&[press], WARP_WARMUP_FRAMES));
    }

    #[test]
    fn a_gesture_may_warp_only_over_the_canvas_and_after_the_warm_up() {
        // Armed and pending, but the window is still settling.
        assert!(!should_warp(
            true,
            true,
            &WarpView {
                index: WARP_WARMUP_FRAMES - 1,
                ..WarpView::default()
            }
        ));
        // Armed and past the warm-up, but the target is not on the canvas.
        assert!(!should_warp(
            true,
            true,
            &WarpView {
                over_canvas: false,
                ..WarpView::default()
            }
        ));
        // Nothing was requested: arming a gesture does not move the pointer by
        // itself.
        assert!(!should_warp(true, false, &WarpView::default()));
        // The gesture, the request and the canvas: the warp may go.
        assert!(should_warp(true, true, &WarpView::default()));
    }

    #[test]
    fn a_pointer_over_the_canvas_cannot_ask_for_its_own_warp() {
        // The request did not come from an operator edit, the pointer is over
        // the board: moving it would feed the readout that asked for the move.
        let hover = WarpView {
            in_stage: true,
            operator: false,
            ..WarpView::default()
        };
        assert_eq!(refusal(true, &hover), Some(WarpRefusal::CanvasHover));
        assert!(!should_warp(true, true, &hover));
        // A committed coordinate edit is the one request that may move it.
        let edit = WarpView {
            operator: true,
            ..hover
        };
        assert!(should_warp(true, true, &edit));
        // A button down still wins over the edit.
        assert!(!should_warp(true, true, &WarpView { held: true, ..edit }));
    }

    #[test]
    fn a_button_down_refuses_a_warp_and_drops_the_request() {
        let mut gate = WarpGate::default();
        gate.arm();
        gate.begin_edit();
        assert!(gate.request([100.0, 100.0]));
        let mut calls = 0;
        let settlement = gate.settle(
            WarpFrame {
                index: 10,
                held: true,
                ..WarpFrame::default()
            },
            |_| {
                calls += 1;
                Ok("stub")
            },
        );
        assert_eq!(settlement.action, WarpAction::Dropped(WarpRefusal::Held));
        assert_eq!(calls, 0, "a refused warp never reaches the helper");
        assert_eq!(gate.pending_target(), None, "the request is dropped");
        assert!(
            !gate.request([100.0, 100.0]),
            "the dropped request does not come back"
        );
    }

    #[test]
    fn one_edit_has_exactly_one_warp() {
        let mut gate = WarpGate::default();
        gate.arm();
        gate.begin_edit();
        assert!(gate.request([10.0, 20.0]));
        assert!(
            !gate.request([10.0, 20.0]),
            "the same edit may not queue twice"
        );
        let mut calls = 0;
        let first = gate.settle(
            WarpFrame {
                index: 10,
                helper: false,
                ..WarpFrame::default()
            },
            |_| {
                calls += 1;
                Ok("stub")
            },
        );
        assert_eq!(first.action, WarpAction::Viewport([10.0, 20.0]));
        assert_eq!(calls, 0);
        assert!(!gate.request([10.0, 20.0]), "the edit already had its warp");
        gate.begin_edit();
        assert!(gate.request([10.0, 20.0]), "a new edit may ask again");
    }

    #[test]
    fn the_setting_off_never_runs_the_helper() {
        let mut gate = WarpGate::default();
        gate.arm();
        gate.begin_edit();
        assert!(gate.request([100.0, 100.0]));
        let mut calls = 0;
        let settlement = gate.settle(
            WarpFrame {
                index: 10,
                helper: false,
                ..WarpFrame::default()
            },
            |_| {
                calls += 1;
                Ok("stub")
            },
        );
        assert_eq!(settlement.action, WarpAction::Viewport([100.0, 100.0]));
        assert_eq!(calls, 0, "the helper is opt-in");
        assert!(settlement.helper.is_none());
    }

    /// A frame in which the helper was asked and the pointer did not move.
    fn helper_frame(index: u64) -> WarpFrame {
        WarpFrame {
            index,
            pointer: [10.0, 10.0],
            ..WarpFrame::default()
        }
    }

    #[test]
    fn two_helper_moves_that_do_not_land_disable_the_helper() {
        let mut gate = WarpGate::default();
        gate.arm();
        let mut calls = 0;
        for round in 0..2u64 {
            gate.begin_edit();
            assert!(gate.request([100.0, 100.0]));
            let start = 10 + round * 10;
            let sent = gate.settle(helper_frame(start), |_| {
                calls += 1;
                Ok("stub")
            });
            assert!(matches!(sent.action, WarpAction::Helper(_)));
            // Two quiet frames later the pointer is still where it started.
            let checked = gate.settle(helper_frame(start + 2), |_| {
                calls += 1;
                Ok("stub")
            });
            let arrival = checked.arrival.expect("the move is checked");
            assert!(!arrival.arrived);
            assert_eq!(arrival.disabled_now, round == 1);
        }
        assert!(gate.disabled());
        // A later edit still asks, but the helper is never run again.
        gate.begin_edit();
        assert!(gate.request([100.0, 100.0]));
        let settlement = gate.settle(helper_frame(40), |_| {
            calls += 1;
            Ok("stub")
        });
        assert_eq!(settlement.action, WarpAction::Viewport([100.0, 100.0]));
        assert_eq!(calls, 2, "one helper run per failed round");
    }

    #[test]
    fn a_dragged_coordinate_warps_once_on_release() {
        let mut edit = GotoEdit::default();
        let mut actions = Vec::new();
        for _ in 0..5 {
            actions.push(edit.step(true, false, true, false, false));
        }
        let release = edit.step(false, false, false, true, false);
        assert!(actions.iter().all(|action| action.follow && !action.commit));
        assert!(actions[0].begin);
        assert!(actions[1..].iter().all(|action| !action.begin));
        assert!(release.commit);
        assert!(!release.follow, "the release carries no new figure");
        assert!(
            !release.begin,
            "the release ends the edit, it does not start one"
        );
    }

    #[test]
    fn a_typed_coordinate_warps_once_on_enter_or_focus_loss() {
        let mut edit = GotoEdit::default();
        assert!(edit.step(true, true, false, false, false).begin);
        assert!(!edit.step(true, true, false, false, false).commit);
        let enter = edit.step(false, true, false, false, true);
        assert!(enter.commit);
        // Enter again with nothing typed commits nothing.
        assert!(!edit.step(false, true, false, false, true).commit);
        // A second edit commits when the field loses the keyboard.
        assert!(edit.step(true, true, false, false, false).begin);
        assert!(edit.step(false, false, false, false, false).commit);
    }

    #[test]
    fn a_pointer_moving_over_the_canvas_never_warps() {
        let mut edit = GotoEdit::default();
        let mut gate = WarpGate::default();
        gate.arm();
        let mut calls = 0;
        // Ten frames of the pointer moving over the board: the readout changes
        // but the card reports no operator edit, so no warp is asked for.
        for index in 0..10 {
            let action = edit.step(false, false, false, false, false);
            assert_eq!(action, GotoAction::default());
            let settlement = gate.settle(
                WarpFrame {
                    index,
                    in_stage: true,
                    ..WarpFrame::default()
                },
                |_| {
                    calls += 1;
                    Ok("stub")
                },
            );
            assert_eq!(settlement.action, WarpAction::Idle);
        }
        // A drag follows the camera without asking for the pointer...
        for index in 10..15 {
            let action = edit.step(true, false, true, false, false);
            if action.begin {
                gate.begin_edit();
            }
            assert!(action.follow && !action.commit);
            let settlement = gate.settle(
                WarpFrame {
                    index,
                    in_stage: false,
                    ..WarpFrame::default()
                },
                |_| {
                    calls += 1;
                    Ok("stub")
                },
            );
            assert_eq!(settlement.action, WarpAction::Idle);
        }
        // ...and the release asks exactly once.
        let release = edit.step(false, false, false, true, false);
        assert!(release.commit);
        gate.arm();
        assert!(gate.request([300.0, 200.0]));
        let sent = gate.settle(
            WarpFrame {
                index: 15,
                pointer: [5.0, 5.0],
                ..WarpFrame::default()
            },
            |_| {
                calls += 1;
                Ok("stub")
            },
        );
        assert!(matches!(sent.action, WarpAction::Helper(_)));
        assert!(!gate.request([300.0, 200.0]), "the release asked once");
        // Hovering the canvas again asks for nothing.
        assert_eq!(
            edit.step(false, false, false, false, false),
            GotoAction::default()
        );
        assert_eq!(
            gate.settle(
                WarpFrame {
                    index: 20,
                    in_stage: true,
                    ..WarpFrame::default()
                },
                |_| {
                    calls += 1;
                    Ok("stub")
                },
            )
            .action,
            WarpAction::Idle
        );
        assert_eq!(calls, 1);
    }

    /// The left divider and a floating window above it.
    fn splitter_and_window() -> (egui::LayerId, egui::LayerId) {
        (
            egui::LayerId::new(egui::Order::Foreground, egui::Id::new("split-left")),
            egui::LayerId::new(egui::Order::Foreground, egui::Id::new("help")),
        )
    }

    #[test]
    fn the_strip_alone_starts_a_drag() {
        let (splitter, _) = splitter_and_window();
        assert!(splitter_may_drag(Some(splitter), splitter, false));
        assert!(splitter_may_drag(Some(splitter), splitter, true));
    }

    #[test]
    fn a_window_over_the_strip_takes_the_pointer() {
        // Open Help or Preferences sits on the divider: the strip is under the
        // window, so neither a press nor a drag that already started may move
        // the panel behind it.
        let (splitter, window) = splitter_and_window();
        assert!(!splitter_may_drag(Some(window), splitter, false));
        assert!(!splitter_may_drag(Some(window), splitter, true));
    }

    #[test]
    fn a_drag_that_crossed_a_window_is_dropped() {
        // The same drag over the board and over the panel it borders keeps the
        // pointer, because both layers sit under the divider.
        let (splitter, window) = splitter_and_window();
        let board = egui::LayerId::new(egui::Order::Background, egui::Id::new("background"));
        let panel = egui::LayerId::new(egui::Order::Middle, egui::Id::new("layers"));
        assert!(splitter_may_drag(Some(board), splitter, true));
        assert!(splitter_may_drag(Some(panel), splitter, true));
        assert!(splitter_may_drag(None, splitter, true));
        // A frame with no drag may not start over either of them.
        assert!(!splitter_may_drag(Some(board), splitter, false));
        assert!(!splitter_may_drag(Some(panel), splitter, false));
        // And the window still wins once the pointer is over it again.
        assert!(!splitter_may_drag(Some(window), splitter, true));
    }
}
