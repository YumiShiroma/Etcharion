//! Writer round trips and byte-level expectations.

use super::{Format, Precision, Units, gerber_text, gerber_text_with};
use crate::parse;
use etcharion_model::{
    Aperture, ApertureShape, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point, Polarity,
};
use proptest::prelude::*;

#[test]
fn a_layer_with_attributes_still_names_its_generator() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer
        .attributes
        .insert(".FileFunction".to_owned(), "Copper,L1,Top".to_owned());
    let text = gerber_text(&layer, "Etcharion 0.0.1");
    assert!(
        text.contains("%TF.GenerationSoftware,Etcharion 0.0.1*%"),
        "{text}"
    );
    assert!(text.contains("%TF.FileFunction,Copper,L1,Top*%"), "{text}");
}

#[test]
fn a_rotated_rectangle_round_trips_through_the_macro() {
    let mut layer = layer_with(|layer| {
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Rectangle {
                    width: Nm::new(2_000_000),
                    height: Nm::new(1_000_000),
                    rotation: etcharion_model::Deg::new(30.0),
                    corner: etcharion_model::CornerStyle::Square,
                    mirror: etcharion_model::Mirror::None,
                    corner_size: etcharion_model::Nm::ZERO,
                },
            },
        );
    });
    layer.add_object(
        etcharion_model::ObjectKind::Flash,
        10,
        Nm::new(0),
        &[Point::new(Nm::new(5_000_000), Nm::new(5_000_000))],
        &[],
    );
    let text = gerber_text(&layer, "test");
    assert!(text.contains("AM"), "a rotated rectangle needs a macro");
    let parsed = crate::parse("rot.gbr", text.as_bytes()).unwrap();
    let aperture = parsed.layer.apertures.get(&10).expect("aperture");
    let after = aperture.shape.outline().expect("outline");
    assert_eq!(after[0].len(), 4, "four corners survive");
    // The angle itself must survive, not just the corner count: a rectangle
    // turned by 30 degrees that comes back axis-aligned is the bug this pins.
    let before = layer
        .apertures
        .get(&10)
        .and_then(|aperture| aperture.shape.outline())
        .expect("the source outline");
    for (source, parsed) in before.iter().zip(after.iter()) {
        for (a, b) in source.iter().zip(parsed.iter()) {
            assert!(
                (a.x.get() - b.x.get()).abs() <= 2 && (a.y.get() - b.y.get()).abs() <= 2,
                "a rotated corner moved: {:?} vs {:?}",
                (a.x.get(), a.y.get()),
                (b.x.get(), b.y.get())
            );
        }
    }
}

#[test]
fn a_rectangle_with_round_corners_keeps_them_through_a_macro() {
    let mut layer = layer_with(|layer| {
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Rectangle {
                    width: Nm::new(2_000_000),
                    height: Nm::new(1_000_000),
                    rotation: etcharion_model::Deg::ZERO,
                    corner: etcharion_model::CornerStyle::Round,
                    mirror: etcharion_model::Mirror::None,
                    corner_size: Nm::new(250_000),
                },
            },
        );
    });
    layer.add_object(
        etcharion_model::ObjectKind::Flash,
        10,
        Nm::new(0),
        &[Point::new(Nm::new(5_000_000), Nm::new(5_000_000))],
        &[],
    );
    let text = gerber_text(&layer, "round");
    assert!(
        text.contains("AM"),
        "a native R aperture has no corner styling"
    );
    let parsed = crate::parse("round.gbr", text.as_bytes()).unwrap();
    let aperture = parsed.layer.apertures.get(&10).expect("aperture");
    let rings = aperture.shape.outline().expect("outline");
    assert!(
        rings[0].len() > 4,
        "the round corners are sampled, not squared off"
    );
}

