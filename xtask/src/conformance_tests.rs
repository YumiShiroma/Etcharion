//! Tests for `conformance`: case parsing and the link checks.

use super::*;

#[test]
fn a_case_directory_and_id_must_agree() {
    let value = serde_json::json!({
        "id": "other",
        "operation": {"kind": "info", "input": "a"},
        "expect": {"kind": "facts", "file": "b"}
    });
    let mut problems = Vec::new();
    let case = case_of(&value, "named", &mut problems);
    assert!(case.is_some());
    assert!(problems.iter().any(|line| line.contains("disagrees")));
}

#[test]
fn a_parse_expectation_needs_no_expected_file() {
    let value = serde_json::json!({
        "id": "named",
        "operation": {"kind": "info", "input": "target/conformance/x/a.gbr"},
        "expect": {"kind": "parse", "unsupported_commands": 6}
    });
    let mut problems = Vec::new();
    let case = case_of(&value, "named", &mut problems).expect("case");
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(case.unsupported, Some(6));
    assert!(case.expected_file.is_none());
}

#[test]
fn a_case_can_select_a_profile_and_count_attributes() {
    let value = serde_json::json!({
        "id": "named",
        "operation": {"kind": "dfm", "input": "a", "profile": "rezonit"},
        "expect": {"kind": "parse", "object_attributes": {".C": 1}}
    });
    let mut problems = Vec::new();
    let case = case_of(&value, "named", &mut problems).expect("case");
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(case.profile.as_deref(), Some("rezonit"));
    assert_eq!(case.object_attributes.get(".C"), Some(&1));
}

#[test]
fn an_input_outside_the_tree_needs_a_declared_artifact() {
    let external = vec!["target/conformance/ucamco-gerber".to_owned()];
    assert!(input_ok(
        Path::new("/nonexistent"),
        "target/conformance/ucamco-gerber/a.gbr",
        &external
    ));
    assert!(!input_ok(
        Path::new("/nonexistent"),
        "target/conformance/other/a.gbr",
        &external
    ));
}

#[test]
fn a_verdict_case_reads_both_sides() {
    let value = serde_json::json!({
        "id": "kicad-clearance-clean",
        "operation": {"kind": "kicad-drc", "board": "conformance/cases/kicad-clearance-clean/board.kicad_pcb"},
        "expect": {
            "kind": "verdict",
            "kicad": {"type": "clearance", "present": false},
            "etcharion": {"rule": "copper.spacing", "present": false}
        }
    });
    let mut problems = Vec::new();
    let case = case_of(&value, "kicad-clearance-clean", &mut problems).expect("case");
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(case.kicad, Some(("clearance".to_owned(), false)));
    assert_eq!(case.etcharion, Some(("copper.spacing".to_owned(), false)));
    assert!(case.board.is_some());
}

#[test]
fn a_rule_expectation_checks_presence_and_numbers() {
    let mut case = Case {
        id: "c".to_owned(),
        operation: "dfm".to_owned(),
        input: String::new(),
        expect: "rule".to_owned(),
        expected_file: None,
        objects: None,
        unsupported: None,
        unknown_macros: None,
        layers: Vec::new(),
        sides: Vec::new(),
        drills: None,
        drill_tools: None,
        drill_slots: None,
        profile: None,
        object_attributes: std::collections::BTreeMap::new(),
        known_gap: None,
        board: None,
        kicad: None,
        etcharion: None,
        rule: Some((
            "copper.trace_width".to_owned(),
            true,
            Some(80_000),
            Some(100_000),
        )),
        requires: Vec::new(),
    };
    let report = serde_json::json!({"findings": [
        {"rule": "copper.trace_width", "measured_nm": 80000, "limit_nm": 100000}
    ]});
    assert!(compare_rule(&case, &report).is_empty());
    case.rule = Some(("copper.trace_width".to_owned(), false, None, None));
    assert_eq!(compare_rule(&case, &report).len(), 1);
}

fn bare_case(id: &str, requires: &[&str]) -> Case {
    Case {
        id: id.to_owned(),
        operation: "info".to_owned(),
        input: String::new(),
        expect: "parse".to_owned(),
        expected_file: None,
        objects: None,
        unsupported: None,
        unknown_macros: None,
        layers: Vec::new(),
        sides: Vec::new(),
        drills: None,
        drill_tools: None,
        drill_slots: None,
        profile: None,
        object_attributes: std::collections::BTreeMap::new(),
        known_gap: None,
        board: None,
        kicad: None,
        etcharion: None,
        rule: None,
        requires: requires.iter().map(|id| (*id).to_owned()).collect(),
    }
}

fn bare_requirement(id: &str, verified_by: &[&str]) -> crate::standards::Requirement {
    crate::standards::Requirement {
        id: id.to_owned(),
        kind: "public".to_owned(),
        profile: None,
        checked: true,
        covered: !verified_by.is_empty(),
        cases: verified_by.iter().map(|id| (*id).to_owned()).collect(),
        unit: "mm".to_owned(),
        limit_kind: "minimum".to_owned(),
        value: 0.1,
        source_name: "test".to_owned(),
        source_revision: "1".to_owned(),
        clause: None,
    }
}

#[test]
fn a_verified_by_link_must_be_named_back_by_the_case() {
    let cases = vec![bare_case("one", &["gerber.x"]), bare_case("two", &[])];
    let forward = vec![bare_requirement("gerber.x", &["one"])];
    assert!(link_problems(&cases, &forward).is_empty());

    // The requirement points at a case that does not list it.
    let silent = vec![bare_requirement("gerber.x", &["two"])];
    let problems = link_problems(&cases, &silent);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("does not require it"));

    // The requirement points at nothing.
    let dangling = vec![bare_requirement("gerber.x", &["three"])];
    let problems = link_problems(&cases, &dangling);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("is not a case"));
}

#[test]
fn a_parse_comparison_reports_each_mismatch() {
    let case = Case {
        id: "c".to_owned(),
        operation: "info".to_owned(),
        input: String::new(),
        expect: "parse".to_owned(),
        expected_file: None,
        objects: Some(8),
        unsupported: Some(0),
        unknown_macros: Some(0),
        layers: Vec::new(),
        sides: Vec::new(),
        drills: None,
        drill_tools: None,
        drill_slots: None,
        profile: None,
        object_attributes: std::collections::BTreeMap::new(),
        known_gap: None,
        board: None,
        kicad: None,
        etcharion: None,
        rule: None,
        requires: Vec::new(),
    };
    let actual = serde_json::json!({
        "object_count": 8, "unsupported_commands": 3, "unknown_macros": 0
    });
    let differences = compare_parse(&case, &actual);
    assert_eq!(differences.len(), 1);
    assert!(differences[0].contains("unsupported_commands"));
}
