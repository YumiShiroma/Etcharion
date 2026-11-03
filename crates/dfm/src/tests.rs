//! Rule tests: one behaviour per name.

use super::*;

use etcharion_model::{Aperture, ApertureShape, Layer, LayerSide};

fn profile() -> Profile {
    Profile::built_in("jlcpcb").unwrap()
}

#[test]
fn profiles_load() {
    for id in Profile::available() {
        let profile = Profile::built_in(id).unwrap();
        assert!(profile.trace_width_nm > 0);
        assert!(profile.drill_min_nm > 0);
    }
    assert!(Profile::built_in("nope").is_err());
}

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
fn a_small_drill_is_reported() {
    let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    layer.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(100_000),
            },
        },
    );
    layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    let mut board = Board::new();
    board.push(layer);

    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "drill.diameter")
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

fn close_pair() -> Board {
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
    board
}

#[test]
fn same_net_copper_is_not_a_clearance_violation() {
    let mut nets = NetMap::new();
    nets.insert((0, 0), 7);
    nets.insert((0, 1), 7);

    let report = run_with_nets(&close_pair(), &profile(), Some(&nets));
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

    let report = run_with_nets(&close_pair(), &profile(), Some(&nets));
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.spacing")
    );
}

fn pad_and_drill(drill_nm: i64) -> Board {
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(drill_nm),
            },
        },
    );
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut board = Board::new();
    board.push(copper);
    board.push(drill);
    board
}

fn mask_and_copper(mask_diameter_nm: i64) -> Board {
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
    mask.apertures.insert(
        11,
        Aperture {
            code: 11,
            shape: ApertureShape::Circle {
                diameter: Nm::new(mask_diameter_nm),
            },
        },
    );
    mask.add_object(ObjectKind::Flash, 11, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut board = Board::new();
    board.push(copper);
    board.push(mask);
    board
}

#[test]
fn a_mask_opening_far_larger_than_the_pad_is_reported() {
    // 1.5 mm opening over a 1.0 mm pad is 0.25 mm per side against a
    // 0.20 mm maximum.
    let report = run(&mask_and_copper(1_500_000), &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "mask.expansion")
        .expect("mask finding");
    assert_eq!(finding.measured_nm, 250_000);
    assert_eq!(finding.limit_nm, 200_000);
    assert!(finding.message.contains("larger"));
}

#[test]
fn a_mask_opening_inside_the_range_is_not_reported() {
    // 1.2 mm over a 1.0 mm pad is 0.10 mm per side: legal, so silent.
    let report = run(&mask_and_copper(1_200_000), &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.expansion")
    );
}

#[test]
fn a_mask_opening_below_a_profile_minimum_is_reported() {
    let mut tight = profile();
    tight.mask_expansion_min_nm = 50_000;
    let report = run(&mask_and_copper(1_020_000), &tight);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "mask.expansion")
        .expect("mask finding");
    assert_eq!(finding.measured_nm, 10_000);
    assert_eq!(finding.limit_nm, 50_000);
    assert!(finding.message.contains("smaller"));
}

#[test]
fn a_thin_silkscreen_stroke_is_reported() {
    let mut silk = Layer::new("F.Silk", LayerKind::Silkscreen, LayerSide::Top);
    silk.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(0.0, 0.0), point(2.0, 0.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(silk);
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "silkscreen.min_width")
    );
}

#[test]
fn silkscreen_over_a_pad_is_reported() {
    let mut board = mask_and_copper(1_200_000);
    let mut silk = Layer::new("F.Silk", LayerKind::Silkscreen, LayerSide::Top);
    silk.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.5, 1.0), point(1.5, 1.0)],
        &[],
    );
    board.push(silk);
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "silkscreen.pad_clearance"),
        "{:?}",
        report.findings
    );
}

#[test]
fn silkscreen_away_from_a_pad_is_not_reported() {
    let mut board = mask_and_copper(1_200_000);
    let mut silk = Layer::new("F.Silk", LayerKind::Silkscreen, LayerSide::Top);
    silk.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(5.0, 5.0), point(6.0, 5.0)],
        &[],
    );
    board.push(silk);
    let report = run(&board, &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "silkscreen.pad_clearance")
    );
}

