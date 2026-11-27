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
    assert!(finding.message.contains("layer span is unknown"));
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
