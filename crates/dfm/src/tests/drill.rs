//! Drill rules.

use super::*;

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

/// A copper layer carrying one circular pad of `pad_nm` at the hole's centre.
fn ring_layer(name: &str, side: LayerSide, pad_nm: i64) -> Layer {
    let mut layer = Layer::new(name, LayerKind::Copper, side);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(pad_nm),
            },
        },
    );
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    layer
}

/// A drill of `drill_nm` under one pad per `(side, pad diameter)`.
fn ring_board(drill_nm: i64, pads: &[(LayerSide, i64)]) -> Board {
    let mut board = Board::new();
    for (index, (side, pad_nm)) in pads.iter().enumerate() {
        board.push(ring_layer(&format!("L{}", index + 1), *side, *pad_nm));
    }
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
    board.push(drill);
    board
}

/// A profile with IPC class-3 external and internal ring limits.
fn ring_profile() -> Profile {
    let mut profile = profile();
    profile.annular_nm = 50_000;
    profile.annular_multilayer_nm = Some(25_000);
    profile
}

#[test]
fn an_outer_ring_is_judged_against_the_external_limit() {
    // 0.30 mm drill in a 0.36 mm pad is a 0.030 mm ring: it passes the 0.025
    // internal limit and breaks the 0.050 external one.
    let board = ring_board(
        300_000,
        &[
            (LayerSide::Top, 360_000),
            (LayerSide::Inner, 1_000_000),
            (LayerSide::Inner, 1_000_000),
            (LayerSide::Bottom, 1_000_000),
        ],
    );
    let report = run(&board, &ring_profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "drill.annular_ring")
        .expect("outer ring finding");
    assert_eq!(finding.layer, "L1");
    assert_eq!(finding.layer_index, Some(0));
    assert_eq!(finding.measured_nm, 30_000);
    assert_eq!(finding.limit_nm, 50_000);
}

#[test]
fn an_inner_ring_above_the_internal_limit_is_silent() {
    // The same 0.030 mm ring on an inner layer passes the 0.025 limit even
    // though it would fail the external one.
    let board = ring_board(
        300_000,
        &[
            (LayerSide::Top, 1_000_000),
            (LayerSide::Inner, 360_000),
            (LayerSide::Inner, 1_000_000),
            (LayerSide::Bottom, 1_000_000),
        ],
    );
    let report = run(&board, &ring_profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "drill.annular_ring")
    );
}

#[test]
fn a_thin_inner_ring_reports_its_own_layer_and_limit() {
    // 0.30 mm drill in a 0.34 mm pad is a 0.020 mm ring against 0.025.
    let board = ring_board(
        300_000,
        &[
            (LayerSide::Top, 1_000_000),
            (LayerSide::Inner, 340_000),
            (LayerSide::Inner, 1_000_000),
            (LayerSide::Bottom, 1_000_000),
        ],
    );
    let report = run(&board, &ring_profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "drill.annular_ring")
        .expect("inner ring finding");
    assert_eq!(finding.layer, "L2");
    assert_eq!(finding.layer_index, Some(1));
    assert_eq!(finding.measured_nm, 20_000);
    assert_eq!(finding.limit_nm, 25_000);
}

#[test]
fn only_the_violating_layer_of_a_hole_is_reported() {
    // Outer 0.060 is fine against 0.050; inner 0.020 is not against 0.025.
    let board = ring_board(
        300_000,
        &[
            (LayerSide::Top, 420_000),
            (LayerSide::Inner, 340_000),
            (LayerSide::Inner, 1_000_000),
            (LayerSide::Bottom, 1_000_000),
        ],
    );
    let report = run(&board, &ring_profile());
    let rings: Vec<_> = report
        .findings
        .iter()
        .filter(|finding| finding.rule == "drill.annular_ring")
        .collect();
    assert_eq!(rings.len(), 1, "{rings:?}");
    assert_eq!(rings[0].layer, "L2");
    assert_eq!(rings[0].limit_nm, 25_000);
}

