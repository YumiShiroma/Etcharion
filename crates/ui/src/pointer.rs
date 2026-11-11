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

/// The helper commands that move the pointer to `at`, in the order tried.
///
/// The coordinates are output pixels: the entry is in points, and a virtual
/// pointer reports in the compositor's pixel space, so the caller scales them.
#[must_use]
pub(crate) fn helpers(at: [f32; 2]) -> Vec<(&'static str, Vec<String>)> {
    let x = format!("{:.0}", at[0]);
    let y = format!("{:.0}", at[1]);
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
pub(crate) fn warp(at: [f32; 2]) -> Result<&'static str, String> {
    let mut tried = Vec::new();
    for (program, args) in helpers(at) {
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
    fn the_helpers_get_the_point_in_pixels() {
        let commands = helpers([120.4, 88.6]);
        assert_eq!(commands[0].0, "wlrctl");
        assert_eq!(commands[0].1, ["pointer", "move", "120", "89"]);
        assert_eq!(commands[1].0, "ydotool");
        assert_eq!(commands[1].1, ["mousemove", "-a", "120", "89"]);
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
}
