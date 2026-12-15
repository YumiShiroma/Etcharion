//! Moving, rotating, mirroring and deleting objects, and the history that
//! makes each of them one undo step.

use super::super::*;
use super::support::board;
use etcharion_model::{
    Aperture, ApertureShape, CornerStyle, Deg, Layer, LayerKind, LayerSide, Mirror, Nm, ObjectKind,
    Point,
};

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

fn rectangle(width: i64, height: i64, rotation: f64) -> ApertureShape {
    ApertureShape::Rectangle {
        width: Nm::new(width),
        height: Nm::new(height),
        rotation: Deg::new(rotation),
        corner: CornerStyle::Square,
        mirror: Mirror::None,
        corner_size: Nm::ZERO,
    }
}

fn flash_board(apertures: &[(u32, ApertureShape)], flashes: &[(u32, i64, i64)]) -> Board {
    let mut layer = Layer::new("top", LayerKind::Copper, LayerSide::Top);
    for (code, shape) in apertures {
        layer.apertures.insert(
            *code,
            Aperture {
                code: *code,
                shape: shape.clone(),
            },
        );
    }
    for &(code, x, y) in flashes {
        layer.add_object(
            ObjectKind::Flash,
            code,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
    }
    let mut board = Board::new();
    board.push(layer);
    board
}

fn rotation_of(shape: &ApertureShape) -> f64 {
    match shape {
        ApertureShape::Rectangle { rotation, .. }
        | ApertureShape::RoundedRectangle { rotation, .. }
        | ApertureShape::Obround { rotation, .. }
        | ApertureShape::Polygon { rotation, .. }
        | ApertureShape::Donut { rotation, .. }
        | ApertureShape::Thermal { rotation, .. }
        | ApertureShape::DPack { rotation, .. }
        | ApertureShape::HomePlate { rotation, .. } => rotation.get(),
        _ => panic!("the aperture is not a rotated shape"),
    }
}

#[test]
fn rotating_a_rectangle_flash_turns_its_aperture() {
    let mut board = flash_board(
        &[(10, rectangle(2_000_000, 1_000_000, 0.0))],
        &[(10, 1_000_000, 0)],
    );
    let mut history = History::new(10);
    rotate_many(&mut board, &mut history, &[(0, 0)], Point::ORIGIN, 90.0).unwrap();

    let code = board.layers[0].objects[0].aperture;
    assert_ne!(code, 10, "the flash needs a turned aperture");
    let shape = &board.layers[0].apertures[&code].shape;
    assert!((rotation_of(shape) - 90.0).abs() < 1e-9);
    let ApertureShape::Rectangle { width, height, .. } = shape else {
        panic!("the rectangle changed family");
    };
    assert_eq!(*width, Nm::new(2_000_000));
    assert_eq!(*height, Nm::new(1_000_000));
}

#[test]
fn four_quarter_turns_return_the_original_aperture() {
    let original = rectangle(2_000_000, 1_000_000, 0.0);
    let mut board = flash_board(&[(10, original.clone())], &[(10, 1_000_000, 0)]);
    let mut history = History::new(10);
    for _ in 0..4 {
        rotate_many(&mut board, &mut history, &[(0, 0)], Point::ORIGIN, 90.0).unwrap();
    }

    let code = board.layers[0].objects[0].aperture;
    assert_eq!(board.layers[0].apertures[&code].shape, original);
}

#[test]
fn a_mixed_layer_turns_every_non_symmetric_flash_and_keeps_the_circle() {
    let circle = ApertureShape::Circle {
        diameter: Nm::new(500_000),
    };
    let rect = rectangle(2_000_000, 1_000_000, 0.0);
    let obround = ApertureShape::Obround {
        width: Nm::new(2_000_000),
        height: Nm::new(1_000_000),
        rotation: Deg::ZERO,
    };
    let mut board = flash_board(
        &[(10, circle), (11, rect), (12, obround)],
        &[(10, 1_000_000, 0), (11, 2_000_000, 0), (12, 3_000_000, 0)],
    );
    let mut history = History::new(10);
    rotate_many(
        &mut board,
        &mut history,
        &[(0, 0), (0, 1), (0, 2)],
        Point::ORIGIN,
        90.0,
    )
    .unwrap();

    assert_eq!(board.layers[0].objects[0].aperture, 10);
    for object in [&board.layers[0].objects[1], &board.layers[0].objects[2]] {
        assert_ne!(object.aperture, 10);
        assert_ne!(object.aperture, 11);
        assert_ne!(object.aperture, 12);
        let shape = &board.layers[0].apertures[&object.aperture].shape;
        assert!((rotation_of(shape) - 90.0).abs() < 1e-9);
    }
}

#[test]
fn rotating_a_subset_leaves_other_flashes_on_the_same_code() {
    let original = rectangle(2_000_000, 1_000_000, 0.0);
    let mut board = flash_board(
        &[(10, original.clone())],
        &[(10, 0, 0), (10, 1_000_000, 0), (10, 2_000_000, 0)],
    );
    let mut history = History::new(10);
    rotate_many(&mut board, &mut history, &[(0, 1)], Point::ORIGIN, 90.0).unwrap();

    let turned = board.layers[0].objects[1].aperture;
    assert_ne!(turned, 10);
    assert_eq!(board.layers[0].objects[0].aperture, 10);
    assert_eq!(board.layers[0].objects[2].aperture, 10);
    assert_eq!(board.layers[0].apertures[&10].shape, original);
    assert!((rotation_of(&board.layers[0].apertures[&turned].shape) - 90.0).abs() < 1e-9);
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[1])[0],
        Point::new(Nm::ZERO, Nm::new(1_000_000))
    );

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects[1].aperture, 10);
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[1])[0],
        Point::new(Nm::new(1_000_000), Nm::ZERO)
    );
    assert_eq!(board.layers[0].apertures[&10].shape, original);

    history.redo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects[1].aperture, turned);
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[1])[0],
        Point::new(Nm::ZERO, Nm::new(1_000_000))
    );
}

