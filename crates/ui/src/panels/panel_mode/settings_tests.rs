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

/// Every text one frame painted, in paint order.
fn painted_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(text) => out.push(text.galley.job.text.clone()),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// One step's header, as the panel draws it.
fn draw_header(ui: &mut egui::Ui, state: &mut (bool, bool)) {
    crate::Theme::Dark.apply(ui.ctx());
    let (done, open) = *state;
    step_header(ui, Theme::Dark, 1, "Array", "2×2 · gap 5", done, open);
}

#[test]
fn a_step_keeps_its_number_when_it_is_done_and_when_it_is_folded() {
    // The badge used to swap its number for a tick, which at this size read as
    // a green square: the number must survive every state.
    for (done, open) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut harness = Harness::new_ui_state(draw_header, (done, open));
        harness.run();
        let texts = painted_texts(&harness.output().shapes);
        assert!(
            texts.iter().any(|text| text == "1"),
            "done {done}, open {open}: the step number is gone: {texts:?}"
        );
        assert_eq!(
            texts.iter().any(|text| text == "✓"),
            done,
            "done {done}, open {open}: the tick does not follow the state: {texts:?}"
        );
    }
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

/// The inner-rail rows with the transition the array step applies.
#[derive(Default)]
struct RingProbe {
    spec: etcharion_ops::PanelSpec,
    notice: Option<&'static str>,
}

/// The two rows, wired exactly as the array step wires them.
fn ring_rows(ui: &mut egui::Ui, state: &mut RingProbe) {
    crate::Theme::Dark.apply(ui.ctx());
    let localizer = crate::test_support::english();
    if let Some(picked) = inner_rails_row(ui, &localizer, Theme::Dark, state.spec.inner_rails) {
        state.notice = pick_inner_rails(&mut state.spec, picked);
    }
    if state.spec.inner_rails.enabled() {
        inner_rail_row(ui, &localizer, Theme::Dark, &mut state.spec.inner_rail_mm);
    }
}

fn ring_harness() -> Harness<'static, RingProbe> {
    Harness::new_ui_state(ring_rows, RingProbe::default())
}

#[test]
fn picking_a_ring_mode_sets_it_and_brings_the_five_millimetre_width() {
    let mut harness = ring_harness();
    harness.run();
    assert_eq!(
        harness.state().spec.inner_rails,
        InnerRails::None,
        "the old geometry is the default"
    );
    assert_eq!(
        harness
            .query_all_by_role(egui::accesskit::Role::SpinButton)
            .count(),
        0,
        "no width row while the ring is off"
    );

    harness.get_by_label("Columns").click();
    harness.run();
    let state = harness.state();
    assert_eq!(state.spec.inner_rails, InnerRails::Columns);
    assert_eq!(state.spec.inner_rail_mm, 5.0, "a first pick brings 5 mm");
    assert_eq!(
        state.spec.tabs_per_edge, 2,
        "the ring needs bridges to hold the boards"
    );
    assert_eq!(state.spec.attachment, FrameAttachment::Tabs);
    assert_eq!(
        state.notice,
        Some("status-inner-rails-tabs-array"),
        "the status line has to say both changed"
    );
    assert_eq!(
        harness
            .query_all_by_role(egui::accesskit::Role::SpinButton)
            .count(),
        1,
        "the width row appeared with the mode"
    );
}

#[test]
fn a_width_already_set_survives_the_next_pick() {
    let probe = RingProbe {
        spec: etcharion_ops::PanelSpec {
            inner_rail_mm: 7.5,
            ..etcharion_ops::PanelSpec::default()
        },
        notice: None,
    };
    let mut harness = Harness::new_ui_state(ring_rows, probe);
    harness.run();
    harness.get_by_label("Rows").click();
    harness.run();
    assert_eq!(harness.state().spec.inner_rail_mm, 7.5);
    assert_eq!(harness.state().spec.inner_rails, InnerRails::Rows);
}

