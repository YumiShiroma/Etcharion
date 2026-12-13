use super::*;
use etcharion_model::Board;
use etcharion_ops::GeneratedTab;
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

/// The two-by-two cells of the fixture, in the build's order.
fn cells() -> Vec<etcharion_model::BBox> {
    etcharion_ops::panel_cells(&board(), &spec()).unwrap()
}

/// Every tab the tool can name for a specification, as the shell builds it.
fn panel_tabs(spec: &PanelSpec) -> Vec<PanelTab> {
    let cells = etcharion_ops::panel_cells(&board(), spec).unwrap();
    let mut tabs = Vec::new();
    for (index, tab) in spec.placed_tabs.iter().enumerate() {
        tabs.push(PanelTab {
            selection: TabSelection::Placed(index),
            tab: *tab,
        });
    }
    for copy in etcharion_ops::cell_tab_copies(spec, &cells) {
        tabs.push(PanelTab {
            selection: TabSelection::Pattern(copy.pattern, copy.cell),
            tab: copy.tab,
        });
    }
    let metrics = etcharion_ops::measure_panel(&board(), spec).unwrap();
    for generated in etcharion_ops::generated_tabs(spec, &metrics) {
        tabs.push(PanelTab {
            selection: TabSelection::Generated(generated.key),
            tab: generated.tab,
        });
    }
    tabs
}

/// The shell's drag landing: snap the tab the drag started from.
fn land(tool: &mut TabTool, spec: &mut PanelSpec, channels: &[Channel], at: [f64; 2]) {
    let cells = etcharion_ops::panel_cells(&board(), spec).unwrap();
    let landed = tool
        .dragging_tab(&cells)
        .and_then(|original| snap_tab(&original, at, channels));
    tool.land_drag(spec, &cells, landed);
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
        tool.stage(&spec(), &channels(), &cells(), at),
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
        tabs.staged.push(StagedTab {
            pattern: etcharion_ops::CellTab {
                cell: etcharion_ops::Cell::All,
                at: [1.0, 2.0],
                angle_deg: 0.0,
                depth_mm: 1.0,
                width_mm: 3.0,
                holes: 3,
                pitch_mm: 0.75,
                hole_mm: 0.5,
                copper_free: true,
                rows: etcharion_ops::TabRows::Both,
            },
            copy: Tab::default_at([1.0, 2.0]),
        });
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
    assert!(tool.stage(&spec(), &channels(), &cells(), [28.5, 20.0]));
    assert_eq!(tool.pick_count(), 0, "the second click takes it back out");
    assert!(tool.staged().is_empty());
}

#[test]
fn a_point_pick_and_a_box_pick_add_the_right_tabs() {
    let mut spec = spec();
    spec.placed_tabs = vec![Tab::default_at([10.0, 10.0]), Tab::default_at([20.0, 10.0])];
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Select);
    assert!(tool.pick_toggle(&panel_tabs(&spec), [10.2, 10.1]));
    assert_eq!(tool.pick_count(), 1);
    assert_eq!(tool.selected, Some(TabSelection::Placed(0)));

    let added = tool.pick_box(&panel_tabs(&spec), [9.0, 9.0], [21.0, 11.0]);
    assert_eq!(added, 1, "the box adds the second placed tab only");
    assert_eq!(tool.pick_count(), 2);
    assert!(tool.picked.contains(&TabSelection::Placed(1)));
}

#[test]
fn point_picks_add_several_derived_bridges() {
    let generated = generated();
    assert!(generated.len() >= 2, "the fixture has bridges");
    let tabs = panel_tabs(&spec());
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Delete);
    for bridge in generated.iter().take(2) {
        assert!(
            tool.pick_toggle(&tabs, bridge.tab.at),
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
        &panel_tabs(&spec()),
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
    assert_eq!(spec.cell_tabs.len(), 2, "each pattern is one entry");
    assert_eq!(spec.cell_tabs[0].cell, etcharion_ops::Cell::All);
    assert!(spec.placed_tabs.is_empty(), "no absolute entries were made");
    let copies = etcharion_ops::expand_cell_tab(&spec.cell_tabs[0], &cells());
    assert_eq!(copies.len(), 4, "one click holds all four boards");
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
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Rotate);
    assert!(tool.pick_toggle(&panel_tabs(&spec), [10.2, 10.1]));
    tool.pick_box(&panel_tabs(&spec), [9.0, 9.0], [21.0, 11.0]);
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
    let _ = &generated;
    let key = generated[0].key;
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Delete);
    assert!(tool.pick_toggle(&panel_tabs(&spec), [10.1, 10.0]));
    tool.pick_box(&panel_tabs(&spec), [18.0, 9.0], [22.0, 11.0]);
    let at = generated[0].tab.at;
    tool.pick_box(
        &panel_tabs(&spec),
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
    tool.stage(&spec, &channels, &cells(), [28.5, 20.0]);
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
    assert!(tool.stage(&spec(), &channels, &cells(), [30.0, 22.0]));
    let tab = tool.staged()[0].copy;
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
        assert!(tool.stage(&spec, &channels, &cells(), [28.5, 20.0]));
        let tab = tool.staged()[0].copy;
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
    assert!(tool.stage(&spec, &channels, &cells(), [28.5, 20.0]));
    let first = tool.staged()[0].copy;
    assert_eq!(first.holes, 5);
    assert_eq!(first.width_mm, 4.5);

    spec.tab_holes = 3;
    assert!(tool.stage(&spec, &channels, &cells(), [28.5, 24.0]));
    let second = tool.staged()[1].copy;
    assert_eq!(second.holes, 3);
    assert_eq!(second.width_mm, 3.0);
    assert_eq!(
        tool.staged()[0].copy,
        first,
        "the earlier tab keeps its own row"
    );
}