#[test]
fn a_single_layer_rotate_turns_its_aperture_at_right_and_arbitrary_angles() {
    let mut board = flash_board(
        &[(10, rectangle(2_000_000, 1_000_000, 0.0))],
        &[(10, 1_000_000, 0)],
    );
    let mut history = History::new(10);
    rotate(&mut board, &mut history, 0, &[0], Point::ORIGIN, 90.0).unwrap();
    let turned = board.layers[0].objects[0].aperture;
    assert_ne!(turned, 10);
    history.undo(&mut board).unwrap();

    rotate(&mut board, &mut history, 0, &[0], Point::ORIGIN, 45.0).unwrap();
    let angled = board.layers[0].objects[0].aperture;
    assert_ne!(angled, 10);
    assert!((rotation_of(&board.layers[0].apertures[&angled].shape) - 45.0).abs() < 1e-9);
}

#[test]
fn mirroring_a_mixed_layer_mirrors_non_symmetric_flashes_and_keeps_the_circle() {
    let circle = ApertureShape::Circle {
        diameter: Nm::new(500_000),
    };
    let rect = rectangle(2_000_000, 1_000_000, 0.0);
    let obround = ApertureShape::Obround {
        width: Nm::new(2_000_000),
        height: Nm::new(1_000_000),
        rotation: Deg::new(30.0),
    };
    let originals = [circle.clone(), rect.clone(), obround.clone()];
    let mut board = flash_board(
        &[(10, circle), (11, rect), (12, obround)],
        &[(10, 1_000_000, 0), (11, 2_000_000, 0), (12, 3_000_000, 0)],
    );
    let mut history = History::new(10);
    mirror_many(
        &mut board,
        &mut history,
        &[(0, 0), (0, 1), (0, 2)],
        Point::ORIGIN,
        false,
    )
    .unwrap();

    assert_eq!(board.layers[0].objects[0].aperture, 10);
    assert_eq!(board.layers[0].apertures[&10].shape, originals[0]);
    for (object, code) in [(1, 11), (2, 12)] {
        let mirrored = board.layers[0].objects[object].aperture;
        assert_ne!(mirrored, code);
        assert_eq!(
            board.layers[0].apertures[&mirrored].shape,
            originals[object].mirrored(Mirror::X)
        );
    }
    for (object, x) in [(0, -1_000_000), (1, -2_000_000), (2, -3_000_000)] {
        assert_eq!(
            board.layers[0].object_points(&board.layers[0].objects[object])[0],
            Point::new(Nm::new(x), Nm::ZERO)
        );
    }
}

