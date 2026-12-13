use super::*;
use etcharion_model::Board;
use etcharion_ops::snap_tab;

fn spec() -> PanelSpec {
    PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 3.0,
        rail_mm: 5.0,
        rail_gap_mm: 2.0,
        attachment: etcharion_ops::FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 1,
        tab_holes: 3,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    }
}

fn channels() -> Vec<Channel> {
    etcharion_ops::channels(
        &spec(),
        &etcharion_ops::measure_panel(&board(), &spec()).unwrap(),
    )
}

/// The shell's drag landing: snap the tab the drag started from.
fn land(tool: &mut TabTool, spec: &mut PanelSpec, channels: &[Channel], at: [f64; 2]) {
    let landed = tool
        .dragging_tab()
        .and_then(|original| snap_tab(&original, at, channels));
    tool.land_drag(spec, landed);
}

fn board() -> Board {
    let mut layer = etcharion_model::Layer::new(
        "F.CU",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    layer.add_object(
        etcharion_model::ObjectKind::Trace,
        0,
        etcharion_model::Nm::new(200_000),
        &[
            etcharion_model::Point::new(etcharion_model::Nm::ZERO, etcharion_model::Nm::ZERO),
            etcharion_model::Point::new(
                etcharion_model::Nm::new(20_000_000),
                etcharion_model::Nm::new(10_000_000),
            ),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

fn generated() -> Vec<GeneratedTab> {
    let metrics = etcharion_ops::measure_panel(&board(), &spec()).unwrap();
    etcharion_ops::generated_tabs(&spec(), &metrics)
}

fn staged_at(tool: &mut TabTool, at: [f64; 2]) {
    assert!(
        tool.stage(&spec(), &channels(), at),
        "a channel is under the click"
    );
}

#[test]
fn every_tool_arms_over_an_empty_set_and_an_untouched_specification() {
    let spec = spec();
    let before = serde_json::to_vec(&spec).unwrap();
    for tool in PanelTool::ALL {
        let mut tabs = TabTool {
            selected: Some(TabSelection::Placed(0)),
            ..TabTool::default()
        };
        tabs.staged.push(Tab::default_at([1.0, 2.0]));
        tabs.arm_tool(tool);
        assert_eq!(tabs.armed_tool(), Some(tool));
        assert_eq!(tabs.pick_count(), 0, "{tool:?} kept a stale pick");
        assert_eq!(tabs.selected, None, "{tool:?} kept a stale tab");
        assert_eq!(
            serde_json::to_vec(&spec).unwrap(),
            before,
            "{tool:?} changed the specification on arming"
        );
    }
}

#[test]
fn a_second_click_drops_a_staged_tab_before_anything_is_committed() {
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    staged_at(&mut tool, [28.5, 20.0]);
    assert_eq!(tool.pick_count(), 1);
    assert!(tool.stage(&spec(), &channels(), [28.5, 20.0]));
    assert_eq!(tool.pick_count(), 0, "the second click takes it back out");
    assert!(tool.staged().is_empty());
}

#[test]
fn a_point_pick_and_a_box_pick_add_the_right_tabs() {
    let mut spec = spec();
    spec.placed_tabs = vec![Tab::default_at([10.0, 10.0]), Tab::default_at([20.0, 10.0])];
    let generated = generated();
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Select);
    assert!(tool.pick_toggle(&spec, &generated, [10.2, 10.1]));
    assert_eq!(tool.pick_count(), 1);
    assert_eq!(tool.selected, Some(TabSelection::Placed(0)));

    let added = tool.pick_box(&spec, &generated, [9.0, 9.0], [21.0, 11.0]);
    assert_eq!(added, 1, "the box adds the second placed tab only");
    assert_eq!(tool.pick_count(), 2);
    assert!(tool.picked.contains(&TabSelection::Placed(1)));
}

#[test]
fn point_picks_add_several_derived_bridges() {
    let generated = generated();
    assert!(generated.len() >= 2, "the fixture has bridges");
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Delete);
    for bridge in generated.iter().take(2) {
        assert!(
            tool.pick_toggle(&spec(), &generated, bridge.tab.at),
            "the bridge is under its own centre"
        );
    }
    assert_eq!(tool.pick_count(), 2);
}

#[test]
fn a_box_pick_reaches_derived_bridges_by_their_key() {
    let generated = generated();
    let bridge = &generated[0];
    let at = bridge.tab.at;
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Delete);
    let added = tool.pick_box(
        &spec(),
        &generated,
        [at[0] - 2.0, at[1] - 2.0],
        [at[0] + 2.0, at[1] + 2.0],
    );
    assert_eq!(added, 1);
    assert_eq!(tool.selected, Some(TabSelection::Generated(bridge.key)));
}

#[test]
fn a_confirmation_places_every_staged_tab_in_one_step() {
    let mut spec = spec();
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    staged_at(&mut tool, [28.5, 20.0]);
    staged_at(&mut tool, [28.5, 22.0]);
    assert_eq!(
        spec.placed_tabs.len(),
        0,
        "nothing lands before the confirm"
    );
    assert!(tool.confirm(&mut spec, &mut history));
    assert_eq!(spec.placed_tabs.len(), 2);
    assert_eq!(history.depth(), 1, "the staged set is one undo step");
    assert!(tool.take_rebuild(), "the panel rebuilds once");
    assert!(!tool.take_rebuild(), "and only once");
    assert_eq!(tool.armed_tool(), None);
}

#[test]
fn rotate_applies_to_the_picked_set_in_one_step() {
    let mut spec = spec();
    spec.placed_tabs = vec![
        Tab::default_at([10.0, 10.0]),
        Tab::default_at([20.0, 10.0]),
        Tab::default_at([30.0, 10.0]),
    ];
    let generated = generated();
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Rotate);
    assert!(tool.pick_toggle(&spec, &generated, [10.2, 10.1]));
    tool.pick_box(&spec, &generated, [9.0, 9.0], [21.0, 11.0]);
    assert_eq!(tool.pick_count(), 2);
    assert!(tool.confirm(&mut spec, &mut history));
    assert_eq!(spec.placed_tabs[0].angle_deg, 90.0);
    assert_eq!(spec.placed_tabs[1].angle_deg, 90.0);
    assert_eq!(spec.placed_tabs[2].angle_deg, 0.0, "an unpicked tab stays");
    assert_eq!(history.depth(), 1, "both turns are one undo step");
    assert_eq!(tool.changed_count(), 2, "the report counts both tabs");
    assert!(tool.take_rebuild(), "the whole set rebuilds once");
    assert!(!tool.take_rebuild(), "and not twice");
    assert_eq!(
        history.undo_tabs(&mut Board::new(), &mut spec).as_deref(),
        Some("rotate tabs")
    );
    assert!(spec.placed_tabs.iter().all(|tab| tab.angle_deg == 0.0));
}

