use super::*;
use crate::film::aperture::Shrunk;
use etcharion_model::{Aperture, ApertureShape, LayerSide, Stackup, StackupLayer};

fn board_with(shape: ApertureShape) -> Board {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(10, Aperture { code: 10, shape });
    layer.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(200_000),
        &[
            Point::new(Nm::new(1_000_000), Nm::new(0)),
            Point::new(Nm::new(2_000_000), Nm::new(0)),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

fn board() -> Board {
    board_with(ApertureShape::Circle {
        diameter: Nm::new(1_000_000),
    })
}

fn with_stackup(mut board: Board, thickness_nm: i64) -> Board {
    let mut stackup = Stackup::default();
    stackup
        .layers
        .push(StackupLayer::copper("F.Cu", 0, thickness_nm));
    board.stackup = stackup;
    board
}

#[test]
fn the_growth_comes_from_the_stackup_and_the_plating() {
    // 35 µm of copper plus 8 µm of plating, over an etch factor of three,
    // is 14.3 µm per side — the published value for 1 oz outer copper.
    let mut board = with_stackup(board(), 35_000);
    let summary = compensate(&mut board, &FilmSpec::default()).expect("compensates");
    assert_eq!(summary.per_side, vec![("F.Cu".to_owned(), 14_333)]);
    assert_eq!(board.layers[0].objects[0].width.get(), 200_000 + 2 * 14_333);
    match board.layers[0].apertures[&10].shape {
        ApertureShape::Circle { diameter } => {
            assert_eq!(diameter.get(), 1_000_000 + 2 * 14_333);
        }
        ref other => panic!("expected a circle, got {other:?}"),
    }
}

#[test]
fn an_outer_layer_is_plated_and_an_inner_one_is_not() {
    let mut inner = Layer::new("In1.Cu", LayerKind::Copper, LayerSide::Inner);
    inner.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    inner.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(0), Nm::new(0))],
        &[],
    );
    let mut board = with_stackup(board(), 35_000);
    board
        .stackup
        .layers
        .push(StackupLayer::copper("In1.Cu", 1, 17_500));
    board.push(inner);
    let summary = compensate(&mut board, &FilmSpec::default()).expect("compensates");
    let inner_growth = summary
        .per_side
        .iter()
        .find(|(name, _)| name == "In1.Cu")
        .map(|(_, growth)| *growth);
    // 17.5 µm without plating, over three.
    assert_eq!(inner_growth, Some(5_833));
}

#[test]
fn an_explicit_growth_wins_over_the_stackup() {
    let mut board = with_stackup(board(), 35_000);
    let spec = FilmSpec {
        per_side_nm: Some(25_000),
        ..FilmSpec::default()
    };
    compensate(&mut board, &spec).expect("compensates");
    assert_eq!(board.layers[0].objects[0].width.get(), 250_000);
}

#[test]
fn a_grown_object_keeps_its_attributes_and_arc() {
    // Film compensation rewrites every dark object. The rewrite used to
    // rebuild the record from scratch, which dropped the `.N` net name and
    // the hint that says the points are a circle rather than a polyline.
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(200_000),
            },
        },
    );
    let centre = Point::new(Nm::new(2_000_000), Nm::new(3_000_000));
    let ring = etcharion_model::circle_ring(centre, Nm::new(1_000_000));
    layer.add_object(ObjectKind::Arc, 10, Nm::new(200_000), &ring, &[]);
    let spec = etcharion_model::ArcSpec {
        centre,
        clockwise: false,
    };
    layer.set_arc(0, Some(spec));
    let attributes = std::collections::BTreeMap::from([(".N".to_owned(), "VCC".to_owned())]);
    let code = layer.intern_attributes(&attributes);
    layer.assign_attributes(0, code);

    let mut board = Board::new();
    board.push(layer);
    compensate(&mut board, &FilmSpec::default()).expect("compensates");

    let object = &board.layers[0].objects[0];
    assert_eq!(object.arc, Some(spec), "the arc hint survives the rewrite");
    assert_eq!(
        board.layers[0]
            .object_attributes(object)
            .and_then(|set| set.get(".N"))
            .map(String::as_str),
        Some("VCC"),
        "the net name survives the rewrite"
    );
}