#[test]
fn a_two_layer_board_keeps_the_external_limit_on_both_sides() {
    // A two-layer board has no inner copper, so the multilayer field must not
    // tighten the top and bottom rings.
    let board = ring_board(
        300_000,
        &[(LayerSide::Top, 360_000), (LayerSide::Bottom, 360_000)],
    );
    let report = run(&board, &ring_profile());
    let rings: Vec<_> = report
        .findings
        .iter()
        .filter(|finding| finding.rule == "drill.annular_ring")
        .collect();
    // One hole gives one finding, on the worst layer; what matters here is the
    // limit, which must stay external on both sides.
    assert_eq!(rings.len(), 1, "{rings:?}");
    assert_eq!(rings[0].limit_nm, 50_000);
}

#[test]
fn resolve_leaves_the_annular_limits_for_the_rule() {
    let board = ring_board(
        300_000,
        &[
            (LayerSide::Top, 360_000),
            (LayerSide::Inner, 360_000),
            (LayerSide::Bottom, 360_000),
        ],
    );
    let resolved = ring_profile().resolve(&board);
    assert_eq!(resolved.annular_nm, 50_000);
    assert_eq!(resolved.annular_multilayer_nm, Some(25_000));
    // The process limits still resolve per board.
    assert_eq!(resolved.trace_width_nm, 90_000);
    assert_eq!(resolved.spacing_nm, 90_000);
    assert_eq!(resolved.drill_min_nm, 150_000);
}

#[test]
fn an_inner_ring_without_a_multilayer_limit_uses_the_external_one() {
    let mut profile = ring_profile();
    profile.annular_nm = 50_000;
    profile.annular_multilayer_nm = None;
    let board = ring_board(
        300_000,
        &[
            (LayerSide::Top, 1_000_000),
            (LayerSide::Inner, 360_000),
            (LayerSide::Inner, 1_000_000),
            (LayerSide::Bottom, 1_000_000),
        ],
    );
    let report = run(&board, &profile);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "drill.annular_ring")
        .expect("inner ring finding");
    assert_eq!(finding.layer, "L2");
    assert_eq!(finding.measured_nm, 30_000);
    assert_eq!(finding.limit_nm, 50_000);
}

#[test]
fn a_drill_with_no_pad_is_its_own_rule() {
    // No copper at the hole's centre is a different defect from a ring that is
    // too narrow: the measured value is zero either way, so only the rule name
    // tells a fabricator whether to add a pad or enlarge one.
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(400_000),
            },
        },
    );
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    let mut board = Board::new();
    board.push(drill);

    let report = run(&board, &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "drill.no_pad")
        .expect("no-pad finding");
    assert_eq!(finding.measured_nm, 0);
    assert_eq!(finding.limit_nm, 180_000);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "drill.annular_ring"),
        "a missing pad must not read as a thin ring"
    );
}

/// One drill hit with the tool metadata the rules read.
fn hole_of(
    diameter_nm: i64,
    plating: etcharion_model::Plating,
    hole: etcharion_model::HoleKind,
) -> Board {
    let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    layer.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(diameter_nm),
            },
        },
    );
    layer.drill_tools.insert(
        1,
        etcharion_model::DrillTool {
            plating,
            kind: etcharion_model::DrillKind::Drill,
            hole,
        },
    );
    layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    let mut board = Board::new();
    board.push(layer);
    board
}

fn copper_trace(layer_kind: LayerKind, side: LayerSide, y_mm: f64) -> Layer {
    let mut layer = Layer::new("copper", layer_kind, side);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(0.0, y_mm), point(3.0, y_mm)],
        &[],
    );
    layer
}

#[test]
fn a_via_below_the_published_range_is_reported() {
    let board = hole_of(
        100_000,
        etcharion_model::Plating::Plated,
        etcharion_model::HoleKind::Via,
    );
    let mut profile = profile();
    profile.via_min_nm = 200_000;
    profile.via_max_nm = 500_000;
    let report = run(&board, &profile);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "via.diameter")
        .expect("via finding");
    assert_eq!(finding.limit_nm, 200_000);
    assert!(finding.message.contains("0.1000 mm"), "{}", finding.message);
}

