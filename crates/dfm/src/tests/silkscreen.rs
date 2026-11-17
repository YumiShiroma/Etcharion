//! Silkscreen rules.

use super::*;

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
