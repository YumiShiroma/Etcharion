//! Annular ring limits per hole class.

use super::*;

#[test]
fn a_via_ring_is_judged_against_the_via_limit() {
    let mut board = pad_and_drill(700_000);
    let drill = board
        .layers
        .iter_mut()
        .find(|layer| layer.kind() == LayerKind::Drill)
        .expect("a drill layer");
    drill.drill_tools.insert(
        1,
        etcharion_model::DrillTool {
            plating: etcharion_model::Plating::Plated,
            kind: etcharion_model::DrillKind::Drill,
            hole: etcharion_model::HoleKind::Via,
        },
    );
    let mut profile = profile();
    profile.annular_nm = 200_000;
    profile.annular_via_nm = 100_000;
    // Pad 1.0 mm, hole 0.7 mm: a 0.15 mm ring, over the via limit and under
    // the pad one.
    let report = run(&board, &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "drill.annular_ring"),
        "a via is held to the via ring"
    );
}