#[test]
fn a_via_inside_the_range_stays_silent() {
    let board = hole_of(
        300_000,
        etcharion_model::Plating::Plated,
        etcharion_model::HoleKind::Via,
    );
    let mut profile = profile();
    profile.via_min_nm = 200_000;
    profile.via_max_nm = 500_000;
    let report = run(&board, &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "via.diameter")
    );
}

#[test]
fn a_component_hole_is_not_judged_as_a_via() {
    let board = hole_of(
        100_000,
        etcharion_model::Plating::Plated,
        etcharion_model::HoleKind::Component,
    );
    let mut profile = profile();
    profile.via_min_nm = 200_000;
    profile.via_max_nm = 500_000;
    let report = run(&board, &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "via.diameter")
    );
}

#[test]
fn inner_layer_copper_too_close_to_a_plated_hole_is_reported() {
    let mut board = hole_of(
        200_000,
        etcharion_model::Plating::Plated,
        etcharion_model::HoleKind::Through,
    );
    board.push(copper_trace(LayerKind::Copper, LayerSide::Inner, 1.3));
    let mut profile = profile();
    profile.pth_clearance_inner_nm = 250_000;
    let report = run(&board, &profile);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.pth_clearance")
        .expect("pth finding");
    // Hole edge at y = 1.1; trace edge at y = 1.25.
    assert_eq!(finding.measured_nm, 150_000);
    assert_eq!(finding.limit_nm, 250_000);
}

#[test]
fn the_pad_of_a_plated_hole_is_not_a_clearance_violation() {
    let mut board = hole_of(
        200_000,
        etcharion_model::Plating::Plated,
        etcharion_model::HoleKind::Through,
    );
    let mut layer = Layer::new("inner", LayerKind::Copper, LayerSide::Inner);
    layer.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(600_000),
            },
        },
    );
    // The via pad surrounds the hole: its copper is the hole's own.
    layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    board.push(layer);
    let mut profile = profile();
    profile.pth_clearance_inner_nm = 250_000;
    let report = run(&board, &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.pth_clearance"),
        "a pad centred on the hole is not a clearance fault"
    );
}

#[test]
fn inner_layer_copper_with_enough_room_stays_silent() {
    let mut board = hole_of(
        200_000,
        etcharion_model::Plating::Plated,
        etcharion_model::HoleKind::Through,
    );
    board.push(copper_trace(LayerKind::Copper, LayerSide::Inner, 1.5));
    let mut profile = profile();
    profile.pth_clearance_inner_nm = 250_000;
    let report = run(&board, &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.pth_clearance")
    );
}

#[test]
fn copper_too_close_to_a_non_plated_hole_is_reported_on_an_outer_layer() {
    let mut board = hole_of(
        200_000,
        etcharion_model::Plating::NonPlated,
        etcharion_model::HoleKind::Through,
    );
    board.push(copper_trace(LayerKind::Copper, LayerSide::Top, 1.3));
    let mut profile = profile();
    profile.npth_clearance_nm = 200_000;
    let report = run(&board, &profile);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.npth_clearance")
        .expect("npth finding");
    assert_eq!(finding.measured_nm, 150_000);
    assert_eq!(finding.limit_nm, 200_000);
}

#[test]
fn copper_with_enough_room_around_a_non_plated_hole_stays_silent() {
    let mut board = hole_of(
        200_000,
        etcharion_model::Plating::NonPlated,
        etcharion_model::HoleKind::Through,
    );
    board.push(copper_trace(LayerKind::Copper, LayerSide::Top, 1.4));
    let mut profile = profile();
    profile.npth_clearance_nm = 200_000;
    let report = run(&board, &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.npth_clearance")
    );
}

