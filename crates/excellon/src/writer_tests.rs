use super::*;
use etcharion_model::{
    Aperture, DrillKind, DrillTool, HoleKind, LayerKind, LayerSide, Nm, Plating, Point,
};
use proptest::prelude::*;

fn drill_layer() -> Layer {
    let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    layer.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(800_000),
            },
        },
    );
    layer.apertures.insert(
        2,
        Aperture {
            code: 2,
            shape: ApertureShape::Circle {
                diameter: Nm::new(3_200_000),
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        1,
        Nm::ZERO,
        &[Point::new(Nm::new(10_000_000), Nm::new(20_000_000))],
        &[],
    );
    layer.add_object(
        ObjectKind::Flash,
        2,
        Nm::ZERO,
        &[Point::new(Nm::new(0), Nm::new(0))],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        2,
        Nm::new(3_200_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(5_000_000), Nm::new(0)),
        ],
        &[],
    );
    layer
}

#[test]
fn a_routed_slot_keeps_every_segment() {
    let mut layer = drill_layer();
    layer.add_object(
        ObjectKind::Trace,
        2,
        Nm::new(3_200_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(5_000_000), Nm::new(0)),
            Point::new(Nm::new(5_000_000), Nm::new(5_000_000)),
        ],
        &[],
    );
    let text = excellon_text(&layer);
    assert_eq!(text.matches("G01").count(), 3, "{text}");
    assert!(text.contains("X5.000Y5.000"), "{text}");
}

#[test]
fn a_routed_arc_survives_a_round_trip() {
    let mut layer = drill_layer();
    // A quarter circle about the origin from (1, 0) to (0, 1).
    let start = Point::new(Nm::new(1_000_000), Nm::new(0));
    let end = Point::new(Nm::new(0), Nm::new(1_000_000));
    let through = Point::new(Nm::new(707_107), Nm::new(707_107));
    let (samples, spec) =
        etcharion_model::arc_geometry::through(start, end, through).expect("a real quarter circle");
    layer.add_object(ObjectKind::Arc, 2, Nm::new(3_200_000), &samples, &[]);
    let index = layer.objects.len() - 1;
    layer.set_arc(index, Some(spec));

    let text = excellon_text(&layer);
    assert!(
        text.contains("G03"),
        "the arc is routed, not dropped:\n{text}"
    );
    let parsed = crate::parse("arc.drl", text.as_bytes()).expect("the written arc parses");
    assert!(parsed.stats.slots > 4, "the arc is sampled into slots");
    let points = parsed
        .layer
        .objects
        .iter()
        .flat_map(|object| parsed.layer.object_points(object))
        .copied()
        .collect::<Vec<_>>();
    assert!(
        points.iter().any(|point| {
            (point.x.get() - 1_000_000).abs() <= 1_000 && point.y.get().abs() <= 1_000
        }),
        "the arc start is missing"
    );
    assert!(
        points.iter().any(|point| {
            point.x.get().abs() <= 1_000 && (point.y.get() - 1_000_000).abs() <= 1_000
        }),
        "the arc end is missing"
    );
}

#[test]
fn a_milled_region_survives_a_round_trip() {
    let mut layer = drill_layer();
    let square = [
        Point::new(Nm::new(0), Nm::new(0)),
        Point::new(Nm::new(5_000_000), Nm::new(0)),
        Point::new(Nm::new(5_000_000), Nm::new(5_000_000)),
        Point::new(Nm::new(0), Nm::new(5_000_000)),
    ];
    layer.add_object(ObjectKind::Region, 2, Nm::new(3_200_000), &square, &[]);

    let text = excellon_text(&layer);
    let parsed = crate::parse("region.drl", text.as_bytes()).expect("the routed region parses");
    assert!(parsed.stats.slots >= 4, "the outline is four routed sides");
    let points = parsed
        .layer
        .objects
        .iter()
        .flat_map(|object| parsed.layer.object_points(object))
        .copied()
        .collect::<Vec<_>>();
    for corner in square {
        assert!(
            points.iter().any(|point| {
                (point.x.get() - corner.x.get()).abs() <= 1_000
                    && (point.y.get() - corner.y.get()).abs() <= 1_000
            }),
            "{corner:?} is missing from the routed outline"
        );
    }
}