#[test]
fn the_scale_is_per_axis_and_pivots_where_asked() {
    let mut board = board();
    board.layers[0].add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(0), Nm::new(10_000_000))],
        &[],
    );
    let spec = FilmSpec {
        per_side_nm: Some(0),
        scale_x_ppm: 100_000,
        scale_y_ppm: 0,
        ..FilmSpec::default()
    };
    compensate(&mut board, &spec).expect("compensates");
    let flash = board.layers[0].object_points(&board.layers[0].objects[1])[0];
    // Ten percent on x only: x moves, y stays.
    assert_eq!(flash.x.get(), 0);
    assert_eq!(flash.y.get(), 10_000_000);
    let trace_end = board.layers[0].object_points(&board.layers[0].objects[0])[1];
    assert_eq!(trace_end.x.get(), 2_200_000);
}

#[test]
fn what_cannot_be_grown_is_reported_by_name() {
    let mut board = board_with(ApertureShape::Unsupported);
    let summary = compensate(&mut board, &FilmSpec::default()).expect("compensates");
    assert_eq!(summary.skipped.get("unsupported"), Some(&1));
    assert_eq!(summary.apertures, 0);
}

#[test]
fn a_polygon_aperture_grows_and_shrinks_by_its_edges() {
    use etcharion_model::{ApertureShape, CornerStyle, Deg, Mirror};
    let polygon = ApertureShape::Polygon {
        diameter: Nm::new(1_000_000),
        vertices: 6,
        rotation: Deg::ZERO,
    };
    let grown = aperture::grow(&polygon, 50_000).expect("a polygon grows");
    let ApertureShape::Polygon { diameter, .. } = grown else {
        panic!("a polygon stays a polygon");
    };
    // 100 µm per edge, divided by cos(π / 6).
    let expected = 1_000_000.0 + 2.0 * 50_000.0 / (std::f64::consts::PI / 6.0).cos();
    assert!((diameter.get() as f64 - expected).abs() <= 1.0);
    let Shrunk::Shape(shrunk) = aperture::shrink(&polygon, 50_000) else {
        panic!("a polygon shrinks");
    };
    let ApertureShape::Polygon { diameter, .. } = shrunk else {
        panic!("a polygon stays a polygon");
    };
    let expected = 1_000_000.0 - 2.0 * 50_000.0 / (std::f64::consts::PI / 6.0).cos();
    assert!((diameter.get() as f64 - expected).abs() <= 1.0);

    // A rounded corner grows and shrinks with the offset; a chamfer keeps
    // its 45° normal offset in its side cut.
    let rounded = ApertureShape::Rectangle {
        width: Nm::new(1_000_000),
        height: Nm::new(800_000),
        rotation: Deg::ZERO,
        corner: CornerStyle::Round,
        mirror: Mirror::None,
        corner_size: Nm::new(200_000),
    };
    let Some(ApertureShape::Rectangle { corner_size, .. }) = aperture::grow(&rounded, 50_000)
    else {
        panic!("a rounded rectangle grows");
    };
    assert_eq!(corner_size.get(), 250_000);
    let ApertureShape::Rectangle {
        width,
        height,
        rotation,
        mirror,
        ..
    } = rounded
    else {
        unreachable!("built as a rectangle");
    };
    let chamfer = ApertureShape::Rectangle {
        width,
        height,
        rotation,
        corner: CornerStyle::Chamfer,
        mirror,
        corner_size: Nm::new(200_000),
    };
    let Some(ApertureShape::Rectangle { corner_size, .. }) = aperture::grow(&chamfer, 50_000)
    else {
        panic!("a chamfered rectangle grows");
    };
    let expected = 200_000.0 + 50_000.0 * (2.0 - std::f64::consts::SQRT_2);
    assert!((corner_size.get() as f64 - expected).abs() <= 1.0);
}

