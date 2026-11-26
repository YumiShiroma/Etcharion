//! Copper rules.

use super::*;

#[test]
fn a_narrow_trace_is_reported() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(50_000),
        &[point(0.0, 0.0), point(5.0, 0.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);

    let report = run(&board, &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.trace_width")
        .unwrap();
    assert_eq!(finding.measured_nm, 50_000);
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(
        finding.layer_index,
        Some(0),
        "the board layer index travels with the finding"
    );
}

#[test]
fn a_wide_trace_is_not_reported() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(500_000),
        &[point(0.0, 0.0), point(5.0, 0.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);

    let report = run(&board, &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.trace_width")
    );
}

#[test]
fn copper_near_the_edge_is_reported() {
    let mut outline = Layer::new("edge", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            point(0.0, 0.0),
            point(10.0, 0.0),
            point(10.0, 10.0),
            point(0.0, 10.0),
        ],
        &[],
    );
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.1, 5.0), point(5.0, 5.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(outline);
    board.push(copper);

    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.copper_to_edge"),
        "{:?}",
        report.findings
    );
}

#[test]
fn same_net_copper_is_not_a_clearance_violation() {
    let mut nets = NetMap::new();
    nets.insert((0, 0), 7);
    nets.insert((0, 1), 7);

    let report = run_with_nets(&close_pair(), &profile(), Some(Nets::extracted(&nets)));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.spacing")
    );
}

#[test]
fn different_nets_still_report_clearance() {
    let mut nets = NetMap::new();
    nets.insert((0, 0), 7);
    nets.insert((0, 1), 8);

    let report = run_with_nets(&close_pair(), &profile(), Some(Nets::extracted(&nets)));
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.spacing")
    );
}

#[test]
fn an_other_layer_never_takes_part_in_clearance() {
    // A mouse-bite drawing lies between two copper traces; if a rule read it as
    // copper the spacing would collapse, but the rule set is copper-only.
    let mut board = close_pair();
    let mut drawing = Layer::new("Mouse-bite", LayerKind::Other, LayerSide::None);
    drawing.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.125), point(5.0, 0.125)],
        &[],
    );
    board.push(drawing);

    let report = run(&board, &profile());
    let spacing = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.spacing")
        .expect("the copper pair still reports its spacing");
    assert_eq!(
        spacing.measured_nm, 50_000,
        "the Other layer joined copper clearance"
    );
}

#[test]
fn a_trace_close_to_a_pour_is_reported() {
    let (board, nets) = pour_and_trace(10.1, false);
    let report = run_with_nets(&board, &profile(), Some(Nets::extracted(&nets)));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.pour_spacing")
        .expect("pour spacing finding");
    assert_eq!(finding.measured_nm, 50_000);
}

#[test]
fn a_same_net_trace_in_a_pour_is_not_reported() {
    let (board, nets) = pour_and_trace(10.1, true);
    let report = run_with_nets(&board, &profile(), Some(Nets::extracted(&nets)));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.pour_spacing")
    );
}

#[test]
fn a_same_net_trace_touching_a_pour_is_not_reported() {
    // The centreline lies on the pour edge, so the stroke overlaps it: copper
    // meeting copper of one net is a connection.
    let (board, nets) = pour_and_trace(10.0, true);
    let report = run_with_nets(&board, &profile(), Some(Nets::extracted(&nets)));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.pour_spacing"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_different_net_trace_touching_a_pour_is_one_short() {
    let (board, mut nets) = pour_and_trace(10.0, true);
    nets.insert((0, 0), 7);
    nets.insert((0, 1), 8);
    let report = run_with_nets(&board, &profile(), Some(Nets::imported(&nets)));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.short")
        .expect("a zero-gap pair of different nets is a short");
    assert_eq!(finding.measured_nm, 0);
    assert!(finding.message.contains("short"));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.pour_spacing"),
        "one short, not a pour clearance row too"
    );
}

#[test]
fn a_trace_without_a_net_touching_a_pour_is_not_reported() {
    // The extractor could not attribute the trace. Treating the touch as a
    // short would invent a net: the trace is copper the pour already owns.
    let (board, mut nets) = pour_and_trace(10.0, false);
    nets.insert((0, 0), 7);
    let report = run_with_nets(&board, &profile(), Some(Nets::extracted(&nets)));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.pour_spacing"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_trace_without_a_net_and_a_positive_gap_is_still_reported() {
    // Unknown connectivity excuses only the zero gap; a real clearance is
    // still closer than the profile allows.
    let (board, mut nets) = pour_and_trace(10.06, false);
    nets.insert((0, 0), 7);
    let report = run_with_nets(&board, &profile(), Some(Nets::extracted(&nets)));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.pour_spacing")
        .expect("a positive gap is a clearance, not a connection");
    assert_eq!(finding.measured_nm, 10_000);
}

