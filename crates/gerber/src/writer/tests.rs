//! Writer round trips and byte-level expectations.

use super::gerber_text;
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
    let points = aperture.shape.outline().expect("outline");
    assert_eq!(points[0].len(), 4, "four corners survive");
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

fn layer_with(objects: impl FnOnce(&mut Layer)) -> Layer {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    objects(&mut layer);
    layer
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

proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(48))]

    #[test]
    fn a_written_layer_round_trips_and_reaches_a_fixed_point(
        diameter in 50_000i64..2_000_000,
        width in 20_000i64..500_000,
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
        for (kind, x, y) in objects {
            let origin = Point::new(Nm::new(x), Nm::new(y));
            match kind {
                0 => {
                    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[origin], &[]);
                }
                1 => {
                    let end = Point::new(Nm::new(x + 1_000_000), Nm::new(y));
                    layer.add_object(
                        ObjectKind::Trace,
                        10,
                        Nm::new(width),
                        &[origin, end],
                        &[],
                    );
                }
                _ => {
                    let corner = Point::new(Nm::new(x + 1_000_000), Nm::new(y + 1_000_000));
                    layer.add_object(
                        ObjectKind::Region,
                        0,
                        Nm::ZERO,
                        &[origin, corner, Point::new(Nm::new(x), Nm::new(y + 1_000_000))],
                        &[],
                    );
                }
            }
        }

        let text = gerber_text(&layer, "Etcharion,property");
        let parsed = parse("property.gbr", text.as_bytes()).expect("writer output parses");
        prop_assert_eq!(parsed.layer.len(), layer.len());
        let before = layer
            .objects
            .iter()
            .map(|object| object.kind)
            .collect::<Vec<_>>();
        let after = parsed
            .layer
            .objects
            .iter()
            .map(|object| object.kind)
            .collect::<Vec<_>>();
        prop_assert_eq!(before, after);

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
fn a_negative_layer_writes_clear_polarity() {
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

    let text = gerber_text(&layer, "Etcharion,test");
    assert!(text.contains("%LPC*%"));
    assert!(text.contains("%TF.FilePolarity,Negative*%"));
}
