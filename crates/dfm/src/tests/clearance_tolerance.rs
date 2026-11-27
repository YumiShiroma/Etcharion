//! The rounding allowance every minimum comparison shares.

use super::*;

/// Two parallel 0.2 mm strokes, `gap_nm` of copper between their edges.
fn parallel_traces(gap_nm: i64) -> Board {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let stroke = 200_000;
    let centreline = stroke + gap_nm;
    for y in [Nm::ZERO, Nm::new(centreline)] {
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(stroke),
            &[Point::new(Nm::ZERO, y), Point::new(Nm::new(5_000_000), y)],
            &[],
        );
    }
    let mut board = Board::new();
    board.push(layer);
    board
}

#[test]
fn a_gap_exactly_at_the_limit_is_silent() {
    let report = run(&parallel_traces(100_000), &profile());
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
fn a_gap_one_nanometre_under_the_limit_is_silent() {
    // A nanometre is a hundredth of the 100 nm Gerber quantum: it cannot be a
    // real defect, so the limit is treated as met.
    let report = run(&parallel_traces(100_000 - 1), &profile());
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
fn a_gap_at_the_tolerance_edge_is_silent() {
    let report = run(
        &parallel_traces(100_000 - CLEARANCE_TOLERANCE_NM),
        &profile(),
    );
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
fn a_gap_one_nanometre_beyond_the_tolerance_is_reported() {
    let report = run(
        &parallel_traces(100_000 - CLEARANCE_TOLERANCE_NM - 1),
        &profile(),
    );
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.spacing")
        .expect("a gap beyond the rounding allowance is a violation");
    assert_eq!(finding.measured_nm, 100_000 - CLEARANCE_TOLERANCE_NM - 1);
    assert_eq!(finding.limit_nm, 100_000);
}

#[test]
fn a_real_twenty_micrometre_gap_still_fires() {
    let report = run(&parallel_traces(20_000), &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.spacing")
        .expect("a 20 µm gap is far below the limit");
    assert_eq!(finding.measured_nm, 20_000);
}
