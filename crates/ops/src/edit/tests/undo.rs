//! Edits that must come back exactly, arc hints and nets included.
//!
//! A move, a width change and a trim all rewrite the object through
//! [`Snapshot::restore`]; a pour and a copy re-add the record through
//! `replay`. Both paths used to keep the geometry and drop the rest of the
//! object, which made an undo look right until the file was exported again.

use std::collections::BTreeMap;

use super::super::*;
use crate::pour_layer;
use etcharion_model::{ArcSpec, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};

/// A half circle of radius 5 mm about `(5 mm, 0)`, hinted clockwise.
fn arc_board() -> Board {
    let centre = 5_000_000.0;
    let points = (0..=8)
        .map(|step| {
            let angle = (180.0 - 22.5 * f64::from(step)).to_radians();
            Point::new(
                Nm::new((centre + centre * angle.cos()).round() as i64),
                Nm::new((centre * angle.sin()).round() as i64),
            )
        })
        .collect::<Vec<_>>();
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    layer.add_object(ObjectKind::Arc, 0, Nm::new(200_000), &points, &[]);
    layer.set_arc(
        0,
        Some(ArcSpec {
            centre: Point::new(Nm::new(5_000_000), Nm::ZERO),
            clockwise: true,
        }),
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

fn points(board: &Board, index: usize) -> Vec<Point> {
    board.layers[0]
        .object_points(&board.layers[0].objects[index])
        .to_vec()
}

#[test]
fn an_arc_keeps_its_hint_through_a_move_and_an_undo() {
    let mut board = arc_board();
    let mut history = History::new(8);
    let points_before = points(&board, 0);
    let hint_before = board.layers[0].objects[0].arc;

    translate(
        &mut board,
        &mut history,
        0,
        &[0],
        Nm::new(2_000_000),
        Nm::new(-1_000_000),
    )
    .expect("move");

    assert_eq!(
        board.layers[0].objects[0].arc,
        Some(ArcSpec {
            centre: Point::new(Nm::new(7_000_000), Nm::new(-1_000_000)),
            clockwise: true,
        }),
        "the hint follows the samples it describes"
    );

    history.undo(&mut board).expect("undo");
    assert_eq!(points(&board, 0), points_before, "the points come back");
    assert_eq!(
        board.layers[0].objects[0].arc, hint_before,
        "the undo must put the arc hint back, or the export writes chords"
    );
}

#[test]
fn a_width_change_round_trips_an_arc_hint() {
    let mut board = arc_board();
    let mut history = History::new(8);
    let hint_before = board.layers[0].objects[0].arc;
    let points_before = points(&board, 0);

    set_width(&mut board, &mut history, 0, &[0], Nm::new(400_000)).expect("width");
    assert_eq!(board.layers[0].objects[0].width, Nm::new(400_000));
    assert_eq!(
        board.layers[0].objects[0].arc, hint_before,
        "the hint stays"
    );

    history.undo(&mut board).expect("undo");
    assert_eq!(board.layers[0].objects[0].width, Nm::new(200_000));
    assert_eq!(board.layers[0].objects[0].arc, hint_before);
    assert_eq!(points(&board, 0), points_before);
}

#[test]
fn a_trim_line_round_trips_an_arc_hint() {
    let mut board = arc_board();
    let mut history = History::new(8);
    let hint_before = board.layers[0].objects[0].arc;
    let points_before = points(&board, 0);

    let report = trim_line(
        &mut board,
        &mut history,
        Point::new(Nm::new(-1_000_000), Nm::new(2_500_000)),
        Point::new(Nm::new(11_000_000), Nm::new(2_500_000)),
        Nm::new(200_000),
    )
    .expect("trim");
    assert!(report.changed(), "the line divides the arc");

    history.undo(&mut board).expect("undo");
    assert_eq!(board.layers[0].objects.len(), 1);
    assert_eq!(points(&board, 0), points_before);
    assert_eq!(board.layers[0].objects[0].arc, hint_before);
}

#[test]
fn a_poured_layer_keeps_its_nets_after_undo() {
    fn square(x: i64, size: i64) -> Vec<Point> {
        let point = |x: i64, y: i64| Point::new(Nm::new(x), Nm::new(y));
        vec![
            point(x, 0),
            point(x + size, 0),
            point(x + size, size),
            point(x, size),
        ]
    }

    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &square(0, 10_000_000), &[]);
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &square(5_000_000, 10_000_000),
        &[],
    );
    for (index, net) in [(0, "GND"), (1, "VCC")] {
        let code = layer.intern_attributes(&BTreeMap::from([(".N".to_owned(), net.to_owned())]));
        layer.assign_attributes(index, code);
    }
    let mut board = Board::new();
    board.push(layer);
    let mut history = History::new(8);

    pour_layer(&mut board, &mut history, 0).expect("pour");
    assert_eq!(
        board.layers[0].objects.len(),
        1,
        "the pour replaces the layer"
    );

    history.undo(&mut board).expect("undo");
    assert_eq!(board.layers[0].objects.len(), 2, "both sources come back");
    let nets = (0..2)
        .map(|index| {
            let object = board.layers[0].objects[index];
            board.layers[0]
                .object_attributes(&object)
                .and_then(|attributes| attributes.get(".N"))
                .cloned()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        nets,
        vec![Some("GND".to_owned()), Some("VCC".to_owned())],
        "undoing a pour must not strip the .N net from every object"
    );
}
