use super::*;
use crate::read;
use etcharion_model::{
    Aperture, Board, CornerStyle, Deg, HomePlateVariant, Layer, LayerKind, LayerSide, MacroShape,
    Mirror,
};

/// The flash every shape test uses; away from the origin so a missing
/// offset cannot hide behind zero.
fn flash() -> Point {
    Point::new(Nm::new(3_000_000), Nm::new(-2_000_000))
}

fn unique_root() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

struct RoundTrip {
    text: String,
    nets: Vec<(usize, String)>,
    layer: Layer,
}

/// Writes one flash on one layer and reads the job back.
fn round_trip(shape: &ApertureShape) -> RoundTrip {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: shape.clone(),
        },
    );
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[flash()], &[]);
    round_trip_layer(layer)
}

fn round_trip_layer(layer: Layer) -> RoundTrip {
    let (text, nets) = features_text(&layer);
    let mut board = Board::new();
    board.push(layer);
    let root = unique_root();
    write(&board, root.path()).unwrap();
    let parsed = read(root.path()).unwrap();
    RoundTrip {
        text,
        nets,
        layer: parsed.board.layers.into_iter().next().unwrap(),
    }
}

fn header_count(text: &str) -> usize {
    text.lines()
        .find_map(|line| line.strip_prefix("F "))
        .and_then(|value| value.trim().parse().ok())
        .unwrap()
}

fn body_count(text: &str) -> usize {
    text.lines()
        .filter(|line| {
            line.starts_with("P ")
                || line.starts_with("L ")
                || line.starts_with("A ")
                || line.starts_with("S ")
        })
        .count()
}

type Box2 = (i64, i64, i64, i64);

fn grow(bounds: &mut Box2, x: i64, y: i64) {
    bounds.0 = bounds.0.min(x);
    bounds.1 = bounds.1.min(y);
    bounds.2 = bounds.2.max(x);
    bounds.3 = bounds.3.max(y);
}

fn outline_box(shape: &ApertureShape, centre: Point) -> Box2 {
    let mut bounds = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for point in shape.outline().unwrap().iter().flatten() {
        grow(
            &mut bounds,
            centre.x.get() + point.x.get(),
            centre.y.get() + point.y.get(),
        );
    }
    bounds
}

fn layer_box(layer: &Layer) -> Option<Box2> {
    let mut bounds = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    let mut any = false;
    for object in &layer.objects {
        let Some(bbox) = layer.object_bounds_geometry(object) else {
            continue;
        };
        grow(&mut bounds, bbox.min().x.get(), bbox.min().y.get());
        grow(&mut bounds, bbox.max().x.get(), bbox.max().y.get());
        any = true;
    }
    any.then_some(bounds)
}

/// Writes, reads back and checks every promise the export makes.
fn assert_survives(name: &str, shape: &ApertureShape, symbol: bool) {
    let trip = round_trip(shape);
    let expected = if symbol {
        1
    } else {
        shape.outline().unwrap().len()
    };
    assert_eq!(
        header_count(&trip.text),
        body_count(&trip.text),
        "{name}: the count does not match the body\n{}",
        trip.text
    );
    assert_eq!(
        header_count(&trip.text),
        expected,
        "{name}: unexpected feature count\n{}",
        trip.text
    );
    assert_eq!(
        trip.layer.objects.len(),
        expected,
        "{name}: lost geometry\n{}",
        trip.text
    );
    assert!(
        !trip.layer.objects.is_empty(),
        "{name}: nothing was written"
    );
    assert_eq!(
        trip.layer.apertures.contains_key(&10),
        symbol,
        "{name}: the shape {} a symbol",
        if symbol { "lost" } else { "gained" }
    );

    let expected = outline_box(shape, flash());
    let actual = layer_box(&trip.layer).unwrap();
    for (axis, want, got) in [
        ("min x", expected.0, actual.0),
        ("min y", expected.1, actual.1),
        ("max x", expected.2, actual.2),
        ("max y", expected.3, actual.3),
    ] {
        assert!(
            (want - got).abs() <= 1_000,
            "{name}: {axis} is {got}, expected {want}\n{}",
            trip.text
        );
    }
}