#[test]
fn a_placement_further_than_two_millimetres_stages_nothing() {
    let channels = channels();
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    assert!(!tool.stage(&spec(), &channels, &cells(), [32.0, 25.0]));
    assert!(tool.staged().is_empty());
}

#[test]
fn a_box_stages_one_tab_on_every_cut_line_it_crosses() {
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    assert!(tool.stage_box(&spec(), &channels(), &cells(), [0.0, 0.0], [60.0, 40.0]));
    assert!(tool.pick_count() >= 2, "the box crossed several channels");
    let placed = tool.staged().to_vec();
    assert!(
        placed
            .windows(2)
            .all(|pair| !same_place(&pair[0].copy, &pair[1].copy)),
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
    tool.stage(&spec, &channels, &cells(), [28.5, 20.0]);
    tool.confirm(&mut spec, &mut history);
    tool.arm_tool(PanelTool::Select);
    // The click at (28.5, 20) falls in the last cell of the second column.
    tool.selected = Some(TabSelection::Pattern(0, 3));
    let pattern = spec.cell_tabs[0];
    tool.begin_drag(&spec);
    land(&mut tool, &mut spec, &channels, [33.0, 26.0]);
    assert_eq!(spec.cell_tabs[0], pattern, "outside the snap it reverts");
    assert_eq!(tool.ghost(), None);
    land(&mut tool, &mut spec, &channels, [28.5, 16.5]);
    let ghost = tool.ghost().expect("the snapped target is drawn dashed");
    let copy = etcharion_ops::expand_cell_tab(&spec.cell_tabs[0], &cells())[3];
    assert_eq!(
        copy.at, ghost.at,
        "the entry keeps its cell-local point, so every copy follows"
    );
    assert!(tool.finish_drag(&spec, &mut history), "the snap is a move");
    assert!(tool.ghost().is_none(), "the ghost goes on release");
    let landed = etcharion_ops::expand_cell_tab(&spec.cell_tabs[0], &cells())[3];
    assert_eq!(landed.at, ghost.at);
}

#[test]
fn cancelling_a_drag_puts_the_tab_back() {
    let mut spec = spec();
    let channels = channels();
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    tool.stage(&spec, &channels, &cells(), [28.5, 20.0]);
    tool.confirm(&mut spec, &mut history);
    tool.arm_tool(PanelTool::Select);
    tool.selected = Some(TabSelection::Pattern(0, 3));
    let before = serde_json::to_vec(&spec).unwrap();
    tool.begin_drag(&spec);
    land(&mut tool, &mut spec, &channels, [28.5, 16.5]);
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
    tool.stage(&spec, &channels, &cells(), [28.5, 20.0]);
    tool.confirm(&mut spec, &mut history);
    tool.arm_tool(PanelTool::Select);
    assert_eq!(tool.selected, None, "the tool starts over an empty pick");

    let origin = etcharion_ops::expand_cell_tab(&spec.cell_tabs[0], &cells())
        .into_iter()
        .next()
        .expect("the pattern has a copy")
        .at;
    assert!(tool.begin_drag_at(&spec, &panel_tabs(&spec), origin));
    assert_eq!(tool.selected, Some(TabSelection::Pattern(0, 0)));
    assert!(tool.dragging(), "the same press armed the drag");

    land(&mut tool, &mut spec, &channels, [28.5, 16.5]);
    let ghost = tool.ghost().expect("the snapped target is drawn dashed");
    assert!(tool.finish_drag(&spec, &mut history));
    // The press picked the first copy, so the entry's point is local to cell 0
    // and every copy moved with it.
    let landed = etcharion_ops::expand_cell_tab(&spec.cell_tabs[0], &cells())[0];
    assert_eq!(landed.at, ghost.at, "the pattern moved, not one copy");
    assert_eq!(history.depth(), 2, "placement plus one move step");
}

#[test]
fn a_click_without_motion_selects_a_tab_and_writes_nothing() {
    let mut spec = spec();
    let channels = channels();
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    tool.stage(&spec, &channels, &cells(), [28.5, 20.0]);
    tool.confirm(&mut spec, &mut history);
    tool.arm_tool(PanelTool::Select);

    let before = spec.clone();
    let origin = etcharion_ops::expand_cell_tab(&spec.cell_tabs[0], &cells())
        .into_iter()
        .next()
        .expect("the pattern has a copy")
        .at;
    assert!(tool.pick(&panel_tabs(&spec), origin));
    assert_eq!(tool.selected, Some(TabSelection::Pattern(0, 0)));
    assert!(!tool.dragging(), "a click does not arm a drag");
    assert_eq!(spec, before, "selecting is not an edit");
    assert_eq!(history.depth(), 1, "only the placement is a step");
}

#[test]
fn the_hit_test_picks_the_tab_under_the_cursor_and_not_one_five_millimetres_away() {
    let near = Tab::default_at([10.0, 10.0]);
    let far = Tab::default_at([20.0, 10.0]);
    let tabs = [
        PanelTab {
            selection: TabSelection::Placed(0),
            tab: near,
        },
        PanelTab {
            selection: TabSelection::Placed(1),
            tab: far,
        },
    ];
    let mut tool = TabTool::default();
    assert!(tool.pick(&tabs, [10.4, 10.2]));
    assert_eq!(tool.selected, Some(TabSelection::Placed(0)));
    assert!(tool.pick(&tabs, [20.2, 9.8]));
    assert_eq!(tool.selected, Some(TabSelection::Placed(1)));
    assert!(!tool.pick(&tabs, [15.0, 10.0]));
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
    assert!(
        tool.stage_tab(&cells(), tab),
        "the first click stages the tab"
    );
    assert_eq!(tool.pick_count(), 1);
    assert!(
        tool.stage_tab(&cells(), tab),
        "the second click takes it back out"
    );
    assert_eq!(tool.pick_count(), 0);
}

/// A tab pattern local to the fixture's cells.
fn pattern() -> etcharion_ops::CellTab {
    etcharion_ops::CellTab {
        cell: etcharion_ops::Cell::All,
        at: [5.0, 5.0],
        angle_deg: 0.0,
        depth_mm: 2.0,
        width_mm: 3.0,
        holes: 3,
        pitch_mm: 0.75,
        hole_mm: 0.5,
        copper_free: true,
        rows: etcharion_ops::TabRows::Both,
    }
}

#[test]
fn delete_takes_the_pattern_and_every_copy_with_it() {
    let mut spec = spec();
    spec.cell_tabs = vec![pattern()];
    let tabs = panel_tabs(&spec);
    let patterns = tabs
        .iter()
        .filter(|panel_tab| matches!(panel_tab.selection, TabSelection::Pattern(..)))
        .count();
    assert_eq!(patterns, 4, "the pattern repeats in four cells");
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Delete);
    let copy = tabs
        .iter()
        .find(|panel_tab| panel_tab.selection == TabSelection::Pattern(0, 3))
        .expect("the fourth cell carries a copy");
    assert!(tool.pick_toggle(&tabs, copy.tab.at));
    assert_eq!(tool.selected, Some(TabSelection::Pattern(0, 3)));
    assert!(tool.confirm(&mut spec, &mut history));
    assert!(
        spec.cell_tabs.is_empty(),
        "the pattern and all its copies went"
    );
    assert_eq!(tool.changed_count(), 1, "one entry, four boards");
}