#[test]
fn a_stroked_polygon_grows_and_a_clear_one_shrinks() {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Polygon,
        0,
        Nm::new(200_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
        ],
        &[],
    );
    layer.add_object_with_polarity(
        ObjectKind::Polygon,
        0,
        Nm::new(500_000),
        &[
            Point::new(Nm::new(2_000_000), Nm::new(0)),
            Point::new(Nm::new(3_000_000), Nm::new(0)),
            Point::new(Nm::new(3_000_000), Nm::new(1_000_000)),
        ],
        &[],
        true,
    );
    let mut board = Board::new();
    board.push(layer);
    let spec = FilmSpec {
        per_side_nm: Some(100_000),
        ..FilmSpec::default()
    };
    let summary = compensate(&mut board, &spec).expect("compensates");
    assert_eq!(board.layers[0].objects[0].width.get(), 400_000);
    assert_eq!(board.layers[0].objects[1].width.get(), 300_000);
    assert_eq!(summary.clear_shrunk, 1);
}

#[test]
fn a_clear_region_with_a_hole_erodes_while_the_island_grows() {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    let hole = [
        Point::new(Nm::new(400_000), Nm::new(400_000)),
        Point::new(Nm::new(600_000), Nm::new(400_000)),
        Point::new(Nm::new(600_000), Nm::new(600_000)),
        Point::new(Nm::new(400_000), Nm::new(600_000)),
    ];
    layer.add_object_with_polarity(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
            Point::new(Nm::new(0), Nm::new(1_000_000)),
        ],
        &[&hole],
        true,
    );
    let mut board = Board::new();
    board.push(layer);
    let spec = FilmSpec {
        per_side_nm: Some(100_000),
        ..FilmSpec::default()
    };
    let summary = compensate(&mut board, &spec).expect("compensates");
    assert_eq!(summary.clear_shrunk, 1);
    let object = &board.layers[0].objects[0];
    let outer = etcharion_geom::area(board.layers[0].object_points(object)) as f64 / 1e12;
    let holes = board.layers[0]
        .object_holes(object)
        .map(|ring| etcharion_geom::area(ring) as f64 / 1e12)
        .collect::<Vec<_>>();
    assert_eq!(holes.len(), 1, "the dark island survives");
    // Outer 1 mm shrinks 100 µm per side to 0.8 mm; the 200 µm island
    // grows 100 µm per side to 0.4 mm: 0.64 - 0.16 = 0.48 mm² net clear.
    assert!((outer - 0.64).abs() < 0.02, "outer area {outer}");
    assert!((holes[0] - 0.16).abs() < 0.02, "hole area {}", holes[0]);
}

#[test]
fn the_film_scale_changes_widths_apertures_and_all_layers() {
    let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    copper.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(200_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(0)),
        ],
        &[],
    );
    copper.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(2_000_000), Nm::new(0))],
        &[],
    );
    let centre = Point::new(Nm::new(5_000_000), Nm::new(5_000_000));
    let ring = etcharion_model::circle_ring(centre, Nm::new(1_000_000));
    copper.add_object(ObjectKind::Arc, 10, Nm::new(200_000), &ring, &[]);
    copper.set_arc(
        2,
        Some(etcharion_model::ArcSpec {
            centre,
            clockwise: false,
        }),
    );
    let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
    mask.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Rectangle {
                width: Nm::new(2_000_000),
                height: Nm::new(1_000_000),
                rotation: etcharion_model::Deg::ZERO,
                corner: etcharion_model::CornerStyle::Square,
                mirror: etcharion_model::Mirror::None,
                corner_size: Nm::ZERO,
            },
        },
    );
    mask.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(3_000_000), Nm::new(4_000_000))],
        &[],
    );
    let mut board = Board::new();
    board.push(copper);
    board.push(mask);
    let spec = FilmSpec {
        per_side_nm: Some(0),
        scale_x_ppm: 100_000,
        scale_y_ppm: 100_000,
        ..FilmSpec::default()
    };
    compensate(&mut board, &spec).expect("compensates");

    let copper = &board.layers[0];
    assert_eq!(copper.objects[0].width.get(), 220_000);
    let trace_end = copper.object_points(&copper.objects[0])[1];
    assert_eq!(trace_end.x.get(), 1_100_000);
    let flash_at = copper.object_points(&copper.objects[1])[0];
    assert_eq!(flash_at.x.get(), 2_200_000);
    let ApertureShape::Circle { diameter } = copper.apertures[&10].shape else {
        panic!("a circle stays a circle");
    };
    assert_eq!(diameter.get(), 1_100_000);
    assert_eq!(copper.objects[2].width.get(), 220_000);
    let hint = copper.objects[2]
        .arc
        .expect("the arc hint follows a uniform scale");
    assert_eq!(hint.centre.x.get(), 5_500_000);
    assert_eq!(hint.centre.y.get(), 5_500_000);
    let mask = &board.layers[1];
    let mask_at = mask.object_points(&mask.objects[0])[0];
    assert_eq!(mask_at.x.get(), 3_300_000);
    assert_eq!(mask_at.y.get(), 4_400_000);
    let ApertureShape::Rectangle { width, height, .. } = mask.apertures[&10].shape else {
        panic!("a rectangle stays a rectangle");
    };
    assert_eq!(width.get(), 2_200_000);
    assert_eq!(height.get(), 1_100_000);
}

