//! The verbose pointer trace, off unless `ETCHARION_POINTER_LOG=1`.
//!
//! The trace answers one question a screenshot cannot: what the window system
//! reported and what this process asked for, frame by frame. It writes to the
//! startup log, which is truncated at each launch, and it never rate-limits:
//! a diagnosis session is short and the log describes that launch alone.
//!
//! `ETCHARION_NO_POINTER_WARP=1` is the hard switch beside it. It refuses every
//! warp path — the gate, the portable viewport command and the helper — so a
//! run with it set proves whether a moving pointer survives this process being
//! out of the picture. Both variables are diagnostics: unset, neither changes
//! what the interface does.

use eframe::egui;

use crate::startup;

/// Whether an environment value switches a diagnostic on.
///
/// `1` is the documented spelling; `true`, `yes` and `on` are accepted because
/// a shell user reaches for them, and a leading or trailing space is ignored.
#[must_use]
pub(crate) fn flag(value: Option<&str>) -> bool {
    value.is_some_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

/// Whether the per-frame pointer trace is on.
#[must_use]
pub(crate) fn pointer_log_enabled() -> bool {
    flag(std::env::var("ETCHARION_POINTER_LOG").ok().as_deref())
}

/// Whether every pointer warp is switched off for this launch.
#[must_use]
pub(crate) fn no_pointer_warp() -> bool {
    flag(std::env::var("ETCHARION_NO_POINTER_WARP").ok().as_deref())
}

/// Writes the two diagnostic switches to the startup log at launch.
pub(crate) fn announce() {
    if pointer_log_enabled() {
        startup::note("pointer: verbose trace enabled by ETCHARION_POINTER_LOG");
    }
    if no_pointer_warp() {
        startup::note("pointer: every warp disabled by ETCHARION_NO_POINTER_WARP");
    }
}

/// Records a `ViewportCommand::CursorPosition` that is about to be sent.
///
/// `source` names the decision that asked for it, so the log distinguishes a
/// warp this process sent from a pointer movement it merely observed.
pub(crate) fn note_cursor_command(source: &str, target: [f32; 2]) {
    if pointer_log_enabled() {
        startup::note(&format!(
            "pointer: send CursorPosition ({:.1}, {:.1}) from {source}",
            target[0], target[1],
        ));
    }
}

/// The last point the trace saw, so a line can carry the frame's delta.
#[derive(Clone, Debug, Default)]
pub(crate) struct Trace {
    last: Option<[f32; 2]>,
}

impl Trace {
    /// The movement since the previous traced frame, and remembers this one.
    ///
    /// A frame with no pointer resets the memory: the first frame after the
    /// pointer returns has no delta rather than a jump from where it left.
    pub(crate) fn delta(&mut self, pointer: Option<[f32; 2]>) -> Option<[f32; 2]> {
        let delta = match (self.last, pointer) {
            (Some(previous), Some(current)) => {
                Some([current[0] - previous[0], current[1] - previous[1]])
            }
            _ => None,
        };
        self.last = pointer;
        delta
    }
}

/// A name for the layer under the pointer, for the trace.
///
/// The areas are created with literals, so their ids are comparable even in a
/// release build, where `Id`'s `Debug` prints a hash rather than the source.
/// Anything not in this list (a window, a tooltip) keeps the debug spelling,
/// which is enough to say that the pointer left the panels.
#[must_use]
pub(crate) fn layer_name(id: egui::Id) -> String {
    if id == egui::Id::NULL {
        return "background".to_owned();
    }
    const AREAS: &[&str] = &[
        "layers",
        "coords",
        "cursor",
        "inspector",
        "table",
        "topbar",
        "toolbar",
        "tool-strip",
        "split-left",
        "split-right",
        "palette",
        "stencil-paste-dialog",
        "gpu-lost",
    ];
    for name in AREAS {
        if id == egui::Id::new(name) {
            return (*name).to_owned();
        }
    }
    format!("{id:?}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_diagnostic_switches_parse_the_documented_spelling() {
        assert!(flag(Some("1")));
        assert!(flag(Some(" 1 ")));
        assert!(flag(Some("true")));
        assert!(flag(Some("ON")));
        assert!(!flag(Some("0")));
        assert!(!flag(Some("false")));
        assert!(!flag(Some("")));
        assert!(!flag(None));
    }

    #[test]
    fn the_trace_reports_the_delta_between_consecutive_points() {
        let mut trace = Trace::default();
        assert_eq!(trace.delta(Some([10.0, 20.0])), None);
        assert_eq!(trace.delta(Some([13.0, 18.0])), Some([3.0, -2.0]));
        assert_eq!(trace.delta(None), None);
        assert_eq!(
            trace.delta(Some([1.0, 2.0])),
            None,
            "a returning pointer has no jump from where it left"
        );
    }

    #[test]
    fn the_trace_names_the_panels_it_knows() {
        assert_eq!(layer_name(egui::Id::new("layers")), "layers");
        assert_eq!(layer_name(egui::Id::new("table")), "table");
        assert_eq!(layer_name(egui::Id::NULL), "background");
    }
}
