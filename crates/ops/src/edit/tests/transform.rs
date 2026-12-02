//! Moving, rotating, mirroring and deleting objects, and the history that
//! makes each of them one undo step.

use super::super::*;
use super::support::board;
use etcharion_model::{Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};

#[test]
fn translate_moves_points_and_undo_restores_them() {
    let mut board = board();
    let mut history = History::new(10);

    translate(
        &mut board,
        &mut history,
        0,
        &[0],
        Nm::new(500),
        Nm::new(250),
    )
    .unwrap();
    let moved = board.layers[0].object_points(&board.layers[0].objects[0])[0];
    assert_eq!(moved, Point::new(Nm::new(500), Nm::new(250)));

    history.undo(&mut board).unwrap();
    let restored = board.layers[0].object_points(&board.layers[0].objects[0])[0];
    assert_eq!(restored, Point::new(Nm::new(0), Nm::new(0)));

    history.redo(&mut board).unwrap();
    let again = board.layers[0].object_points(&board.layers[0].objects[0])[0];
    assert_eq!(again, Point::new(Nm::new(500), Nm::new(250)));
}

#[test]
fn rotate_is_exact_for_right_angles() {
    let mut board = board();
    let mut history = History::new(10);
    rotate(
        &mut board,
        &mut history,
        0,
        &[0],
        Point::new(Nm::new(0), Nm::new(0)),
        90.0,
    )
    .unwrap();

    let end = board.layers[0].object_points(&board.layers[0].objects[0])[1];
    assert_eq!(end, Point::new(Nm::new(0), Nm::new(1_000_000)));
}

#[test]
fn delete_empties_the_object_and_keeps_the_index() {
    let mut board = board();
    let mut history = History::new(4);
    delete(&mut board, &mut history, 0, &[0]).unwrap();

    assert_eq!(board.layers[0].objects.len(), 1);
    assert_eq!(board.layers[0].objects[0].len, 0);
    assert!(
        board.layers[0]
            .object_bounds(&board.layers[0].objects[0])
            .is_none()
    );

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects[0].len, 2);
}

#[test]
fn the_history_is_bounded() {
    let mut board = board();
    let mut history = History::new(2);
    for _ in 0..5 {
        translate(&mut board, &mut history, 0, &[0], Nm::new(10), Nm::new(0)).unwrap();
    }
    assert_eq!(history.depth(), 2);
}

#[test]
fn a_new_edit_clears_redo() {
    let mut board = board();
    let mut history = History::new(10);
    translate(&mut board, &mut history, 0, &[0], Nm::new(10), Nm::new(0)).unwrap();
    history.undo(&mut board);
    assert_eq!(history.redo_depth(), 1);
    translate(&mut board, &mut history, 0, &[0], Nm::new(20), Nm::new(0)).unwrap();
    assert_eq!(history.redo_depth(), 0);
}

#[test]
fn a_missing_object_is_an_error() {
    let mut board = board();
    let mut history = History::new(10);
    assert!(matches!(
        translate(&mut board, &mut history, 0, &[7], Nm::ZERO, Nm::ZERO),
        Err(EditError::NoObject { .. })
    ));
}

#[test]
fn translate_many_moves_a_mixed_layer_selection_in_one_step() {
    let mut board = board();
    board.layers[0].add_object(
        ObjectKind::Trace,
        10,
        Nm::new(100_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(0)),
        ],
        &[],
    );
    let mut top = Layer::new("b", LayerKind::Copper, LayerSide::Bottom);
    top.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(100_000),
        &[Point::new(Nm::new(5), Nm::new(5))],
        &[],
    );
    board.push(top);
    let mut history = History::new(10);

    let moved = translate_many(
        &mut board,
        &mut history,
        &[(0, 0), (0, 1), (1, 0)],
        Nm::new(10),
        Nm::new(20),
    )
    .unwrap();
    assert_eq!(moved, 3);
    for (layer, object) in [(0, 0), (0, 1), (1, 0)] {
        let points = board.layers[layer].object_points(&board.layers[layer].objects[object]);
        assert_ne!(points[0], Point::new(Nm::new(0), Nm::new(0)));
    }
    assert_eq!(
        board.layers[1].object_points(&board.layers[1].objects[0])[0],
        Point::new(Nm::new(15), Nm::new(25))
    );

    history.undo(&mut board).unwrap();
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[0])[0],
        Point::new(Nm::new(0), Nm::new(0))
    );
    assert_eq!(
        board.layers[1].object_points(&board.layers[1].objects[0])[0],
        Point::new(Nm::new(5), Nm::new(5))
    );
}

