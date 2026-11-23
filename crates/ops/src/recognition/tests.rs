use super::*;
use etcharion_model::{Layer, LayerKind, LayerSide, ObjectKind};

fn mm(value: f64) -> i64 {
    (value * 1_000_000.0).round() as i64
}

fn round_trip(shape: ApertureShape) {
    let found = recognise(&shape, TOLERANCE_NM);
    assert!(
        found.is_some(),
        "nothing recognised in {:?}",
        shape.outline().map(|rings| rings[0].len())
    );
}

#[test]
fn a_circle_is_recognised_as_a_circle() {
    let shape = ApertureShape::Circle {
        diameter: Nm::new(mm(1.2)),
    };
    let found = recognise(&shape, TOLERANCE_NM).expect("a circle");
    let ApertureShape::Circle { diameter } = found.shape else {
        panic!("expected a circle, got {:?}", found.shape);
    };
    assert!((diameter.get() - mm(1.2)).abs() <= 2_000);
    assert!(found.confidence > 0.9);
}

#[test]
fn a_rotated_rectangle_keeps_its_angle() {
    let shape = ApertureShape::Rectangle {
        width: Nm::new(mm(2.6)),
        height: Nm::new(mm(1.4)),
        rotation: Deg::new(30.0),
        corner: CornerStyle::Square,
        mirror: Mirror::None,
        corner_size: Nm::ZERO,
    };
    let found = recognise(&shape, TOLERANCE_NM).expect("a rectangle");
    let ApertureShape::Rectangle {
        width,
        height,
        rotation,
        ..
    } = found.shape
    else {
        panic!("expected a rectangle, got {:?}", found.shape);
    };
    assert!((width.get() - mm(2.6)).abs() <= 2_000, "{width:?}");
    assert!((height.get() - mm(1.4)).abs() <= 2_000, "{height:?}");
    assert!(
        (rotation.get() - 30.0).abs() <= 0.5 || (rotation.get() - 120.0).abs() <= 0.5,
        "angle {}",
        rotation.get()
    );
}

#[test]
fn a_regular_hexagon_is_recognised_as_a_polygon() {
    let shape = ApertureShape::Polygon {
        diameter: Nm::new(mm(2.0)),
        vertices: 6,
        rotation: Deg::new(15.0),
    };
    let found = recognise(&shape, TOLERANCE_NM).expect("a polygon");
    let ApertureShape::Polygon {
        diameter,
        vertices,
        rotation,
    } = found.shape
    else {
        panic!("expected a polygon, got {:?}", found.shape);
    };
    assert_eq!(vertices, 6);
    assert!((diameter.get() - mm(2.0)).abs() <= 2_000);
    // The polygon repeats every 60 degrees, so any vertex names it.
    let turn = (rotation.get() - 15.0).rem_euclid(60.0);
    assert!(turn <= 0.5 || turn >= 59.5, "angle {}", rotation.get());
}

#[test]
fn a_rounded_rectangle_keeps_its_radius() {
    let shape = ApertureShape::RoundedRectangle {
        width: Nm::new(mm(2.0)),
        height: Nm::new(mm(1.0)),
        radius: Nm::new(mm(0.2)),
        rotation: Deg::new(20.0),
    };
    let found = recognise(&shape, TOLERANCE_NM).expect("a rounded rectangle");
    let ApertureShape::RoundedRectangle {
        width,
        height,
        radius,
        ..
    } = found.shape
    else {
        panic!("expected a rounded rectangle, got {:?}", found.shape);
    };
    assert!((width.get() - mm(2.0)).abs() <= 4_000, "{width:?}");
    assert!((height.get() - mm(1.0)).abs() <= 4_000, "{height:?}");
    assert!((radius.get() - mm(0.2)).abs() <= 20_000, "{radius:?}");
}

#[test]
fn an_obround_stays_an_obround() {
    let shape = ApertureShape::Obround {
        width: Nm::new(mm(1.8)),
        height: Nm::new(mm(0.9)),
        rotation: Deg::ZERO,
    };
    let found = recognise(&shape, TOLERANCE_NM).expect("an obround");
    assert!(
        matches!(found.shape, ApertureShape::Obround { .. }),
        "got {:?}",
        found.shape
    );
}

#[test]
fn an_irregular_outline_is_not_a_shape() {
    let shape = ApertureShape::Outline {
        points: vec![
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(mm(2.0)), Nm::new(0)),
            Point::new(Nm::new(mm(2.0)), Nm::new(mm(0.5))),
            Point::new(Nm::new(mm(1.0)), Nm::new(mm(0.5))),
            Point::new(Nm::new(mm(1.0)), Nm::new(mm(1.5))),
            Point::new(Nm::new(0), Nm::new(mm(1.5))),
        ],
    };
    assert!(recognise(&shape, TOLERANCE_NM).is_none());
}

#[test]
fn a_sharp_macro_pad_is_recognised() {
    // A macro that draws one rectangle: the outline is a rectangle, and the
    // replacement is the same rectangle stored as a shape.
    let shape = ApertureShape::Macro {
        shapes: vec![etcharion_model::MacroShape::Rectangle {
            centre: Point::ORIGIN,
            width: Nm::new(mm(1.5)),
            height: Nm::new(mm(0.7)),
            rotation: Deg::new(10.0),
        }],
    };
    let found = recognise(&shape, TOLERANCE_NM).expect("a rectangle macro");
    assert!(
        matches!(found.shape, ApertureShape::Rectangle { .. }),
        "got {:?}",
        found.shape
    );
}

