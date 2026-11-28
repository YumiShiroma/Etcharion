//! Dielectric thickness between copper layers.

use super::*;
use etcharion_model::{Stackup, StackupLayer};

/// A stackup with one dielectric row between two copper rows.
fn stackup(thickness_nm: i64) -> Stackup {
    let mut stackup = Stackup::default();
    stackup.layers.push(StackupLayer::copper("L1", 0, 35_000));
    stackup
        .layers
        .push(StackupLayer::dielectric("core", thickness_nm, "FR-4"));
    stackup.layers.push(StackupLayer::copper("L2", 1, 35_000));
    stackup
}

fn with_limit(limit_nm: i64) -> Profile {
    let mut profile = Profile::empty("test", "Test");
    profile.dielectric_min_nm = limit_nm;
    profile
}

fn dielectric_finding(board: &Board, limit_nm: i64) -> Option<Finding> {
    run(board, &with_limit(limit_nm))
        .findings
        .into_iter()
        .find(|finding| finding.rule == "stackup.dielectric")
}

#[test]
fn a_sixty_micrometre_row_fails_the_sixty_five_micrometre_floor() {
    let mut board = Board::new();
    board.stackup = stackup(60_000);
    let finding = dielectric_finding(&board, 65_000).expect("a dielectric finding");
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(finding.measured_nm, 60_000);
    assert_eq!(finding.limit_nm, 65_000);
    assert!(finding.message.contains("L1–L2"), "{}", finding.message);
}

#[test]
fn a_row_at_the_floor_and_above_it_pass() {
    for thickness in [65_000, 66_000] {
        let mut board = Board::new();
        board.stackup = stackup(thickness);
        assert!(
            dielectric_finding(&board, 65_000).is_none(),
            "{thickness} nm"
        );
    }
}

#[test]
fn a_class_one_profile_without_the_field_does_not_check() {
    let text = r#"{
        "id": "x", "name": "x", "ipc_class": 1,
        "trace_width_nm": 0, "copper_to_edge_nm": 0,
        "drill_min_nm": 0, "drill_max_nm": 0,
        "board_min_nm": [0, 0], "board_max_nm": [0, 0]
    }"#;
    let profile: Profile = serde_json::from_str(text).expect("deserialise");
    assert_eq!(profile.dielectric_min_nm, 0);
    let mut board = Board::new();
    board.stackup = stackup(10_000);
    assert!(
        !run(&board, &profile)
            .findings
            .iter()
            .any(|finding| finding.rule == "stackup.dielectric")
    );
}

#[test]
fn a_class_three_profile_without_the_field_defaults_to_sixty_five_micrometres() {
    let text = r#"{
        "id": "x", "name": "x", "ipc_class": 3,
        "trace_width_nm": 0, "copper_to_edge_nm": 0,
        "drill_min_nm": 0, "drill_max_nm": 0,
        "board_min_nm": [0, 0], "board_max_nm": [0, 0]
    }"#;
    let profile: Profile = serde_json::from_str(text).expect("deserialise");
    assert_eq!(profile.dielectric_min_nm, 65_000);
}

#[test]
fn a_raised_old_drawing_limit_catches_an_eighty_micrometre_row() {
    let mut board = Board::new();
    board.stackup = stackup(80_000);
    let finding = dielectric_finding(&board, 90_000).expect("a dielectric finding");
    assert_eq!(finding.measured_nm, 80_000);
    assert_eq!(finding.limit_nm, 90_000);
}

#[test]
fn a_missing_stackup_reports_one_info_row() {
    let board = Board::new();
    let finding = dielectric_finding(&board, 65_000).expect("an info finding");
    assert_eq!(finding.severity, Severity::Info);
    assert_eq!(finding.message, "stackup has no dielectric thicknesses");
}

#[test]
fn a_zero_thickness_row_reports_one_info_row() {
    let mut board = Board::new();
    board.stackup = stackup(0);
    let finding = dielectric_finding(&board, 65_000).expect("an info finding");
    assert_eq!(finding.severity, Severity::Info);
    assert_eq!(finding.message, "stackup has no dielectric thicknesses");
}
