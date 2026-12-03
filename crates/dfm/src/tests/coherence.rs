//! The netlist and DFM must agree about the same physical copper.

use super::*;

#[test]
fn a_pair_one_micrometre_apart_is_one_conductor() {
    // The netlist's 2 µm allowance decides, so the same pair cannot be two
    // nets in the extractor and one short here.
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::ZERO,
        &[point(0.0, 0.0), point(1.0, 0.0)],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::ZERO,
        &[point(1.001, 0.0), point(2.0, 0.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    let mut nets = NetMap::new();
    nets.insert((0, 0), 7);
    nets.insert((0, 1), 8);

    let report = run_with_nets(&board, &profile(), Some(Nets::imported(&nets)));
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.short"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_land_drawn_as_a_region_is_in_the_via_span() {
    // The netlist lands a drill in any copper object, not only a flash. DFM
    // reads the same index, so a pad drawn as a region gives the same span in
    // both answers.
    let mut top = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    top.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(4.0, -1.0),
            point(6.0, -1.0),
            point(6.0, 1.0),
            point(4.0, 1.0),
        ],
        &[],
    );
    let mut bottom = Layer::new("B.CU", LayerKind::Copper, LayerSide::Bottom);
    bottom.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(4.0, -1.0),
            point(6.0, -1.0),
            point(6.0, 1.0),
            point(4.0, 1.0),
        ],
        &[],
    );
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(300_000),
            },
        },
    );
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(5.0, 0.0)], &[]);
    let mut board = Board::new();
    board.push(top);
    board.push(bottom);
    board.push(drill);
    board
        .stackup
        .layers
        .push(etcharion_model::StackupLayer::copper("F.CU", 0, 35_000));
    board
        .stackup
        .layers
        .push(etcharion_model::StackupLayer::dielectric(
            "core", 1_600_000, "FR-4",
        ));
    board
        .stackup
        .layers
        .push(etcharion_model::StackupLayer::copper("B.CU", 1, 35_000));

    let spans = etcharion_netlist::spans::report(&board);
    let hole = &spans.holes[0];
    assert_eq!(hole.layers.len(), 2);
    let via = ViaSpanIndex::new(&board);
    match via.span(point(5.0, 0.0)) {
        DerivedSpan::Layers { first, last, .. } => {
            assert_eq!(first, 0);
            assert_eq!(last, 1);
        }
        other => panic!("expected a two-layer span, got {other:?}"),
    }
    assert_eq!(hole.span.map(|span| span.first), Some(1));
    assert_eq!(hole.span.map(|span| span.last), Some(2));
}
