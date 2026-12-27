//! Tests for the layer and board model.

use super::*;

fn point(x: i64, y: i64) -> Point {
    Point::new(Nm::new(x), Nm::new(y))
}

#[test]
fn outline_bounds_measure_the_path_not_the_stroke() {
    // The measure tool reads the drawn edge, so a 0.1 mm line around a
    // 10 x 5 mm panel reports 10 x 5 mm, not 10.1 x 5.1.
    let mut board = Board::new();
    let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            point(0, 0),
            point(10_000_000, 0),
            point(10_000_000, 5_000_000),
        ],
        &[],
    );
    board.push(outline);
    let bounds = board.outline_bounds().expect("the outline has bounds");
    assert_eq!(bounds.width(), Nm::new(10_000_000));
    assert_eq!(bounds.height(), Nm::new(5_000_000));
}

#[test]
fn a_drawing_larger_than_its_outline_reports_both_sizes() {
    // The border is the cut line; the drawing is everything on the layers. A
    // copper trace that runs past the edge makes the two different, and each
    // answer keeps its own size.
    let mut board = Board::new();
    let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::ZERO,
        &[
            point(0, 0),
            point(10_000_000, 0),
            point(10_000_000, 5_000_000),
        ],
        &[],
    );
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.add_object(
        ObjectKind::Trace,
        0,
        Nm::ZERO,
        &[
            point(0, 0),
            point(12_000_000, 0),
            point(12_000_000, 5_000_000),
        ],
        &[],
    );
    board.push(outline);
    board.push(copper);

    let border = board.outline_bounds().expect("the outline has bounds");
    assert_eq!(border.width(), Nm::new(10_000_000));
    let drawing = board.drawing_bounds().expect("the drawing has bounds");
    assert_eq!(drawing.width(), Nm::new(12_000_000));
    assert_eq!(drawing.height(), Nm::new(5_000_000));
}

#[test]
fn a_board_without_an_outline_has_only_its_drawing() {
    let mut board = Board::new();
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.add_object(
        ObjectKind::Trace,
        0,
        Nm::ZERO,
        &[point(1_000_000, 2_000_000), point(4_000_000, 6_000_000)],
        &[],
    );
    board.push(copper);

    assert!(board.outline_bounds().is_none(), "there is no border");
    let drawing = board.drawing_bounds().expect("the drawing has bounds");
    assert_eq!(drawing.width(), Nm::new(3_000_000));
    assert_eq!(drawing.height(), Nm::new(4_000_000));
}

#[test]
fn an_empty_board_has_no_bounds() {
    let board = Board::new();
    assert!(board.outline_bounds().is_none());
    assert!(board.drawing_bounds().is_none());
}

#[test]
fn a_job_is_datumed_at_its_outline() {
    // None of the import formats states a datum; the outline is the board, so
    // its lower-left is where the origin belongs.
    let mut board = Board::new();
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(10_000_000, 10_000_000)],
        &[],
    );
    let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            point(15_000_000, 20_000_000),
            point(50_000_000, 20_000_000),
            point(50_000_000, 45_000_000),
        ],
        &[],
    );
    board.push(copper);
    board.push(outline);
    assert_eq!(board.datum_corner(), Some(point(15_000_000, 20_000_000)));
}

#[test]
fn a_board_without_an_outline_datums_at_its_drawing() {
    let mut board = Board::new();
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(1_000_000, 2_000_000), point(3_000_000, 4_000_000)],
        &[],
    );
    board.push(copper);
    assert_eq!(board.datum_corner(), Some(point(1_000_000, 2_000_000)));
    assert_eq!(
        board.import_datum(),
        Some(point(1_000_000, 2_000_000)),
        "an off-centre drawing still takes its lower-left corner"
    );
}

