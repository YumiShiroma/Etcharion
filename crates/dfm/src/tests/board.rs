//! Board rules.

use super::*;

#[test]
fn the_shipped_template_creates_a_profile_with_the_published_values() {
    let template = crate::tests::example_template();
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
        spacing: None,
        nets: 0,
        net_source: None,
        netlist: None,
        findings: vec![Finding {
            rule: "copper.spacing".to_owned(),
            severity: Severity::Error,
            count: 1,
            layer: "F.CU".to_owned(),
            layer_index: None,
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
        profile: None,
        reason: Some("accepted by the fab".to_owned()),
        created: None,
        count_at_time: None,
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
        spacing: None,
        nets: 0,
        net_source: None,
        netlist: None,
        findings: vec![Finding {
            rule: "copper.spacing".to_owned(),
            severity: Severity::Error,
            count: 1,
            layer: "F.CU".to_owned(),
            layer_index: None,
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
        profile: None,
        reason: None,
        created: None,
        count_at_time: None,
    }]);
    assert_eq!(report.count(Severity::Error), 1);
    assert_eq!(report.waived_count(), 0);
}

/// A warning of `rule` on `layer`, with one instance unless told otherwise.
fn warning(rule: &str, layer: &str, count: usize) -> Finding {
    Finding {
        rule: rule.to_owned(),
        severity: Severity::Warning,
        count,
        layer: layer.to_owned(),
        layer_index: None,
        measured_nm: 50_000,
        limit_nm: 100_000,
        position_nm: [0, 0],
        message: "close".to_owned(),
        sites: Vec::new(),
    }
}

/// A report of `findings` under `profile`.
fn report_of(profile: &str, findings: Vec<Finding>) -> Report {
    Report {
        profile: profile.to_owned(),
        ipc_class: 2,
        template: None,
        level: None,
        foil_um: None,
        spacing: None,
        nets: 0,
        net_source: None,
        netlist: None,
        findings,
        waived: Vec::new(),
    }
}

/// A bulk waiver: the rule, and the layer when it is one layer.
fn bulk(rule: &str, layer: Option<&str>, profile: &str) -> Waiver {
    Waiver {
        rule: rule.to_owned(),
        layer: layer.map(str::to_owned),
        position_mm: None,
        profile: Some(profile.to_owned()),
        reason: Some("accepted by the shop".to_owned()),
        created: Some(1_700_000_000),
        count_at_time: Some(216),
    }
}

#[test]
fn a_bulk_waiver_accepts_every_finding_of_its_rule_on_its_layer_and_nothing_else() {
    let mut report = report_of(
        "shop",
        vec![
            warning("mask.expansion", "F.Mask", 100),
            warning("mask.expansion", "F.Mask", 16),
            warning("mask.expansion", "B.Mask", 100),
            warning("assembly.missing", "F.Mask", 1),
        ],
    );
    report.apply_waivers(&[bulk("mask.expansion", Some("F.Mask"), "shop")]);
    assert_eq!(report.waived_count(), 2, "both findings of that layer");
    assert_eq!(
        report.count(Severity::Warning),
        2,
        "the other layer and rule"
    );
    let waived: Vec<usize> = report.waived.iter().map(|entry| entry.index).collect();
    assert_eq!(waived, vec![0, 1]);
    assert_eq!(report.waived_count(), 2, "two rows");
    assert_eq!(
        report.waived_instances(),
        116,
        "the header counts the places, not the rows"
    );
}

#[test]
fn a_bulk_waiver_without_a_layer_silences_the_rule_on_every_layer() {
    let mut report = report_of(
        "shop",
        vec![
            warning("mask.expansion", "F.Mask", 100),
            warning("mask.expansion", "B.Mask", 100),
            warning("assembly.missing", "F.Mask", 1),
        ],
    );
    report.apply_waivers(&[bulk("mask.expansion", None, "shop")]);
    assert_eq!(report.waived_count(), 2);
    assert_eq!(report.count(Severity::Warning), 1);
    assert!(!report.is_waived(2), "another rule keeps its severity");
}

#[test]
fn a_waiver_made_under_one_profile_does_not_silence_another() {
    let mut report = report_of("strict", vec![warning("mask.expansion", "F.Mask", 216)]);
    report.apply_waivers(&[bulk("mask.expansion", Some("F.Mask"), "lenient")]);
    assert_eq!(report.waived_count(), 0);
    assert_eq!(report.count(Severity::Warning), 1);

    let mut same = report_of("lenient", vec![warning("mask.expansion", "F.Mask", 216)]);
    same.apply_waivers(&[bulk("mask.expansion", Some("F.Mask"), "lenient")]);
    assert_eq!(same.count(Severity::Warning), 0);
}

#[test]
fn un_waiving_one_rule_restores_the_findings_the_others_accepted() {
    let findings = vec![
        warning("mask.expansion", "F.Mask", 100),
        warning("mask.expansion", "B.Mask", 100),
        warning("assembly.missing", "F.Mask", 1),
    ];
    let first = bulk("mask.expansion", Some("F.Mask"), "shop");
    let second = bulk("mask.expansion", Some("B.Mask"), "shop");

    let mut all = report_of("shop", findings.clone());
    all.apply_waivers(&[first.clone(), second.clone()]);
    assert_eq!(all.waived_count(), 2);

    all.rebuild_waivers(std::slice::from_ref(&first));
    let mut expected = report_of("shop", findings);
    expected.apply_waivers(&[first]);
    assert_eq!(all.waived, expected.waived, "the exact remaining list");
    assert_eq!(all.count(Severity::Warning), 2, "B.Mask reports again");
    assert!(all.is_waived(0), "F.Mask stays waived");
    assert!(!all.is_waived(1), "only the removed waiver went away");
}

#[test]
fn two_bulk_waivers_of_one_rule_on_different_layers_coexist() {
    let mut report = report_of(
        "shop",
        vec![
            warning("mask.expansion", "F.Mask", 108),
            warning("mask.expansion", "B.Mask", 108),
        ],
    );
    report.apply_waivers(&[
        bulk("mask.expansion", Some("F.Mask"), "shop"),
        bulk("mask.expansion", Some("B.Mask"), "shop"),
    ]);
    assert_eq!(report.waived_count(), 2);
    assert_eq!(report.count(Severity::Warning), 0);
    // Un-waiving one layer leaves the other waiver in force.
    report.rebuild_waivers(&[bulk("mask.expansion", Some("B.Mask"), "shop")]);
    assert_eq!(report.waived_count(), 1);
    assert_eq!(report.waived[0].layer, "B.Mask");
}

#[test]
fn an_old_single_finding_waiver_without_a_profile_still_applies() {
    let mut report = report_of("strict", vec![warning("mask.expansion", "F.Mask", 1)]);
    report.apply_waivers(&[Waiver {
        rule: "mask.expansion".to_owned(),
        layer: Some("F.Mask".to_owned()),
        position_mm: Some([0.0, 0.0]),
        profile: None,
        reason: None,
        created: None,
        count_at_time: None,
    }]);
    assert_eq!(report.waived_count(), 1);
    assert_eq!(report.count(Severity::Warning), 0);
}