#[test]
fn mirroring_a_subset_leaves_other_flashes_on_the_same_code() {
    let original = rectangle(2_000_000, 1_000_000, 20.0);
    let mut board = flash_board(
        &[(10, original.clone())],
        &[(10, 1_000_000, 0), (10, 2_000_000, 0), (10, 3_000_000, 0)],
    );
    let mut history = History::new(10);
    mirror(&mut board, &mut history, 0, &[1], Point::ORIGIN, false).unwrap();

    let mirrored = board.layers[0].objects[1].aperture;
    assert_ne!(mirrored, 10);
    assert_eq!(board.layers[0].objects[0].aperture, 10);
    assert_eq!(board.layers[0].objects[2].aperture, 10);
    assert_eq!(board.layers[0].apertures[&10].shape, original);
    assert_eq!(
        board.layers[0].apertures[&mirrored].shape,
        original.mirrored(Mirror::X)
    );
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[1])[0],
        Point::new(Nm::new(-2_000_000), Nm::ZERO)
    );
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[0])[0],
        Point::new(Nm::new(1_000_000), Nm::ZERO)
    );
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[2])[0],
        Point::new(Nm::new(3_000_000), Nm::ZERO)
    );

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects[1].aperture, 10);
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[1])[0],
        Point::new(Nm::new(2_000_000), Nm::ZERO)
    );
    assert_eq!(board.layers[0].apertures[&10].shape, original);

    history.redo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects[1].aperture, mirrored);
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[1])[0],
        Point::new(Nm::new(-2_000_000), Nm::ZERO)
    );
}

#[test]
fn a_double_mirror_returns_the_original_aperture_and_code() {
    for horizontal in [false, true] {
        let axis = if horizontal { Mirror::Y } else { Mirror::X };
        let original = rectangle(2_000_000, 1_000_000, 20.0);
        let mut board = flash_board(&[(10, original.clone())], &[(10, 1_000_000, 0)]);
        let mut history = History::new(10);
        mirror_many(
            &mut board,
            &mut history,
            &[(0, 0)],
            Point::ORIGIN,
            horizontal,
        )
        .unwrap();
        let once = board.layers[0].objects[0].aperture;
        assert_ne!(once, 10);
        assert_eq!(
            board.layers[0].apertures[&once].shape,
            original.mirrored(axis)
        );

        mirror_many(
            &mut board,
            &mut history,
            &[(0, 0)],
            Point::ORIGIN,
            horizontal,
        )
        .unwrap();
        assert_eq!(board.layers[0].objects[0].aperture, 10);
        assert_eq!(board.layers[0].apertures[&10].shape, original);
        assert_eq!(
            board.layers[0].object_points(&board.layers[0].objects[0])[0],
            Point::new(Nm::new(1_000_000), Nm::ZERO)
        );
    }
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

#[test]
fn rotating_a_rectangle_flash_by_forty_five_degrees_turns_its_aperture() {
    let mut board = flash_board(
        &[(10, rectangle(2_000_000, 1_000_000, 0.0))],
        &[(10, 1_000_000, 0)],
    );
    let mut history = History::new(10);
    rotate_many(&mut board, &mut history, &[(0, 0)], Point::ORIGIN, 45.0).unwrap();
    let code = board.layers[0].objects[0].aperture;
    assert_ne!(code, 10);
    let shape = &board.layers[0].apertures[&code].shape;
    assert!((rotation_of(shape) - 45.0).abs() < 1e-9, "{shape:?}");
    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects[0].aperture, 10);
    assert_eq!(
        board.layers[0].apertures[&10].shape,
        rectangle(2_000_000, 1_000_000, 0.0)
    );
}

#[test]
fn rotating_an_outline_flash_by_an_arbitrary_angle_turns_its_boundary() {
    let outline = ApertureShape::Outline {
        points: vec![
            Point::new(Nm::new(1_000_000), Nm::ZERO),
            Point::new(Nm::ZERO, Nm::new(1_000_000)),
            Point::new(Nm::new(-1_000_000), Nm::ZERO),
        ],
    };
    let mut board = flash_board(&[(10, outline.clone())], &[(10, 0, 0)]);
    let mut history = History::new(10);
    rotate_many(&mut board, &mut history, &[(0, 0)], Point::ORIGIN, 30.0).unwrap();
    let code = board.layers[0].objects[0].aperture;
    assert_ne!(code, 10);
    let ApertureShape::Outline { points } = &board.layers[0].apertures[&code].shape else {
        panic!("the outline changed family");
    };
    assert_eq!(points[0], Point::new(Nm::new(866_025), Nm::new(500_000)));
    assert_eq!(
        outline.rotated_by(30.0).outline(),
        board.layers[0].apertures[&code].shape.outline()
    );
    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects[0].aperture, 10);
}

#[test]
fn rotating_a_macro_flash_by_an_arbitrary_angle_turns_its_parts() {
    let macro_shape = ApertureShape::Macro {
        shapes: vec![etcharion_model::MacroShape::Rectangle {
            centre: Point::new(Nm::new(1_000_000), Nm::ZERO),
            width: Nm::new(2_000_000),
            height: Nm::new(1_000_000),
            rotation: Deg::new(10.0),
        }],
    };
    let mut board = flash_board(&[(10, macro_shape)], &[(10, 0, 0)]);
    let mut history = History::new(10);
    rotate_many(&mut board, &mut history, &[(0, 0)], Point::ORIGIN, 30.0).unwrap();
    let code = board.layers[0].objects[0].aperture;
    let ApertureShape::Macro { shapes } = &board.layers[0].apertures[&code].shape else {
        panic!("the macro changed family");
    };
    let etcharion_model::MacroShape::Rectangle {
        centre, rotation, ..
    } = &shapes[0]
    else {
        panic!("the macro part changed family");
    };
    assert_eq!(*centre, Point::new(Nm::new(866_025), Nm::new(500_000)));
    assert!((rotation.get() - 40.0).abs() < 1e-9);
}