#[test]
fn the_film_scale_scales_region_holes_and_keeps_anisotropy_on_outlines() {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
            Point::new(Nm::new(0), Nm::new(1_000_000)),
        ],
        &[&[
            Point::new(Nm::new(250_000), Nm::new(250_000)),
            Point::new(Nm::new(750_000), Nm::new(250_000)),
            Point::new(Nm::new(750_000), Nm::new(750_000)),
            Point::new(Nm::new(250_000), Nm::new(750_000)),
        ]],
    );
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Outline {
                points: vec![
                    Point::new(Nm::new(0), Nm::new(0)),
                    Point::new(Nm::new(1_000_000), Nm::new(0)),
                    Point::new(Nm::new(0), Nm::new(1_000_000)),
                ],
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::ZERO, Nm::ZERO)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    let spec = FilmSpec {
        per_side_nm: Some(0),
        scale_x_ppm: 100_000,
        scale_y_ppm: 50_000,
        ..FilmSpec::default()
    };
    compensate(&mut board, &spec).expect("compensates");
    let layer = &board.layers[0];
    let object = &layer.objects[0];
    let hole = layer.object_holes(object).next().expect("the hole scales");
    assert_eq!(hole[0].x.get(), 275_000);
    assert_eq!(hole[0].y.get(), 262_500);
    assert_eq!(hole[2].x.get(), 825_000);
    assert_eq!(hole[2].y.get(), 787_500);
    let ApertureShape::Outline { points } = &layer.apertures[&10].shape else {
        panic!("an outline stays an outline");
    };
    assert_eq!(points[1].x.get(), 1_100_000);
    assert_eq!(points[2].y.get(), 1_050_000);
}

#[test]
fn growth_runs_before_the_film_scale() {
    let mut board = with_stackup(board(), 35_000);
    let spec = FilmSpec {
        per_side_nm: Some(100_000),
        scale_x_ppm: 100_000,
        scale_y_ppm: 100_000,
        ..FilmSpec::default()
    };
    compensate(&mut board, &spec).expect("compensates");
    // 200 µm stroke grows to 400 µm, then 10 % film scale gives 440 µm.
    assert_eq!(board.layers[0].objects[0].width.get(), 440_000);
    // 1 mm pad grows to 1.2 mm, then 10 % gives 1.32 mm.
    let ApertureShape::Circle { diameter } = board.layers[0].apertures[&10].shape else {
        panic!("expected a circle");
    };
    assert_eq!(diameter.get(), 1_320_000);
}

#[test]
fn the_film_plan_exposes_the_stackup_formula_and_fallback() {
    let board = with_stackup(board(), 35_000);
    let plan = film_plan(&board, &FilmSpec::default());
    assert_eq!(plan.len(), 1);
    assert!(plan[0].from_stackup);
    assert!(plan[0].outer);
    assert_eq!(plan[0].thickness_nm, 35_000);
    assert_eq!(plan[0].plating_nm, 8_000);
    assert_eq!(plan[0].per_side_nm, 14_333);
    assert!(!plan[0].manual);

    let fallback = film_plan(
        &board_with(ApertureShape::Unsupported),
        &FilmSpec::default(),
    );
    assert!(!fallback[0].from_stackup);
    assert_eq!(fallback[0].thickness_nm, 35_000);
    let manual = FilmSpec {
        per_side_nm: Some(12_000),
        ..FilmSpec::default()
    };
    let plan = film_plan(&board, &manual);
    assert!(plan[0].manual);
    assert_eq!(plan[0].per_side_nm, 12_000);
}

