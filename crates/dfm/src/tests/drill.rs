//! Drill rules.

use super::*;

#[test]
fn a_small_drill_is_reported() {
    let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    layer.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(100_000),
            },
        },
    );
    layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    let mut board = Board::new();
    board.push(layer);

    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "drill.diameter")
    );
}

#[test]
fn a_deep_narrow_drill_is_reported() {
    let mut board = pad_and_drill(150_000);
    board
        .stackup
        .layers
        .push(etcharion_model::StackupLayer::dielectric(
            "core", 1_600_000, "FR-4",
        ));
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "via.aspect_ratio")
    );
}

#[test]
fn a_shallow_drill_is_not_reported() {
    let mut board = pad_and_drill(400_000);
    board
        .stackup
        .layers
        .push(etcharion_model::StackupLayer::dielectric(
            "core", 1_600_000, "FR-4",
        ));
    let report = run(&board, &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "via.aspect_ratio")
    );
}

#[test]
fn two_close_drills_are_reported() {
    let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    layer.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(400_000),
            },
        },
    );
    layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.5, 1.0)], &[]);
    let mut board = Board::new();
    board.push(layer);
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "drill.hole_to_hole")
    );
}

#[test]
fn a_thin_annular_ring_is_reported() {
    let report = run(&pad_and_drill(800_000), &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "drill.annular_ring")
        .expect("annular finding");
    assert_eq!(finding.measured_nm, 100_000);
    assert_eq!(finding.limit_nm, 180_000);
}

#[test]
fn a_wide_annular_ring_is_not_reported() {
    let report = run(&pad_and_drill(500_000), &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "drill.annular_ring")
    );
}