#[test]
fn two_close_pours_are_reported() {
    let report = run(&two_pours(0.05), &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.pour_spacing")
        .expect("pour spacing finding");
    assert_eq!(finding.measured_nm, 50_000);
    assert!(finding.message.contains("pours"));
}

#[test]
fn two_pours_on_the_same_net_are_not_reported() {
    let board = two_pours(0.05);
    let mut nets = NetMap::new();
    nets.insert((0, 0), 7);
    nets.insert((0, 1), 7);
    let report = run_with_nets(&board, &profile(), Some(Nets::extracted(&nets)));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.pour_spacing")
    );
}

#[test]
fn two_pours_with_space_are_not_reported() {
    let report = run(&two_pours(0.2), &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.pour_spacing")
    );
}

#[test]
fn a_trace_away_from_a_pour_is_not_reported() {
    let (board, nets) = pour_and_trace(12.0, false);
    let report = run_with_nets(&board, &profile(), Some(Nets::extracted(&nets)));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.pour_spacing")
    );
}

#[test]
fn two_close_traces_are_reported() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.0), point(5.0, 0.0)],
        &[],
    );
    // Centrelines 0.25 mm apart, strokes 0.2 mm: 0.05 mm of copper gap.
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.25), point(5.0, 0.25)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);

    let report = run(&board, &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.spacing")
        .expect("spacing finding");
    assert_eq!(finding.measured_nm, 50_000);
}

#[test]
fn well_spaced_traces_are_not_reported() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.0), point(5.0, 0.0)],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 2.0), point(5.0, 2.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);

    let report = run(&board, &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.spacing")
    );
}

#[test]
fn a_spacing_row_carries_the_places_it_stands_for() {
    // Two traces side by side: the gap is smaller than the profile allows, so
    // the row must point at the pair that achieved it.
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.0), point(5.0, 0.0)],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.25), point(5.0, 0.25)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);

    let report = run(&board, &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.spacing")
        .expect("a spacing row");
    assert_eq!(finding.count, finding.sites.len(), "one place per pair");
    let site = &finding.sites[0];
    assert_eq!(
        site.measured_nm, 50_000,
        "0.25 mm between centres of 0.2 mm strokes"
    );
    assert!(
        site.a_nm.is_some() && site.b_nm.is_some(),
        "the pair travels with the site"
    );
    let (a, b) = (site.a_nm.unwrap(), site.b_nm.unwrap());
    // The pair is on the centrelines; the gap subtracts the two half strokes.
    assert!(
        ((a[1] - b[1]).abs() - 250_000).abs() < 2_000,
        "the pair spans the two centrelines"
    );
}

#[test]
fn every_merged_pair_leaves_a_site() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    // Five parallel pairs, each 0.05 mm apart, all on one layer.
    for index in 0..5 {
        let y = index as f64 * 2.0;
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, y), point(5.0, y)],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, y + 0.25), point(5.0, y + 0.25)],
            &[],
        );
    }
    let mut board = Board::new();
    board.push(layer);
    let report = run(&board, &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.spacing")
        .expect("a spacing row");
    assert_eq!(finding.count, 5);
    assert_eq!(finding.sites.len(), 5, "every pair is walkable");
}

fn outlined_copper(x_mm: f64, scored: bool) -> Board {
    let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(20_000_000), Nm::ZERO),
            Point::new(Nm::new(20_000_000), Nm::new(20_000_000)),
            Point::new(Nm::ZERO, Nm::new(20_000_000)),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(x_mm, 5.0), point(x_mm, 10.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(outline);
    board.push(copper);
    if scored {
        board.push(Layer::new("V-Cut", LayerKind::Other, LayerSide::None));
    }
    board
}

#[test]
fn a_scored_edge_uses_the_scored_limit_and_names_it() {
    let board = outlined_copper(0.3, true);
    let mut profile = profile();
    profile.copper_to_edge_nm = 250_000;
    profile.scored_edge_clearance_nm = 400_000;
    let report = run(&board, &profile);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.scored_edge")
        .expect("scored-edge finding");
    assert_eq!(finding.measured_nm, 250_000);
    assert_eq!(finding.limit_nm, 400_000);
    assert!(finding.message.contains("scored"), "{}", finding.message);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.copper_to_edge")
    );
}

#[test]
fn the_same_copper_on_a_routed_edge_passes() {
    let board = outlined_copper(0.3, false);
    let mut profile = profile();
    profile.copper_to_edge_nm = 250_000;
    profile.scored_edge_clearance_nm = 400_000;
    let report = run(&board, &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.scored_edge"
                || finding.rule == "copper.copper_to_edge")
    );
}

