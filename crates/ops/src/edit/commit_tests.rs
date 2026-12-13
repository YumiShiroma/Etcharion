use super::*;
use etcharion_model::{Board, Layer, LayerKind, LayerSide, Library, LibraryItem, Nm, ObjectKind};
use serde_json::json;

fn source() -> Board {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(5_000_000), Nm::ZERO),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

fn spec() -> crate::panel::PanelSpec {
    crate::panel::PanelSpec {
        columns: 2,
        rows: 1,
        gap_mm: 1.0,
        rail_mm: 1.0,
        fiducial_mm: 0.0,
        attachment: crate::panel::FrameAttachment::Tabs,
        ..crate::panel::PanelSpec::default()
    }
}

#[test]
fn a_layer_replacement_undoes_and_redoes() {
    let mut board = source();
    let before = board.layers[0].clone();
    board.layers[0].add_object(
        ObjectKind::Flash,
        0,
        Nm::ZERO,
        &[Point::new(Nm::new(1_000_000), Nm::new(1_000_000))],
        &[],
    );
    let after = board.layers[0].clone();
    let mut history = History::new(10);
    history.push(Commit::layers(
        "paste",
        vec![LayerEdit {
            index: 0,
            before: Some(before),
            after: Some(after),
        }],
    ));

    assert_eq!(board.layers[0].len(), 2);
    assert_eq!(history.undo(&mut board).as_deref(), Some("paste"));
    assert_eq!(board.layers[0].len(), 1, "undo restores the old layer");
    assert_eq!(history.redo(&mut board).as_deref(), Some("paste"));
    assert_eq!(board.layers[0].len(), 2, "redo brings the new layer back");
}

#[test]
fn an_appended_layer_disappears_on_undo() {
    let mut board = source();
    let mut paste = Layer::new("F.Paste", LayerKind::Paste, LayerSide::Top);
    paste.add_object(
        ObjectKind::Flash,
        0,
        Nm::ZERO,
        &[Point::new(Nm::ZERO, Nm::ZERO)],
        &[],
    );
    board.push(paste.clone());
    let mut history = History::new(10);
    history.push(Commit::layers(
        "paste",
        vec![LayerEdit {
            index: 1,
            before: None,
            after: Some(paste),
        }],
    ));

    assert_eq!(board.layers.len(), 2);
    history.undo(&mut board);
    assert_eq!(board.layers.len(), 1, "undo removes the generated layer");
    history.redo(&mut board);
    assert_eq!(board.layers.len(), 2, "redo puts it back");
}

#[test]
fn a_library_edit_undoes_and_redoes() {
    let mut board = source();
    let before = board.library.clone();
    board.library.insert(LibraryItem::new(
        "aperture/test/1",
        etcharion_model::LibraryKind::Aperture,
        "Test",
        json!({"shape": "circle"}),
    ));
    let after = board.library.clone();
    let mut history = History::new(10);
    history.push(Commit::library("new aperture", before, after));

    assert_eq!(board.library.len(), 1);
    history.undo(&mut board);
    assert_eq!(board.library.len(), 0, "undo removes the library item");
    history.redo(&mut board);
    assert_eq!(board.library.len(), 1, "redo restores it");
}

#[test]
fn a_panel_undoes_to_the_source_and_redoes_deterministically() {
    let source_board = source();
    let (panel, _) = crate::panel::panelize(&source_board, &spec()).unwrap();
    let panel_layers = panel.layers.len();
    let mut board = panel;
    let mut history = History::new(10);
    history.push(Commit::panel("panel", source_board, spec()));

    assert!(panel_layers > 1, "the panel has instances and an outline");
    history.undo(&mut board);
    assert_eq!(board.layers.len(), 1, "undo restores the source board");
    history.redo(&mut board);
    assert_eq!(
        board.layers.len(),
        panel_layers,
        "redo rebuilds the same panel"
    );
}

#[test]
fn a_placed_tab_undoes_and_redoes_through_the_specification() {
    let mut board = source();
    let mut spec = spec();
    let before = spec.clone();
    spec.placed_tabs
        .push(crate::panel::Tab::default_at([5.0, 5.0]));
    let mut history = History::new(10);
    history.push(Commit::tabs("place tab", before, spec.clone()));

    assert_eq!(spec.placed_tabs.len(), 1);
    assert_eq!(
        history.undo_tabs(&mut board, &mut spec).as_deref(),
        Some("place tab")
    );
    assert!(spec.placed_tabs.is_empty(), "undo takes the tab out");
    assert_eq!(
        history.redo_tabs(&mut board, &mut spec).as_deref(),
        Some("place tab")
    );
    assert_eq!(spec.placed_tabs.len(), 1, "redo puts it back");

    // A board step is not a tab step: the panel in front must not replay it.
    let mut history = History::new(10);
    history.push(Commit::layers("paste", Vec::new()));
    assert!(history.undo_tabs(&mut board, &mut spec).is_none());
    assert_eq!(history.depth(), 1, "a refused undo pops nothing");
}

#[test]
fn an_extra_cut_undoes_and_redoes_through_the_whole_specification() {
    // `TabsEdit` stores two `PanelSpec` values, not a list of tabs, so an
    // extra cut drawn by the manual tool travels through the same step.
    let mut board = source();
    let mut spec = spec();
    let first = crate::panel::ExtraCut {
        cell: crate::panel::Cell::All,
        closed: true,
        points: vec![[5.0, 0.0], [9.0, 0.0], [9.0, 1.0], [5.0, 1.0]],
    };
    let second = crate::panel::ExtraCut {
        cell: crate::panel::Cell::Index(1),
        closed: false,
        points: vec![[12.0, 0.0], [15.0, 0.0]],
    };
    spec.extra_cuts.push(first.clone());
    let before = spec.clone();
    let mut after = before.clone();
    after.extra_cuts.push(second.clone());
    let mut history = History::new(10);
    history.push(Commit::tabs("draw cut", before, after.clone()));

    spec = after;
    assert_eq!(spec.extra_cuts.len(), 2);
    assert_eq!(
        history.undo_tabs(&mut board, &mut spec).as_deref(),
        Some("draw cut")
    );
    assert_eq!(
        spec.extra_cuts,
        vec![first.clone()],
        "undo takes the drawn cut out"
    );
    assert_eq!(
        history.redo_tabs(&mut board, &mut spec).as_deref(),
        Some("draw cut")
    );
    assert_eq!(spec.extra_cuts, vec![first, second], "redo puts it back");
}

#[test]
fn the_library_type_is_unchanged_by_a_commit() {
    // A guard against `Commit::library` accidentally sharing state.
    let library = Library::default();
    let commit = Commit::library("noop", library.clone(), library);
    assert!(commit.library.is_some());
    assert!(commit.layers.is_empty());
    assert!(commit.panel.is_none());
}