#[test]
fn plating_survives_a_round_trip() {
    let mut layer = drill_layer();
    layer.drill_tools.insert(
        1,
        DrillTool {
            plating: Plating::Plated,
            kind: DrillKind::Drill,
            hole: HoleKind::Via,
        },
    );
    layer.drill_tools.insert(
        2,
        DrillTool {
            plating: Plating::NonPlated,
            kind: DrillKind::Drill,
            hole: HoleKind::Component,
        },
    );
    let text = excellon_text(&layer);
    assert!(text.contains("TA.AperFunction,Plated,PTH,ViaDrill"));
    assert!(text.contains("TA.AperFunction,NonPlated,NPTH,ComponentDrill"));
    let parsed = crate::parse("drill", text.as_bytes()).expect("round trip");
    let via = parsed
        .layer
        .drill_tools
        .values()
        .find(|tool| tool.hole == HoleKind::Via)
        .expect("via tool");
    assert_eq!(via.plating, Plating::Plated);
    let mounting = parsed
        .layer
        .drill_tools
        .values()
        .find(|tool| tool.hole == HoleKind::Component)
        .expect("component tool");
    assert_eq!(mounting.plating, Plating::NonPlated);
}

proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(32))]

    #[test]
    fn a_written_drill_file_round_trips(
        hits in proptest::collection::vec(
            (0u8..2, -20_000i64..20_000, -20_000i64..20_000),
            1..30,
        ),
        slot in (-20_000i64..20_000, -20_000i64..20_000, -20_000i64..20_000, -20_000i64..20_000),
    ) {
        let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        for (code, diameter) in [(1u32, 800_000i64), (2, 1_600_000)] {
            layer.apertures.insert(
                code,
                Aperture {
                    code,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(diameter),
                    },
                },
            );
        }
        for (tool, x, y) in &hits {
            let point = Point::new(Nm::new(x * 1_000), Nm::new(y * 1_000));
            layer.add_object(
                ObjectKind::Flash,
                u32::from(*tool) + 1,
                Nm::ZERO,
                &[point],
                &[],
            );
        }
        let start = Point::new(Nm::new(slot.0 * 1_000), Nm::new(slot.1 * 1_000));
        let end = Point::new(Nm::new(slot.2 * 1_000), Nm::new(slot.3 * 1_000));
        layer.add_object(ObjectKind::Trace, 2, Nm::new(1_600_000), &[start, end], &[]);

        let mut used = std::collections::BTreeSet::new();
        for (tool, _, _) in &hits {
            used.insert(u32::from(*tool) + 1);
        }
        used.insert(2);

        let text = excellon_text(&layer);
        let parsed = crate::parse("drill.drl", text.as_bytes()).expect("writer output parses");
        prop_assert_eq!(parsed.stats.tools, used.len());
        prop_assert_eq!(parsed.stats.hits, hits.len());
        prop_assert_eq!(parsed.stats.slots, 1);
    }
}

#[test]
fn a_coordinate_that_needs_rounding_reads_back_at_three_decimals() {
    let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    layer.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    // The property below feeds multiples of 1 000 nm, which never exercise
    // the three-decimal rounding. These nanometres do.
    let at = Point::new(Nm::new(1_234_567), Nm::new(-2_345_678));
    layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[at], &[]);

    let text = excellon_text(&layer);
    assert!(text.contains("X1.235Y-2.346"), "{text}");
    let parsed = crate::parse("rounding.drl", text.as_bytes()).expect("the file parses");
    let read_back = parsed.layer.object_points(&parsed.layer.objects[0])[0];
    assert_eq!(
        read_back,
        Point::new(Nm::new(1_235_000), Nm::new(-2_346_000))
    );
}

#[test]
fn tools_are_numbered_by_diameter() {
    let text = excellon_text(&drill_layer());
    assert!(text.starts_with("M48\nMETRIC,TZ\nG90\nT1C0.800\nT2C3.200\n%\nG05\n"));
    assert!(text.ends_with("M30\n"));
}

#[test]
fn hits_and_slots_are_grouped_by_tool() {
    let text = excellon_text(&drill_layer());
    assert!(text.contains("T1\nX10.000Y20.000\n"));
    assert!(text.contains("T2\nX0.000Y0.000\nG00X0.000Y0.000\nM15\nG01X5.000Y0.000\nM16\n"));
}

