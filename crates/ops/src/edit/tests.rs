use super::*;
use etcharion_model::{LayerColors, LayerKind, LayerSide, LayerType, ObjectKind};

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
fn adding_a_layer_is_one_undo_step_and_the_name_never_collides() {
    let mut board = board();
    let mut history = History::new(10);
    let first = add_layer(&mut board, &mut history, LayerType::SilkscreenTop);
    assert_eq!(board.layers[first].ty, LayerType::SilkscreenTop);
    assert_eq!(board.layers[first].side, LayerSide::Top);
    let second = add_layer(&mut board, &mut history, LayerType::Graphic);
    assert_ne!(board.layers[first].name, board.layers[second].name);

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers.len(), first + 1);
    history.undo(&mut board).unwrap();
    assert_eq!(board.layers.len(), 1);
}

#[test]
fn deleting_a_layer_can_be_undone() {
    let mut board = board();
    let mut history = History::new(10);
    delete_layer(&mut board, &mut history, 0).unwrap();
    assert!(board.layers.is_empty());
    history.undo(&mut board).unwrap();
    assert_eq!(board.layers.len(), 1);
    assert_eq!(board.layers[0].name, "t");
}

#[test]
fn a_layer_can_be_moved_in_the_stack() {
    let mut board = board();
    let mut history = History::new(10);
    let _ = add_layer(&mut board, &mut history, LayerType::Bottom);
    let top = board.layers[0].name.clone();
    move_layer(&mut board, &mut history, 0, 1).unwrap();
    assert_eq!(board.layers[1].name, top);
}

#[test]
fn aligning_a_layer_moves_it_by_the_centres_and_undoes_in_one_step() {
    let mut board = board();
    let mut history = History::new(10);
    // The layer that stays: the trace sits at the centre of (0..1 mm, 0).
    // The layer that moves: one pad at (10 mm, 5 mm).
    let mut source = Layer::new("B", LayerKind::Copper, LayerSide::Top);
    source.apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: etcharion_model::ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    source.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(10_000_000), Nm::new(5_000_000))],
        &[],
    );
    board.push(source);

    let shift = align_layer(&mut board, &mut history, 1, 0, 0, 0)
        .unwrap()
        .expect("the two centres differ");
    assert_eq!(shift.dx, Nm::new(-9_500_000));
    assert_eq!(shift.dy, Nm::new(-5_000_000));
    let pad = board.layers[1].object_points(&board.layers[1].objects[0])[0];
    assert_eq!(
        pad,
        Point::new(Nm::new(500_000), Nm::new(0)),
        "the pad's centre lands on the reference object's centre"
    );
    assert_eq!(
        board.layers[1].object_points(&board.layers[1].objects[0])[0].x,
        Nm::new(500_000)
    );
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[0])[0],
        Point::new(Nm::new(0), Nm::new(0)),
        "the reference layer never moves"
    );

    history.undo(&mut board).unwrap();
    let back = board.layers[1].object_points(&board.layers[1].objects[0])[0];
    assert_eq!(back, Point::new(Nm::new(10_000_000), Nm::new(5_000_000)));
}

#[test]
fn an_alignment_of_coincident_centres_records_nothing() {
    let mut board = board();
    let mut source = Layer::new("B", LayerKind::Copper, LayerSide::Top);
    // The trace's bounds centre is (0.5 mm, 0); this region shares it.
    source.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            Point::new(Nm::new(250_000), Nm::new(-250_000)),
            Point::new(Nm::new(750_000), Nm::new(-250_000)),
            Point::new(Nm::new(750_000), Nm::new(250_000)),
            Point::new(Nm::new(250_000), Nm::new(250_000)),
        ],
        &[],
    );
    board.push(source);
    let mut history = History::new(10);

    let shift = align_layer(&mut board, &mut history, 1, 0, 0, 0).unwrap();
    assert!(shift.is_none(), "coincident centres move nothing");
    assert!(history.undo(&mut board).is_none(), "nothing was recorded");
}

