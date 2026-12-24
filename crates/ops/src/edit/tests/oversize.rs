//! Growing traces and pads, in place or onto a new layer.

use super::super::*;
use super::support::board;
use etcharion_model::{Nm, ObjectKind, Point};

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
fn oversizing_keeps_the_turn_of_a_rotated_pad() {
    use etcharion_model::{ApertureShape, Deg};
    let mut board = board();
    let shape = ApertureShape::Obround {
        width: Nm::new(1_550_000),
        height: Nm::new(350_000),
        rotation: Deg::ZERO,
    };
    board.layers[0]
        .apertures
        .insert(10, etcharion_model::Aperture { code: 10, shape });
    board.layers[0].add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(2_000_000), Nm::new(3_000_000))],
        &[],
    );
    let mut history = History::new(10);
    rotate_many(&mut board, &mut history, &[(0, 1)], Point::ORIGIN, 90.0).unwrap();
    oversize(&mut board, &mut history, 0, &[1], Nm::new(100_000), 100.0).unwrap();
    let code = board.layers[0].objects[1].aperture;
    let shape = &board.layers[0].apertures[&code].shape;
    let ApertureShape::Obround {
        width,
        height,
        rotation,
    } = shape
    else {
        panic!("the resized pad changed family");
    };
    assert_eq!(*width, Nm::new(1_650_000));
    assert_eq!(*height, Nm::new(450_000));
    assert!(
        (rotation.get() - 90.0).abs() < 1e-9,
        "the pad keeps its turn: {}",
        rotation.get()
    );
}

#[test]
fn oversizing_a_rotated_home_plate_keeps_its_cut_and_turn() {
    use etcharion_model::{ApertureShape, Deg, HomePlateVariant};
    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: ApertureShape::HomePlate {
                width: Nm::new(2_000_000),
                height: Nm::new(1_000_000),
                cut: Nm::new(200_000),
                corner_radius: Nm::new(100_000),
                rotation: Deg::new(30.0),
                variant: HomePlateVariant::Plain,
            },
        },
    );
    board.layers[0].add_object(ObjectKind::Flash, 10, Nm::ZERO, &[Point::ORIGIN], &[]);
    let mut history = History::new(10);
    let count = oversize(&mut board, &mut history, 0, &[1], Nm::new(100_000), 100.0).unwrap();
    assert_eq!(count, 1);
    let code = board.layers[0].objects[1].aperture;
    let ApertureShape::HomePlate {
        width,
        height,
        rotation,
        ..
    } = &board.layers[0].apertures[&code].shape
    else {
        panic!("the resized plate changed family");
    };
    assert_eq!((*width, *height), (Nm::new(2_100_000), Nm::new(1_100_000)));
    assert!((rotation.get() - 30.0).abs() < 1e-9);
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
fn percent_scales_both_sides_of_a_rectangle_equally() {
    use etcharion_model::{ApertureShape, CornerStyle, Deg, Mirror};
    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: ApertureShape::Rectangle {
                width: Nm::new(1_650_000),
                height: Nm::new(250_000),
                rotation: Deg::ZERO,
                corner: CornerStyle::Round,
                mirror: Mirror::None,
                corner_size: Nm::new(200_000),
            },
        },
    );
    board.layers[0].add_object(ObjectKind::Flash, 10, Nm::ZERO, &[Point::ORIGIN], &[]);
    let mut history = History::new(10);
    oversize(&mut board, &mut history, 0, &[1], Nm::ZERO, 95.0).unwrap();
    let code = board.layers[0].objects[1].aperture;
    let ApertureShape::Rectangle {
        width,
        height,
        corner_size,
        ..
    } = &board.layers[0].apertures[&code].shape
    else {
        panic!("the rectangle changed family");
    };
    assert_eq!((*width, *height), (Nm::new(1_567_500), Nm::new(237_500)));
    assert_eq!(*corner_size, Nm::new(190_000));
    let before = 1_650_000.0 / 250_000.0;
    let after = width.get() as f64 / height.get() as f64;
    assert!(
        (before - after).abs() < 1e-9,
        "the rectangle keeps its aspect ratio"
    );
}

#[test]
fn oversizing_an_outline_scales_about_its_centre_and_offsets_its_sides() {
    use etcharion_model::ApertureShape;
    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: ApertureShape::Outline {
                points: vec![
                    Point::new(Nm::new(500_000), Nm::new(-500_000)),
                    Point::new(Nm::new(1_500_000), Nm::new(-500_000)),
                    Point::new(Nm::new(1_500_000), Nm::new(500_000)),
                    Point::new(Nm::new(500_000), Nm::new(500_000)),
                ],
            },
        },
    );
    board.layers[0].add_object(ObjectKind::Flash, 10, Nm::ZERO, &[Point::ORIGIN], &[]);
    let mut history = History::new(10);
    oversize(&mut board, &mut history, 0, &[1], Nm::new(100_000), 50.0).unwrap();
    let code = board.layers[0].objects[1].aperture;
    let ApertureShape::Outline { points } = &board.layers[0].apertures[&code].shape else {
        panic!("the outline changed family");
    };
    let min_x = points.iter().map(|p| p.x.get()).min().unwrap();
    let max_x = points.iter().map(|p| p.x.get()).max().unwrap();
    let min_y = points.iter().map(|p| p.y.get()).min().unwrap();
    let max_y = points.iter().map(|p| p.y.get()).max().unwrap();
    // 1 mm scaled to 50 % is 0.5 mm, then the 0.1 mm change adds 0.05 mm
    // per side: 0.6 mm across, centred on the original 1 mm × 1 mm square.
    assert!((max_x - min_x - 600_000).abs() <= 2_000, "{min_x}..{max_x}");
    assert!((max_y - min_y - 600_000).abs() <= 2_000, "{min_y}..{max_y}");
    assert!((min_x + max_x - 2_000_000).abs() <= 2_000, "centre x moved");
    assert!((min_y + max_y).abs() <= 2_000, "centre y moved");
}

#[test]
fn shrinking_an_outline_erodes_its_points() {
    use etcharion_model::ApertureShape;
    let mut board = board();
    board.layers[0].apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: ApertureShape::Outline {
                points: vec![
                    Point::new(Nm::new(-500_000), Nm::new(-500_000)),
                    Point::new(Nm::new(500_000), Nm::new(-500_000)),
                    Point::new(Nm::new(500_000), Nm::new(500_000)),
                    Point::new(Nm::new(-500_000), Nm::new(500_000)),
                ],
            },
        },
    );
    board.layers[0].add_object(ObjectKind::Flash, 10, Nm::ZERO, &[Point::ORIGIN], &[]);
    let mut history = History::new(10);
    oversize(&mut board, &mut history, 0, &[1], Nm::new(-200_000), 100.0).unwrap();
    let code = board.layers[0].objects[1].aperture;
    let ApertureShape::Outline { points } = &board.layers[0].apertures[&code].shape else {
        panic!("the outline changed family");
    };
    let width = points.iter().map(|p| p.x.get()).max().unwrap()
        - points.iter().map(|p| p.x.get()).min().unwrap();
    let height = points.iter().map(|p| p.y.get()).max().unwrap()
        - points.iter().map(|p| p.y.get()).min().unwrap();
    assert!((width - 800_000).abs() <= 2_000, "{width}");
    assert!((height - 800_000).abs() <= 2_000, "{height}");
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