#[test]
fn a_centred_drawing_without_an_outline_keeps_zero_on_import() {
    // A stencil set has no outline layer and its frame is exported around the
    // zero: the file carries the centre as its datum already.
    let mut board = Board::new();
    let mut frame = Layer::new("Frame", LayerKind::Other, LayerSide::None);
    frame.add_object(
        ObjectKind::Trace,
        0,
        Nm::ZERO,
        &[point(-10_000_000, -5_000_000), point(10_000_800, 5_000_600)],
        &[],
    );
    board.push(frame);
    assert_eq!(board.import_datum(), Some(Point::ORIGIN));
    assert_eq!(
        board.datum_corner(),
        Some(point(-10_000_000, -5_000_000)),
        "the datum dialog's Board corner still reads the lower-left corner"
    );
}

#[test]
fn an_off_centre_drawing_without_an_outline_does_not_keep_zero() {
    let mut board = Board::new();
    let mut frame = Layer::new("Frame", LayerKind::Other, LayerSide::None);
    frame.add_object(
        ObjectKind::Trace,
        0,
        Nm::ZERO,
        &[point(-10_000_000, -5_000_000), point(10_002_100, 5_000_000)],
        &[],
    );
    board.push(frame);
    assert_eq!(board.import_datum(), Some(point(-10_000_000, -5_000_000)));
}

#[test]
fn a_centred_board_with_an_outline_still_datums_at_the_outline() {
    let mut board = Board::new();
    let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::ZERO,
        &[point(-10_000_000, -5_000_000), point(10_000_000, 5_000_000)],
        &[],
    );
    board.push(outline);
    assert_eq!(board.import_datum(), Some(point(-10_000_000, -5_000_000)));
}

#[test]
fn objects_index_their_points() {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(100),
        &[point(0, 0), point(1000, 0)],
        &[],
    );
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(500, 500)], &[]);

    assert_eq!(layer.len(), 2);
    assert_eq!(layer.object_points(&layer.objects[0]).len(), 2);
    assert_eq!(layer.object_points(&layer.objects[1]), &[point(500, 500)]);
}

#[test]
fn an_arc_hint_belongs_to_its_object_and_starts_empty() {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Arc,
        10,
        Nm::new(200_000),
        &[point(1_000_000, 0), point(0, 1_000_000)],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(200_000),
        &[point(0, 0), point(0, 1_000_000)],
        &[],
    );
    // A reader that knows the circle says so; a trace is never given one.
    assert!(layer.objects[0].arc.is_none(), "the hint starts empty");
    assert!(layer.objects[1].arc.is_none(), "only arcs carry a hint");
    let spec = ArcSpec {
        centre: point(0, 0),
        clockwise: false,
    };
    layer.set_arc(0, Some(spec));
    assert_eq!(layer.objects[0].arc, Some(spec));
    // An index that is not in the layer changes nothing.
    layer.set_arc(7, Some(spec));
    assert_eq!(layer.objects.len(), 2);
    layer.set_arc(0, None);
    assert!(layer.objects[0].arc.is_none());
}

#[test]
fn holes_are_reachable_per_object() {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    let ring = [point(0, 0), point(10, 0), point(10, 10), point(0, 10)];
    let hole = [point(2, 2), point(4, 2), point(4, 4)];
    layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &ring, &[&hole]);

    let object = layer.objects[0];
    let holes = layer.object_holes(&object).collect::<Vec<_>>();
    assert_eq!(holes.len(), 1);
    assert_eq!(holes[0], &hole);
}

#[test]
fn moving_an_object_shrinks_the_layer_bounds() {
    let mut layer = Layer::new("F.Cu", super::LayerKind::Copper, super::LayerSide::Top);
    layer.add_object(
        super::ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(10_000_000), Nm::ZERO),
        ],
        &[],
    );
    assert_eq!(layer.bounds().unwrap().width(), Nm::new(10_000_000));

    // Replacing a trace with a shorter one must not keep the old extent.
    layer.replace_object(
        0,
        super::ObjectSpec {
            kind: super::ObjectKind::Trace,
            aperture: 0,
            width: Nm::new(100_000),
            clear: false,
        },
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(2_000_000), Nm::ZERO),
        ],
        &[],
    );
    assert_eq!(layer.bounds().unwrap().width(), Nm::new(2_000_000));
}