#[test]
fn same_size_tools_keep_their_plating() {
    let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    for (code, x) in [(1u32, 1_000_000i64), (2, 5_000_000)] {
        layer.apertures.insert(
            code,
            Aperture {
                code,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            code,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(0))],
            &[],
        );
    }
    layer.drill_tools.insert(
        1,
        DrillTool {
            plating: Plating::Plated,
            kind: DrillKind::Drill,
            hole: HoleKind::Via,
        },
    );
    layer.drill_tools.insert(
        2,
        DrillTool {
            plating: Plating::NonPlated,
            kind: DrillKind::Drill,
            hole: HoleKind::Component,
        },
    );

    let text = excellon_text(&layer);
    // One size, two tools: the attributes are what keeps them apart.
    assert_eq!(text.matches("C1.000\n").count(), 2, "{text}");
    assert!(text.contains("TA.AperFunction,Plated,PTH,ViaDrill"));
    assert!(text.contains("TA.AperFunction,NonPlated,NPTH,ComponentDrill"));

    let parsed = crate::parse("drill", text.as_bytes()).expect("round trip");
    assert_eq!(parsed.stats.tools, 2);
    assert_eq!(parsed.stats.hits, 2);
    assert_eq!(
        parsed
            .layer
            .drill_tools
            .values()
            .filter(|tool| tool.plating == Plating::Plated)
            .count(),
        1
    );
    assert_eq!(
        parsed
            .layer
            .drill_tools
            .values()
            .filter(|tool| tool.plating == Plating::NonPlated)
            .count(),
        1
    );
}

#[test]
fn every_unit_and_zero_format_reads_back_at_its_own_precision() {
    let layer = drill_layer();
    let formats = [
        (Format::default(), "METRIC,TZ", 1_000),
        (
            Format {
                units: Units::Mils,
                zeros: Zeros::Decimal,
                slots: Slots::Routed,
                field: Field::Auto,
            },
            "INCH,TZ",
            3_000,
        ),
        (
            Format {
                units: Units::Millimetres,
                zeros: Zeros::Leading,
                slots: Slots::Routed,
                field: Field::Auto,
            },
            "METRIC,LZ",
            1_000,
        ),
        (
            Format {
                units: Units::Millimetres,
                zeros: Zeros::Trailing,
                slots: Slots::Routed,
                field: Field::Auto,
            },
            "METRIC,TZ",
            1_000,
        ),
        (
            Format {
                units: Units::Mils,
                zeros: Zeros::Leading,
                slots: Slots::Routed,
                field: Field::Auto,
            },
            "INCH,LZ",
            3_000,
        ),
        (
            Format {
                units: Units::Mils,
                zeros: Zeros::Trailing,
                slots: Slots::Routed,
                field: Field::Auto,
            },
            "INCH,TZ",
            3_000,
        ),
    ];
    for (format, units, tolerance) in formats {
        let text = excellon_text_with(&layer, format);
        assert!(text.contains(units), "{units}:\n{text}");
        if format.zeros != Zeros::Decimal {
            assert!(text.contains(";FILE_FORMAT="), "{text}");
        }
        let parsed = crate::parse("format.drl", text.as_bytes()).expect("the file parses");
        let mut hits = parsed
            .layer
            .objects
            .iter()
            .filter(|object| object.kind == ObjectKind::Flash)
            .map(|object| parsed.layer.object_points(object)[0])
            .collect::<Vec<_>>();
        hits.sort_by_key(|point| (point.x.get(), point.y.get()));
        assert_eq!(hits.len(), 2, "{text}");
        assert!((hits[0].x.get()).abs() <= tolerance, "{text}");
        assert!((hits[0].y.get()).abs() <= tolerance, "{text}");
        assert!((hits[1].x.get() - 10_000_000).abs() <= tolerance, "{text}");
        assert!((hits[1].y.get() - 20_000_000).abs() <= tolerance, "{text}");
    }
}

