use super::*;
use etcharion_model::{LayerKind, LayerSide, ObjectKind};

fn board() -> Board {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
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
    board
}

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
