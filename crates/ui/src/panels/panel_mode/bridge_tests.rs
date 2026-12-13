//! The Bridge tool's drag and its one history step.

use super::super::{PanelTool, TabTool};
use super::*;
use crate::*;
use etcharion_model::{BBox, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind};
use etcharion_ops::{
    BRIDGE_DELETE, BRIDGE_GRAB, Bridge, Cell, FrameAttachment, History, PanelSpec, Tab,
    cut_path_at, panel_cells, panelize, take_bridge,
};

/// Screen points per millimetre in the gesture harness.
const SCALE: f32 = 16.0;

/// A 10 x 6 board whose border is four straight two-point traces.
fn source() -> Board {
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    let at = |x: f64, y: f64| Point::new(Nm::from_mm(x), Nm::from_mm(y));
    for (a, b) in [
        ((0.0, 0.0), (10.0, 0.0)),
        ((10.0, 0.0), (10.0, 6.0)),
        ((10.0, 6.0), (0.0, 6.0)),
        ((0.0, 6.0), (0.0, 0.0)),
    ] {
        border.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[at(a.0, a.1), at(b.0, b.1)],
            &[],
        );
    }
    let mut board = Board::new();
    board.push(border);
    board
}

/// A 2 x 1 V-cut array: two 10 mm cells 3 mm apart, each behind a 5 mm rail.
fn spec() -> PanelSpec {
    PanelSpec {
        columns: 2,
        rows: 1,
        gap_mm: 3.0,
        rail_mm: 5.0,
        attachment: FrameAttachment::VCut,
        ..PanelSpec::default()
    }
}

/// The state the gesture harness drives: a built panel and the tool.
struct Probe {
    board: Board,
    spec: PanelSpec,
    cells: Vec<BBox>,
    tool: BridgeTool,
    history: History,
    origin: egui::Pos2,
}

impl Probe {
    fn new() -> Self {
        let source = source();
        let spec = spec();
        let cells = panel_cells(&source, &spec).expect("two cells");
        let (board, _) = panelize(&source, &spec).expect("the built panel");
        Self {
            board,
            spec,
            cells,
            tool: BridgeTool::default(),
            history: History::new(8),
            origin: egui::Pos2::ZERO,
        }
    }
}

/// A screen point as panel nanometres.
fn world(pos: egui::Pos2, origin: egui::Pos2) -> Point {
    Point::new(
        Nm::from_mm(f64::from((pos.x - origin.x) / SCALE)),
        Nm::from_mm(f64::from((pos.y - origin.y) / SCALE)),
    )
}

/// The shell's gesture, reduced to the canvas calls it makes.
fn gesture(ui: &mut egui::Ui, state: &mut Probe) {
    let response = ui.allocate_response(ui.available_size(), egui::Sense::click_and_drag());
    state.origin = response.rect.min;
    if response.drag_started_by(egui::PointerButton::Primary) {
        let press = response
            .ctx
            .input(|input| input.pointer.press_origin())
            .or_else(|| response.interact_pointer_pos());
        if let Some(press) = press {
            let cells = state.cells.clone();
            if let Some(path) = cut_path_at(&state.board, world(press, state.origin), BRIDGE_GRAB) {
                state.tool.begin(path, &cells);
            }
        }
    }
    if response.dragged_by(egui::PointerButton::Primary)
        && state.tool.dragging()
        && let Some(now) = response.interact_pointer_pos()
    {
        let cells = state.cells.clone();
        state.tool.drag_to(world(now, state.origin), &cells);
    }
    if response.drag_stopped_by(egui::PointerButton::Primary)
        && state.tool.dragging()
        && let Some(bridge) = state.tool.finish()
    {
        let before = state.spec.clone();
        state.spec.bridges.push(bridge);
        state.history.push(etcharion_ops::Commit::tabs(
            "draw bridge",
            before,
            state.spec.clone(),
        ));
    }
}

fn harness() -> egui_kittest::Harness<'static, Probe> {
    egui_kittest::Harness::builder()
        .with_size(egui::vec2(600.0, 300.0))
        .build_ui_state(gesture, Probe::new())
}

/// A press, a drag in steps and a release over the first instance's bottom edge.
fn drag_along_the_bottom_edge(
    harness: &mut egui_kittest::Harness<'_, Probe>,
    from: f32,
    to: f32,
    y: f32,
) {
    let origin = harness.state().origin;
    let point = |x: f32| origin + egui::vec2(x * SCALE, y * SCALE);
    harness.hover_at(point(from));
    harness.run();
    harness.drag_at(point(from));
    harness.run();
    for step in 0..=8 {
        let x = from + (to - from) * step as f32 / 8.0;
        harness.hover_at(point(x));
        harness.run();
    }
    harness.drop_at(point(to));
    harness.run();
}