#[test]
fn a_microvia_reports_that_its_depth_is_unknown() {
    let mut board = hole_of(
        150_000,
        etcharion_model::Plating::Plated,
        etcharion_model::HoleKind::Via,
    );
    for name in ["In1.CU", "In2.CU"] {
        board.push(copper_trace(LayerKind::Copper, LayerSide::Inner, 5.0));
        board.layers.last_mut().expect("a layer").name = name.to_owned();
    }
    board.push(copper_trace(LayerKind::Copper, LayerSide::Top, 5.0));
    let mut profile = profile();
    profile.microvia_aspect_max = 0.75;
    let report = run(&board, &profile);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "via.microvia_aspect")
        .expect("microvia aspect finding");
    assert_eq!(finding.severity, Severity::Info);
    assert!(finding.message.contains("no span"), "{}", finding.message);
}

/// A copper layer carrying one 1 mm flash at `at`.
fn pad_layer(name: &str, side: LayerSide, at: Point) -> Layer {
    let mut layer = Layer::new(name, LayerKind::Copper, side);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[at], &[]);
    layer
}

/// A copper layer with no pad, so the stack still has more than two layers.
fn bare_layer(name: &str, side: LayerSide) -> Layer {
    Layer::new(name, LayerKind::Copper, side)
}

/// The four copper layers a span test builds on.
fn span_layers(pads: &[usize]) -> Board {
    let mut board = Board::new();
    for (index, side) in [
        LayerSide::Top,
        LayerSide::Inner,
        LayerSide::Inner,
        LayerSide::Bottom,
    ]
    .into_iter()
    .enumerate()
    {
        let name = format!("L{}", index + 1);
        if pads.contains(&index) {
            board.push(pad_layer(&name, side, point(1.0, 1.0)));
        } else {
            board.push(bare_layer(&name, side));
        }
    }
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(150_000),
            },
        },
    );
    drill.drill_tools.insert(
        1,
        etcharion_model::DrillTool {
            plating: etcharion_model::Plating::Plated,
            kind: etcharion_model::DrillKind::Drill,
            hole: etcharion_model::HoleKind::Via,
        },
    );
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    board.push(drill);
    board
}

/// A stackup of 35 µm copper and 100 µm dielectric rows for four layers.
fn span_stackup() -> etcharion_model::Stackup {
    let mut stackup = etcharion_model::Stackup::default();
    for index in 0..4 {
        stackup.layers.push(etcharion_model::StackupLayer::copper(
            format!("L{}", index + 1),
            index,
            35_000,
        ));
        if index < 3 {
            stackup
                .layers
                .push(etcharion_model::StackupLayer::dielectric(
                    format!("Prepreg {}", index + 1),
                    100_000,
                    "FR-4",
                ));
        }
    }
    stackup
}

fn microvia_finding(board: &Board, max: f32) -> Finding {
    let mut profile = profile();
    profile.microvia_aspect_max = max;
    run(board, &profile)
        .findings
        .into_iter()
        .find(|finding| finding.rule == "via.microvia_aspect")
        .expect("a microvia aspect finding")
}

#[test]
fn a_via_with_pads_on_l1_and_l3_spans_them_and_takes_its_depth_from_the_stackup() {
    let mut board = span_layers(&[0, 2]);
    board.stackup = span_stackup();
    let finding = microvia_finding(&board, 0.75);
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(finding.measured_nm, 235_000, "100 + 35 + 100 µm");
    assert_eq!(finding.limit_nm, 112_500, "0.75 × 150 µm");
    assert!(finding.message.contains("L1–L3"), "{}", finding.message);
    assert!(finding.message.contains("1.57:1"), "{}", finding.message);
}

#[test]
fn a_via_with_one_pad_has_no_span() {
    let mut board = span_layers(&[0]);
    board.stackup = span_stackup();
    let finding = microvia_finding(&board, 0.75);
    assert_eq!(finding.severity, Severity::Info);
    assert!(finding.message.contains("no span"), "{}", finding.message);
}

#[test]
fn a_via_with_pads_on_every_layer_spans_the_whole_stack() {
    let mut board = span_layers(&[0, 1, 2, 3]);
    board.stackup = span_stackup();
    let finding = microvia_finding(&board, 0.75);
    assert_eq!(finding.measured_nm, 370_000, "100 + 35 + 100 + 35 + 100 µm");
    assert!(finding.message.contains("L1–L4"), "{}", finding.message);
}