#[test]
fn a_scored_edge_with_enough_room_stays_silent() {
    let board = outlined_copper(0.5, true);
    let mut profile = profile();
    profile.copper_to_edge_nm = 250_000;
    profile.scored_edge_clearance_nm = 400_000;
    let report = run(&board, &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.scored_edge")
    );
}

fn pad_with_a_trace(start_x_nm: i64) -> Board {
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
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::new(start_x_nm), Nm::new(1_000_000)),
            point(2.5, 1.0),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

#[test]
fn a_pad_on_its_own_trace_is_not_a_spacing_violation() {
    // The pad edge is at 1.500000 mm; the trace's copper starts 157 nm later.
    // The extractor saw no contact and left the pad without a net, but the two
    // are one conductor within the 2 µm rounding allowance.
    let board = pad_with_a_trace(1_550_157);
    let mut nets = NetMap::new();
    nets.insert((0, 1), 7);
    let report = run_with_nets(&board, &profile(), Some(Nets::extracted(&nets)));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.spacing" || finding.rule == "copper.short"),
        "{:?}",
        report.findings
    );
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.unattributed"),
        "the pad joined the trace's group"
    );
}

#[test]
fn two_pads_of_one_net_inside_a_pour_are_silent() {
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
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(0.0, 0.0),
            point(10.0, 0.0),
            point(10.0, 10.0),
            point(0.0, 10.0),
        ],
        &[],
    );
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(3.0, 3.0)], &[]);
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(6.0, 6.0)], &[]);
    let mut board = Board::new();
    board.push(layer);
    let mut nets = NetMap::new();
    for object in 0..3 {
        nets.insert((0, object), 7);
    }
    let report = run_with_nets(&board, &profile(), Some(Nets::extracted(&nets)));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.spacing"
                || finding.rule == "copper.short"
                || finding.rule == "copper.pour_spacing"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_trace_of_another_net_touching_a_pad_is_one_named_short() {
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
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(1.5, 1.0), point(2.5, 1.0)],
        &[],
    );
    let vcc = layer.intern_attributes(&std::collections::BTreeMap::from([(
        ".N".to_owned(),
        "VCC".to_owned(),
    )]));
    let gnd = layer.intern_attributes(&std::collections::BTreeMap::from([(
        ".N".to_owned(),
        "GND".to_owned(),
    )]));
    layer.assign_attributes(0, vcc);
    layer.assign_attributes(1, gnd);

    let mut board = Board::new();
    board.push(layer);
    let mut nets = NetMap::new();
    nets.insert((0, 0), 7);
    nets.insert((0, 1), 8);
    let report = run_with_nets(&board, &profile(), Some(Nets::imported(&nets)));
    let shorts = report
        .findings
        .iter()
        .filter(|finding| finding.rule == "copper.short")
        .collect::<Vec<_>>();
    assert_eq!(shorts.len(), 1, "{:?}", report.findings);
    assert!(shorts[0].message.contains("short"));
    assert!(shorts[0].message.contains("VCC"));
    assert!(shorts[0].message.contains("GND"));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.spacing")
    );
}

#[test]
fn a_half_micrometre_between_different_known_nets_is_a_short() {
    // 0.5 µm is below the 2 µm rounding allowance, so the two nets are one
    // conductor. Reporting a spacing figure would hide the short.
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.0), point(5.0, 0.0)],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[
            Point::new(Nm::ZERO, Nm::new(200_500)),
            Point::new(Nm::new(5_000_000), Nm::new(200_500)),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    let mut nets = NetMap::new();
    nets.insert((0, 0), 7);
    nets.insert((0, 1), 8);
    let report = run_with_nets(&board, &profile(), Some(Nets::imported(&nets)));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.short")
        .expect("a half-micrometre gap between two nets is a short");
    assert!(finding.message.contains("short"));
    assert!(finding.message.contains("#7"));
    assert!(finding.message.contains("#8"));
}

#[test]
fn a_group_with_three_objects_of_one_net_and_one_of_another_is_one_short() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    for (end_x, end_y) in [(0.0, 0.0), (10.0, 0.0), (0.0, 10.0), (10.0, 10.0)] {
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(5.0, 5.0), point(end_x, end_y)],
            &[],
        );
    }
    let mut board = Board::new();
    board.push(layer);
    let mut nets = NetMap::new();
    nets.insert((0, 0), 7);
    nets.insert((0, 1), 7);
    nets.insert((0, 2), 7);
    nets.insert((0, 3), 8);
    let report = run_with_nets(&board, &profile(), Some(Nets::imported(&nets)));
    let shorts = report
        .findings
        .iter()
        .filter(|finding| finding.rule == "copper.short")
        .collect::<Vec<_>>();
    assert_eq!(shorts.len(), 1, "{:?}", report.findings);
    assert!(shorts[0].message.contains("#7"));
    assert!(shorts[0].message.contains("#8"));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.spacing")
    );
}