#[test]
fn rotate_and_delete_span_layers_in_one_commit() {
    let mut board = board();
    let mut top = Layer::new("b", LayerKind::Copper, LayerSide::Bottom);
    top.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(100_000),
        &[
            Point::new(Nm::new(1_000_000), Nm::new(0)),
            Point::new(Nm::new(2_000_000), Nm::new(0)),
        ],
        &[],
    );
    board.push(top);
    let mut history = History::new(10);

    rotate_many(
        &mut board,
        &mut history,
        &[(0, 0), (1, 0)],
        Point::ORIGIN,
        90.0,
    )
    .unwrap();
    let rotated = board.layers[1].object_points(&board.layers[1].objects[0])[0];
    assert_eq!(rotated, Point::new(Nm::new(0), Nm::new(1_000_000)));
    history.undo(&mut board).unwrap();
    let restored = board.layers[1].object_points(&board.layers[1].objects[0])[0];
    assert_eq!(restored, Point::new(Nm::new(1_000_000), Nm::new(0)));

    delete_many(&mut board, &mut history, &[(0, 0), (1, 0)]).unwrap();
    assert!(
        board.layers[0]
            .object_points(&board.layers[0].objects[0])
            .is_empty(),
        "top layer object keeps its record but loses its points"
    );
    assert!(
        board.layers[1]
            .object_points(&board.layers[1].objects[0])
            .is_empty()
    );
    history.undo(&mut board).unwrap();
    assert_eq!(
        board.layers[1]
            .object_points(&board.layers[1].objects[0])
            .len(),
        2
    );
}

#[test]
fn a_paste_object_takes_every_edit_and_each_undo_restores_it() {
    let mut layer = Layer::new("B.Paste", LayerKind::Paste, LayerSide::Bottom);
    layer.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(100_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(0)),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    let mut history = History::new(10);
    let start = board.layers[0]
        .object_points(&board.layers[0].objects[0])
        .to_vec();

    translate_many(
        &mut board,
        &mut history,
        &[(0, 0)],
        Nm::new(500),
        Nm::new(250),
    )
    .unwrap();
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[0])[0],
        Point::new(Nm::new(500), Nm::new(250))
    );
    history.undo(&mut board).unwrap();
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[0]),
        &start[..]
    );

    rotate_many(
        &mut board,
        &mut history,
        &[(0, 0)],
        Point::new(Nm::ZERO, Nm::ZERO),
        90.0,
    )
    .unwrap();
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[0])[1],
        Point::new(Nm::ZERO, Nm::new(1_000_000))
    );
    history.undo(&mut board).unwrap();

    mirror_many(
        &mut board,
        &mut history,
        &[(0, 0)],
        Point::new(Nm::ZERO, Nm::ZERO),
        false,
    )
    .unwrap();
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[0])[1],
        Point::new(Nm::new(-1_000_000), Nm::ZERO),
        "a bottom paste object mirrors exactly like copper"
    );
    history.undo(&mut board).unwrap();
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[0]),
        &start[..]
    );

    let copy = duplicate(&mut board, &mut history, 0, 0).unwrap();
    assert_eq!(board.layers[0].objects.len(), 2);
    assert_eq!(copy, 1);
    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 1);

    delete_many(&mut board, &mut history, &[(0, 0)]).unwrap();
    assert!(
        board.layers[0]
            .object_points(&board.layers[0].objects[0])
            .is_empty()
    );
    history.undo(&mut board).unwrap();
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[0]),
        &start[..]
    );
}

#[test]
fn duplicate_appends_an_identical_object_and_undo_removes_it() {
    let mut board = board();
    let mut history = History::new(10);
    let copy = duplicate(&mut board, &mut history, 0, 0).unwrap();
    assert_eq!(copy, 1);
    assert_eq!(board.layers[0].objects.len(), 2);
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[1]),
        board.layers[0].object_points(&board.layers[0].objects[0])
    );

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 1);
    history.redo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 2);
}

#[test]
fn duplicate_many_copies_two_objects_as_one_step() {
    let mut board = board();
    let mut second = Layer::new("b", LayerKind::Copper, LayerSide::Bottom);
    second.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[
            Point::new(Nm::new(0), Nm::new(2_000_000)),
            Point::new(Nm::new(1_000_000), Nm::new(2_000_000)),
        ],
        &[],
    );
    board.push(second);
    let mut history = History::new(10);

    let copies = duplicate_many(&mut board, &mut history, &[(0, 0), (1, 0)]).unwrap();
    assert_eq!(copies, vec![(0, 1), (1, 1)]);
    assert_eq!(board.layers[0].objects.len(), 2);
    assert_eq!(board.layers[1].objects.len(), 2);
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[1]),
        board.layers[0].object_points(&board.layers[0].objects[0]),
        "the first copy matches its object"
    );
    assert_eq!(
        board.layers[1].object_points(&board.layers[1].objects[1]),
        board.layers[1].object_points(&board.layers[1].objects[0]),
        "the second copy matches its object"
    );
    assert_eq!(history.depth(), 1, "both copies are one undo step");

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 1);
    assert_eq!(board.layers[1].objects.len(), 1);
    history.redo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 2);
    assert_eq!(board.layers[1].objects.len(), 2);
}

#[test]
fn widen_changes_every_collected_object_in_one_step() {
    let mut board = Board::new();
    for (name, width) in [("top", 200_000), ("bottom", 300_000)] {
        let mut layer = Layer::new(name, LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(width),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(0)),
            ],
            &[],
        );
        board.push(layer);
    }
    let mut history = History::new(4);

    assert_eq!(
        widen_many(&mut board, &mut history, &[(0, 0), (1, 0)], 50_000).unwrap(),
        2
    );
    assert_eq!(board.layers[0].objects[0].width, Nm::new(250_000));
    assert_eq!(board.layers[1].objects[0].width, Nm::new(350_000));
    assert_eq!(history.depth(), 1, "the whole set is one undo step");

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects[0].width, Nm::new(200_000));
    assert_eq!(board.layers[1].objects[0].width, Nm::new(300_000));
}