fn polygon(diameter: i64, vertices: u32) -> ApertureShape {
    ApertureShape::Polygon {
        diameter: Nm::new(diameter),
        vertices,
        rotation: Deg::ZERO,
    }
}

fn kind_name(kind: ObjectKind) -> &'static str {
    match kind {
        ObjectKind::Flash => "flash",
        ObjectKind::Trace => "trace",
        ObjectKind::Arc => "arc",
        ObjectKind::Polygon => "polygon",
        ObjectKind::Region => "region",
    }
}

fn tally(layer: &Layer, clear: bool) -> std::collections::BTreeMap<&'static str, usize> {
    let mut counts = std::collections::BTreeMap::new();
    for object in layer.objects.iter().filter(|object| object.clear == clear) {
        *counts.entry(kind_name(object.kind)).or_insert(0) += 1;
    }
    counts
}

fn counts(pairs: &[(&'static str, usize)]) -> std::collections::BTreeMap<&'static str, usize> {
    pairs.iter().copied().collect()
}

#[test]
fn every_symbol_shape_reads_back_with_its_bounds() {
    let cases = [
        (
            "circle",
            ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        ),
        (
            "square-cornered rectangle",
            ApertureShape::Rectangle {
                width: Nm::new(1_700_000),
                height: Nm::new(900_000),
                rotation: Deg::ZERO,
                corner: CornerStyle::Square,
                mirror: Mirror::None,
                corner_size: Nm::ZERO,
            },
        ),
        (
            "rounded rectangle",
            ApertureShape::RoundedRectangle {
                width: Nm::new(1_200_000),
                height: Nm::new(660_000),
                radius: Nm::new(165_000),
                rotation: Deg::ZERO,
            },
        ),
        (
            "obround",
            ApertureShape::Obround {
                width: Nm::new(1_200_000),
                height: Nm::new(800_000),
                rotation: Deg::ZERO,
            },
        ),
        ("octagon", polygon(1_600_000, 8)),
        (
            "donut",
            ApertureShape::Donut {
                width: Nm::new(2_000_000),
                height: Nm::new(2_000_000),
                thickness: Nm::new(400_000),
                rotation: Deg::ZERO,
            },
        ),
        (
            "thermal",
            ApertureShape::Thermal {
                outer: Nm::new(2_000_000),
                inner: Nm::new(1_200_000),
                spokes: 4,
                spoke_angle: Deg::new(45.0),
                gap: Nm::new(300_000),
                rotation: Deg::ZERO,
            },
        ),
    ];
    for (name, shape) in cases {
        assert_survives(name, &shape, true);
    }
}

#[test]
fn every_contour_shape_reads_back_with_its_bounds() {
    let cases = [
        (
            "rotated rectangle",
            ApertureShape::Rectangle {
                width: Nm::new(1_700_000),
                height: Nm::new(900_000),
                rotation: Deg::new(30.0),
                corner: CornerStyle::Square,
                mirror: Mirror::None,
                corner_size: Nm::ZERO,
            },
        ),
        ("triangle", polygon(1_500_000, 3)),
        ("hexagon", polygon(1_500_000, 6)),
        (
            "D-pack",
            ApertureShape::DPack {
                width: Nm::new(500_000),
                height: Nm::new(400_000),
                gap_x: Nm::new(200_000),
                gap_y: Nm::new(200_000),
                columns: 3,
                rows: 2,
                corner: Nm::ZERO,
                rotation: Deg::ZERO,
            },
        ),
        (
            "home plate",
            ApertureShape::HomePlate {
                width: Nm::new(2_000_000),
                height: Nm::new(1_000_000),
                cut: Nm::new(300_000),
                corner_radius: Nm::ZERO,
                rotation: Deg::ZERO,
                variant: HomePlateVariant::Plain,
            },
        ),
        (
            "outline",
            ApertureShape::Outline {
                points: vec![
                    Point::new(Nm::new(0), Nm::new(0)),
                    Point::new(Nm::new(1_000_000), Nm::new(0)),
                    Point::new(Nm::new(1_000_000), Nm::new(500_000)),
                    Point::new(Nm::new(0), Nm::new(500_000)),
                ],
            },
        ),
        (
            "macro",
            ApertureShape::Macro {
                shapes: vec![
                    MacroShape::Circle {
                        centre: Point::new(Nm::new(2_000_000), Nm::ZERO),
                        diameter: Nm::new(1_000_000),
                    },
                    MacroShape::Rectangle {
                        centre: Point::new(Nm::ZERO, Nm::new(1_000_000)),
                        width: Nm::new(1_000_000),
                        height: Nm::new(500_000),
                        rotation: Deg::new(20.0),
                    },
                ],
            },
        ),
    ];
    for (name, shape) in cases {
        assert_survives(name, &shape, false);
    }
}

#[test]
fn a_rounded_rectangle_keeps_its_radius() {
    let shape = ApertureShape::RoundedRectangle {
        width: Nm::new(1_200_000),
        height: Nm::new(660_000),
        radius: Nm::new(165_000),
        rotation: Deg::ZERO,
    };
    let trip = round_trip(&shape);
    match &trip.layer.apertures[&10].shape {
        ApertureShape::RoundedRectangle { radius, .. } => {
            assert_eq!(*radius, Nm::new(165_000), "{}", trip.text);
        }
        other => panic!("the radius became {other:?}\n{}", trip.text),
    }
}

#[test]
fn an_unsupported_flash_is_reported_and_not_written() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Unsupported,
        },
    );
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[flash()], &[]);
    let (text, _) = features_text(&layer);
    assert_eq!(header_count(&text), 0, "{text}");
    assert!(text.contains("1 object(s) skipped"), "{text}");
    assert_eq!(body_count(&text), 0, "{text}");
}

