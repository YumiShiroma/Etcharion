//! Placing a flash and turning drawn geometry into one.

use super::super::*;
use super::support::board;
use etcharion_model::{ApertureShape, Deg, Nm, ObjectKind, Point};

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
        ApertureShape::Rectangle { width, height, rotation, .. }
            if width == Nm::new(1_000_000)
                && height == Nm::new(500_000)
                && rotation == Deg::ZERO
    ));
    let centre = board.layers[0].object_points(&object)[0];
    assert_eq!(centre, Point::new(Nm::new(500_000), Nm::new(250_000)));

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects[1].kind, ObjectKind::Region);
}

#[test]
fn drawing_to_flash_turns_a_round_trace_into_an_obround_capsule() {
    let mut board = board();
    board.layers[0].objects[0].width = Nm::new(200_000);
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
    assert_ne!(object.aperture, 10, "the capsule needs its own aperture");
    assert!(matches!(
        board.layers[0].apertures[&object.aperture].shape,
        ApertureShape::Obround { width, height, rotation }
            if width == Nm::new(1_200_000)
                && height == Nm::new(200_000)
                && rotation == Deg::ZERO
    ));
    let centre = board.layers[0].object_points(&object)[0];
    assert_eq!(centre, Point::new(Nm::new(500_000), Nm::new(0)));
}

#[test]
fn identical_vertical_round_traces_share_one_obround_aperture() {
    let mut board = board();
    board.layers[0].objects.clear();
    board.layers[0].apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(400_000),
            },
        },
    );
    for x in [0, 2_000_000] {
        board.layers[0].add_object(
            ObjectKind::Trace,
            10,
            Nm::new(400_000),
            &[
                Point::new(Nm::new(x), Nm::new(0)),
                Point::new(Nm::new(x), Nm::new(1_000_000)),
            ],
            &[],
        );
    }
    let mut history = History::new(10);
    draw_to_flash(&mut board, &mut history, 0, &[0, 1]).unwrap();
    let first = board.layers[0].objects[0].aperture;
    let second = board.layers[0].objects[1].aperture;
    assert_eq!(first, second, "the same capsule got two D-codes");
    assert_eq!(first, 11);
    assert!(matches!(
        board.layers[0].apertures[&first].shape,
        ApertureShape::Obround { width, height, rotation }
            if width == Nm::new(1_400_000)
                && height == Nm::new(400_000)
                && rotation == Deg::new(90.0)
    ));
}

#[test]
fn a_rotated_region_becomes_a_rotated_rectangle() {
    let mut board = board();
    let corner = |x: i64, y: i64| Point::new(Nm::new(x), Nm::new(y));
    board.layers[0].add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            corner(0, 0),
            corner(600_000, 800_000),
            corner(200_000, 1_100_000),
            corner(-400_000, 300_000),
        ],
        &[],
    );
    let mut history = History::new(10);
    let count = draw_to_flash(&mut board, &mut history, 0, &[1]).unwrap();
    assert_eq!(count, 1);
    let object = board.layers[0].objects[1];
    let aperture = &board.layers[0].apertures[&object.aperture];
    let ApertureShape::Rectangle {
        width,
        height,
        rotation,
        ..
    } = aperture.shape
    else {
        panic!(
            "a rotated rectangle stayed an outline: {:?}",
            aperture.shape
        );
    };
    assert_eq!(width, Nm::new(1_000_000));
    assert_eq!(height, Nm::new(500_000));
    assert!((rotation.get() - 53.130_102_359).abs() < 0.001);
}

#[test]
fn identical_noisy_rectangles_share_one_aperture() {
    let mut board = board();
    let corner = |x: i64, y: i64| Point::new(Nm::new(x), Nm::new(y));
    board.layers[0].add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            corner(0, 0),
            corner(600_000, 800_000),
            corner(200_000, 1_100_000),
            corner(-400_000, 300_000),
            corner(0, 0),
        ],
        &[],
    );
    board.layers[0].add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            corner(5_400_000, 8_200_001),
            corner(5_800_000, 7_900_000),
            corner(5_200_000, 7_100_000),
            corner(4_800_000, 7_400_000),
        ],
        &[],
    );
    let mut history = History::new(10);
    let count = draw_to_flash(&mut board, &mut history, 0, &[1, 2]).unwrap();
    assert_eq!(count, 2);
    let first = board.layers[0].objects[1].aperture;
    let second = board.layers[0].objects[2].aperture;
    assert_eq!(first, second, "the rounded copy got its own D-code");
    assert_eq!(board.layers[0].apertures.len(), 1);
}

#[test]
fn different_rectangle_sizes_keep_different_apertures() {
    let mut board = board();
    let corner = |x: i64, y: i64| Point::new(Nm::new(x), Nm::new(y));
    board.layers[0].add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            corner(0, 0),
            corner(1_000_000, 0),
            corner(1_000_000, 500_000),
            corner(0, 500_000),
        ],
        &[],
    );
    board.layers[0].add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            corner(3_000_000, 0),
            corner(4_001_000, 0),
            corner(4_001_000, 500_000),
            corner(3_000_000, 500_000),
        ],
        &[],
    );
    let mut history = History::new(10);
    draw_to_flash(&mut board, &mut history, 0, &[1, 2]).unwrap();
    assert_ne!(
        board.layers[0].objects[1].aperture,
        board.layers[0].objects[2].aperture
    );
    assert_eq!(board.layers[0].apertures.len(), 2);
}

#[test]
fn a_rotated_region_reuses_a_matching_standard_rectangle() {
    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: ApertureShape::Rectangle {
                width: Nm::new(1_000_000),
                height: Nm::new(500_000),
                rotation: Deg::new(53.1301),
                corner: etcharion_model::CornerStyle::Square,
                mirror: etcharion_model::Mirror::None,
                corner_size: Nm::ZERO,
            },
        },
    );
    let corner = |x: i64, y: i64| Point::new(Nm::new(x), Nm::new(y));
    board.layers[0].add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            corner(0, 0),
            corner(600_000, 800_000),
            corner(200_000, 1_100_000),
            corner(-400_000, 300_000),
        ],
        &[],
    );
    let mut history = History::new(10);
    draw_to_flash(&mut board, &mut history, 0, &[1]).unwrap();
    assert_eq!(board.layers[0].objects[1].aperture, 10);
    assert_eq!(board.layers[0].apertures.len(), 1);
}

#[test]
fn identical_outline_regions_share_one_aperture_with_noise_and_reordered_vertices() {
    let mut board = board();
    let corner = |x: i64, y: i64| Point::new(Nm::new(x), Nm::new(y));
    board.layers[0].add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[corner(0, 0), corner(2_000_000, 0), corner(0, 1_000_000)],
        &[],
    );
    board.layers[0].add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            corner(4_000_050, 5_999_950),
            corner(6_000_000, 5_000_000),
            corner(4_000_000, 5_000_000),
        ],
        &[],
    );
    let mut history = History::new(10);
    draw_to_flash(&mut board, &mut history, 0, &[1, 2]).unwrap();
    let first = board.layers[0].objects[1].aperture;
    assert_eq!(board.layers[0].objects[2].aperture, first);
    assert!(matches!(
        board.layers[0].apertures[&first].shape,
        ApertureShape::Outline { .. }
    ));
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
