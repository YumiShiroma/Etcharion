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

/// Whether a requested pointer warp may be issued.
///
/// All four have to hold: a gesture armed it since the last load, a warp is
/// pending, the point it aims at is on the canvas rather than over a panel, and
/// the warm-up frames are past. Nothing here asks the window system anything, so
/// the decision is testable without a viewport.
#[must_use]
pub(crate) fn should_warp(armed: bool, pending: bool, over_canvas: bool, frame_index: u64) -> bool {
    armed && pending && over_canvas && frame_index >= WARP_WARMUP_FRAMES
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
                !should_warp(false, true, true, frame),
                "frame {frame} warped without a gesture"
            );
        }
        assert!(!should_warp(false, true, true, 10_000));
    }

    #[test]
    fn a_gesture_may_warp_only_over_the_canvas_and_after_the_warm_up() {
        // Armed and pending, but the window is still settling.
        assert!(!should_warp(true, true, true, WARP_WARMUP_FRAMES - 1));
        // Armed and past the warm-up, but the warp would land over a panel.
        assert!(!should_warp(true, true, false, WARP_WARMUP_FRAMES));
        // Nothing was requested: arming a gesture does not move the pointer by
        // itself.
        assert!(!should_warp(true, false, true, WARP_WARMUP_FRAMES));
        // The gesture, the request and the canvas: the warp may go.
        assert!(should_warp(true, true, true, WARP_WARMUP_FRAMES));
    }
}