#[test]
fn delete_applies_to_the_picked_set_including_generated_bridges() {
    let mut spec = spec();
    spec.placed_tabs = vec![Tab::default_at([10.0, 10.0]), Tab::default_at([20.0, 10.0])];
    let generated = generated();
    assert!(!generated.is_empty(), "the test panel derives bridges");
    let key = generated[0].key;
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Delete);
    assert!(tool.pick_toggle(&spec, &generated, [10.1, 10.0]));
    tool.pick_box(&spec, &generated, [18.0, 9.0], [22.0, 11.0]);
    let at = generated[0].tab.at;
    tool.pick_box(
        &spec,
        &generated,
        [at[0] - 2.0, at[1] - 2.0],
        [at[0] + 2.0, at[1] + 2.0],
    );
    assert!(tool.picked.contains(&TabSelection::Generated(key)));
    assert!(tool.confirm(&mut spec, &mut history));
    assert!(spec.placed_tabs.is_empty(), "both placed tabs went");
    assert_eq!(spec.suppressed_tabs, vec![key]);
    assert_eq!(history.depth(), 1, "one undo step for the whole set");
    assert_eq!(
        tool.changed_count(),
        3,
        "two placed tabs and one suppressed bridge were changed"
    );
    assert!(tool.take_rebuild(), "the whole set rebuilds once");
    assert!(!tool.take_rebuild(), "and not twice");
    assert_eq!(
        history.undo_tabs(&mut Board::new(), &mut spec).as_deref(),
        Some("delete tabs")
    );
    assert_eq!(spec.placed_tabs.len(), 2);
    assert!(spec.suppressed_tabs.is_empty());
}