#[test]
fn a_span_without_a_stackup_has_an_unknown_depth() {
    let board = span_layers(&[0, 2]);
    let finding = microvia_finding(&board, 0.75);
    assert_eq!(finding.severity, Severity::Info);
    assert!(
        finding.message.contains("unknown depth (no stackup)"),
        "{}",
        finding.message
    );
}

#[test]
fn a_blind_via_over_a_point_one_millimetre_dielectric_has_the_right_ratio() {
    let mut board = span_layers(&[0, 1]);
    let mut stackup = etcharion_model::Stackup::default();
    stackup
        .layers
        .push(etcharion_model::StackupLayer::copper("L1", 0, 35_000));
    stackup
        .layers
        .push(etcharion_model::StackupLayer::dielectric(
            "Prepreg 1",
            100_000,
            "FR-4",
        ));
    stackup
        .layers
        .push(etcharion_model::StackupLayer::copper("L2", 1, 35_000));
    board.stackup = stackup;
    let finding = microvia_finding(&board, 0.6);
    assert_eq!(finding.measured_nm, 100_000);
    assert_eq!(finding.limit_nm, 90_000, "0.6 × 150 µm");
    assert!(finding.message.contains("0.67:1"), "{}", finding.message);
}

#[test]
fn two_thousand_vias_are_derived_once_per_run() {
    let mut board = span_layers(&[0, 1, 2, 3]);
    board.stackup = span_stackup();
    let copper = board.layers.len() - 1;
    // One pad per layer per via, and one drill hit per via.
    for layer in board.layers.iter_mut().take(copper) {
        for step in 0..2_000 {
            let at = point(10.0 + step as f64 * 0.01, 5.0);
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[at], &[]);
        }
    }
    let drill = &mut board.layers[copper];
    for step in 0..2_000 {
        let at = point(10.0 + step as f64 * 0.01, 5.0);
        drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[at], &[]);
    }
    let mut profile = profile();
    profile.microvia_aspect_max = 0.75;
    let mut findings = Vec::new();
    let started = std::time::Instant::now();
    crate::rules::check_microvia_aspect(&board, &profile, &mut findings);
    let elapsed = started.elapsed();
    eprintln!("microvia span for 2 000 vias: {elapsed:?}");
    assert_eq!(findings.len(), 2_001, "the helper's own via is one more");
}

/// A four-layer board with a capture and a target pad at one point.
fn land_board(capture_nm: i64, target_nm: i64, drill_nm: i64) -> Board {
    let mut board = Board::new();
    for (index, side) in [
        LayerSide::Top,
        LayerSide::Inner,
        LayerSide::Inner,
        LayerSide::Bottom,
    ]
    .into_iter()
    .enumerate()
    {
        let mut layer = Layer::new(format!("L{}", index + 1), LayerKind::Copper, side);
        if index == 0 || index == 2 {
            let diameter = if index == 0 { capture_nm } else { target_nm };
            layer.apertures.insert(
                10,
                Aperture {
                    code: 10,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(diameter),
                    },
                },
            );
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);
        }
        board.push(layer);
    }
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
    drill.drill_tools.insert(
        1,
        etcharion_model::DrillTool {
            plating: etcharion_model::Plating::Plated,
            kind: etcharion_model::DrillKind::Drill,
            hole: etcharion_model::HoleKind::Via,
        },
    );
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    board.push(drill);
    board.stackup = span_stackup();
    board
}

fn land_profile() -> Profile {
    profile()
}