#[test]
fn a_macro_of_two_circles_is_recognised_as_a_donut() {
    // Two concentric circles are a pad with a hole: one standard shape draws
    // both rings, so the macro can be replaced without losing either.
    let shape = ApertureShape::Macro {
        shapes: vec![
            etcharion_model::MacroShape::Circle {
                centre: Point::ORIGIN,
                diameter: Nm::new(mm(2.0)),
            },
            etcharion_model::MacroShape::Circle {
                centre: Point::ORIGIN,
                diameter: Nm::new(mm(1.0)),
            },
        ],
    };
    let found = recognise(&shape, TOLERANCE_NM).expect("a ring of paste");
    assert!(
        matches!(found.shape, ApertureShape::Donut { .. }),
        "got {:?}",
        found.shape
    );
}

#[test]
fn a_macro_of_two_rectangles_is_not_one_pad() {
    // Two pieces side by side are not a standard pad: replacing them with one
    // shape would draw copper where there was none.
    let shape = ApertureShape::Macro {
        shapes: vec![
            etcharion_model::MacroShape::Rectangle {
                centre: Point::new(Nm::new(mm(-1.0)), Nm::ZERO),
                width: Nm::new(mm(1.0)),
                height: Nm::new(mm(1.0)),
                rotation: Deg::ZERO,
            },
            etcharion_model::MacroShape::Rectangle {
                centre: Point::new(Nm::new(mm(1.0)), Nm::ZERO),
                width: Nm::new(mm(1.0)),
                height: Nm::new(mm(1.0)),
                rotation: Deg::ZERO,
            },
        ],
    };
    assert!(recognise(&shape, TOLERANCE_NM).is_none());
}

fn board_with(shape: ApertureShape) -> Board {
    let mut board = Board::new();
    for (name, kind, side) in [
        ("F.CU", LayerKind::Copper, LayerSide::Top),
        ("F.MASK", LayerKind::SolderMask, LayerSide::Top),
    ] {
        let mut layer = Layer::new(name, kind, side);
        layer.apertures.insert(
            12,
            Aperture {
                code: 12,
                shape: shape.clone(),
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            12,
            Nm::ZERO,
            &[Point::new(Nm::new(mm(1.0)), Nm::new(mm(1.0)))],
            &[],
        );
        board.push(layer);
    }
    board
}

#[test]
fn a_scan_finds_the_same_code_on_every_layer_and_one_undo_reverts_both() {
    let custom = ApertureShape::Macro {
        shapes: vec![etcharion_model::MacroShape::Rectangle {
            centre: Point::ORIGIN,
            width: Nm::new(mm(1.2)),
            height: Nm::new(mm(0.8)),
            rotation: Deg::new(45.0),
        }],
    };
    let mut board = board_with(custom.clone());
    let mut history = History::new(10);
    let found = scan(&board, &all_layers(&board), TOLERANCE_NM);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|finding| finding.flashes == 1));
    assert_eq!(apply(&mut board, &mut history, &found).unwrap(), 2);
    for layer in &board.layers {
        assert!(matches!(
            layer.apertures.get(&12).unwrap().shape,
            ApertureShape::Rectangle { .. }
        ));
    }
    assert_eq!(history.depth(), 1, "one step for the whole scan");
    history.undo(&mut board).unwrap();
    for layer in &board.layers {
        assert_eq!(layer.apertures.get(&12).unwrap().shape, custom);
    }
}

#[test]
fn a_finding_on_a_missing_layer_changes_nothing() {
    let custom = ApertureShape::Macro {
        shapes: vec![etcharion_model::MacroShape::Rectangle {
            centre: Point::ORIGIN,
            width: Nm::new(mm(1.2)),
            height: Nm::new(mm(0.8)),
            rotation: Deg::new(45.0),
        }],
    };
    let mut board = board_with(custom);
    let mut history = History::new(10);
    let mut found = scan(&board, &all_layers(&board), TOLERANCE_NM);
    assert_eq!(found.len(), 2, "{found:?}");
    found[1].layer = 9;
    let before = format!("{board:?}");

    let result = apply(&mut board, &mut history, &found);

    assert!(matches!(result, Err(EditError::NoLayer(9))));
    assert_eq!(
        format!("{board:?}"),
        before,
        "the first layer must not be rewritten when a later finding is bad"
    );
    assert_eq!(history.depth(), 0, "a refused scan writes no step");
}

#[test]
fn a_scan_skips_shapes_that_are_already_standard() {
    let board = board_with(ApertureShape::Circle {
        diameter: Nm::new(mm(1.0)),
    });
    assert!(scan(&board, &all_layers(&board), TOLERANCE_NM).is_empty());
}

#[test]
fn round_trips_of_every_standard_shape() {
    round_trip(ApertureShape::Circle {
        diameter: Nm::new(mm(0.8)),
    });
    round_trip(ApertureShape::Rectangle {
        width: Nm::new(mm(1.6)),
        height: Nm::new(mm(0.9)),
        rotation: Deg::new(75.0),
        corner: CornerStyle::Square,
        mirror: Mirror::None,
        corner_size: Nm::ZERO,
    });
    round_trip(ApertureShape::Obround {
        width: Nm::new(mm(1.6)),
        height: Nm::new(mm(0.8)),
        rotation: Deg::new(40.0),
    });
}