#[test]
fn an_added_polygon_keeps_its_ring_and_width() {
    let mut board = board();
    let mut history = History::new(10);
    let ring = [
        Point::new(Nm::new(0), Nm::new(0)),
        Point::new(Nm::new(1_000_000), Nm::new(0)),
        Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
        Point::new(Nm::new(0), Nm::new(1_000_000)),
    ];
    let count = add_polygon(&mut board, &mut history, 0, &ring, Nm::new(200_000)).unwrap();
    assert_eq!(count, 1);
    let object = board.layers[0].objects[1];
    assert_eq!(object.kind, ObjectKind::Polygon);
    assert_eq!(object.width, Nm::new(200_000));
    assert_eq!(
        board.layers[0].object_points(&object).len(),
        4,
        "the ring is stored without a repeated first point"
    );

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 1);
}

#[test]
fn an_added_trace_is_one_commit_and_one_undo() {
    let mut board = board();
    let mut history = History::new(10);
    let points = [
        Point::new(Nm::new(0), Nm::new(0)),
        Point::new(Nm::new(1_000_000), Nm::new(0)),
        Point::new(Nm::new(0), Nm::new(0)),
    ];
    let count = add_trace(&mut board, &mut history, 0, &points, Nm::new(200_000)).unwrap();
    assert_eq!(count, 1);
    let object = board.layers[0].objects[1];
    assert_eq!(object.kind, ObjectKind::Trace);
    assert_eq!(object.width, Nm::new(200_000));
    assert_eq!(object.aperture, 10, "a drawn trace gets a D-code");
    let aperture = board.layers[0].apertures.get(&10).expect("the aperture");
    assert_eq!(
        aperture.shape,
        etcharion_model::ApertureShape::Circle {
            diameter: Nm::new(200_000)
        }
    );

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 1);
}

#[test]
fn a_trace_reuses_a_circle_of_its_width_and_adds_another_for_a_new_one() {
    let mut board = board();
    let mut history = History::new(10);
    let points = [
        Point::new(Nm::new(0), Nm::new(0)),
        Point::new(Nm::new(1_000_000), Nm::new(0)),
    ];
    let base = board.layers[0].objects.len();
    add_trace(&mut board, &mut history, 0, &points, Nm::new(200_000)).unwrap();
    add_trace(&mut board, &mut history, 0, &points, Nm::new(200_000)).unwrap();
    add_trace(&mut board, &mut history, 0, &points, Nm::new(300_000)).unwrap();
    let codes = board.layers[0]
        .objects
        .iter()
        .skip(base)
        .map(|object| object.aperture)
        .collect::<Vec<_>>();
    assert_eq!(codes, vec![10, 10, 11], "same width, same code");
}

#[test]
fn added_regions_are_one_commit_and_one_undo() {
    let mut board = board();
    let mut history = History::new(10);
    let square = vec![
        Point::new(Nm::new(0), Nm::new(0)),
        Point::new(Nm::new(1_000_000), Nm::new(0)),
        Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
        Point::new(Nm::new(0), Nm::new(1_000_000)),
    ];
    let hole = vec![
        Point::new(Nm::new(300_000), Nm::new(300_000)),
        Point::new(Nm::new(300_000), Nm::new(700_000)),
        Point::new(Nm::new(700_000), Nm::new(700_000)),
        Point::new(Nm::new(700_000), Nm::new(300_000)),
    ];
    let shapes = vec![(square, vec![hole])];

    let count = add_regions(&mut board, &mut history, 0, &shapes, "add text").unwrap();
    assert_eq!(count, 1);
    assert_eq!(board.layers[0].objects.len(), 2);
    let object = board.layers[0].objects[1];
    assert_eq!(object.kind, ObjectKind::Region);
    assert_eq!(board.layers[0].object_holes(&object).count(), 1);

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 1);
}