#[test]
fn picking_a_scored_frame_clears_the_ring() {
    let mut harness = ring_harness();
    harness.run();
    harness.get_by_label("Cross").click();
    harness.run();
    assert!(harness.state().spec.inner_rails.enabled());
    let probe = harness.state_mut();
    probe.notice = pick_attachment(&mut probe.spec, FrameAttachment::VCut);
    assert_eq!(probe.spec.inner_rails, InnerRails::None);
    assert_eq!(probe.spec.attachment, FrameAttachment::VCut);
    assert_eq!(probe.notice, Some("status-inner-rails-cleared"));
    // A scored pick with no ring on says nothing and changes nothing else.
    let probe = harness.state_mut();
    probe.notice = pick_attachment(&mut probe.spec, FrameAttachment::Mixed);
    assert_eq!(probe.notice, None);
    assert_eq!(probe.spec.attachment, FrameAttachment::Mixed);
}

#[test]
fn a_pick_under_the_tabs_frame_keeps_the_attachment_and_the_status_quiet() {
    let mut probe = RingProbe {
        spec: etcharion_ops::PanelSpec {
            attachment: FrameAttachment::Tabs,
            ..etcharion_ops::PanelSpec::default()
        },
        notice: None,
    };
    assert_eq!(pick_inner_rails(&mut probe.spec, InnerRails::Rows), None);
    assert_eq!(probe.spec.attachment, FrameAttachment::Tabs);
    assert_eq!(probe.spec.inner_rail_mm, 5.0);
    assert_eq!(
        probe.spec.tabs_per_edge, 2,
        "no array would hold the boards"
    );
    // Turning the ring off is not a switch either.
    assert_eq!(pick_inner_rails(&mut probe.spec, InnerRails::None), None);
    assert_eq!(probe.spec.inner_rails, InnerRails::None);
}

#[test]
fn a_tabs_per_edge_already_set_survives_the_ring_pick() {
    let mut probe = RingProbe {
        spec: etcharion_ops::PanelSpec {
            tabs_per_edge: 3,
            ..etcharion_ops::PanelSpec::default()
        },
        notice: None,
    };
    let notice = pick_inner_rails(&mut probe.spec, InnerRails::Rows);
    assert_eq!(probe.spec.tabs_per_edge, 3, "the owner's count is kept");
    assert_eq!(notice, Some("status-inner-rails-tabs"));
}

/// The sample board's outline: a 61.2 × 64.2 box with a bay and four lugs.
fn sample_board() -> etcharion_model::Board {
    use etcharion_model::{Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};
    let at = |x: f64, y: f64| Point::new(Nm::from_mm(x), Nm::from_mm(y));
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    border.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            at(0.0, 0.0),
            at(6.0, 0.0),
            at(6.0, 3.38),
            at(54.0, 3.38),
            at(54.0, 0.0),
            at(61.2, 0.0),
            at(61.2, 6.0),
            at(56.89, 6.0),
            at(56.89, 58.2),
            at(61.2, 58.2),
            at(61.2, 64.2),
            at(54.0, 64.2),
            at(54.0, 60.52),
            at(6.0, 60.52),
            at(6.0, 64.2),
            at(0.0, 64.2),
            at(0.0, 58.2),
            at(3.32, 58.2),
            at(14.42, 56.21),
            at(14.42, 40.42),
            at(3.32, 40.42),
            at(3.32, 6.0),
            at(0.0, 6.0),
            at(0.0, 0.0),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(border);
    board
}

#[test]
fn the_ring_hand_off_hands_the_build_an_array_of_bridges() {
    // A fresh V-cut panel with no tabs per edge: the pick alone has to leave a
    // specification whose build holds every board.
    let mut spec = etcharion_ops::PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 5.0,
        rail_mm: 5.0,
        ..etcharion_ops::PanelSpec::default()
    };
    assert_eq!(spec.attachment, FrameAttachment::VCut);
    assert_eq!(spec.tabs_per_edge, 0);
    let notice = pick_inner_rails(&mut spec, InnerRails::Cross);
    assert_eq!(notice, Some("status-inner-rails-tabs-array"));
    spec.inner_rail_mm = 2.0;
    let (_, summary) = etcharion_ops::panelize(&sample_board(), &spec).expect("the built panel");
    assert_eq!(
        summary.tabs, 28,
        "the ring mode with two tabs per edge places the array's bridges"
    );
}