#[test]
fn mils_are_an_inch_file_with_a_tenth_of_a_mil_in_the_last_digit() {
    let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    layer.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(800_000),
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        1,
        Nm::ZERO,
        &[Point::new(Nm::new(10_000_000), Nm::new(20_000_000))],
        &[],
    );
    let text = excellon_text_with(
        &layer,
        Format {
            units: Units::Mils,
            zeros: Zeros::Decimal,
            slots: Slots::Routed,
            field: Field::Auto,
        },
    );
    assert!(text.contains("INCH,TZ"), "{text}");
    assert!(text.contains("C0.0315"), "the tool is in inches:\n{text}");
    assert!(text.contains("X0.3937Y0.7874"), "{text}");
}

#[test]
fn a_fixed_field_drops_the_zeros_the_header_names() {
    let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    layer.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(800_000),
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        1,
        Nm::ZERO,
        &[Point::new(Nm::new(10_500_000), Nm::new(500_000))],
        &[],
    );
    let leading = excellon_text_with(
        &layer,
        Format {
            units: Units::Millimetres,
            zeros: Zeros::Leading,
            slots: Slots::Routed,
            field: Field::Auto,
        },
    );
    // 10.500 keeps its integer width and loses the fraction's zeros.
    assert!(leading.contains("X0105Y0005"), "{leading}");
    let trailing = excellon_text_with(
        &layer,
        Format {
            units: Units::Millimetres,
            zeros: Zeros::Trailing,
            slots: Slots::Routed,
            field: Field::Auto,
        },
    );
    // 10.500 keeps the fraction and drops the integer's leading zeros.
    assert!(trailing.contains("X10500Y500"), "{trailing}");
}

#[test]
fn g85_writes_a_straight_slot_as_one_line() {
    let layer = drill_layer();
    let text = excellon_text_with(
        &layer,
        Format {
            slots: Slots::G85,
            field: Field::Auto,
            ..Format::default()
        },
    );
    assert!(text.contains("G85"), "{text}");
    let parsed = crate::parse("slot.drl", text.as_bytes()).expect("the file parses");
    assert!(parsed.stats.slots >= 1, "{text}");
}

#[test]
fn one_file_groups_the_plated_and_non_plated_tools() {
    let plated = plating_layer(Plating::Plated, 1_000_000);
    let non_plated = plating_layer(Plating::NonPlated, 5_000_000);
    let text = excellon_text_merged(&[&plated, &non_plated], Format::default());
    assert!(text.contains(";TYPE=PLATED"), "{text}");
    assert!(text.contains(";TYPE=NON_PLATED"), "{text}");
    let parsed = crate::parse("both.drl", text.as_bytes()).expect("the file parses");
    assert_eq!(parsed.stats.hits, 2, "{text}");
    assert_eq!(
        parsed
            .layer
            .drill_tools
            .values()
            .filter(|tool| tool.plating == Plating::Plated)
            .count(),
        1
    );
    assert_eq!(
        parsed
            .layer
            .drill_tools
            .values()
            .filter(|tool| tool.plating == Plating::NonPlated)
            .count(),
        1
    );
}

fn plating_layer(plating: Plating, x: i64) -> Layer {
    let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    layer.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    layer.drill_tools.insert(
        1,
        DrillTool {
            plating,
            ..DrillTool::default()
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        1,
        Nm::ZERO,
        &[Point::new(Nm::new(x), Nm::ZERO)],
        &[],
    );
    layer
}

#[test]
fn the_field_format_overrides_the_units() {
    let layer = drill_layer();
    let text = excellon_text_with(
        &layer,
        Format {
            zeros: Zeros::Leading,
            field: Field::TwoFour,
            ..Format::default()
        },
    );
    assert!(text.contains(";FILE_FORMAT=2:4"), "{text}");
    let parsed = crate::parse("two-four.drl", text.as_bytes()).expect("the file parses");
    let mut hits = parsed
        .layer
        .objects
        .iter()
        .filter(|object| object.kind == ObjectKind::Flash)
        .map(|object| parsed.layer.object_points(object)[0])
        .collect::<Vec<_>>();
    hits.sort_by_key(|point| (point.x.get(), point.y.get()));
    assert_eq!((hits[1].x.get(), hits[1].y.get()), (10_000_000, 20_000_000));
}

#[test]
fn an_empty_layer_still_produces_a_valid_file() {
    let layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    let text = excellon_text(&layer);
    assert_eq!(text, "M48\nMETRIC,TZ\nG90\n%\nG05\nM30\n");
}