#[test]
fn a_region_grows_with_the_copper() {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
            Point::new(Nm::new(0), Nm::new(1_000_000)),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    // A quarter of a millimetre per side: the square becomes 1.5 mm square
    // with round corners, 2.196 mm² against the original 1 mm².
    let spec = FilmSpec {
        per_side_nm: Some(250_000),
        ..FilmSpec::default()
    };
    let summary = compensate(&mut board, &spec).expect("compensates");
    assert_eq!(summary.regions_grown, 1);
    assert_eq!(summary.regions_not_grown, 0);
    let points = board.layers[0].object_points(&board.layers[0].objects[0]);
    let area = etcharion_geom::area(points) as f64 / 1e12;
    assert!((area - 2.196).abs() < 0.02, "area is {area}");
}

#[test]
fn a_region_hole_shrinks_as_the_copper_closes_in() {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    // 400 µm across: the 100 µm growth leaves 200 µm.
    let hole = [
        Point::new(Nm::new(300_000), Nm::new(300_000)),
        Point::new(Nm::new(700_000), Nm::new(300_000)),
        Point::new(Nm::new(700_000), Nm::new(700_000)),
        Point::new(Nm::new(300_000), Nm::new(700_000)),
    ];
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
            Point::new(Nm::new(0), Nm::new(1_000_000)),
        ],
        &[&hole],
    );
    let mut board = Board::new();
    board.push(layer);
    let spec = FilmSpec {
        per_side_nm: Some(100_000),
        ..FilmSpec::default()
    };
    let summary = compensate(&mut board, &spec).expect("compensates");
    assert_eq!(summary.regions_grown, 1);
    let grown = &board.layers[0].objects[0];
    let holes = board.layers[0]
        .object_holes(grown)
        .map(<[Point]>::to_vec)
        .collect::<Vec<_>>();
    assert_eq!(holes.len(), 1, "the hole is still there");
    let area = etcharion_geom::area(&holes[0]) as f64 / 1e6;
    // A 200 µm square is 40 000 µm²; a miter keeps the corners sharp, so
    // the area lands within a few percent of that.
    assert!((40_000.0 - area).abs() < 2_000.0, "hole area is {area} µm²");
}

#[test]
fn a_hole_narrower_than_the_growth_closes() {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    let hole = [
        Point::new(Nm::new(490_000), Nm::new(490_000)),
        Point::new(Nm::new(510_000), Nm::new(490_000)),
        Point::new(Nm::new(510_000), Nm::new(510_000)),
        Point::new(Nm::new(490_000), Nm::new(510_000)),
    ];
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
            Point::new(Nm::new(0), Nm::new(1_000_000)),
        ],
        &[&hole],
    );
    let mut board = Board::new();
    board.push(layer);
    let spec = FilmSpec {
        per_side_nm: Some(100_000),
        ..FilmSpec::default()
    };
    compensate(&mut board, &spec).expect("compensates");
    let holes = board.layers[0]
        .object_holes(&board.layers[0].objects[0])
        .count();
    assert_eq!(holes, 0, "a 20 µm hole meets 100 µm of growth");
}

#[test]
fn a_clear_flash_gets_its_own_smaller_aperture() {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    let at = Point::new(Nm::new(2_000_000), Nm::new(2_000_000));
    // One dark pad and one clear pad on the same D-code.
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[at], &[]);
    layer.add_object_with_polarity(ObjectKind::Flash, 10, Nm::ZERO, &[at], &[], true);
    let mut board = Board::new();
    board.push(layer);
    let spec = FilmSpec {
        per_side_nm: Some(100_000),
        ..FilmSpec::default()
    };
    let summary = compensate(&mut board, &spec).expect("compensates");
    assert_eq!(summary.clear_shrunk, 1);

    let layer = &board.layers[0];
    let dark = &layer.objects[0];
    let clear = &layer.objects[1];
    assert_eq!(dark.aperture, 10, "the dark pad keeps its code");
    assert_ne!(clear.aperture, 10, "the clear one moved to its own");
    match layer.apertures[&dark.aperture].shape {
        ApertureShape::Circle { diameter } => assert_eq!(diameter.get(), 1_200_000),
        ref other => panic!("expected a circle, got {other:?}"),
    }
    match layer.apertures[&clear.aperture].shape {
        ApertureShape::Circle { diameter } => assert_eq!(diameter.get(), 800_000),
        ref other => panic!("expected a circle, got {other:?}"),
    }
}