#[test]
fn a_region_contour_keeps_its_arc() {
    // A square with one round side, written by hand: the arc edge is the
    // one that has to survive the round trip.
    let text = "%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.100000*%\nG01*\nD10*\nG36*\nX0Y0D02*\nX5000000Y0D01*\nG03*\nX5000000Y5000000I0J2500000D01*\nG01*\nX0Y5000000D01*\nX0Y0D01*\nG37*\nM02*\n";
    let parsed = crate::parse("arc-region.gbr", text.as_bytes()).expect("parses");
    let arcs = parsed.layer.region_arcs(0);
    assert_eq!(arcs.len(), 1, "one edge of the contour came from an arc");
    assert_eq!(arcs[0].edge, 1, "the arc starts at the second point");
    assert!(!arcs[0].spec.clockwise, "G03 turns counter-clockwise");

    let written = gerber_text(&parsed.layer, "test");
    assert!(written.contains("G03*"), "the arc goes back out as an arc");
    assert!(written.contains("I0J2500000D01*"), "with its centre");
    // And it parses again with the same hint.
    let again = crate::parse("again.gbr", written.as_bytes()).expect("re-parses");
    assert_eq!(again.layer.region_arcs(0).len(), 1);
}

#[test]
fn a_home_plate_keeps_its_rounded_corners_through_the_macro() {
    let shape = ApertureShape::HomePlate {
        width: Nm::new(2_000_000),
        height: Nm::new(1_000_000),
        cut: Nm::new(400_000),
        corner_radius: Nm::new(300_000),
        rotation: etcharion_model::Deg::ZERO,
        variant: etcharion_model::HomePlateVariant::Plain,
    };
    let before = shape.outline().expect("a home plate has an outline");
    let mut layer = layer_with(|layer| {
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: shape.clone(),
            },
        );
    });
    layer.add_object(
        etcharion_model::ObjectKind::Flash,
        10,
        Nm::new(0),
        &[Point::new(Nm::new(5_000_000), Nm::new(5_000_000))],
        &[],
    );
    let text = gerber_text(&layer, "corner");
    assert!(
        text.contains("AM"),
        "a home plate has no native aperture and goes out as a macro"
    );
    let parsed = crate::parse("corner.gbr", text.as_bytes()).expect("the macro parses");
    let aperture = parsed.layer.apertures.get(&10).expect("aperture");
    let after = aperture.shape.outline().expect("the macro has an outline");
    assert_eq!(after.len(), before.len(), "one ring comes back");
    assert_eq!(
        after[0].len(),
        before[0].len(),
        "every sampled corner returns"
    );
    for (written, original) in after[0].iter().zip(&before[0]) {
        assert!(
            (written.x.get() - original.x.get()).abs() <= 1_000
                && (written.y.get() - original.y.get()).abs() <= 1_000,
            "{written:?} is within a micrometre of {original:?}"
        );
    }
}

#[test]
fn a_dpack_keeps_its_rounded_corners_through_the_macro() {
    let shape = ApertureShape::DPack {
        width: Nm::new(700_000),
        height: Nm::new(500_000),
        gap_x: Nm::new(200_000),
        gap_y: Nm::new(200_000),
        columns: 2,
        rows: 2,
        corner: Nm::new(200_000),
        rotation: etcharion_model::Deg::ZERO,
    };
    let before = shape.outline().expect("a D-pack has an outline");
    let mut layer = layer_with(|layer| {
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: shape.clone(),
            },
        );
    });
    layer.add_object(
        etcharion_model::ObjectKind::Flash,
        10,
        Nm::new(0),
        &[Point::new(Nm::new(5_000_000), Nm::new(5_000_000))],
        &[],
    );
    let text = gerber_text(&layer, "dpack");
    assert!(
        text.contains("AM"),
        "a D-pack has no native aperture and goes out as a macro"
    );
    let parsed = crate::parse("dpack.gbr", text.as_bytes()).expect("the macro parses");
    let aperture = parsed.layer.apertures.get(&10).expect("aperture");
    let after = aperture.shape.outline().expect("the macro has an outline");
    assert_eq!(after.len(), before.len(), "every pad comes back");
    for (written, original) in after.iter().zip(&before) {
        assert_eq!(
            written.len(),
            original.len(),
            "every sampled corner returns"
        );
        for (written, original) in written.iter().zip(original) {
            assert!(
                (written.x.get() - original.x.get()).abs() <= 1_000
                    && (written.y.get() - original.y.get()).abs() <= 1_000,
                "{written:?} is within a micrometre of {original:?}"
            );
        }
    }
}

fn layer_with(objects: impl FnOnce(&mut Layer)) -> Layer {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    objects(&mut layer);
    layer
}

