//! Interface language: where the choice is stored and how it is swapped.
//!
//! Every string the shell draws comes through the localiser, so a language
//! change is one swap: no text is cached and nothing is rebuilt.

use super::*;

impl Shell {
    /// Switches the interface language and remembers the choice.
    pub(crate) fn set_language(&mut self, code: &str) {
        let Ok(localizer) = Localizer::new(code) else {
            return;
        };
        self.localizer = localizer;
        self.layout.language = code.to_owned();
    }
}

/// The stored language outlives the command line; the first run seeds it.
///
/// Returns the layout with the choice filled in and the localiser to draw with.
pub(crate) fn start(
    board: &mut Board,
    options: &ViewOptions,
    localizer: Localizer,
) -> (Layout, Localizer) {
    let mut layout = Shell::initial_layout(board, options);
    if layout.language.is_empty() {
        layout.language.clone_from(&options.language);
        return (layout, localizer);
    }
    match Localizer::new(&layout.language) {
        Ok(stored) => (layout, stored),
        Err(_) => (layout, localizer),
    }
}