#[test]
fn layer_bounds_fold_the_cached_extents() {
    // A trace is bounded by its polyline, not by its ink: `object_bounds`
    // is the one that adds the half stroke. The layer reads the extent
    // recorded at insertion, so a query costs one step per object instead
    // of one per point.
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    let object = layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(10_000_000), Nm::ZERO),
        ],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[Point::new(Nm::new(20_000_000), Nm::new(1_000_000))],
        &[],
    );
    let bounds = layer.bounds().unwrap();
    assert_eq!(bounds.min(), Point::new(Nm::ZERO, Nm::ZERO));
    assert_eq!(
        bounds.max(),
        Point::new(Nm::new(20_000_000), Nm::new(1_000_000))
    );
    assert_eq!(
        layer.object_bounds(&object).unwrap().min(),
        Point::new(Nm::new(-50_000), Nm::new(-50_000))
    );
}

#[test]
fn bounds_grow_by_half_the_stroke() {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    let object = layer.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(200),
        &[point(0, 0), point(1000, 0)],
        &[],
    );
    let bbox = layer.object_bounds(&object).unwrap();
    assert_eq!(bbox.min(), point(-100, -100));
    assert_eq!(bbox.max(), point(1100, 100));
}

#[test]
fn board_bounds_cover_every_layer() {
    let mut a = Layer::new("a", LayerKind::Copper, LayerSide::Top);
    a.add_object(ObjectKind::Flash, 0, Nm::ZERO, &[point(0, 0)], &[]);
    let mut b = Layer::new("b", LayerKind::Copper, LayerSide::Bottom);
    b.add_object(ObjectKind::Flash, 0, Nm::ZERO, &[point(100, 50)], &[]);

    let mut board = Board::new();
    board.push(a);
    board.push(b);

    assert_eq!(board.object_count(), 2);
    assert_eq!(board.bounds().unwrap().max(), point(100, 50));
}

#[test]
fn empty_boards_have_no_bounds() {
    assert!(Board::new().bounds().is_none());
}

#[test]
fn a_new_aperture_starts_at_ten_whatever_the_low_codes() {
    let shape = || ApertureShape::Circle {
        diameter: Nm::new(1_000_000),
    };
    let mut empty = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    assert_eq!(
        empty.alloc_aperture(shape()),
        10,
        "an empty table starts at 10"
    );

    let mut low = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    for code in [1, 2] {
        low.apertures.insert(
            code,
            Aperture {
                code,
                shape: shape(),
            },
        );
    }
    assert_eq!(
        low.alloc_aperture(shape()),
        10,
        "low operation codes do not lower the floor"
    );

    let mut high = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    for code in [10, 12] {
        high.apertures.insert(
            code,
            Aperture {
                code,
                shape: shape(),
            },
        );
    }
    assert_eq!(
        high.alloc_aperture(shape()),
        13,
        "the code after the highest"
    );
}

#[test]
fn a_net_voltage_is_set_and_cleared() {
    let mut board = Board::new();
    board.set_net_voltage("VBUS", Some(240.0)).expect("set");
    assert_eq!(board.net_voltage("VBUS"), Some(240.0));

    board.set_net_voltage("VBUS", None).expect("clear");
    assert_eq!(board.net_voltage("VBUS"), None);
    assert!(board.net_voltages.is_empty());
}

#[test]
fn a_non_positive_net_voltage_is_refused() {
    let mut board = Board::new();
    for value in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(
            board.set_net_voltage("VBUS", Some(value)).is_err(),
            "{value} must be refused"
        );
    }
    assert!(board.set_net_voltage("", Some(12.0)).is_err());
    assert!(board.net_voltages.is_empty());
}

#[test]
fn a_new_aperture_takes_the_code_after_the_highest_one() {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    let shape = || ApertureShape::Circle {
        diameter: Nm::new(1_000_000),
    };
    assert_eq!(layer.alloc_aperture(shape()), 10);
    assert_eq!(layer.alloc_aperture(shape()), 11);
    assert!(layer.apertures.contains_key(&11));

    let mut sparse = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    sparse.apertures.insert(
        14,
        Aperture {
            code: 14,
            shape: shape(),
        },
    );
    assert_eq!(sparse.alloc_aperture(shape()), 15, "a gap is not reused");
}