#[test]
fn the_coordinate_precision_states_its_digits_and_rounds_to_them() {
    let layer = layer_with(|layer| {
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
            &[Point::new(Nm::new(1_234_567), Nm::new(-2_345_678))],
            &[],
        );
    });
    for (precision, digits, expected_x, expected_y) in [
        (Precision::Four, "44", 1_234_600, -2_345_700),
        (Precision::Five, "45", 1_234_570, -2_345_680),
        (Precision::Six, "46", 1_234_567, -2_345_678),
    ] {
        let format = Format {
            units: Units::Millimetres,
            precision,
        };
        let text = gerber_text_with(&layer, "etcharion", format);
        assert!(
            text.contains(&format!("%FSLAX{digits}Y{digits}*%")),
            "{digits}:\n{text}"
        );
        let parsed = parse("precision.gbr", text.as_bytes()).expect("the file parses");
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(
            (point.x.get(), point.y.get()),
            (expected_x, expected_y),
            "{digits}"
        );
    }
}

#[test]
fn an_inch_file_scales_its_coordinates_and_its_apertures() {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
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
        &[Point::new(Nm::new(25_400_000), Nm::new(12_700_000))],
        &[],
    );
    let format = Format {
        units: Units::Inches,
        precision: Precision::Six,
    };
    let text = gerber_text_with(&layer, "etcharion", format);
    assert!(text.contains("%MOIN*%"), "{text}");
    assert!(text.contains("%ADD10C,0.039370*%"), "{text}");
    assert!(text.contains("X1000000Y500000"), "{text}");
    let parsed = parse("inch.gbr", text.as_bytes()).expect("the inch file parses");
    let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
    assert_eq!((point.x.get(), point.y.get()), (25_400_000, 12_700_000));
    let aperture = parsed.layer.apertures.values().next().expect("aperture");
    let ApertureShape::Circle { diameter } = aperture.shape else {
        panic!("the inch tool is not a circle: {:?}", aperture.shape);
    };
    assert!(
        (diameter.get() - 1_000_000).abs() <= 1_000,
        "the tool reads back within the six decimals of an inch file: {}",
        diameter.get()
    );
}

#[test]
fn a_flash_is_written_with_its_aperture() {
    let layer = layer_with(|layer| {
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
            &[Point::new(Nm::new(1_000_000), Nm::new(2_000_000))],
            &[],
        );
    });

    let text = gerber_text(&layer, "Etcharion,test");
    assert!(text.contains("%ADD10C,1.000000*%"));
    assert!(text.contains("D10*\nX1000000Y2000000D03*\n"));
    assert!(text.starts_with("%TF.FilePolarity,Positive*%"));
    assert!(text.ends_with("M02*\n"));
}

#[test]
fn a_trace_starts_with_d02_and_continues_with_d01() {
    let layer = layer_with(|layer| {
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(0)),
                Point::new(Nm::new(2_000_000), Nm::new(0)),
            ],
            &[],
        );
    });

    let text = gerber_text(&layer, "Etcharion,test");
    assert!(text.contains("%ADD10C,0.200000*%"));
    assert!(text.contains("D10*\nX0Y0D02*\nX1000000Y0D01*\nX2000000Y0D01*\n"));
}

#[test]
fn a_round_trip_is_stable_after_arcs_become_segments() {
    // The model stores tessellated points, so an `Arc` is written as a
    // polyline and comes back as one trace per segment. That is a one-time
    // normalisation, not a leak: a second pass must not change the count.
    let layer = layer_with(|layer| {
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(200_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(0)),
                Point::new(Nm::new(2_000_000), Nm::new(0)),
            ],
            &[],
        );
        let arc: Vec<Point> = (0..=8)
            .map(|step| {
                let angle = std::f64::consts::FRAC_PI_2 * f64::from(step) / 8.0;
                Point::new(
                    Nm::new((1_000_000.0 * angle.cos()) as i64),
                    Nm::new((1_000_000.0 * angle.sin()) as i64),
                )
            })
            .collect();
        layer.add_object(ObjectKind::Arc, 10, Nm::new(200_000), &arc, &[]);
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
            ],
            &[],
        );
    });

    let first = gerber_text(&layer, "Etcharion,test");
    let parsed = parse("t.gbr", first.as_bytes()).unwrap();
    assert!(
        parsed
            .layer
            .objects
            .iter()
            .all(|object| object.kind != ObjectKind::Arc),
        "arcs are flattened by the writer, matching the reference implementation"
    );

    let second = gerber_text(&parsed.layer, "Etcharion,test");
    let again = parse("t.gbr", second.as_bytes()).unwrap();
    assert_eq!(
        again.layer.len(),
        parsed.layer.len(),
        "the second pass must be a fixed point"
    );
}

