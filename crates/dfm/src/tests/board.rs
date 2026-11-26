//! Board rules.

use super::*;

#[test]
fn the_shipped_template_creates_a_profile_with_the_published_values() {
    let template = crate::Template::rezonit();
    assert_eq!(template.id, "rezonit");
    assert!(template.varies_by_foil());
    let profile = template.create_profile("mine", "Mine", crate::Level::Advanced, 35, 2);
    assert_eq!(profile.trace_width_nm, 150_000);
    assert_eq!(profile.drill_min_nm, 200_000);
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
        ipc_class: 2,
        template: None,
        level: None,
        foil_um: None,
        nets: 0,
        net_source: None,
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
        ipc_class: 2,
        template: None,
        level: None,
        foil_um: None,
        nets: 0,
        net_source: None,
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
