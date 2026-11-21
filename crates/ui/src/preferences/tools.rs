//! Tools: the ribbon editor, one arrangement per mode.
//!
//! The editable state moved to [`super::ribbon_editor`] when the ribbon became
//! a pair of panes; this page is the entry point the Preferences dispatcher
//! calls.

use super::*;

impl Shell {
    /// The ribbon's two panes for the active mode.
    pub(super) fn preferences_ribbon(&mut self, ui: &mut egui::Ui) {
        self.ribbon_editor(ui);
    }
}