#[test]
fn silkscreen_over_a_trace_is_not_a_pad_violation() {
    // Ink over a trace is ordinary artwork; only pads and openings matter.
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 5.0), point(5.0, 5.0)],
        &[],
    );
    let mut silk = Layer::new("F.Silk", LayerKind::Silkscreen, LayerSide::Top);
    silk.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.5, 5.0), point(1.5, 5.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(copper);
    board.push(silk);
    let report = run(&board, &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "silkscreen.pad_clearance"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_pad_inside_its_opening_is_not_a_trace_clearance() {
    // The opening is 1.2 mm over a 1.0 mm pad: the pad is the copper the
    // opening exposes, so it must not be reported as a neighbour.
    let board = mask_and_copper(1_200_000);
    let report = run(&board, &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.trace_clearance"),
        "{:?}",
        report.findings
    );
}

#[test]
fn copper_short_of_an_opening_is_a_trace_clearance() {
    // A trace ending 0.05 mm outside the opening is what registration error
    // turns into an exposed trace.
    let mut board = mask_and_copper(1_200_000);
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(1.7, 1.0), point(2.5, 1.0)],
        &[],
    );
    board.push(copper);
    let report = run(&board, &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "mask.trace_clearance")
        .unwrap_or_else(|| panic!("trace clearance finding, got {:?}", report.findings));
    assert!(
        (finding.measured_nm - 50_000).abs() < 5_000,
        "measured {}",
        finding.measured_nm
    );
    assert_eq!(finding.count, 1);
}

fn component_board() -> Board {
    use etcharion_model::Component;

    let mut outline = Layer::new("outline", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            point(0.0, 0.0),
            point(20.0, 0.0),
            point(20.0, 20.0),
            point(0.0, 20.0),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(outline);
    let mut component = Component::new(
        "R1",
        "10k",
        "R0402",
        LayerSide::Top,
        point(5.0, 5.0),
        etcharion_model::Deg::ZERO,
    );
    component.reference = "R1".to_owned();
    board.components.push(component);
    board
}

#[test]
fn a_duplicate_reference_is_reported() {
    let mut board = component_board();
    let mut copy = board.components[0].clone();
    copy.position = point(8.0, 8.0);
    board.components.push(copy);
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "assembly.reference")
    );
}

#[test]
fn a_component_outside_the_outline_is_reported() {
    let mut board = component_board();
    board.components[0].position = point(30.0, 5.0);
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "assembly.component_outside")
    );
}

#[test]
fn a_component_without_value_is_reported() {
    let mut board = component_board();
    board.components[0].value.clear();
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "assembly.missing")
    );
}

#[test]
fn a_placed_component_passes_assembly() {
    let report = run(&component_board(), &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule.starts_with("assembly."))
    );
}

#[test]
fn a_deep_narrow_drill_is_reported() {
    let mut board = pad_and_drill(150_000);
    board
        .stackup
        .layers
        .push(etcharion_model::StackupLayer::dielectric(
            "core", 1_600_000, "FR-4",
        ));
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "via.aspect_ratio")
    );
}

#[test]
fn a_shallow_drill_is_not_reported() {
    let mut board = pad_and_drill(400_000);
    board
        .stackup
        .layers
        .push(etcharion_model::StackupLayer::dielectric(
            "core", 1_600_000, "FR-4",
        ));
    let report = run(&board, &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "via.aspect_ratio")
    );
}

#[test]
fn two_close_mask_openings_are_reported() {
    let mut layer = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    // 1.0 mm openings 1.05 mm apart leave a 0.05 mm web.
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(2.05, 1.0)], &[]);
    let mut board = Board::new();
    board.push(layer);
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.bridging")
    );
}

#[test]
fn overlapping_mask_openings_are_one_opening() {
    // Two openings 0.9 mm apart with a 1.0 mm diameter overlap: there is no
    // web to print, and the reference engine calls the pair one opening.
    let mut layer = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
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
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.9, 1.0)], &[]);
    let mut board = Board::new();
    board.push(layer);
    let report = run(&board, &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.bridging")
    );
}

