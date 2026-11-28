//! Conductor spacing by voltage, IPC-2221B Table 6-1.

use super::*;

/// A board with two traces 0.05 mm apart on one copper layer.
fn pair_on(side: LayerSide) -> Board {
    let mut layer = Layer::new("COPPER", LayerKind::Copper, side);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.0), point(5.0, 0.0)],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.25), point(5.0, 0.25)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

/// The same board with a solder-mask layer on the top side.
fn pair_with_mask(openings: bool) -> Board {
    let mut board = pair_on(LayerSide::Top);
    let mut mask = Layer::new("F.MASK", LayerKind::SolderMask, LayerSide::Top);
    if openings {
        mask.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(0.0, 0.0), point(5.0, 0.0)],
            &[],
        );
    }
    board.push(mask);
    board
}

fn spacing(profile: &Profile, board: &Board) -> Finding {
    run(board, profile)
        .findings
        .into_iter()
        .find(|finding| finding.rule == "copper.spacing")
        .expect("a spacing finding")
}

/// The 0.05 mm pair with a net name and an optional voltage on each trace.
fn pair_with_nets(names: [&str; 2], volts: [Option<f64>; 2]) -> Board {
    let mut board = pair_on(LayerSide::Top);
    let layer = &mut board.layers[0];
    for (index, name) in names.iter().enumerate() {
        let attributes = layer.intern_attributes(&std::collections::BTreeMap::from([(
            ".N".to_owned(),
            (*name).to_owned(),
        )]));
        layer.assign_attributes(index, attributes);
        if let Some(volts) = volts[index] {
            board.net_voltages.insert((*name).to_owned(), volts);
        }
    }
    board
}

#[test]
fn a_net_at_240_volts_against_ground_uses_the_b_column() {
    let mut profile = profile();
    profile.spacing_nm = 50_000;
    profile.voltage_v = 0.0;
    let board = pair_with_nets(["HV", "GND"], [Some(240.0), None]);
    let finding = spacing(&profile, &board);
    assert_eq!(finding.limit_nm, 1_250_000);
    assert!(
        finding.message.contains("HV against ground"),
        "{}",
        finding.message
    );
    assert!(finding.message.contains("240.000 V"), "{}", finding.message);
    assert!(finding.message.contains("B2"), "{}", finding.message);
}

#[test]
fn two_close_net_voltages_leave_almost_nothing_to_the_ipc_table() {
    let mut profile = profile();
    profile.spacing_nm = 50_000;
    profile.voltage_v = 0.0;
    let board = pair_with_nets(["HV", "LV"], [Some(240.0), Some(235.0)]);
    let finding = spacing(&profile, &board);
    assert_eq!(
        finding.limit_nm, 100_000,
        "a 5 V difference is the 0.1 mm row"
    );
    assert!(
        finding.message.contains("HV–LV, 5.000 V"),
        "{}",
        finding.message
    );
}

#[test]
fn one_known_net_is_measured_against_zero() {
    let mut profile = profile();
    profile.spacing_nm = 50_000;
    profile.voltage_v = 0.0;
    let board = pair_with_nets(["HV", "UNKNOWN"], [Some(240.0), None]);
    let finding = spacing(&profile, &board);
    assert_eq!(finding.limit_nm, 1_250_000, "the unknown side is ground");
}

#[test]
fn two_unknown_nets_fall_back_to_the_profile_voltage() {
    let mut profile = profile();
    profile.spacing_nm = 50_000;
    profile.voltage_v = 240.0;
    let board = pair_with_nets(["A", "B"], [None, None]);
    let finding = spacing(&profile, &board);
    assert_eq!(finding.limit_nm, 1_250_000);
    assert!(
        !finding.message.contains("against ground"),
        "{}",
        finding.message
    );
}

#[test]
fn a_pour_pair_uses_the_same_net_voltages() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(0.0, 0.0),
            point(10.0, 0.0),
            point(10.0, 10.0),
            point(0.0, 10.0),
        ],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(10.3, 5.0), point(12.0, 5.0)],
        &[],
    );
    let gnd = layer.intern_attributes(&std::collections::BTreeMap::from([(
        ".N".to_owned(),
        "GND".to_owned(),
    )]));
    let hv = layer.intern_attributes(&std::collections::BTreeMap::from([(
        ".N".to_owned(),
        "HV".to_owned(),
    )]));
    layer.assign_attributes(0, gnd);
    layer.assign_attributes(1, hv);
    let mut board = Board::new();
    board.push(layer);
    board.net_voltages.insert("HV".to_owned(), 240.0);

    let mut profile = profile();
    profile.spacing_nm = 50_000;
    profile.voltage_v = 0.0;
    let finding = run(&board, &profile)
        .findings
        .into_iter()
        .find(|finding| finding.rule == "copper.pour_spacing")
        .expect("a pour spacing finding");
    assert_eq!(finding.limit_nm, 1_250_000);
    assert!(
        finding.message.contains("HV against ground"),
        "{}",
        finding.message
    );
}

#[test]
fn zero_volts_leaves_the_profile_limit_in_charge() {
    let mut profile = profile();
    profile.spacing_nm = 150_000;
    profile.voltage_v = 0.0;
    let finding = spacing(&profile, &pair_on(LayerSide::Top));
    assert_eq!(finding.limit_nm, 150_000);
    assert!(
        !finding.message.contains("IPC-2221B"),
        "{}",
        finding.message
    );
}