#[test]
fn the_primary_button_rebuilds_only_after_the_settings_move() {
    let mut spec = etcharion_ops::PanelSpec::default();
    assert_eq!(
        build_action_key(spec_changed(None, &spec)),
        "action-build-panel",
        "before a build there is nothing to rebuild"
    );
    let built = spec.clone();
    assert_eq!(
        build_action_key(spec_changed(Some(&built), &spec)),
        "action-build-panel",
        "an unchanged specification builds nothing anew"
    );
    spec.gap_mm += 2.0;
    assert_eq!(
        build_action_key(spec_changed(Some(&built), &spec)),
        "action-rebuild-panel"
    );
    spec.gap_mm -= 2.0;
    assert_eq!(
        build_action_key(spec_changed(Some(&built), &spec)),
        "action-build-panel",
        "a change put back is no change"
    );
    let en = crate::test_support::english();
    assert_eq!(en.tr("action-build-panel"), "Build panel");
    assert_eq!(en.tr("action-rebuild-panel"), "Rebuild panel");
    let ru = Localizer::new("ru").expect("the test locale loads");
    assert_eq!(ru.tr("action-rebuild-panel"), "Пересобрать панель");
}

#[test]
fn a_width_above_the_build_limit_is_clamped_in_the_field() {
    // The grid clamps at 20; a field that accepted 25 would print a width the
    // panel does not get.
    let probe = RingProbe {
        spec: etcharion_ops::PanelSpec {
            inner_rails: InnerRails::Cross,
            inner_rail_mm: 5.0,
            attachment: FrameAttachment::Tabs,
            ..etcharion_ops::PanelSpec::default()
        },
        notice: None,
    };
    let mut harness = Harness::new_ui_state(ring_rows, probe);
    harness.run();
    {
        let node = harness
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .next()
            .expect("the inner rail is a spin button");
        node.focus();
    }
    harness.run();
    {
        let node = harness
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .next()
            .expect("the inner rail is a spin button");
        node.type_text("25");
    }
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().spec.inner_rail_mm,
        etcharion_ops::MAX_INNER_RAIL_MM,
        "25 mm is more than the build takes"
    );
}

#[test]
fn the_inner_rail_strings_exist_in_both_languages() {
    let en = crate::test_support::english();
    assert_eq!(en.tr("panel-inner-rails"), "Inner rails");
    assert_eq!(en.tr("panel-inner-rail"), "Inner rail");
    for key in [
        "panel-inner-rails-none",
        "panel-inner-rails-columns",
        "panel-inner-rails-rows",
        "panel-inner-rails-cross",
    ] {
        assert!(!en.tr(key).starts_with('⟦'), "{key} is missing");
    }
    let tag = en.tr("panel-inner-rail-summary");
    assert!(tag.contains("inner"), "{tag}");
    assert!(en.tr("status-inner-rails-tabs").ends_with('.'));
    assert!(en.tr("status-inner-rails-tabs-array").ends_with('.'));
    assert!(en.tr("status-inner-rails-cleared").ends_with('.'));
    let ru = Localizer::new("ru").expect("the test locale loads");
    for key in [
        "panel-inner-rails",
        "panel-inner-rails-none",
        "panel-inner-rails-columns",
        "panel-inner-rails-rows",
        "panel-inner-rails-cross",
        "panel-inner-rail",
        "panel-inner-rail-summary",
        "status-inner-rails-tabs",
        "status-inner-rails-tabs-array",
        "status-inner-rails-cleared",
    ] {
        assert!(!ru.tr(key).starts_with('⟦'), "{key} is missing in ru");
    }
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