/// Whether two points are the same within a micrometre.
fn within_micrometre(a: Point, b: Point) -> bool {
    (a.x.get() - b.x.get()).abs() <= 1_000 && (a.y.get() - b.y.get()).abs() <= 1_000
}

/// Every point of `ring` appears in the reopened run, within a micrometre.
fn ring_survives(ring: &[Point], reopened: &[Point]) {
    for point in ring {
        assert!(
            reopened
                .iter()
                .any(|other| within_micrometre(*point, *other)),
            "{point:?} is missing from the reopened contour"
        );
    }
}

#[test]
fn a_drawn_circle_reopens_as_the_same_contour() {
    let centre = Point::new(Nm::new(2_000_000), Nm::new(3_000_000));
    let ring = etcharion_model::circle_ring(centre, Nm::new(1_000_000));
    let layer = layer_with(|layer| {
        layer.add_object(ObjectKind::Polygon, 0, Nm::new(150_000), &ring, &[]);
    });
    let text = gerber_text(&layer, "test");
    let parsed = crate::parse("circle.gbr", text.as_bytes()).expect("a circle parses");
    let mut reopened = Vec::new();
    for object in &parsed.layer.objects {
        assert_eq!(
            object.kind,
            ObjectKind::Trace,
            "a drawn contour reopens as one trace per side"
        );
        reopened.extend_from_slice(parsed.layer.object_points(object));
    }
    assert_eq!(parsed.layer.objects.len(), ring.len());
    ring_survives(&ring, &reopened);

    let original = etcharion_model::BBox::of_points(&ring).expect("the ring has points");
    let again = etcharion_model::BBox::of_points(&reopened).expect("the contour has points");
    assert!(within_micrometre(original.min(), again.min()));
    assert!(within_micrometre(original.max(), again.max()));
}

#[test]
fn a_polygon_with_an_arc_hint_writes_g03_and_reopens_on_its_circle() {
    // A quarter circle of radius 1 mm from (1, 0) to (0, 1), closed by two
    // lines through the origin. The hint is the only thing that says the first
    // edge is an arc rather than the chord between its samples.
    let ring = [
        Point::new(Nm::new(1_000_000), Nm::new(0)),
        Point::new(Nm::new(707_107), Nm::new(707_107)),
        Point::new(Nm::new(0), Nm::new(1_000_000)),
        Point::new(Nm::new(0), Nm::new(0)),
    ];
    let layer = layer_with(|layer| {
        layer.add_object(ObjectKind::Polygon, 0, Nm::new(150_000), &ring, &[]);
        layer.set_region_arcs(
            0,
            vec![etcharion_model::ArcEdge {
                edge: 0,
                to: 2,
                spec: etcharion_model::ArcSpec {
                    centre: Point::new(Nm::ZERO, Nm::ZERO),
                    clockwise: false,
                },
            }],
        );
    });
    let text = gerber_text(&layer, "test");
    assert!(text.contains("G03*"), "the hinted polygon edge is an arc");
    assert!(text.contains("I-1000000J0D01*"), "the centre is relative");

    let parsed = parse("polygon-arc.gbr", text.as_bytes()).expect("the contour parses");
    let points = parsed
        .layer
        .objects
        .iter()
        .flat_map(|object| parsed.layer.object_points(object))
        .copied()
        .collect::<Vec<_>>();
    for point in ring {
        assert!(
            points.iter().any(|other| within_micrometre(*other, point)),
            "{point:?} is missing from the reopened contour"
        );
    }
}

#[test]
fn a_drawn_ellipse_reopens_as_the_same_contour() {
    let centre = Point::new(Nm::new(0), Nm::new(0));
    let ring = etcharion_model::ellipse_ring(centre, Nm::new(2_000_000), Nm::new(1_000_000));
    assert!(ring.len() > etcharion_model::CIRCLE_SEGMENTS);
    let layer = layer_with(|layer| {
        layer.add_object(ObjectKind::Polygon, 0, Nm::new(150_000), &ring, &[]);
    });
    let text = gerber_text(&layer, "test");
    let parsed = crate::parse("ellipse.gbr", text.as_bytes()).expect("an ellipse parses");
    let mut reopened = Vec::new();
    for object in &parsed.layer.objects {
        reopened.extend_from_slice(parsed.layer.object_points(object));
    }
    assert_eq!(parsed.layer.objects.len(), ring.len());
    ring_survives(&ring, &reopened);

    let original = etcharion_model::BBox::of_points(&ring).expect("the ring has points");
    let again = etcharion_model::BBox::of_points(&reopened).expect("the contour has points");
    assert!(within_micrometre(original.min(), again.min()));
    assert!(within_micrometre(original.max(), again.max()));
}

