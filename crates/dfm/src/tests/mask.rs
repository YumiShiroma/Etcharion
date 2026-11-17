//! Mask rules.

use super::*;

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
