//! Placing a flash and turning drawn geometry into one.

use super::super::*;
use super::support::board;
use etcharion_model::{Nm, ObjectKind, Point};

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