#[test]
fn a_drag_on_a_built_panel_adds_one_bridge_and_one_history_step() {
    let mut harness = harness();
    harness.run();
    assert!(
        harness.state().spec.bridges.is_empty(),
        "nothing before the drag"
    );

    // The first cell starts at (5, 5); its bottom edge runs to (15, 5).
    drag_along_the_bottom_edge(&mut harness, 10.0, 14.0, 5.2);

    let state = harness.state();
    assert_eq!(state.spec.bridges.len(), 1, "one drag is one bridge");
    let bridge = state.spec.bridges[0];
    assert_eq!(bridge.cell, Cell::All, "the run repeats in every cell");
    assert!(
        (bridge.length_mm - 4.0).abs() < 0.05,
        "the run is {} mm",
        bridge.length_mm
    );
    assert!(
        (bridge.at[0] - 7.0).abs() < 0.1 && bridge.at[1].abs() < 0.1,
        "the midpoint is local to the cell: {:?}",
        bridge.at
    );
    assert_eq!(state.history.depth(), 1, "one release is one undo step");

    let mut board = state.board.clone();
    let mut spec = state.spec.clone();
    assert_eq!(
        harness
            .state_mut()
            .history
            .undo_tabs(&mut board, &mut spec)
            .as_deref(),
        Some("draw bridge")
    );
    assert!(spec.bridges.is_empty(), "undo takes the bridge out again");
}

#[test]
fn a_click_without_a_drag_keeps_nothing() {
    let mut harness = harness();
    harness.run();
    let origin = harness.state().origin;
    let point = origin + egui::vec2(10.0 * SCALE, 5.0 * SCALE);
    harness.hover_at(point);
    harness.run();
    harness.drag_at(point);
    harness.run();
    harness.drop_at(point);
    harness.run();
    assert!(harness.state().spec.bridges.is_empty());
    assert_eq!(harness.state().history.depth(), 0);
}

#[test]
fn a_press_away_from_a_cut_path_keeps_nothing() {
    let mut harness = harness();
    harness.run();
    let origin = harness.state().origin;
    let point = origin + egui::vec2(10.0 * SCALE, 10.0 * SCALE);
    harness.hover_at(point);
    harness.run();
    harness.drag_at(point);
    harness.run();
    harness.hover_at(point + egui::vec2(4.0 * SCALE, 0.0));
    harness.run();
    harness.drop_at(point + egui::vec2(4.0 * SCALE, 0.0));
    harness.run();
    assert!(harness.state().spec.bridges.is_empty());
    assert_eq!(harness.state().history.depth(), 0);
}

#[test]
fn a_run_shorter_than_a_millimetre_is_dropped_by_the_tool() {
    let mut probe = Probe::new();
    let path = cut_path_at(
        &probe.board,
        world(egui::pos2(10.0 * SCALE, 5.0 * SCALE), egui::Pos2::ZERO),
        BRIDGE_GRAB,
    )
    .expect("the bottom edge");
    probe.tool.begin(path, &probe.cells);
    probe.tool.drag_to(
        Point::new(Nm::from_mm(10.5), Nm::from_mm(5.0)),
        &probe.cells,
    );
    assert!(probe.tool.finish().is_none(), "0.5 mm is not a bridge");
    assert!(!probe.tool.dragging());
}

#[test]
fn cancelling_a_bridge_drag_writes_nothing() {
    let mut probe = Probe::new();
    let path = cut_path_at(
        &probe.board,
        world(egui::pos2(10.0 * SCALE, 5.0 * SCALE), egui::Pos2::ZERO),
        BRIDGE_GRAB,
    )
    .expect("the bottom edge");
    let before = serde_json::to_vec(&probe.spec).expect("a spec");
    probe.tool.begin(path, &probe.cells);
    probe.tool.drag_to(
        Point::new(Nm::from_mm(14.0), Nm::from_mm(5.0)),
        &probe.cells,
    );
    assert!(probe.tool.run().is_some(), "the overlay has a run");
    assert!(probe.tool.cancel());
    assert!(!probe.tool.dragging());
    assert_eq!(
        serde_json::to_vec(&probe.spec).expect("a spec"),
        before,
        "Esc changes neither the spec nor the history"
    );
    assert_eq!(probe.history.depth(), 0);
}

#[test]
fn a_delete_click_that_names_a_tab_and_a_bridge_takes_the_tab() {
    // Both hit tests are asked at the same panel point; the shell asks the tab
    // tool first, so a Delete click takes the tab and leaves the bridge.
    let mut probe = Probe::new();
    let surface = Point::new(Nm::from_mm(12.0), Nm::from_mm(5.0));
    probe.spec.placed_tabs.push(Tab::default_at([12.0, 5.0]));
    probe.spec.bridges.push(Bridge {
        cell: Cell::All,
        at: [7.0, 0.0],
        length_mm: 4.0,
    });
    let mut tool = TabTool::default();
    tool.arm_tool(PanelTool::Delete);
    assert!(
        tool.pick_toggle(&probe.spec, &[], [12.0, 5.0]),
        "the tab owns the click"
    );
    let mut bridges = probe.spec.bridges.clone();
    assert!(
        take_bridge(&mut bridges, &probe.cells, surface, BRIDGE_DELETE).is_some(),
        "the bridge is under the same click, but the tab answered first"
    );
    assert_eq!(tool.pick_count(), 1);
}