#[test]
fn a_region_keeps_its_hole_and_its_polarity() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let body = [
        Point::new(Nm::new(0), Nm::new(0)),
        Point::new(Nm::new(4_000_000), Nm::new(0)),
        Point::new(Nm::new(4_000_000), Nm::new(4_000_000)),
        Point::new(Nm::new(0), Nm::new(4_000_000)),
    ];
    let hole = [
        Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
        Point::new(Nm::new(3_000_000), Nm::new(1_000_000)),
        Point::new(Nm::new(3_000_000), Nm::new(3_000_000)),
        Point::new(Nm::new(1_000_000), Nm::new(3_000_000)),
    ];
    layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &body, &[&hole]);
    layer.add_object_with_polarity(ObjectKind::Region, 0, Nm::ZERO, &body, &[&hole], true);
    let trip = round_trip_layer(layer);
    assert_eq!(header_count(&trip.text), 2, "{}", trip.text);
    assert_eq!(body_count(&trip.text), 2, "{}", trip.text);
    assert_eq!(trip.layer.objects.len(), 2, "{}", trip.text);
    assert!(
        trip.layer
            .objects
            .iter()
            .all(|object| object.kind == ObjectKind::Region)
    );
    assert_eq!(
        trip.layer
            .objects
            .iter()
            .filter(|object| object.clear)
            .count(),
        1,
        "{}",
        trip.text
    );
    for object in &trip.layer.objects {
        assert_eq!(trip.layer.object_holes(object).count(), 1);
        assert_eq!(
            trip.layer.object_holes(object).next().unwrap().len(),
            hole.len()
        );
    }
}