#[test]
fn a_quick_part_collects_the_pads_and_undoes_in_one_step() {
    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: etcharion_model::ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    board.layers[0].add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(1_000_000), Nm::new(2_000_000))],
        &[],
    );
    board.layers[0].add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(3_000_000), Nm::new(2_000_000))],
        &[],
    );
    let mut history = History::new(10);

    let index = quick_part(
        &mut board,
        &mut history,
        &[(0, 1), (0, 2)],
        LayerSide::Bottom,
        "R11",
    )
    .unwrap();
    let component = &board.components[index];
    assert_eq!(component.reference, "R11");
    assert_eq!(component.side, LayerSide::Bottom);
    assert_eq!(component.pins.len(), 2);
    assert_eq!(
        component.pins[1].position,
        Point::new(Nm::new(3_000_000), Nm::new(2_000_000))
    );
    assert_eq!(
        component.position,
        Point::new(Nm::new(2_000_000), Nm::new(2_000_000)),
        "the centre of the rectangle around the pads"
    );

    history.undo(&mut board).unwrap();
    assert!(board.components.is_empty(), "undo removes the component");
    assert_eq!(board.layers[0].objects.len(), 3, "the pads stay");
}

#[test]
fn a_quick_part_refuses_a_taken_designator_and_a_trace() {
    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: etcharion_model::ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    board.layers[0].add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(1_000_000), Nm::ZERO)],
        &[],
    );
    let mut history = History::new(10);
    assert!(
        quick_part(&mut board, &mut history, &[(0, 0)], LayerSide::Top, "R1").is_err(),
        "object 0 is the trace, not a pad"
    );
    assert!(matches!(
        quick_part(&mut board, &mut history, &[(0, 1)], LayerSide::Top, ""),
        Err(EditError::EmptyReference)
    ));
    quick_part(&mut board, &mut history, &[(0, 1)], LayerSide::Top, "R1").unwrap();
    assert!(matches!(
        quick_part(&mut board, &mut history, &[(0, 1)], LayerSide::Top, "r1"),
        Err(EditError::DuplicateReference(_))
    ));
    let before = board.components.len();
    assert_eq!(before, 1);
}

#[test]
fn a_placed_flash_is_appended_and_undoes_in_one_step() {
    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: etcharion_model::ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    let mut history = History::new(10);
    let at = Point::new(Nm::new(2_000_000), Nm::new(1_000_000));

    let index = place_flash(&mut board, &mut history, 0, 10, at).unwrap();
    assert_eq!(index, 1);
    assert_eq!(board.layers[0].objects.len(), 2);
    assert_eq!(board.layers[0].objects[1].kind, ObjectKind::Flash);
    assert_eq!(board.layers[0].objects[1].aperture, 10);
    assert_eq!(
        board.layers[0].object_points(&board.layers[0].objects[1])[0],
        at
    );

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 1);
}

#[test]
fn a_placed_flash_needs_its_d_code_on_the_layer() {
    let mut board = board();
    let mut history = History::new(10);
    assert!(
        place_flash(&mut board, &mut history, 0, 99, Point::ORIGIN).is_err(),
        "D99 is not defined on this layer"
    );
    assert_eq!(board.layers[0].objects.len(), 1);
}

#[test]
fn drawing_to_flash_turns_a_region_into_a_pad_with_its_own_aperture() {
    let mut board = board();
    board.layers[0].add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(500_000)),
            Point::new(Nm::new(0), Nm::new(500_000)),
        ],
        &[],
    );
    let mut history = History::new(10);

    let count = draw_to_flash(&mut board, &mut history, 0, &[1]).unwrap();
    assert_eq!(count, 1);
    let object = board.layers[0].objects[1];
    assert_eq!(object.kind, ObjectKind::Flash);
    assert_ne!(object.aperture, 0, "the flash carries a new D-code");
    let aperture = board.layers[0]
        .apertures
        .get(&object.aperture)
        .expect("the aperture was created");
    assert!(matches!(
        aperture.shape,
        etcharion_model::ApertureShape::Outline { .. }
    ));
    let centre = board.layers[0].object_points(&object)[0];
    assert_eq!(centre, Point::new(Nm::new(500_000), Nm::new(250_000)));

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects[1].kind, ObjectKind::Region);
}

