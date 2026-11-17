//! Adding primitives: polygons, traces, regions and quick parts.

use super::super::*;
use super::support::board;
use etcharion_model::{LayerSide, Nm, ObjectKind, Point};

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
