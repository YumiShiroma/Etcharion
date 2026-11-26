//! Assembly rules.

use super::*;

#[test]
fn a_duplicate_reference_is_reported() {
    let mut board = component_board();
    let mut copy = board.components[0].clone();
    copy.position = point(8.0, 8.0);
    board.components.push(copy);
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "assembly.reference")
    );
}

#[test]
fn a_component_outside_the_outline_is_reported() {
    let mut board = component_board();
    board.components[0].position = point(30.0, 5.0);
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "assembly.component_outside")
    );
}

#[test]
fn a_component_without_value_is_reported() {
    let mut board = component_board();
    board.components[0].value.clear();
    let report = run(&board, &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "assembly.missing")
        .expect("the component is reported");
    assert!(
        finding.layer.is_empty() && finding.layer_index.is_none(),
        "a component finding belongs to no layer, not to the side it sits on"
    );
}

#[test]
fn a_placed_component_passes_assembly() {
    let report = run(&component_board(), &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule.starts_with("assembly."))
    );
}
