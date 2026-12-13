use super::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// A harness holding the tab row state: one typed value and the count.
fn tab_row(state: (f64, u32)) -> Harness<'static, (f64, u32)> {
    Harness::new_ui_state(
        |ui, state: &mut (f64, u32)| {
            crate::Theme::Dark.apply(ui.ctx());
            let localizer = crate::test_support::english();
            let (value, count) = state;
            pair_row(ui, &localizer, Theme::Dark, "panel-tab", value, count);
        },
        state,
    )
}

/// Focus the n-th spin button and type into it, then settle the frames.
fn type_into(harness: &mut Harness<'_, (f64, u32)>, index: usize, text: &str) {
    {
        let node = harness
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .nth(index)
            .expect("the tab field is a spin button");
        node.focus();
    }
    harness.run();
    {
        let node = harness
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .nth(index)
            .expect("the tab field is a spin button");
        node.type_text(text);
    }
    harness.run();
}

#[test]
fn a_typed_tab_length_keeps_its_fraction() {
    let mut harness = tab_row((0.0, 2));
    harness.run();
    type_into(&mut harness, 0, "2.5");
    assert_eq!(harness.state().0, 2.5, "the tab length lost its fraction");
}

#[test]
fn a_typed_count_stays_a_whole_number() {
    let mut harness = tab_row((2.5, 0));
    harness.run();
    type_into(&mut harness, 1, "2.5");
    assert_eq!(harness.state().1, 2, "the count field is not an integer");
    assert_eq!(harness.state().0, 2.5, "the length beside it moved");
}

/// The state of one placed tab's field row and its history.
struct FieldProbe {
    spec: etcharion_ops::PanelSpec,
    tool: TabTool,
    history: etcharion_ops::History,
}

fn field_probe() -> FieldProbe {
    let mut spec = etcharion_ops::PanelSpec::default();
    spec.placed_tabs
        .push(etcharion_ops::Tab::default_at([10.0, 10.0]));
    FieldProbe {
        spec,
        tool: TabTool::default(),
        history: etcharion_ops::History::new(8),
    }
}

/// One tab length row with the commit gate the real fields use.
fn field_row(ui: &mut egui::Ui, state: &mut FieldProbe) {
    let localizer = crate::test_support::english();
    let before = state.spec.clone();
    let mut edit = crate::widgets::DragField::default();
    let response = length_row(
        ui,
        &localizer,
        Theme::Dark,
        "panel-tab-depth",
        &mut state.spec.placed_tabs[0].depth_mm,
        0.5,
        10.0,
    );
    edit.observe(&response);
    if let Some(before) = state.tool.field_edit_commit(&before, &edit)
        && before != state.spec
    {
        state.history.push(etcharion_ops::Commit::tabs(
            "edit tab",
            before,
            state.spec.clone(),
        ));
    }
}

fn field_harness() -> Harness<'static, FieldProbe> {
    Harness::new_ui_state(field_row, field_probe())
}

fn field_rect(harness: &Harness<'_, FieldProbe>) -> egui::Rect {
    harness
        .get_all_by_role(egui::accesskit::Role::SpinButton)
        .next()
        .expect("the tab length is a spin button")
        .rect()
}

fn focus_field(harness: &mut Harness<'_, FieldProbe>) {
    harness
        .get_all_by_role(egui::accesskit::Role::SpinButton)
        .next()
        .expect("the tab length is a spin button")
        .focus();
    harness.run();
}

#[test]
fn a_drag_across_frames_is_one_undo_step_and_lands_the_final_value() {
    let mut harness = field_harness();
    harness.run();
    let start = field_rect(&harness).center();
    harness.hover_at(start);
    harness.run();
    harness.drag_at(start);
    harness.run();
    for step in 1..=8 {
        harness.hover_at(start + egui::vec2(3.0 * step as f32, 0.0));
        harness.run();
    }
    harness.drop_at(start + egui::vec2(24.0, 0.0));
    harness.run();

    assert_eq!(
        harness.state().history.depth(),
        1,
        "the whole drag is one undo step"
    );
    assert!(
        harness.state().spec.placed_tabs[0].depth_mm > 2.0,
        "the release kept the live value: {}",
        harness.state().spec.placed_tabs[0].depth_mm
    );
    let state = harness.state_mut();
    assert_eq!(
        state
            .history
            .undo_tabs(&mut etcharion_model::Board::new(), &mut state.spec)
            .as_deref(),
        Some("edit tab")
    );
    assert_eq!(
        state.spec.placed_tabs[0].depth_mm, 2.0,
        "one undo returns the value the drag started from"
    );
}

#[test]
fn a_typed_value_is_one_step_and_an_arrow_key_is_another() {
    let mut harness = field_harness();
    harness.run();
    focus_field(&mut harness);
    harness
        .get_all_by_role(egui::accesskit::Role::SpinButton)
        .next()
        .expect("the tab length is a spin button")
        .type_text("2.5");
    harness.run();
    assert_eq!(harness.state().spec.placed_tabs[0].depth_mm, 2.5);
    assert_eq!(harness.state().history.depth(), 1, "one typed step");

    harness.key_press(egui::Key::ArrowUp);
    harness.run();
    assert!(
        harness.state().spec.placed_tabs[0].depth_mm > 2.5,
        "the arrow key moved the value"
    );
    assert_eq!(
        harness.state().history.depth(),
        2,
        "the key press is its own step"
    );
}

#[test]
fn the_bridge_count_row_shows_the_count_and_offers_no_field() {
    let mut harness = Harness::new_ui_state(
        |ui, count: &mut usize| {
            crate::Theme::Dark.apply(ui.ctx());
            let localizer = crate::test_support::english();
            readonly_count_row(ui, &localizer, Theme::Dark, "panel-bridges", *count);
        },
        16usize,
    );
    harness.run();
    assert!(
        harness.query_by_label("Bridges").is_some(),
        "the row names what it counts"
    );
    assert!(
        harness.query_by_label("16").is_some(),
        "the count is on screen"
    );
    assert_eq!(
        harness
            .query_all_by_role(egui::accesskit::Role::SpinButton)
            .count(),
        0,
        "the bridge row is read-only"
    );
}

#[test]
fn the_panel_reset_question_and_report_name_what_is_discarded() {
    let en = crate::test_support::english();
    assert_eq!(
        en.tr("panel-reset-confirm"),
        "Reset the panel? The specification, the built panel and both views are discarded."
    );
    let done = en.tr("panel-reset-done");
    for word in ["specification", "built panel", "both views"] {
        assert!(done.contains(word), "{done}");
    }
    let ru = Localizer::new("ru").expect("the test locale loads");
    assert!(ru.tr("panel-reset-confirm").contains("панель"));
    assert!(ru.tr("panel-reset-done").contains("панель"));
}