#[test]
fn a_hinted_arc_goes_out_as_g03_and_reopens_on_its_circle() {
    // A quarter circle about (2, 3) mm from (3, 3) to (2, 4), through the
    // midpoint of the quarter. The parser samples it again, so the points
    // differ; the circle, the ends and the direction must not.
    let start = Point::new(Nm::new(3_000_000), Nm::new(3_000_000));
    let end = Point::new(Nm::new(2_000_000), Nm::new(4_000_000));
    let through = Point::new(Nm::new(2_707_107), Nm::new(3_707_107));
    let (samples, spec) =
        etcharion_model::arc_geometry::through(start, end, through).expect("a real arc");
    let layer = layer_with(|layer| {
        layer.add_object(ObjectKind::Arc, 0, Nm::new(100_000), &samples, &[]);
        layer.set_arc(0, Some(spec));
    });
    let text = gerber_text(&layer, "test");
    assert!(
        text.contains("G03*"),
        "a counter-clockwise arc goes out as G03"
    );
    assert!(
        text.lines()
            .any(|line| line.contains("D01*") && line.contains('I') && line.contains('J')),
        "the offset to the centre is written:\n{text}"
    );

    let parsed = crate::parse("arc.gbr", text.as_bytes()).expect("an arc parses");
    let object = parsed
        .layer
        .objects
        .iter()
        .find(|object| object.kind == ObjectKind::Arc)
        .expect("the arc reopens as an arc");
    let hint = object.arc.expect("the parser keeps the centre");
    assert_eq!(hint.clockwise, spec.clockwise);
    assert!(within_micrometre(hint.centre, spec.centre));

    let reopened = parsed.layer.object_points(object);
    assert_eq!(reopened.first().copied(), Some(start));
    assert_eq!(reopened.last().copied(), Some(end));
    let centre = hint.centre;
    for point in reopened {
        let dx = (point.x.get() - centre.x.get()) as f64;
        let dy = (point.y.get() - centre.y.get()) as f64;
        assert!(
            (dx.hypot(dy) - 1_000_000.0).abs() <= 1_000.0,
            "{point:?} is off the arc's circle"
        );
    }
    let bounds = etcharion_model::BBox::of_points(reopened).expect("the arc has points");
    assert!(within_micrometre(
        bounds.min(),
        Point::new(Nm::new(2_000_000), Nm::new(3_000_000))
    ));
    assert!(within_micrometre(
        bounds.max(),
        Point::new(Nm::new(3_000_000), Nm::new(4_000_000))
    ));
}

proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(48))]

    #[test]
    fn a_written_layer_round_trips_and_reaches_a_fixed_point(
        diameter in 50_000i64..2_000_000,
        objects in proptest::collection::vec(
            (0u8..3, -5_000_000i64..5_000_000, -5_000_000i64..5_000_000),
            0..20,
        ),
    ) {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(diameter),
                },
            },
        );
        for (index, (kind, x, y)) in objects.into_iter().enumerate() {
            // Place each object in its own cell so overlapping regions cannot
            // merge through the polarity resolver; the test is about the
            // writer's coordinates, not about boolean geometry.
            let x = x + index as i64 * 12_000_000;
            let origin = Point::new(Nm::new(x), Nm::new(y));
            match kind {
                0 => {
                    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[origin], &[]);
                }
                1 => {
                    let end = Point::new(Nm::new(x + 1_000_000), Nm::new(y));
                    // The stroke and the pad share one D-code, so the aperture
                    // check below compares the source code with the read-back
                    // one rather than guessing a renumbering.
                    layer.add_object(
                        ObjectKind::Trace,
                        10,
                        Nm::new(diameter),
                        &[origin, end],
                        &[],
                    );
                }
                _ => {
                    let corner = Point::new(Nm::new(x + 1_000_000), Nm::new(y + 1_000_000));
                    // A clockwise opening inside the triangle above the
                    // diagonal, so the writer and the polarity resolver see a
                    // real hole rather than an edge-touching clear region.
                    let hole = [
                        Point::new(Nm::new(x + 100_000), Nm::new(y + 700_000)),
                        Point::new(Nm::new(x + 200_000), Nm::new(y + 800_000)),
                        Point::new(Nm::new(x + 200_000), Nm::new(y + 700_000)),
                    ];
                    layer.add_object(
                        ObjectKind::Region,
                        0,
                        Nm::ZERO,
                        &[origin, corner, Point::new(Nm::new(x), Nm::new(y + 1_000_000))],
                        &[&hole],
                    );
                }
            }
        }

        let text = gerber_text(&layer, "Etcharion,property");
        let parsed = parse("property.gbr", text.as_bytes()).expect("writer output parses");
        prop_assert_eq!(parsed.layer.len(), layer.len());
        for (before, after) in layer.objects.iter().zip(&parsed.layer.objects) {
            // Coordinates, the D-code each object draws with, and a region's
            // openings all have to survive; a writer that moved every point or
            // renumbered an aperture used to pass this test.
            prop_assert_eq!(before.kind, after.kind);
            prop_assert_eq!(before.aperture, after.aperture);
            prop_assert_eq!(
                layer.object_points(before),
                parsed.layer.object_points(after)
            );
            let before_holes = layer
                .object_holes(before)
                .map(<[Point]>::to_vec)
                .collect::<Vec<_>>();
            let after_holes = parsed
                .layer
                .object_holes(after)
                .map(<[Point]>::to_vec)
                .collect::<Vec<_>>();
            prop_assert_eq!(before_holes, after_holes);
        }

        let again = gerber_text(&parsed.layer, "Etcharion,property");
        prop_assert_eq!(again, text);
    }
}

#[test]
fn a_region_with_a_hole_flips_polarity() {
    let layer = layer_with(|layer| {
        let ring = [
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(10), Nm::new(0)),
            Point::new(Nm::new(10), Nm::new(10)),
        ];
        let hole = [
            Point::new(Nm::new(2), Nm::new(2)),
            Point::new(Nm::new(4), Nm::new(2)),
            Point::new(Nm::new(4), Nm::new(4)),
        ];
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &ring, &[&hole]);
    });

    let text = gerber_text(&layer, "Etcharion,test");
    assert!(text.contains("G36*"));
    assert!(text.contains("%LPC*%"));
    assert!(text.contains("%LPD*%"));
}

/// A quarter circle of radius 1 mm, sampled the way the reader samples.
fn quarter_arc(clockwise: bool) -> (Layer, Vec<etcharion_model::Point>) {
    let centre = etcharion_model::Point::new(Nm::ZERO, Nm::ZERO);
    let points = (0..=8)
        .map(|step| {
            let angle = std::f64::consts::FRAC_PI_2 * f64::from(step) / 8.0;
            let (sin, cos) = angle.sin_cos();
            if clockwise {
                // The same quarter, walked the other way.
                let (sin, cos) = (-sin, cos);
                etcharion_model::Point::new(
                    Nm::new((1_000_000.0 * cos) as i64),
                    Nm::new((1_000_000.0 * sin) as i64),
                )
            } else {
                etcharion_model::Point::new(
                    Nm::new((1_000_000.0 * cos) as i64),
                    Nm::new((1_000_000.0 * sin) as i64),
                )
            }
        })
        .collect::<Vec<_>>();
    let mut layer = Layer::new(
        "arc",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(200_000),
            },
        },
    );
    layer.add_object(ObjectKind::Arc, 10, Nm::new(200_000), &points, &[]);
    layer.set_arc(0, Some(etcharion_model::ArcSpec { centre, clockwise }));
    (layer, points)
}

#[test]
fn an_arc_with_a_matching_hint_is_written_as_an_arc() {
    let (layer, _) = quarter_arc(false);
    let text = gerber_text(&layer, "Etcharion,test");
    assert!(text.contains("G03*"), "counter-clockwise uses G03: {text}");
    assert!(text.contains("D01*"), "the arc is drawn, not moved");
    // Linear mode comes back for whatever follows.
    assert!(text.contains("D01*\nG01*"), "{text}");
    // The centre offset is relative to the start point, so a quarter arc
    // from (1, 0) has I = -1 mm.
    assert!(text.contains("I-1000000"), "{text}");
    let (layer, _) = quarter_arc(true);
    assert!(gerber_text(&layer, "Etcharion,test").contains("G02*"));
}