#[test]
fn two_close_drills_are_reported() {
    let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    layer.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(400_000),
            },
        },
    );
    layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.5, 1.0)], &[]);
    let mut board = Board::new();
    board.push(layer);
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "drill.hole_to_hole")
    );
}

#[test]
fn a_thin_annular_ring_is_reported() {
    let report = run(&pad_and_drill(800_000), &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "drill.annular_ring")
        .expect("annular finding");
    assert_eq!(finding.measured_nm, 100_000);
    assert_eq!(finding.limit_nm, 180_000);
}

#[test]
fn a_wide_annular_ring_is_not_reported() {
    let report = run(&pad_and_drill(500_000), &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "drill.annular_ring")
    );
}

fn pour_and_trace(trace_x: f64, same_net: bool) -> (Board, NetMap) {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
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
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(trace_x, 5.0), point(trace_x + 2.0, 5.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    let mut nets = NetMap::new();
    if same_net {
        nets.insert((0, 0), 7);
        nets.insert((0, 1), 7);
    }
    (board, nets)
}

#[test]
fn a_trace_close_to_a_pour_is_reported() {
    let (board, nets) = pour_and_trace(10.1, false);
    let report = run_with_nets(&board, &profile(), Some(&nets));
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
    let report = run_with_nets(&board, &profile(), Some(&nets));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.spacing")
    );
}

fn two_pours(gap_mm: f64) -> Board {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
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
    let start = 10.0 + gap_mm;
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(start, 0.0),
            point(start + 10.0, 0.0),
            point(start + 10.0, 10.0),
            point(start, 10.0),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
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
    let report = run_with_nets(&board, &profile(), Some(&nets));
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
    let report = run_with_nets(&board, &profile(), Some(&nets));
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
fn the_report_is_deterministic_and_serialises() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    for index in 0..5 {
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(50_000),
            &[point(index as f64, 0.0), point(index as f64 + 1.0, 0.0)],
            &[],
        );
    }
    let mut board = Board::new();
    board.push(layer);

    let first = run(&board, &profile());
    let second = run(&board, &profile());
    assert_eq!(first, second);
    assert!(first.to_json().unwrap().contains("copper.trace_width"));
    assert!(first.to_markdown().contains("DFM report"));
}

#[test]
fn a_waiver_removes_a_finding_from_the_counts() {
    let mut report = Report {
        profile: "test".to_owned(),
        findings: vec![Finding {
            rule: "copper.spacing".to_owned(),
            severity: Severity::Error,
            count: 1,
            layer: "F.CU".to_owned(),
            measured_nm: 50_000,
            limit_nm: 100_000,
            position_nm: [1_000_000, 2_000_000],
            message: "close".to_owned(),
            sites: Vec::new(),
        }],
        waived: Vec::new(),
    };
    report.apply_waivers(&[Waiver {
        rule: "copper.spacing".to_owned(),
        layer: Some("F.CU".to_owned()),
        position_mm: Some([1.0, 2.0]),
        reason: Some("accepted by the fab".to_owned()),
    }]);
    assert_eq!(report.count(Severity::Error), 0);
    assert_eq!(report.waived_count(), 1);
    // The measurement is untouched.
    assert_eq!(report.findings[0].measured_nm, 50_000);
}

#[test]
fn a_waiver_for_another_layer_does_not_apply() {
    let mut report = Report {
        profile: "test".to_owned(),
        findings: vec![Finding {
            rule: "copper.spacing".to_owned(),
            severity: Severity::Error,
            count: 1,
            layer: "F.CU".to_owned(),
            measured_nm: 50_000,
            limit_nm: 100_000,
            position_nm: [1_000_000, 2_000_000],
            message: "close".to_owned(),
            sites: Vec::new(),
        }],
        waived: Vec::new(),
    };
    report.apply_waivers(&[Waiver {
        rule: "copper.spacing".to_owned(),
        layer: Some("B.CU".to_owned()),
        position_mm: None,
        reason: None,
    }]);
    assert_eq!(report.count(Severity::Error), 1);
    assert_eq!(report.waived_count(), 0);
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