#[test]
fn a_clear_pad_smaller_than_the_growth_closes() {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(100_000),
            },
        },
    );
    layer.add_object_with_polarity(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(0), Nm::new(0))],
        &[],
        true,
    );
    let mut board = Board::new();
    board.push(layer);
    let spec = FilmSpec {
        per_side_nm: Some(100_000),
        ..FilmSpec::default()
    };
    let summary = compensate(&mut board, &spec).expect("compensates");
    assert_eq!(summary.clear_removed, 1);
    assert_eq!(board.layers[0].objects[0].len, 0, "nothing is cut");
}

#[test]
fn a_note_adds_pass_onto_pass() {
    let note = FilmNote::default();
    assert_eq!(note.total(), 0);
    let mut note = FilmNote::default();
    let summary = FilmSummary {
        per_side: vec![("F.Cu".to_owned(), 14_333)],
        ..FilmSummary::default()
    };
    note.record(&FilmSpec::default(), &summary);
    assert_eq!(note.total(), 14_333);
    assert!(note.has_compensation());
    // A second pass stacks: the geometry already carries the first.
    note.record(&FilmSpec::default(), &summary);
    assert_eq!(note.total(), 28_666);
    assert_eq!(note.applied.len(), 1);
    let scale = FilmSpec {
        per_side_nm: Some(0),
        scale_x_ppm: 100,
        ..FilmSpec::default()
    };
    let empty = FilmSummary::default();
    let mut note = FilmNote::default();
    note.record(&scale, &empty);
    assert_eq!((note.scale_x_ppm, note.scale_y_ppm), (100, 0));
    note.record(&scale, &empty);
    assert_eq!(note.scale_x_ppm, 200);
    assert!(note.has_compensation());
}

#[test]
fn undo_restores_the_film_note_with_the_geometry() {
    use crate::edit::{Commit, FilmNoteEdit, History, LayerEdit};
    let mut board = with_stackup(board(), 35_000);
    let before = board.layers[0].clone();
    let spec = FilmSpec {
        per_side_nm: Some(100_000),
        ..FilmSpec::default()
    };
    let summary = compensate(&mut board, &spec).expect("compensates");
    let mut note = FilmNote::default();
    note.record(&spec, &summary);
    let mut history = History::new(10);
    let mut commit = Commit::layers(
        "film",
        vec![LayerEdit {
            index: 0,
            before: Some(before),
            after: Some(board.layers[0].clone()),
        }],
    );
    commit.film = Some(FilmNoteEdit {
        before: None,
        after: Some(note.clone()),
    });
    history.push(commit);

    let mut saved = Some(note.clone());
    assert_eq!(
        history.undo_with_film(&mut board, &mut saved).as_deref(),
        Some("film")
    );
    assert_eq!(saved, None, "undo restores the note before the pass");
    assert_eq!(board.layers[0].objects[0].width.get(), 200_000);
    assert_eq!(
        history.redo_with_film(&mut board, &mut saved).as_deref(),
        Some("film")
    );
    assert_eq!(saved, Some(note), "redo restores the note after the pass");
    assert_eq!(board.layers[0].objects[0].width.get(), 400_000);
}

#[test]
fn an_impossible_scale_is_rejected() {
    let mut board = board();
    let spec = FilmSpec {
        scale_x_ppm: 500_000,
        ..FilmSpec::default()
    };
    assert_eq!(
        compensate(&mut board, &spec),
        Err(FilmError::InvalidParameters)
    );
    let spec = FilmSpec {
        etch_factor: 0.0,
        ..FilmSpec::default()
    };
    assert_eq!(
        compensate(&mut board, &spec),
        Err(FilmError::InvalidParameters)
    );
}