#[test]
fn esc_leaves_the_specification_byte_identical() {
    let mut spec = spec();
    let channels = channels();
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    tool.stage(&spec, &channels, [28.5, 20.0]);
    let before = serde_json::to_vec(&spec).unwrap();
    tool.cancel(&mut spec);
    assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
    assert!(tool.staged().is_empty());
    assert_eq!(tool.armed_tool(), None);
}

#[test]
fn a_placement_within_two_millimetres_snaps_across_the_channel() {
    let channels = channels();
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    assert!(tool.stage(&spec(), &channels, [30.0, 22.0]));
    let tab = tool.staged()[0];
    assert_eq!(tab.at, [28.5, 22.0], "1.5 mm off lands on the channel");
    assert_eq!(tab.depth_mm, 3.0, "the depth is the gap");
    assert_eq!(tab.width_mm, 3.0, "the template width survives");
    assert_eq!(tab.angle_deg, 90.0, "the long axis runs along the seam");
    assert_eq!(tab.rows, etcharion_ops::TabRows::Both);
}

#[test]
fn a_placement_takes_its_holes_and_width_from_the_specification() {
    let channels = channels();
    for (holes, width) in [(5, 4.5), (3, 3.0)] {
        let mut spec = spec();
        spec.tab_holes = holes;
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Place);
        assert!(tool.stage(&spec, &channels, [28.5, 20.0]));
        let tab = tool.staged()[0];
        assert_eq!(tab.holes, holes, "{holes} holes requested");
        assert_eq!(tab.width_mm, width, "the row's computed width");
        assert_eq!(
            etcharion_ops::tab_hole_centres(&tab).len(),
            holes as usize * 2,
            "two rows of {holes} holes"
        );
    }
}

#[test]
fn changing_the_hole_setting_changes_only_tabs_staged_afterwards() {
    let channels = channels();
    let mut spec = spec();
    spec.tab_holes = 5;
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    assert!(tool.stage(&spec, &channels, [28.5, 20.0]));
    let first = tool.staged()[0];
    assert_eq!(first.holes, 5);
    assert_eq!(first.width_mm, 4.5);

    spec.tab_holes = 3;
    assert!(tool.stage(&spec, &channels, [28.5, 24.0]));
    let second = tool.staged()[1];
    assert_eq!(second.holes, 3);
    assert_eq!(second.width_mm, 3.0);
    assert_eq!(tool.staged()[0], first, "the earlier tab keeps its own row");
}

#[test]
fn a_placement_further_than_two_millimetres_stages_nothing() {
    let channels = channels();
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    assert!(!tool.stage(&spec(), &channels, [32.0, 25.0]));
    assert!(tool.staged().is_empty());
}

#[test]
fn a_box_stages_one_tab_on_every_cut_line_it_crosses() {
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    assert!(tool.stage_box(&spec(), &channels(), [0.0, 0.0], [60.0, 40.0]));
    assert!(tool.pick_count() >= 2, "the box crossed several channels");
    let placed = tool.staged().to_vec();
    assert!(
        placed
            .windows(2)
            .all(|pair| !same_place(&pair[0], &pair[1])),
        "no channel is staged twice"
    );
}

#[test]
fn a_drag_outside_the_snap_reverts_and_a_snapped_one_keeps_a_ghost() {
    let mut spec = spec();
    let channels = channels();
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    tool.stage(&spec, &channels, [28.5, 20.0]);
    tool.confirm(&mut spec, &mut history);
    tool.arm_tool(PanelTool::Select);
    tool.selected = Some(TabSelection::Placed(0));
    let placed = spec.placed_tabs[0];
    tool.begin_drag(&spec);
    land(&mut tool, &mut spec, &channels, [33.0, 26.0]);
    assert_eq!(spec.placed_tabs[0], placed, "outside the snap it reverts");
    assert_eq!(tool.ghost(), None);
    land(&mut tool, &mut spec, &channels, [28.5, 22.0]);
    let ghost = tool.ghost().expect("the snapped target is drawn dashed");
    assert_eq!(ghost.at, [28.5, 22.0]);
    assert!(tool.finish_drag(&spec, &mut history), "the snap is a move");
    assert!(tool.ghost().is_none(), "the ghost goes on release");
    assert_eq!(spec.placed_tabs[0].at, [28.5, 22.0]);
}