#[test]
fn copy_many_to_another_layer_remaps_the_aperture_attributes_and_offset() {
    let mut board = flash_board(
        &[(10, rectangle(2_000_000, 1_000_000, 0.0))],
        &[(10, 1_000_000, 0)],
    );
    let attributes = std::collections::BTreeMap::from([(".N".to_owned(), "GND".to_owned())]);
    let id = board.layers[0].intern_attributes(&attributes);
    board.layers[0].assign_attributes(0, id);
    board.layers[0].apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: rectangle(2_000_000, 1_000_000, 0.0),
        },
    );
    board.push(Layer::new("bottom", LayerKind::Copper, LayerSide::Bottom));
    let mut history = History::new(10);

    let copies = copy_many_to(
        &mut board,
        &mut history,
        &[(0, 0)],
        Some(1),
        Nm::new(500_000),
        Nm::new(-250_000),
    )
    .unwrap();
    assert_eq!(copies, vec![(1, 0)]);
    assert_eq!(board.layers[0].objects.len(), 1, "the source stays put");
    assert_eq!(board.layers[1].objects.len(), 1);
    let copied = &board.layers[1].objects[0];
    assert_ne!(copied.aperture, 0, "the copy keeps an aperture");
    let shape = &board.layers[1].apertures[&copied.aperture].shape;
    assert_eq!(*shape, rectangle(2_000_000, 1_000_000, 0.0));
    assert_eq!(
        board.layers[1].object_points(copied)[0],
        Point::new(Nm::new(1_500_000), Nm::new(-250_000))
    );
    let attrs = board.layers[1]
        .object_attributes(copied)
        .expect("the attribute set followed the copy");
    assert_eq!(attrs.get(".N").map(String::as_str), Some("GND"));

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[1].objects.len(), 0);
    assert_eq!(board.layers[0].objects.len(), 1);
    history.redo(&mut board).unwrap();
    assert_eq!(board.layers[1].objects.len(), 1);
    let redone = &board.layers[1].objects[0];
    assert_eq!(
        board.layers[1].object_points(redone)[0],
        Point::new(Nm::new(1_500_000), Nm::new(-250_000))
    );
    assert!(
        board.layers[1]
            .object_attributes(redone)
            .is_some_and(|attrs| attrs.get(".N").is_some_and(|net| net == "GND"))
    );
}

#[test]
fn copy_many_to_reuses_an_identical_aperture_on_the_target_layer() {
    let mut board = flash_board(
        &[(10, rectangle(2_000_000, 1_000_000, 0.0))],
        &[(10, 1_000_000, 0)],
    );
    let shape = rectangle(2_000_000, 1_000_000, 0.0);
    let mut target = Layer::new("bottom", LayerKind::Copper, LayerSide::Bottom);
    target.apertures.insert(
        42,
        Aperture {
            code: 42,
            shape: shape.clone(),
        },
    );
    board.push(target);
    let mut history = History::new(10);
    let copies = copy_many_to(
        &mut board,
        &mut history,
        &[(0, 0)],
        Some(1),
        Nm::ZERO,
        Nm::ZERO,
    )
    .unwrap();
    assert_eq!(copies, vec![(1, 0)]);
    assert_eq!(board.layers[1].objects[0].aperture, 42);
    assert_eq!(
        board.layers[1].apertures.len(),
        1,
        "no extra D-code was made"
    );
}

#[test]
fn copy_many_to_the_same_layer_keeps_the_code_and_applies_the_offset() {
    let mut board = flash_board(
        &[(10, rectangle(2_000_000, 1_000_000, 0.0))],
        &[(10, 1_000_000, 0)],
    );
    let mut history = History::new(10);
    let copies = copy_many_to(
        &mut board,
        &mut history,
        &[(0, 0)],
        None,
        Nm::new(250_000),
        Nm::new(300_000),
    )
    .unwrap();
    assert_eq!(copies, vec![(0, 1)]);
    assert_eq!(board.layers[0].objects[1].aperture, 10);
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[1])[0],
        Point::new(Nm::new(1_250_000), Nm::new(300_000))
    );
    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 1);
}