/// One object of every kind, each positive and clear, plus the awkward two:
/// an arc with a hint and a trace whose width is zero.
fn layer_with_every_kind() -> Layer {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(200_000),
            },
        },
    );
    let point = |x: i64, y: i64| Point::new(Nm::new(x), Nm::new(y));
    let width = Nm::new(200_000);

    // Flash and trace, each positive and clear, plus a zero-width trace.
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
    layer.add_object_with_polarity(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[point(1_000_000, 0)],
        &[],
        true,
    );
    layer.add_object(
        ObjectKind::Trace,
        10,
        width,
        &[point(0, 1_000_000), point(1_000_000, 1_000_000)],
        &[],
    );
    layer.add_object_with_polarity(
        ObjectKind::Trace,
        10,
        width,
        &[point(0, 2_000_000), point(1_000_000, 2_000_000)],
        &[],
        true,
    );
    layer.add_object(
        ObjectKind::Trace,
        10,
        Nm::ZERO,
        &[point(0, 3_000_000), point(1_000_000, 3_000_000)],
        &[],
    );

    // An arc with a hint and a clear flag, and one with neither.
    let centre = point(5_000_000, 5_000_000);
    let hinted = etcharion_model::arc_geometry::sample(
        centre,
        point(6_000_000, 5_000_000),
        point(5_000_000, 6_000_000),
        false,
    );
    layer.add_object_with_polarity(ObjectKind::Arc, 10, width, &hinted, &[], true);
    let arc_index = layer.objects.len() - 1;
    layer.set_arc(
        arc_index,
        Some(etcharion_model::ArcSpec {
            centre,
            clockwise: false,
        }),
    );
    let plain_arc = etcharion_model::arc_geometry::sample(
        centre,
        point(4_000_000, 5_000_000),
        point(5_000_000, 4_000_000),
        true,
    );
    layer.add_object(ObjectKind::Arc, 10, width, &plain_arc, &[]);

    // A closed stroked polygon, positive and clear.
    let ring = [
        point(0, 4_000_000),
        point(2_000_000, 4_000_000),
        point(2_000_000, 6_000_000),
        point(0, 6_000_000),
        point(-1_000_000, 5_000_000),
    ];
    layer.add_object(ObjectKind::Polygon, 10, width, &ring, &[]);
    layer.add_object_with_polarity(ObjectKind::Polygon, 10, width, &ring, &[], true);

    // A region with a hole, positive and clear.
    let body = [
        point(10_000_000, 0),
        point(14_000_000, 0),
        point(14_000_000, 4_000_000),
        point(10_000_000, 4_000_000),
    ];
    let hole = [
        point(11_000_000, 1_000_000),
        point(13_000_000, 1_000_000),
        point(13_000_000, 3_000_000),
        point(11_000_000, 3_000_000),
    ];
    layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &body, &[&hole]);
    layer.add_object_with_polarity(ObjectKind::Region, 0, Nm::ZERO, &body, &[&hole], true);
    layer
}

#[test]
fn a_scribe_layer_keeps_its_name_and_kind() {
    let mut layer = Layer::new("V-Cut", LayerKind::Other, LayerSide::None);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(0), Nm::new(10_000_000)),
        ],
        &[],
    );
    let trip = round_trip_layer(layer);
    assert_eq!(trip.layer.name, "V-Cut");
    assert_eq!(trip.layer.kind(), LayerKind::Other);
    assert_eq!(trip.layer.objects.len(), 1);
}

