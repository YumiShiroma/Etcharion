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

/// Two chips, `EN` and `RU`, returning the code the user picked.
///
/// Shared by the places that offer a switch, so they cannot disagree about the
/// labels or about which one is current.
pub(crate) fn language_chips(ui: &mut egui::Ui, current: &str) -> Option<&'static str> {
    let mut picked = None;
    for (code, label) in [("en", "EN"), ("ru", "RU")] {
        if ui.selectable_label(current == code, label).clicked() && current != code {
            picked = Some(code);
        }
    }
    picked
}

/// The stored language outlives the command line; the first run seeds it.
///
/// Returns the layout with the choice filled in and the localiser to draw with.
pub(crate) fn start(
    board: &mut Board,
    options: &ViewOptions,
    localizer: Localizer,
    privacy: &crate::privacy::Privacy,
) -> (Layout, Localizer) {
    let mut layout = Shell::initial_layout(board, options, privacy);
    let _ = crate::shell::apply_layout_colours(board, &layout);
    if layout.language.is_empty() {
        layout.language.clone_from(&options.language);
        return (layout, localizer);
    }
    match Localizer::new(&layout.language) {
        Ok(stored) => (layout, stored),
        Err(_) => (layout, localizer),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn the_chips_report_the_other_language() {
        let mut harness = Harness::new_ui_state(
            |ui, picked: &mut Option<&'static str>| {
                if let Some(code) = language_chips(ui, "en") {
                    *picked = Some(code);
                }
            },
            None,
        );
        harness.run();
        assert_eq!(*harness.state(), None, "nothing is picked on its own");

        harness.get_by_label("RU").click();
        harness.run();
        assert_eq!(*harness.state(), Some("ru"));
    }

    #[test]
    fn the_current_language_is_not_reported_again() {
        let mut harness = Harness::new_ui_state(
            |ui, picked: &mut Option<&'static str>| {
                if let Some(code) = language_chips(ui, "ru") {
                    *picked = Some(code);
                }
            },
            None,
        );
        harness.run();
        harness.get_by_label("RU").click();
        harness.run();
        assert_eq!(*harness.state(), None, "the chip is already selected");
    }
}
