use super::*;

/// A tab specification with `holes` on a seam long enough not to clamp.
fn holes_spec(holes: u32) -> PanelSpec {
    PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 3.0,
        rail_gap_mm: 2.0,
        rail_mm: 5.0,
        attachment: FrameAttachment::Tabs,
        tab_mm: 0.0,
        tabs_per_edge: 1,
        tab_holes: holes,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    }
}

#[test]
fn three_holes_make_a_3_mm_bridge_with_a_0_25_mm_ligament() {
    let layout = bridge_layout(3, 0.5, f64::INFINITY);
    assert_eq!(layout.width_mm, 3.0);
    assert_eq!(layout.pitch_mm, 0.75);
    assert_eq!(layout.edge_margin_mm, 0.5);
    let ligament = layout.pitch_mm - 0.5;
    assert!((ligament - 0.25).abs() < 1e-12, "exactly 0.25 mm");

    let spec = holes_spec(3);
    let metrics = measure_panel(&board(), &spec).unwrap();
    let tab = generated_tabs(&spec, &metrics)
        .into_iter()
        .find(|generated| generated.key.instance == 0 && generated.key.edge == TabEdge::Right)
        .expect("a board bridge")
        .tab;
    assert_eq!(tab.width_mm, 3.0, "tab_mm is not the driver");
    assert_eq!(tab.pitch_mm, 0.75);
    // A right-edge bridge runs its width along y.
    let mut along = tab_hole_centres(&tab)
        .into_iter()
        .map(|point| point[1] - tab.at[1])
        .collect::<Vec<_>>();
    along.sort_by(f64::total_cmp);
    along.dedup();
    for pair in along.windows(2) {
        assert!(
            ((pair[1] - pair[0]) - 0.5 - 0.25).abs() < 1e-9,
            "edge to edge is the 0.25 mm ligament"
        );
    }
}

#[test]
fn five_holes_make_a_4_5_mm_bridge() {
    let layout = bridge_layout(5, 0.5, f64::INFINITY);
    assert_eq!(layout.width_mm, 4.5);
    assert_eq!(layout.pitch_mm, 0.75);
    let spec = holes_spec(5);
    let metrics = measure_panel(&board(), &spec).unwrap();
    let tab = generated_tabs(&spec, &metrics)
        .into_iter()
        .find(|generated| generated.key.instance == 0 && generated.key.edge == TabEdge::Right)
        .expect("a board bridge")
        .tab;
    assert_eq!(tab.width_mm, 4.5);
}

#[test]
fn a_short_seam_drops_the_margin_then_the_ligament_but_never_past_0_2() {
    // 5 × 0.5 + 4 × 0.25 + 2 × 0.5 = 4.5 mm requested.
    let full = bridge_layout(5, 0.5, 5.0);
    assert_eq!(full.width_mm, 4.5);
    // 4.0 mm cannot hold the margins, but holds the 3.5 mm bare row.
    let bare = bridge_layout(5, 0.5, 4.0);
    assert_eq!(bare.width_mm, 3.5);
    assert_eq!(bare.edge_margin_mm, 0.0);
    assert_eq!(bare.pitch_mm, 0.75, "the ligament survives the margin loss");
    // 3.0 mm shrinks the ligament, floored at 0.2 mm: 2.5 + 4 × 0.2 = 3.3.
    let tight = bridge_layout(5, 0.5, 3.0);
    assert_eq!(tight.width_mm, 3.3);
    assert!((tight.pitch_mm - 0.7).abs() < 1e-12);
    assert!((tight.pitch_mm - 0.5 - 0.2).abs() < 1e-12, "the 0.2 floor");
    // Even an impossible seam stops at the floor rather than collapsing.
    let floor = bridge_layout(5, 0.5, 1.0);
    assert!(floor.pitch_mm - 0.5 >= 0.2 - 1e-12);
}

#[test]
fn an_unclamped_row_keeps_the_edge_margin_inside_the_bridge() {
    for holes in [3, 5, 8] {
        let spec = holes_spec(holes);
        let metrics = measure_panel(&board(), &spec).unwrap();
        let tab = generated_tabs(&spec, &metrics)
            .into_iter()
            .find(|generated| generated.key.instance == 0 && generated.key.edge == TabEdge::Right)
            .expect("a board bridge")
            .tab;
        let mut centres = tab_hole_centres(&tab)
            .into_iter()
            .map(|point| point[1] - tab.at[1])
            .collect::<Vec<_>>();
        centres.sort_by(f64::total_cmp);
        let outer = centres.first().copied().unwrap().abs();
        let edge = outer + tab.hole_mm / 2.0;
        let margin = tab.width_mm / 2.0 - edge;
        assert!(
            (margin - TAB_EDGE_MARGIN_MM).abs() < 1e-9,
            "{holes} holes leave a {margin} mm margin"
        );
    }
}

#[test]
fn a_rail_bridge_and_a_board_bridge_compute_the_same_width() {
    let spec = holes_spec(5);
    let metrics = measure_panel(&board(), &spec).unwrap();
    let tabs = generated_tabs(&spec, &metrics);
    let board_bridge = tabs
        .iter()
        .find(|generated| generated.key.instance == 0 && generated.key.edge == TabEdge::Right)
        .expect("a board bridge")
        .tab;
    let rail_bridge = tabs
        .iter()
        .find(|generated| generated.key.instance == 0 && generated.key.edge == TabEdge::Left)
        .expect("a rail bridge")
        .tab;
    assert_eq!(board_bridge.width_mm, 4.5);
    assert_eq!(rail_bridge.width_mm, board_bridge.width_mm);
    assert_eq!(rail_bridge.pitch_mm, board_bridge.pitch_mm);
}