#[test]
fn oversizing_thickens_a_trace_and_grows_a_pad_with_its_own_aperture() {
    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: etcharion_model::ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    board.layers[0].add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(2_000_000), Nm::new(0))],
        &[],
    );
    let mut history = History::new(10);

    let count = oversize(
        &mut board,
        &mut history,
        0,
        &[0, 1],
        Nm::new(100_000),
        100.0,
    )
    .unwrap();
    assert_eq!(count, 2);
    assert_eq!(board.layers[0].objects[0].width, Nm::new(200_000));
    let flash = board.layers[0].objects[1];
    assert_ne!(flash.aperture, 10, "the pad gets an aperture of its own");
    let aperture = board.layers[0].apertures.get(&flash.aperture).unwrap();
    assert!(matches!(
        aperture.shape,
        etcharion_model::ApertureShape::Circle { diameter } if diameter == Nm::new(1_100_000)
    ));

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects[0].width, Nm::new(100_000));
    assert_eq!(board.layers[0].objects[1].aperture, 10);
}

#[test]
fn oversizing_onto_a_new_layer_copies_the_positions_and_keeps_the_source() {
    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: etcharion_model::ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    let placed = Point::new(Nm::new(2_000_000), Nm::new(3_000_000));
    board.layers[0].add_object(ObjectKind::Flash, 10, Nm::ZERO, &[placed], &[]);
    let mut history = History::new(10);

    let index = oversize_to_new_layer(
        &mut board,
        &mut history,
        0,
        &[1],
        Nm::new(-250_000),
        100.0,
        "Resized",
    )
    .unwrap()
    .expect("a layer is created");
    assert_eq!(board.layers.len(), 2);
    assert_eq!(board.layers[index].name, "Resized");
    assert_eq!(
        board.layers[0].objects[1].aperture, 10,
        "the source is untouched"
    );
    let copy = board.layers[index].objects[0];
    assert_eq!(copy.kind, ObjectKind::Flash);
    assert_eq!(board.layers[index].object_points(&copy)[0], placed);
    let aperture = board.layers[index]
        .apertures
        .get(&copy.aperture)
        .expect("the copy carries its aperture");
    assert!(matches!(
        aperture.shape,
        etcharion_model::ApertureShape::Circle { diameter } if diameter == Nm::new(750_000)
    ));

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers.len(), 1, "undo removes the whole layer");
    assert_eq!(board.layers[0].objects.len(), 2);
}

#[test]
fn a_layer_created_by_oversizing_never_shares_a_name() {
    let mut board = board();
    let mut history = History::new(10);
    let first = oversize_to_new_layer(
        &mut board,
        &mut history,
        0,
        &[0],
        Nm::new(100_000),
        100.0,
        "Pads",
    )
    .unwrap()
    .expect("the trace is resized");
    let second = oversize_to_new_layer(
        &mut board,
        &mut history,
        0,
        &[0],
        Nm::new(200_000),
        100.0,
        "Pads",
    )
    .unwrap()
    .expect("the trace is resized again");
    assert_eq!(board.layers[first].name, "Pads");
    assert_eq!(board.layers[second].name, "Pads 2");
    assert_eq!(board.layers[first].objects[0].width, Nm::new(200_000));
    assert_eq!(board.layers[second].objects[0].width, Nm::new(300_000));
}

#[test]
fn a_new_layer_is_not_created_when_nothing_can_be_resized() {
    let mut board = board();
    let mut history = History::new(10);
    let target = oversize_to_new_layer(
        &mut board,
        &mut history,
        0,
        &[],
        Nm::new(100_000),
        100.0,
        "Pads",
    )
    .unwrap();
    assert!(target.is_none());
    assert_eq!(board.layers.len(), 1, "an empty result makes no layer");
}

#[test]
fn drawing_to_flash_converts_a_line_that_has_a_d_code() {
    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: etcharion_model::ApertureShape::Circle {
                diameter: Nm::new(200_000),
            },
        },
    );
    let mut history = History::new(10);
    let count = draw_to_flash(&mut board, &mut history, 0, &[0]).unwrap();
    assert_eq!(count, 1);
    let object = board.layers[0].objects[0];
    assert_eq!(object.kind, ObjectKind::Flash);
    assert_eq!(object.aperture, 10, "the line keeps its own aperture");
    let centre = board.layers[0].object_points(&object)[0];
    assert_eq!(centre, Point::new(Nm::new(500_000), Nm::new(0)));
}