#[test]
fn a_polygon_reads_back_as_a_region_with_its_ring() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let at = |x: i64, y: i64| Point::new(Nm::new(x), Nm::new(y));
    let ring = [
        at(0, 0),
        at(4_000_000, 0),
        at(4_000_000, 3_000_000),
        at(0, 3_000_000),
    ];
    layer.add_object(ObjectKind::Polygon, 0, Nm::new(200_000), &ring, &[]);

    let trip = round_trip_layer(layer);
    assert_eq!(header_count(&trip.text), 1, "{}", trip.text);
    assert_eq!(body_count(&trip.text), 1, "{}", trip.text);
    assert!(trip.text.contains("S P 1"), "{}", trip.text);
    assert_eq!(trip.layer.objects.len(), 1, "{}", trip.text);
    let object = &trip.layer.objects[0];
    assert_eq!(object.kind, ObjectKind::Region, "{}", trip.text);
    // The ring comes back in the order it was written, within a micrometre.
    let outline = trip.layer.object_points(object);
    assert_eq!(outline.len(), ring.len(), "{}", trip.text);
    for (want, got) in ring.iter().zip(outline) {
        assert!(
            (want.x.get() - got.x.get()).abs() <= 1_000
                && (want.y.get() - got.y.get()).abs() <= 1_000,
            "the ring moved: {want:?} became {got:?}\n{}",
            trip.text
        );
    }
}

#[test]
fn an_arc_with_a_hint_reads_back_as_an_arc() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let centre = Point::new(Nm::new(5_000_000), Nm::new(5_000_000));
    let from = Point::new(Nm::new(6_000_000), Nm::new(5_000_000));
    let to = Point::new(Nm::new(5_000_000), Nm::new(6_000_000));
    let points = etcharion_model::arc_geometry::sample(centre, from, to, false);
    layer.add_object(ObjectKind::Arc, 0, Nm::new(200_000), &points, &[]);
    let index = layer.objects.len() - 1;
    layer.set_arc(
        index,
        Some(etcharion_model::ArcSpec {
            centre,
            clockwise: false,
        }),
    );

    let trip = round_trip_layer(layer);
    assert!(trip.text.contains("\nA "), "{}", trip.text);
    assert_eq!(trip.layer.objects.len(), 1, "{}", trip.text);
    let object = &trip.layer.objects[0];
    assert_eq!(object.kind, ObjectKind::Arc, "{}", trip.text);
    assert!(trip.layer.object_points(object).len() > 4, "{}", trip.text);
}

#[test]
fn every_object_kind_survives_the_round_trip() {
    let layer = layer_with_every_kind();
    let plain_arc_segments = etcharion_model::arc_geometry::sample(
        Point::new(Nm::new(5_000_000), Nm::new(5_000_000)),
        Point::new(Nm::new(4_000_000), Nm::new(5_000_000)),
        Point::new(Nm::new(5_000_000), Nm::new(4_000_000)),
        true,
    )
    .len()
        - 1;

    let input = tally(&layer, false);
    let input_clear = tally(&layer, true);
    assert_eq!(
        input,
        counts(&[
            ("flash", 1),
            ("trace", 2),
            ("arc", 1),
            ("polygon", 1),
            ("region", 1)
        ])
    );
    assert_eq!(
        input_clear,
        counts(&[
            ("flash", 1),
            ("trace", 1),
            ("arc", 1),
            ("polygon", 1),
            ("region", 1)
        ])
    );

    let trip = round_trip_layer(layer);
    let reopened = tally(&trip.layer, false);
    let reopened_clear = tally(&trip.layer, true);
    let expected = counts(&[
        ("flash", 1),
        ("trace", 2 + plain_arc_segments),
        ("region", 2),
    ]);
    let expected_clear = counts(&[("flash", 1), ("trace", 1), ("arc", 1), ("region", 2)]);
    assert_eq!(reopened, expected, "{}", trip.text);
    assert_eq!(reopened_clear, expected_clear, "{}", trip.text);
    assert_eq!(
        header_count(&trip.text),
        body_count(&trip.text),
        "{}",
        trip.text
    );
    assert_eq!(
        header_count(&trip.text),
        trip.layer.objects.len(),
        "{}",
        trip.text
    );
    assert_eq!(
        trip.layer
            .objects
            .iter()
            .filter(|object| object.kind == ObjectKind::Trace && object.width == Nm::ZERO)
            .count(),
        1,
        "the zero-width trace lost its width\n{}",
        trip.text
    );
    assert!(
        trip.layer.apertures.values().any(|aperture| matches!(
            aperture.shape,
            ApertureShape::Circle { diameter } if diameter == Nm::ZERO
        )),
        "no zero-width symbol\n{}",
        trip.text
    );
}