#[test]
fn rotate_turns_the_pattern_and_every_copy() {
    let mut spec = spec();
    spec.cell_tabs = vec![pattern()];
    let tabs = panel_tabs(&spec);
    let mut history = History::new(8);
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Rotate);
    let copy = tabs
        .iter()
        .find(|panel_tab| panel_tab.selection == TabSelection::Pattern(0, 1))
        .expect("the second cell carries a copy");
    assert!(tool.pick_toggle(&tabs, copy.tab.at));
    assert!(tool.confirm(&mut spec, &mut history));
    assert_eq!(spec.cell_tabs[0].angle_deg, 90.0, "the entry turned");
    let copies = etcharion_ops::expand_cell_tab(&spec.cell_tabs[0], &cells());
    assert_eq!(copies.len(), 4);
    assert!(
        copies.iter().all(|tab| tab.angle_deg == 90.0),
        "every copy turned"
    );
}

#[test]
fn a_second_click_in_another_cell_drops_the_staged_pattern() {
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Place);
    staged_at(&mut tool, [28.5, 20.0]);
    let staged = tool.staged()[0];
    assert_eq!(staged.pattern.cell, etcharion_ops::Cell::All);
    // The same local point in the first cell: the pattern's copy is there, so
    // the click takes the whole pattern back out.
    let origin = cells()[0].min();
    let again = [
        origin.x.get() as f64 / 1e6 + staged.pattern.at[0],
        origin.y.get() as f64 / 1e6 + staged.pattern.at[1],
    ];
    assert!(tool.stage(&spec(), &channels(), &cells(), again));
    assert!(
        tool.staged().is_empty(),
        "the second click drops the pattern"
    );
}