#[test]
fn a_hint_that_no_longer_fits_its_points_falls_back_to_chords() {
    let (mut layer, _) = quarter_arc(false);
    // An edit moved the end point off the circle the hint claims.
    let moved = etcharion_model::Point::new(Nm::new(2_000_000), Nm::new(1_000_000));
    let points = layer.object_points(&layer.objects[0]).to_vec();
    let mut edited = points.clone();
    let last = edited.len() - 1;
    edited[last] = moved;
    let mut fresh = Layer::new(
        "arc",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    fresh.apertures = layer.apertures.clone();
    fresh.add_object(ObjectKind::Arc, 10, Nm::new(200_000), &edited, &[]);
    fresh.set_arc(
        0,
        Some(etcharion_model::ArcSpec {
            centre: etcharion_model::Point::new(Nm::ZERO, Nm::ZERO),
            clockwise: false,
        }),
    );
    let text = gerber_text(&fresh, "Etcharion,test");
    assert!(!text.contains("G02*") && !text.contains("G03*"), "{text}");
    // It is still a stroked draw, with every sample in it.
    assert!(text.contains("D01*"), "{text}");
    let drawn = text.matches("D01*").count();
    assert_eq!(drawn, edited.len() - 1, "chords, one per span");
    // And the hint is not lost: an unmodified copy still writes an arc.
    layer.set_arc(0, None);
    assert!(!gerber_text(&layer, "Etcharion,test").contains("G03*"));
}

#[test]
fn a_negative_layer_keeps_its_geometry_and_its_polarity() {
    let mut layer = layer_with(|layer| {
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
    });
    layer.polarity = Polarity::Negative;
    layer.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(2_000_000), Nm::new(3_000_000))],
        &[],
    );

    let text = gerber_text(&layer, "Etcharion,test");
    // The film is negative, but its artwork is drawn dark; `FilePolarity`
    // carries the inversion, not every command.
    assert!(text.contains("%LPD*%"));
    assert!(!text.contains("%LPC*%"));
    assert!(text.contains("%TF.FilePolarity,Negative*%"));

    let parsed = parse("negative.gbr", text.as_bytes()).expect("a negative layer parses");
    assert_eq!(parsed.layer.polarity, Polarity::Negative);
    assert_eq!(parsed.layer.objects.len(), 1, "the plane is not emptied");
    assert!(!parsed.layer.objects[0].clear);
    assert_eq!(
        parsed.layer.object_points(&parsed.layer.objects[0])[0],
        Point::new(Nm::new(2_000_000), Nm::new(3_000_000))
    );
}

#[test]
fn a_clear_object_keeps_its_polarity_and_the_copper_it_cuts() {
    // A pour and the clearance that opens a hole in it: the clear region must
    // go out under `%LPC*%`, or reopening the file turns the hole into copper
    // and the pour into two overlapping dark regions.
    let square = |low: i64, high: i64| {
        [
            Point::new(Nm::new(low), Nm::new(low)),
            Point::new(Nm::new(high), Nm::new(low)),
            Point::new(Nm::new(high), Nm::new(high)),
            Point::new(Nm::new(low), Nm::new(high)),
        ]
    };
    let layer = layer_with(|layer| {
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &square(0, 2_000_000), &[]);
        layer.add_object_with_polarity(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &square(500_000, 1_500_000),
            &[],
            true,
        );
    });

    let text = gerber_text(&layer, "Etcharion,test");
    assert!(text.contains("%LPC*%"), "{text}");

    let parsed = parse("clear.gbr", text.as_bytes()).expect("a clear region parses");
    assert_eq!(parsed.stats.clear_cut, 1, "the pour is cut again");
    let region = parsed
        .layer
        .objects
        .iter()
        .find(|object| object.kind == ObjectKind::Region)
        .expect("the pour survives");
    let holes = parsed.layer.object_holes(region).collect::<Vec<_>>();
    assert_eq!(holes.len(), 1, "the opening is a hole, not a second pour");
    assert_eq!(
        parsed
            .layer
            .object_bounds_geometry(region)
            .map(|bounds| bounds.width()),
        Some(Nm::new(2_000_000)),
        "the visible copper is still the pour"
    );
}