#[test]
fn a_written_job_reads_back() {
    use etcharion_model::{Aperture, ApertureShape};

    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(1_500_000), Nm::new(-2_000_000))],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(1_000_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(5_000_000), Nm::new(0)),
        ],
        &[],
    );
    let mut board = etcharion_model::Board::new();
    board.push(layer);

    let root = tempfile::tempdir().unwrap();
    write(&board, root.path()).unwrap();

    let parsed = read(root.path()).unwrap();
    assert_eq!(parsed.stats.layers, 1);
    assert_eq!(parsed.stats.pads, 1);
    assert_eq!(parsed.stats.lines, 1);
    assert_eq!(parsed.board.layers[0].kind(), LayerKind::Copper);
    assert_eq!(parsed.board.layers[0].side, LayerSide::Top);
    assert_eq!(parsed.board.object_count(), 2);
}

#[test]
fn components_round_trip_through_the_writer() {
    use etcharion_model::{Aperture, Component, ComponentPin, Nm, Point};

    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(1_000_000), Nm::new(1_000_000))],
        &[],
    );
    let mut board = etcharion_model::Board::new();
    board.push(layer);

    let mut component = Component::new(
        "R1",
        "10k",
        "R0402",
        LayerSide::Top,
        Point::new(Nm::new(5_000_000), Nm::new(6_000_000)),
        Deg::ZERO,
    );
    let mut first = ComponentPin::new("1", Point::new(Nm::new(5_000_000), Nm::new(6_000_000)));
    first.net = Some("GND".to_owned());
    let mut second = ComponentPin::new("2", Point::new(Nm::new(6_000_000), Nm::new(6_000_000)));
    second.net = Some("VCC".to_owned());
    component.pins.push(first);
    component.pins.push(second);
    board.components.push(component);

    let root = tempfile::tempdir().unwrap();
    write(&board, root.path()).unwrap();
    let parsed = read(root.path()).unwrap();
    assert_eq!(parsed.board.components.len(), 1);
    assert_eq!(parsed.board.components[0].reference, "R1");
    assert_eq!(parsed.board.components[0].value, "10k");
    assert_eq!(parsed.board.components[0].pins.len(), 2);
    assert_eq!(
        parsed.board.components[0].pins[0].net.as_deref(),
        Some("GND")
    );
}
#[test]
fn net_names_round_trip_through_eda_data() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[flash()], &[]);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(250_000),
        &[
            Point::new(Nm::new(0), Nm::ZERO),
            Point::new(Nm::new(2_000_000), Nm::ZERO),
        ],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(250_000),
        &[
            Point::new(Nm::new(0), Nm::new(1_000_000)),
            Point::new(Nm::new(2_000_000), Nm::new(1_000_000)),
        ],
        &[],
    );
    for (object, name) in [(0, "VCC"), (1, "GND")] {
        let attributes = std::collections::BTreeMap::from([(".N".to_owned(), name.to_owned())]);
        let index = layer.intern_attributes(&attributes);
        layer.assign_attributes(object, index);
    }

    let trip = round_trip_layer(layer);
    assert!(
        trip.nets.contains(&(0, "VCC".to_owned())),
        "{:?}",
        trip.nets
    );
    assert!(
        trip.nets.contains(&(1, "GND".to_owned())),
        "{:?}",
        trip.nets
    );
    let net = |index: usize| {
        trip.layer
            .object_attributes(&trip.layer.objects[index])
            .and_then(|attributes| attributes.get(".N"))
            .map(String::as_str)
    };
    assert_eq!(net(0), Some("VCC"));
    assert_eq!(net(1), Some("GND"));
    assert_eq!(net(2), None, "an unnamed object stays unnamed");
}