#[test]
fn extracted_junctions_are_info_and_clearance_between_groups_still_fires() {
    // A pour, a pad and a trace that touch: the extractor numbers centre-line
    // contact, so the pad and the trace keep their own ids inside the pour.
    // That is one conductor, not a short. Two other traces are separate
    // conductors 0.05 mm apart, and that clearance is still real.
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
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(0.0, 0.0),
            point(10.0, 0.0),
            point(10.0, 10.0),
            point(0.0, 10.0),
        ],
        &[],
    );
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(3.0, 3.0)], &[]);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(1.5, 3.0), point(3.5, 3.0)],
        &[],
    );
    for x in [12.0, 12.25] {
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(x, 0.0), point(x, 5.0)],
            &[],
        );
    }
    let mut board = Board::new();
    board.push(layer);
    let mut nets = NetMap::new();
    nets.insert((0, 0), 10);
    nets.insert((0, 1), 11);
    nets.insert((0, 2), 12);
    nets.insert((0, 3), 30);
    nets.insert((0, 4), 31);

    let report = run_with_nets(&board, &profile(), Some(Nets::extracted(&nets)));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.short"),
        "an extracted junction cannot be proven a short: {:?}",
        report.findings
    );
    let junctions = report
        .findings
        .iter()
        .filter(|finding| finding.rule == "copper.junctions")
        .collect::<Vec<_>>();
    assert_eq!(junctions.len(), 1, "one row, not one per junction");
    assert_eq!(junctions[0].severity, Severity::Info);
    assert_eq!(junctions[0].count, 1);
    assert_eq!(junctions[0].sites.len(), 1);
    assert!(junctions[0].message.contains("extraction is approximate"));
    let spacing = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.spacing")
        .expect("two separate groups are still a clearance");
    assert_eq!(spacing.measured_nm, 50_000);
}

#[test]
fn imported_same_net_touching_is_not_a_short() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.0), point(5.0, 0.0)],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(5.0, 0.0), point(5.0, 5.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    let mut nets = NetMap::new();
    nets.insert((0, 0), 7);
    nets.insert((0, 1), 7);

    let report = run_with_nets(&board, &profile(), Some(Nets::imported(&nets)));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.short" || finding.rule == "copper.junctions"),
        "{:?}",
        report.findings
    );
}

#[test]
fn an_imported_group_with_unattributed_copper_is_info_not_a_short() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.0), point(5.0, 0.0)],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(5.0, 0.0), point(5.0, 5.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    let nets = NetMap::new();

    let report = run_with_nets(&board, &profile(), Some(Nets::imported(&nets)));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.short"),
        "{:?}",
        report.findings
    );
    let unattributed = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.unattributed")
        .expect("unattributed copper is visible");
    assert_eq!(unattributed.severity, Severity::Info);
    assert_eq!(unattributed.count, 2);
}

/// A 0.8 x 0.7 mm pad turned 45 degrees, and one trace of the given width.
fn rotated_pad_with_trace(trace: &[(f64, f64)], width_nm: i64) -> Board {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Rectangle {
                width: Nm::new(800_000),
                height: Nm::new(700_000),
                rotation: etcharion_model::Deg::new(45.0),
                corner: etcharion_model::CornerStyle::Square,
                mirror: etcharion_model::Mirror::None,
                corner_size: Nm::ZERO,
            },
        },
    );
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0.0, 0.0)], &[]);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(width_nm),
        &[point(trace[0].0, trace[0].1), point(trace[1].0, trace[1].1)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

#[test]
fn a_trace_landing_on_a_rotated_pads_corner_edge_is_a_connection() {
    // The trace starts inside the pad and leaves through the edge between the
    // ring's last and first corners. Measured against the other edges only, the
    // start sits 0.145 mm from that edge and the 0.25 mm stroke leaves a 20 um
    // gap that is not there.
    let board = rotated_pad_with_trace(&[(-0.035355, -0.325269), (-0.279300, -0.569200)], 250_000);
    let report = run(&board, &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.spacing"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_gap_beside_the_closing_edge_of_a_rotated_pad_is_reported() {
    // The same rotated pad, with a 0.1 mm trace 0.07 mm outside the corner edge:
    // 0.02 mm of copper. That edge used to be dropped, so the pair measured to
    // the opposite side and nothing fired.
    let board = rotated_pad_with_trace(&[(-0.473762, -0.190919), (-0.190919, -0.473762)], 100_000);
    let report = run(&board, &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.spacing")
        .expect("a spacing row");
    assert_eq!(finding.measured_nm, 20_000);
}
