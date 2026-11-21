//! Adding primitives: polygons, traces, regions and quick parts.

use super::super::*;
use super::support::board;
use etcharion_model::{BBox, LayerSide, Nm, ObjectKind, Point};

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
    let count = add_polygon(&mut board, &mut history, 0, &ring, Nm::new(200_000), None).unwrap();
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
    let count = add_trace(&mut board, &mut history, 0, &points, Nm::new(200_000), None).unwrap();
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
    add_trace(&mut board, &mut history, 0, &points, Nm::new(200_000), None).unwrap();
    add_trace(&mut board, &mut history, 0, &points, Nm::new(200_000), None).unwrap();
    add_trace(&mut board, &mut history, 0, &points, Nm::new(300_000), None).unwrap();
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
fn an_added_circle_is_a_polygon_with_the_frozen_sampling() {
    let mut board = board();
    let mut history = History::new(10);
    let centre = Point::new(Nm::new(2_000_000), Nm::new(3_000_000));
    let width = Nm::new(150_000);
    assert_eq!(
        add_circle(
            &mut board,
            &mut history,
            0,
            centre,
            Nm::new(1_000_000),
            width,
            None
        )
        .unwrap(),
        1
    );
    let object = board.layers[0].objects[1];
    assert_eq!(object.kind, ObjectKind::Polygon);
    assert_eq!(object.width, width);
    let points = board.layers[0].object_points(&object);
    assert_eq!(points.len(), etcharion_model::CIRCLE_SEGMENTS);
    let bounds = BBox::of_points(points).expect("a sampled circle has points");
    assert_eq!(
        bounds.min(),
        Point::new(Nm::new(1_000_000), Nm::new(2_000_000))
    );
    assert_eq!(
        bounds.max(),
        Point::new(Nm::new(3_000_000), Nm::new(4_000_000))
    );

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 1, "undo restores the layer");
}

#[test]
fn an_added_ellipse_samples_the_long_axis_more_densely() {
    let mut board = board();
    let mut history = History::new(10);
    let centre = Point::new(Nm::new(2_000_000), Nm::new(3_000_000));
    add_ellipse(
        &mut board,
        &mut history,
        0,
        centre,
        Nm::new(2_000_000),
        Nm::new(1_000_000),
        Nm::new(120_000),
        None,
    )
    .unwrap();
    let object = board.layers[0].objects[1];
    assert_eq!(object.kind, ObjectKind::Polygon);
    let points = board.layers[0].object_points(&object);
    assert_eq!(
        points.len(),
        etcharion_model::ellipse_segments(Nm::new(2_000_000), Nm::new(1_000_000))
    );
    assert!(points.len() > etcharion_model::CIRCLE_SEGMENTS);
    let bounds = BBox::of_points(points).expect("a sampled ellipse has points");
    assert_eq!(bounds.min(), Point::new(Nm::new(0), Nm::new(2_000_000)));
    assert_eq!(
        bounds.max(),
        Point::new(Nm::new(4_000_000), Nm::new(4_000_000))
    );

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 1);
}

#[test]
fn an_added_arc_keeps_its_hint_and_undo_removes_it() {
    let mut board = board();
    let mut history = History::new(10);
    let start = Point::new(Nm::new(3_000_000), Nm::new(3_000_000));
    let end = Point::new(Nm::new(2_000_000), Nm::new(4_000_000));
    let through = Point::new(Nm::new(2_707_107), Nm::new(3_707_107));
    let width = Nm::new(100_000);
    add_arc(
        &mut board,
        &mut history,
        0,
        start,
        end,
        through,
        width,
        None,
    )
    .unwrap();
    let object = board.layers[0].objects[1];
    assert_eq!(object.kind, ObjectKind::Arc);
    assert_eq!(object.width, width);
    let spec = object.arc.expect("the arc carries the circle it followed");
    let centre = Point::new(Nm::new(2_000_000), Nm::new(3_000_000));
    assert!((spec.centre.x.get() - centre.x.get()).abs() <= 1_000);
    assert!((spec.centre.y.get() - centre.y.get()).abs() <= 1_000);
    assert!(!spec.clockwise);
    let points = board.layers[0].object_points(&object);
    assert_eq!(points.first().copied(), Some(start));
    assert_eq!(points.last().copied(), Some(end));
    let bounds = BBox::of_points(points).expect("a sampled arc has points");
    assert!((bounds.min().x.get() - 2_000_000).abs() <= 1_000);
    assert!((bounds.min().y.get() - 3_000_000).abs() <= 1_000);
    assert!((bounds.max().x.get() - 3_000_000).abs() <= 1_000);
    assert!((bounds.max().y.get() - 4_000_000).abs() <= 1_000);

    history.undo(&mut board).unwrap();
    assert_eq!(board.layers[0].objects.len(), 1, "undo restores the layer");
    history.redo(&mut board).unwrap();
    let redone = board.layers[0].objects[1];
    assert_eq!(redone.kind, ObjectKind::Arc);
    assert!(redone.arc.is_some(), "redo keeps the hint the writer needs");
}

#[test]
fn a_degenerate_round_shape_is_refused() {
    let mut board = board();
    let mut history = History::new(10);
    assert!(matches!(
        add_circle(
            &mut board,
            &mut history,
            0,
            Point::ORIGIN,
            Nm::ZERO,
            Nm::new(100_000),
            None
        ),
        Err(EditError::InvalidShape)
    ));
    assert!(matches!(
        add_arc(
            &mut board,
            &mut history,
            0,
            Point::ORIGIN,
            Point::new(Nm::new(1_000_000), Nm::ZERO),
            Point::new(Nm::new(2_000_000), Nm::ZERO),
            Nm::new(100_000),
            None
        ),
        Err(EditError::InvalidShape)
    ));
}
