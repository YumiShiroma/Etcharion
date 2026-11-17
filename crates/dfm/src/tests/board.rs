//! Board rules.

use super::*;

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