#[test]
fn cancelling_a_drag_puts_the_tab_back() {
    let mut spec = spec();
    let channels = channels();
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    tool.stage(&spec, &channels, [28.5, 20.0]);
    tool.confirm(&mut spec, &mut history);
    tool.arm_tool(PanelTool::Select);
    tool.selected = Some(TabSelection::Placed(0));
    let before = serde_json::to_vec(&spec).unwrap();
    tool.begin_drag(&spec);
    land(&mut tool, &mut spec, &channels, [28.5, 22.0]);
    assert_ne!(serde_json::to_vec(&spec).unwrap(), before);
    assert!(tool.cancel(&mut spec));
    assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
}

#[test]
fn a_press_on_an_unselected_tab_selects_it_and_arms_the_drag() {
    // The first press used to only select, so the owner had to release and
    // press again before the tab would follow the pointer. One gesture now
    // selects, arms and moves it, and the release is still one step.
    let mut spec = spec();
    let channels = channels();
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    tool.stage(&spec, &channels, [28.5, 20.0]);
    tool.confirm(&mut spec, &mut history);
    tool.arm_tool(PanelTool::Select);
    assert_eq!(tool.selected, None, "the tool starts over an empty pick");

    let origin = spec.placed_tabs[0].at;
    assert!(tool.begin_drag_at(&spec, &generated(), origin));
    assert_eq!(tool.selected, Some(TabSelection::Placed(0)));
    assert!(tool.dragging(), "the same press armed the drag");

    land(&mut tool, &mut spec, &channels, [28.5, 22.0]);
    assert!(tool.finish_drag(&spec, &mut history));
    assert_eq!(spec.placed_tabs[0].at, [28.5, 22.0]);
    assert_eq!(history.depth(), 2, "placement plus one move step");
}

#[test]
fn a_click_without_motion_selects_a_tab_and_writes_nothing() {
    let mut spec = spec();
    let channels = channels();
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    tool.stage(&spec, &channels, [28.5, 20.0]);
    tool.confirm(&mut spec, &mut history);
    tool.arm_tool(PanelTool::Select);

    let before = spec.clone();
    let origin = spec.placed_tabs[0].at;
    assert!(tool.pick(&spec, &generated(), origin));
    assert_eq!(tool.selected, Some(TabSelection::Placed(0)));
    assert!(!tool.dragging(), "a click does not arm a drag");
    assert_eq!(spec, before, "selecting is not an edit");
    assert_eq!(history.depth(), 1, "only the placement is a step");
}

#[test]
fn the_hit_test_picks_the_tab_under_the_cursor_and_not_one_five_millimetres_away() {
    let near = Tab::default_at([10.0, 10.0]);
    let far = Tab::default_at([20.0, 10.0]);
    let tabs = [near, far];
    assert_eq!(TabTool::hit(&tabs, [10.4, 10.2]), Some(0));
    assert_eq!(TabTool::hit(&tabs, [20.2, 9.8]), Some(1));
    assert_eq!(TabTool::hit(&tabs, [15.0, 10.0]), None);
}

#[test]
fn a_tab_placed_by_the_caller_is_staged_and_a_second_click_drops_it() {
    // The ring mode computes the tab outside the tool, because the outline is
    // not the tool's to measure; the staged set behaves as it does for a
    // channel placement.
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    let tab = Tab {
        at: [28.5, 22.0],
        angle_deg: 0.0,
        depth_mm: 1.5,
        ..Tab::default_at([0.0, 0.0])
    };
    assert!(tool.stage_tab(tab), "the first click stages the tab");
    assert_eq!(tool.pick_count(), 1);
    assert!(tool.stage_tab(tab), "the second click takes it back out");
    assert_eq!(tool.pick_count(), 0);
}
