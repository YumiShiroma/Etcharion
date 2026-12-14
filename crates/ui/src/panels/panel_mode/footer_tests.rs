//! The footer's tests: the build label and the Reset question's fit.
//!
//! Kept beside `footer.rs` and compiled as its `tests` module, so the label
//! keys and the question stay private while still drawn through egui without a
//! shell or a GPU.

use super::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

#[test]
fn the_primary_button_rebuilds_once_a_panel_exists() {
    // The rule is the panel, not the settings: the button never compares the
    // specification with the build, so an untouched spec still says Rebuild.
    let fresh = PanelBuild::default();
    assert_eq!(
        build_action_key(&fresh),
        "action-build-panel",
        "before a build there is nothing to rebuild"
    );
    let built = PanelBuild {
        summary: Some(etcharion_ops::PanelSummary::default()),
        metrics: None,
    };
    assert_eq!(
        build_action_key(&built),
        "action-rebuild-panel",
        "a built panel is rebuilt, changed settings or not"
    );
    // Reset drops the build, and the label goes back with it.
    assert_eq!(
        build_action_key(&PanelBuild::default()),
        "action-build-panel",
        "Reset leaves nothing to rebuild"
    );
    let en = crate::test_support::english();
    assert_eq!(en.tr("action-build-panel"), "Build panel");
    assert_eq!(en.tr("action-rebuild-panel"), "Rebuild panel");
    let ru = Localizer::new("ru").expect("the test locale loads");
    assert_eq!(ru.tr("action-rebuild-panel"), "Пересобрать панель");
}

/// The Reset question drawn on its own, as the footer draws it.
fn draw_reset_question(ui: &mut egui::Ui, _: &mut ()) {
    crate::Theme::Dark.apply(ui.ctx());
    let localizer = crate::test_support::english();
    reset_question(ui, &localizer, Theme::Dark);
}

#[test]
fn the_reset_question_fits_both_answers_in_a_narrow_panel() {
    // The sentence and both buttons used to share one row, and the second
    // button ran past the panel's edge at its minimum width.
    let mut harness = Harness::builder()
        .with_size([220.0, 180.0])
        .build_ui_state(draw_reset_question, ());
    harness.run();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(220.0, 180.0));
    let reset = harness.get_by_label("Reset").rect();
    let cancel = harness.get_by_label("Cancel").rect();
    assert!(
        bounds.contains_rect(reset),
        "Reset is cut off: {reset:?} outside {bounds:?}"
    );
    assert!(
        bounds.contains_rect(cancel),
        "Cancel is cut off: {cancel:?} outside {bounds:?}"
    );
    assert!(
        !reset.intersects(cancel),
        "the two answers overlap: {reset:?} and {cancel:?}"
    );
    let sentence = harness
        .get_by_label(
            "Reset the panel? The specification, the built panel and both views are discarded.",
        )
        .rect();
    assert!(
        sentence.bottom() <= reset.top(),
        "the sentence is not above the answers: {sentence:?} vs {reset:?}"
    );
}