#[test]
fn forty_eight_volts_uses_the_b1_column_on_an_inner_layer() {
    let mut profile = profile();
    profile.spacing_nm = 50_000;
    profile.voltage_v = 48.0;
    let finding = spacing(&profile, &pair_on(LayerSide::Inner));
    assert_eq!(finding.limit_nm, 100_000);
    assert!(finding.message.contains("B1"), "{}", finding.message);
}

#[test]
fn an_inner_layer_ignores_the_coating_field() {
    let mut profile = profile();
    profile.spacing_nm = 50_000;
    profile.voltage_v = 48.0;
    profile.conductor_condition = ConductorCondition::B4;
    let b4 = spacing(&profile, &pair_on(LayerSide::Inner));
    profile.conductor_condition = ConductorCondition::B2;
    let b2 = spacing(&profile, &pair_on(LayerSide::Inner));
    assert_eq!(b4.limit_nm, 100_000);
    assert_eq!(b2.limit_nm, 100_000);
    assert!(b2.message.contains("B1"), "{}", b2.message);
}

#[test]
fn forty_eight_volts_uses_b2_for_bare_outer_copper() {
    let mut profile = profile();
    profile.spacing_nm = 50_000;
    profile.voltage_v = 48.0;
    let finding = spacing(&profile, &pair_on(LayerSide::Top));
    assert_eq!(finding.limit_nm, 600_000);
    assert!(finding.message.contains("B2"), "{}", finding.message);
}

#[test]
fn forty_eight_volts_uses_b4_for_masked_outer_copper() {
    let mut profile = profile();
    profile.spacing_nm = 50_000;
    profile.voltage_v = 48.0;
    let finding = spacing(&profile, &pair_with_mask(false));
    assert_eq!(finding.limit_nm, 130_000);
    assert!(finding.message.contains("B4"), "{}", finding.message);
}

#[test]
fn a_mask_opening_moves_an_outer_gap_to_b2() {
    let mut profile = profile();
    profile.spacing_nm = 50_000;
    profile.voltage_v = 48.0;
    let finding = spacing(&profile, &pair_with_mask(true));
    assert_eq!(finding.limit_nm, 600_000);
    assert!(finding.message.contains("B2"), "{}", finding.message);
    assert!(
        finding.message.contains("not provably cover"),
        "{}",
        finding.message
    );
}

#[test]
fn three_hundred_and_twenty_five_volts_needs_two_and_a_half_millimetres() {
    let mut profile = profile();
    profile.spacing_nm = 50_000;
    profile.voltage_v = 325.0;
    let finding = spacing(&profile, &pair_on(LayerSide::Top));
    assert_eq!(finding.limit_nm, 2_500_000);
    assert!(finding.message.contains("B2"), "{}", finding.message);
}

#[test]
fn a_thousand_volts_adds_to_the_five_hundred_row() {
    let mut profile = profile();
    profile.spacing_nm = 50_000;
    profile.voltage_v = 1000.0;
    let bare = spacing(&profile, &pair_on(LayerSide::Top));
    assert_eq!(bare.limit_nm, 5_000_000);
    let masked = spacing(&profile, &pair_with_mask(false));
    // 0.80 mm at 500 V plus 0.00305 mm/V for the next 500 V. The task brief
    // quoted 4.025 mm, which used the B2 500 V row; Table 6-1's B4 row is
    // 0.80 mm, so the table wins.
    assert_eq!(masked.limit_nm, 2_325_000);
    assert!(masked.message.contains("B4"), "{}", masked.message);
}

#[test]
fn a_negative_voltage_is_refused() {
    let mut profile = profile();
    profile.voltage_v = -1.0;
    let error = profile.validate().expect_err("a negative voltage");
    assert!(error.to_string().contains("voltage_v"), "{error}");
}

#[test]
fn an_old_profile_reads_as_zero_volts_and_b4() {
    let text = r#"{
        "id": "x", "name": "x",
        "trace_width_nm": 0, "copper_to_edge_nm": 0,
        "drill_min_nm": 0, "drill_max_nm": 0,
        "board_min_nm": [0, 0], "board_max_nm": [0, 0]
    }"#;
    let profile: Profile = serde_json::from_str(text).expect("deserialise");
    assert_eq!(profile.voltage_v, 0.0);
    assert_eq!(profile.conductor_condition, ConductorCondition::B4);
}

#[test]
fn a_voltage_and_condition_serialise_by_their_names() {
    let mut profile = profile();
    profile.voltage_v = 325.0;
    profile.conductor_condition = ConductorCondition::B2;
    let text = serde_json::to_string(&profile).expect("serialise");
    assert!(text.contains("\"voltage_v\":325.0"), "{text}");
    assert!(text.contains("\"conductor_condition\":\"B2\""), "{text}");
    let back: Profile = serde_json::from_str(&text).expect("deserialise");
    assert_eq!(back.conductor_condition, ConductorCondition::B2);
}

#[test]
fn the_header_names_the_governing_column() {
    let mut profile = profile();
    profile.spacing_nm = 150_000;
    profile.voltage_v = 325.0;
    let report = run(&pair_on(LayerSide::Top), &profile);
    let text = report.to_markdown();
    assert!(
        text.contains("Spacing: profile 0.150 · IPC-2221B 2.50 (B2, 325 V)"),
        "{text}"
    );
}

#[test]
fn the_header_stays_quiet_when_the_profile_is_stricter() {
    let mut profile = profile();
    profile.spacing_nm = 3_000_000;
    profile.voltage_v = 325.0;
    let report = run(&pair_on(LayerSide::Top), &profile);
    assert!(
        !report.to_markdown().contains("Spacing:"),
        "the profile wins"
    );
}