#[test]
fn a_capture_land_below_the_guideline_fires() {
    let board = land_board(300_000, 400_000, 100_000);
    let mut profile = land_profile();
    profile.microvia_capture_min_nm = 325_000;
    profile.sources.insert(
        "microvia_capture_min_nm".to_owned(),
        crate::ValueSource::Guideline {
            source: "NCAB".to_owned(),
            class: 2,
        },
    );
    let finding = run(&board, &profile)
        .findings
        .into_iter()
        .find(|finding| finding.rule == "via.microvia_land")
        .expect("a capture land finding");
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(finding.measured_nm, 300_000);
    assert_eq!(finding.limit_nm, 325_000);
    assert!(finding.message.contains("capture"), "{}", finding.message);
    assert!(
        finding.message.contains("NCAB, class 2"),
        "{}",
        finding.message
    );
}

#[test]
fn a_capture_land_at_the_guideline_passes() {
    let board = land_board(350_000, 400_000, 100_000);
    let mut profile = land_profile();
    profile.microvia_capture_min_nm = 325_000;
    assert!(
        !run(&board, &profile)
            .findings
            .iter()
            .any(|finding| finding.rule == "via.microvia_land")
    );
}

#[test]
fn a_target_land_below_the_guideline_fires() {
    let board = land_board(400_000, 300_000, 100_000);
    let mut profile = land_profile();
    profile.microvia_target_min_nm = 325_000;
    let finding = run(&board, &profile)
        .findings
        .into_iter()
        .find(|finding| finding.rule == "via.microvia_land")
        .expect("a target land finding");
    assert_eq!(finding.measured_nm, 300_000);
    assert_eq!(finding.limit_nm, 325_000);
    assert!(finding.message.contains("target"), "{}", finding.message);
}

#[test]
fn a_target_land_at_the_guideline_passes() {
    let board = land_board(400_000, 350_000, 100_000);
    let mut profile = land_profile();
    profile.microvia_target_min_nm = 325_000;
    assert!(
        !run(&board, &profile)
            .findings
            .iter()
            .any(|finding| finding.rule == "via.microvia_land")
    );
}

#[test]
fn a_drill_outside_the_guideline_range_fires() {
    let board = land_board(400_000, 400_000, 120_000);
    let mut profile = land_profile();
    profile.microvia_diameter_min_nm = 80_000;
    profile.microvia_diameter_max_nm = 100_000;
    let finding = run(&board, &profile)
        .findings
        .into_iter()
        .find(|finding| finding.rule == "via.microvia_land")
        .expect("a drill finding");
    assert_eq!(finding.measured_nm, 120_000);
    assert_eq!(finding.limit_nm, 100_000);
    assert!(
        finding.message.contains("larger than"),
        "{}",
        finding.message
    );
}

#[test]
fn a_drill_without_a_guideline_range_stays_quiet() {
    let board = land_board(400_000, 400_000, 120_000);
    let profile = land_profile();
    assert!(
        !run(&board, &profile)
            .findings
            .iter()
            .any(|finding| finding.rule == "via.microvia_land")
    );
}

#[test]
fn no_span_or_unknown_depth_is_counted_once() {
    let mut board = span_layers(&[0]);
    board.stackup = span_stackup();
    // A second padless via at another point, so two holes have no span.
    let drill = board.layers.last_mut().expect("the drill layer");
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(3.0, 3.0)], &[]);
    let mut profile = land_profile();
    profile.microvia_capture_min_nm = 325_000;
    let findings = run(&board, &profile).findings;
    let counted: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == "via.microvia_land")
        .collect();
    assert_eq!(counted.len(), 1, "{counted:?}");
    assert_eq!(counted[0].count, 2);
    assert!(
        counted[0].message.contains("no span"),
        "{}",
        counted[0].message
    );
}

#[test]
fn a_microvia_aspect_without_a_range_stays_quiet() {
    let mut board = hole_of(
        150_000,
        etcharion_model::Plating::Plated,
        etcharion_model::HoleKind::Via,
    );
    for _ in 0..3 {
        board.push(copper_trace(LayerKind::Copper, LayerSide::Inner, 5.0));
    }
    let mut profile = profile();
    profile.microvia_min_nm = None;
    profile.microvia_max_nm = None;
    profile.microvia_aspect_max = 0.75;
    let report = run(&board, &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "via.microvia_aspect")
    );
}
