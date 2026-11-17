//! Layers: adding, deleting, moving, aligning and changing their type or
//! apertures.

use super::super::*;
use super::support::board;
use etcharion_model::{
    Aperture, ApertureShape, Board, Layer, LayerColors, LayerKind, LayerSide, LayerType, Nm,
    ObjectKind, Point,
};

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

fn names(board: &Board) -> Vec<&str> {
    board
        .layers
        .iter()
        .map(|layer| layer.name.as_str())
        .collect()
}

#[test]
fn deleting_a_middle_layer_restores_the_whole_stack() {
    let mut board = board();
    board.push(Layer::new("m", LayerKind::Copper, LayerSide::Top));
    board.push(Layer::new("b", LayerKind::Copper, LayerSide::Top));
    let mut history = History::new(10);
    assert_eq!(names(&board), ["t", "m", "b"]);

    delete_layer(&mut board, &mut history, 1).unwrap();
    assert_eq!(names(&board), ["t", "b"]);
    history.undo(&mut board).unwrap();
    assert_eq!(
        names(&board),
        ["t", "m", "b"],
        "undo inserts, not overwrites"
    );
    history.redo(&mut board).unwrap();
    assert_eq!(names(&board), ["t", "b"], "redo removes it again");
}

#[test]
fn a_layer_can_be_moved_in_the_stack() {
    let mut board = board();
    let mut history = History::new(10);
    board.push(Layer::new("m", LayerKind::Copper, LayerSide::Top));
    board.push(Layer::new("b", LayerKind::Copper, LayerSide::Top));
    move_layer(&mut board, &mut history, 0, 2).unwrap();
    assert_eq!(names(&board), ["m", "b", "t"]);
    history.undo(&mut board).unwrap();
    assert_eq!(names(&board), ["t", "m", "b"], "undo swaps it back");
    history.redo(&mut board).unwrap();
    assert_eq!(names(&board), ["m", "b", "t"], "redo moves it again");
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

/// A layer holding one trace and one flash, the two things a colour tells apart.
fn board_with_a_flash_and_a_trace() -> Board {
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
    board.layers[0].add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(2_000_000), Nm::new(0))],
        &[],
    );
    board
}

#[test]
fn recolouring_a_flash_and_a_trace_is_one_step_and_undo_restores_both_colours() {
    let mut board = board_with_a_flash_and_a_trace();
    let kinds = board.layers[0]
        .objects
        .iter()
        .map(|object| object.kind)
        .collect::<Vec<_>>();
    assert_eq!(kinds, [ObjectKind::Trace, ObjectKind::Flash]);
    let before = board.layers[0].colors;
    let after = LayerColors {
        flash: [1, 2, 3, 255],
        draw: [4, 5, 6, 255],
    };
    let mut history = History::new(10);

    assert!(set_layer_colors(
        &mut board,
        &mut history,
        &[(0, after)],
        false
    ));

    assert_eq!(history.depth(), 1, "one recolour is one undo step");
    assert_eq!(board.layers[0].colors, after);

    history.undo(&mut board).unwrap();
    assert_eq!(
        board.layers[0].colors.flash, before.flash,
        "undo restores the flash colour"
    );
    assert_eq!(
        board.layers[0].colors.draw, before.draw,
        "and the trace colour"
    );
    assert_eq!(
        board.layers[0].objects.len(),
        2,
        "the objects themselves never moved"
    );

    history.redo(&mut board).unwrap();
    assert_eq!(board.layers[0].colors, after, "redo paints it again");
}

#[test]
fn a_picker_drag_folds_into_the_step_it_began() {
    let mut board = board_with_a_flash_and_a_trace();
    let before = board.layers[0].colors;
    let first = LayerColors {
        flash: [1, 2, 3, 255],
        draw: [4, 5, 6, 255],
    };
    let last = LayerColors {
        flash: [9, 8, 7, 255],
        draw: [6, 5, 4, 255],
    };
    let mut history = History::new(10);

    assert!(set_layer_colors(
        &mut board,
        &mut history,
        &[(0, first)],
        true
    ));
    assert!(set_layer_colors(
        &mut board,
        &mut history,
        &[(0, last)],
        true
    ));

    assert_eq!(history.depth(), 1, "the drag did not bury the stack");
    assert_eq!(board.layers[0].colors, last, "the last colour wins");
    history.undo(&mut board).unwrap();
    assert_eq!(
        board.layers[0].colors, before,
        "one undo returns the colour the drag started from"
    );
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