#[test]
fn drawing_to_flash_leaves_a_line_without_a_d_code_alone() {
    let mut board = board();
    board.layers[0].objects[0].aperture = 0;
    let mut history = History::new(10);
    let count = draw_to_flash(&mut board, &mut history, 0, &[0]).unwrap();
    assert_eq!(count, 0, "a line without an aperture cannot be a pad");
    assert_eq!(board.layers[0].objects[0].kind, ObjectKind::Trace);
}

#[test]
fn an_aperture_change_reaches_every_flash_and_undoes_in_one_step() {
    use etcharion_model::{Aperture, ApertureShape};

    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    board.layers[0].apertures.insert(
        11,
        Aperture {
            code: 11,
            shape: ApertureShape::Circle {
                diameter: Nm::new(300_000),
            },
        },
    );
    let mut history = History::new(10);

    set_aperture_shape(
        &mut board,
        &mut history,
        0,
        10,
        ApertureShape::Rectangle {
            width: Nm::new(1_000_000),
            height: Nm::new(500_000),
            rotation: etcharion_model::Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: etcharion_model::Nm::ZERO,
        },
    )
    .unwrap();
    assert!(matches!(
        board.layers[0].apertures[&10].shape,
        ApertureShape::Rectangle { .. }
    ));
    assert!(matches!(
        board.layers[0].apertures[&11].shape,
        ApertureShape::Circle { .. }
    ));

    history.undo(&mut board).unwrap();
    assert!(matches!(
        board.layers[0].apertures[&10].shape,
        ApertureShape::Circle { .. }
    ));
    assert!(
        set_aperture_shape(
            &mut board,
            &mut history,
            0,
            99,
            ApertureShape::Circle {
                diameter: Nm::new(1)
            }
        )
        .is_err()
    );
}

#[test]
fn a_new_code_follows_the_highest_one_and_is_one_undo() {
    use etcharion_model::{Aperture, ApertureShape};
    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(200_000),
            },
        },
    );
    let mut history = History::new(10);
    let code = add_aperture_definition(
        &mut board,
        &mut history,
        0,
        ApertureShape::Circle {
            diameter: Nm::new(300_000),
        },
    )
    .unwrap();
    assert_eq!(code, 11, "the code after the highest one");
    assert_eq!(
        board.layers[0].apertures[&11].shape,
        ApertureShape::Circle {
            diameter: Nm::new(300_000)
        }
    );
    history.undo(&mut board).unwrap();
    assert!(!board.layers[0].apertures.contains_key(&11));
}

#[test]
fn a_type_change_repaints_a_layer_that_wore_its_old_palette() {
    let mut board = board();
    let mut history = History::new(10);
    let top = LayerColors::default_for(LayerType::Top);
    assert_eq!(board.layers[0].colors, top);

    set_layer_type(&mut board, &mut history, 0, LayerType::SilkscreenTop).unwrap();
    assert_eq!(
        board.layers[0].colors,
        LayerColors::default_for(LayerType::SilkscreenTop)
    );

    // A colour the user chose survives the next type change.
    board.layers[0].colors.draw = [1, 2, 3, 4];
    set_layer_type(&mut board, &mut history, 0, LayerType::Bottom).unwrap();
    assert_eq!(board.layers[0].colors.draw, [1, 2, 3, 4]);
}

#[test]
fn setting_a_layer_type_moves_the_side_and_undoes_in_one_step() {
    let mut board = board();
    let mut history = History::new(10);
    set_layer_type(&mut board, &mut history, 0, LayerType::Internal).unwrap();
    assert_eq!(board.layers[0].ty, LayerType::Internal);
    assert_eq!(board.layers[0].side, LayerSide::Inner);

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].ty, LayerType::Top);
    assert_eq!(board.layers[0].side, LayerSide::Top);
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
