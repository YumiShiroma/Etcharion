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

/// Whether the built-in warp has to be backed up by a helper.
///
/// Only a Wayland session needs it, only when a warp was asked for, and only
/// when the pointer did not arrive: a compositor that honours the request must
/// not have a second process nudging the pointer to the same place.
#[must_use]
pub(crate) fn needs_helper(wayland: bool, requested: bool, arrived: bool) -> bool {
    wayland && requested && !arrived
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

/// Whether the layer under the pointer belongs to the interface.
///
/// The shell paints the board on the background layer and every panel, dock and
/// window as an `Area` above it, so the layer's order names its owner: anything
/// but `Background` is interface. `Context::is_pointer_over_egui` cannot answer
/// here: `App::ui` hands the whole window to a `CentralPanel`, which leaves the
/// root Ui no rectangle of its own, and every point then reads as "over egui" —
/// the board included.
#[must_use]
pub(crate) fn is_interface_layer(order: egui::Order) -> bool {
    order != egui::Order::Background
}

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

/// Whether a requested pointer warp may be issued.
///
/// All of these have to hold: a gesture armed it since the last load, a warp is
/// pending, the point it aims at is on the canvas, the pointer itself is over
/// the stage and over no interface layer, and the warm-up frames are past.
/// Nothing here asks the window system anything, so the decision is testable
/// without a viewport.
#[must_use]
pub(crate) fn should_warp(
    armed: bool,
    pending: bool,
    over_canvas: bool,
    in_stage: bool,
    over_panel: bool,
    frame_index: u64,
) -> bool {
    armed && pending && over_canvas && in_stage && !over_panel && frame_index >= WARP_WARMUP_FRAMES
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
    fn a_helper_is_only_needed_when_the_warp_was_refused() {
        // Wayland, asked, and the pointer did not arrive: ask the helper.
        assert!(needs_helper(true, true, false));
        // The same request honoured: no second process nudging the pointer.
        assert!(!needs_helper(true, true, true));
        // X11 or Windows move it themselves.
        assert!(!needs_helper(false, true, false));
        // Nothing was asked for.
        assert!(!needs_helper(true, false, false));
    }

    #[test]
    fn no_input_means_no_warp_in_the_first_frames() {
        // The owner starts the programme and does nothing: every frame asks for
        // a warp, and every frame must leave the pointer where it was.
        for frame in 0..WARP_WARMUP_FRAMES {
            assert!(
                !should_warp(false, true, true, true, false, frame),
                "frame {frame} warped without a gesture"
            );
        }
        assert!(!should_warp(false, true, true, true, false, 10_000));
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
            true,
            true,
            false,
            WARP_WARMUP_FRAMES - 1
        ));
        // Armed and past the warm-up, but the warp would land over a panel.
        assert!(!should_warp(
            true,
            true,
            false,
            true,
            false,
            WARP_WARMUP_FRAMES
        ));
        // Nothing was requested: arming a gesture does not move the pointer by
        // itself.
        assert!(!should_warp(
            true,
            false,
            true,
            true,
            false,
            WARP_WARMUP_FRAMES
        ));
        // The gesture, the request and the canvas: the warp may go.
        assert!(should_warp(
            true,
            true,
            true,
            true,
            false,
            WARP_WARMUP_FRAMES
        ));
    }

    #[test]
    fn a_pending_warp_is_dropped_while_the_pointer_is_over_a_panel() {
        // The request is armed and aims at the board, but the pointer itself
        // sits on the layer list: moving it would pull the cursor out from under
        // the click the owner is making there.
        assert!(!should_warp(
            true,
            true,
            true,
            true,
            true,
            WARP_WARMUP_FRAMES
        ));
        // Over no panel at all, but outside the stage rect the shell computed —
        // the top bar, a margin, another monitor: the pointer is not the
        // shell's to move either.
        assert!(!should_warp(
            true,
            true,
            true,
            false,
            false,
            WARP_WARMUP_FRAMES
        ));
    }

    #[test]
    fn a_warp_fires_only_over_the_stage_and_after_a_gesture() {
        // Armed by a gesture, pending, target on the canvas, pointer on the
        // stage and clear of every panel: the only combination that moves it.
        assert!(should_warp(
            true,
            true,
            true,
            true,
            false,
            WARP_WARMUP_FRAMES
        ));
        // The same frame without the gesture only looks at the request.
        assert!(!should_warp(
            false,
            true,
            true,
            true,
            false,
            WARP_WARMUP_FRAMES
        ));
    }

    #[test]
    fn only_the_background_layer_is_the_board() {
        // The board is painted on the background layer; every panel, dock,
        // window and tooltip is an `Area` above it.
        assert!(!is_interface_layer(egui::Order::Background));
        assert!(is_interface_layer(egui::Order::Middle));
        assert!(is_interface_layer(egui::Order::Foreground));
        assert!(is_interface_layer(egui::Order::Tooltip));
        assert!(is_interface_layer(egui::Order::Debug));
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
