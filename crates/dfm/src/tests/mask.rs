//! Mask rules.

use super::*;

#[test]
fn a_mask_opening_far_larger_than_the_pad_is_reported() {
    // 1.5 mm opening over a 1.0 mm pad is 0.25 mm per side against a
    // 0.20 mm maximum.
    let report = run(&mask_and_copper(1_500_000), &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "mask.expansion")
        .expect("mask finding");
    assert_eq!(finding.measured_nm, 250_000);
    assert_eq!(finding.limit_nm, 200_000);
    assert!(finding.message.contains("larger"));
}

#[test]
fn a_mask_opening_inside_the_range_is_not_reported() {
    // 1.2 mm over a 1.0 mm pad is 0.10 mm per side: legal, so silent.
    let report = run(&mask_and_copper(1_200_000), &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.expansion")
    );
}

#[test]
fn a_mask_opening_below_a_profile_minimum_is_reported() {
    let mut tight = profile();
    tight.mask_expansion_min_nm = 50_000;
    let report = run(&mask_and_copper(1_020_000), &tight);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "mask.expansion")
        .expect("mask finding");
    assert_eq!(finding.measured_nm, 10_000);
    assert_eq!(finding.limit_nm, 50_000);
    assert!(finding.message.contains("smaller"));
}

#[test]
fn a_mask_opening_at_the_minimum_is_not_reported() {
    // 1.05 mm over a 1.0 mm pad is 0.025 mm per side, exactly the minimum.
    let mut profile = profile();
    profile.mask_expansion_min_nm = 25_000;
    profile.mask_expansion_max_nm = 0;
    let report = run(&mask_and_copper(1_050_000), &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.expansion"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_mask_opening_one_micrometre_under_is_within_the_rounding_tolerance() {
    // 0.024 mm per side is 1 µm under 0.025 mm: the Gerber conversion rounds
    // by that much, so the limit is treated as met.
    let mut profile = profile();
    profile.mask_expansion_min_nm = 25_000;
    profile.mask_expansion_max_nm = 0;
    let report = run(&mask_and_copper(1_048_000), &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.expansion"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_mask_opening_ten_micrometres_under_is_reported() {
    let mut profile = profile();
    profile.mask_expansion_min_nm = 25_000;
    profile.mask_expansion_max_nm = 0;
    let report = run(&mask_and_copper(1_030_000), &profile);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "mask.expansion")
        .expect("10 µm under is outside the rounding allowance");
    assert_eq!(finding.measured_nm, 15_000);
    assert!(finding.message.contains("smaller"));
}

#[test]
fn a_wide_opening_is_silent_when_the_maximum_is_unset() {
    // 0.5 mm per side, no upper limit published: a design choice, not a defect.
    let mut profile = profile();
    profile.mask_expansion_min_nm = 25_000;
    profile.mask_expansion_max_nm = 0;
    let report = run(&mask_and_copper(2_000_000), &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.expansion"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_wide_opening_is_reported_when_the_maximum_is_set() {
    let mut profile = profile();
    profile.mask_expansion_min_nm = 25_000;
    profile.mask_expansion_max_nm = 200_000;
    let report = run(&mask_and_copper(2_000_000), &profile);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "mask.expansion")
        .expect("0.5 mm is over the 0.2 mm maximum");
    assert_eq!(finding.measured_nm, 500_000);
    assert!(finding.message.contains("larger"));
}

#[test]
fn an_opening_smaller_than_its_pad_is_reported_even_with_no_limits() {
    // 0.98 mm opening over a 1.0 mm pad is -0.01 mm per side: resist on the
    // pad. A negative expansion is never a legal design choice.
    let mut profile = profile();
    profile.mask_expansion_min_nm = 0;
    profile.mask_expansion_max_nm = 0;
    let report = run(&mask_and_copper(980_000), &profile);
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "mask.expansion")
        .expect("a negative expansion is always reported");
    assert_eq!(finding.measured_nm, -10_000);
    assert!(finding.message.contains("smaller"));
    assert!(
        finding.message.contains("mask-defined"),
        "a negative expansion names the intentional case: {}",
        finding.message
    );
}

/// A copper pad that a trace runs through, with the mask opening over the pad.
fn pad_with_a_trace(rotation: f64) -> Board {
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Obround {
                width: Nm::new(1_500_000),
                height: Nm::new(350_000),
                rotation: etcharion_model::Deg::new(rotation),
            },
        },
    );
    copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    copper.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(250_000),
        &[point(0.0, 1.0), point(2.5, 1.0)],
        &[],
    );

    let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
    mask.apertures.insert(
        11,
        Aperture {
            code: 11,
            shape: ApertureShape::Obround {
                width: Nm::new(1_550_000),
                height: Nm::new(400_000),
                rotation: etcharion_model::Deg::new(rotation),
            },
        },
    );
    mask.add_object(ObjectKind::Flash, 11, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut board = Board::new();
    board.push(copper);
    board.push(mask);
    board
}

#[test]
fn a_trace_through_an_opening_does_not_stand_in_for_the_pad() {
    // The trace box is 2.5 x 0.25 mm, almost the opening's 1.55 x 0.40 mm box,
    // so ranking by box area picked it and reported -0.475 mm. The pad is the
    // copper the opening exposes; 0.025 mm per side must be silent.
    let mut profile = profile();
    profile.mask_expansion_min_nm = 25_000;
    profile.mask_expansion_max_nm = 0;
    let report = run(&pad_with_a_trace(0.0), &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.expansion"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_rotated_pad_is_matched_to_its_rotated_opening() {
    // Both apertures carry the same 30 degree rotation. A crossing trace is
    // still the wrong match: the opening exposes the rotated pad.
    let mut profile = profile();
    profile.mask_expansion_min_nm = 25_000;
    profile.mask_expansion_max_nm = 0;
    let report = run(&pad_with_a_trace(30.0), &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.expansion" && finding.measured_nm < 0),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_clear_mask_object_is_not_an_opening() {
    // A clear flash is where the mask is present, not a hole. Only the 1.05 mm
    // positive opening is measured; the 0.5 mm clear object would report a
    // -0.25 mm expansion if the rule mistook it for an opening.
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
    mask.apertures.insert(
        11,
        Aperture {
            code: 11,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    mask.apertures.insert(
        12,
        Aperture {
            code: 12,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_050_000),
            },
        },
    );
    mask.add_object_with_polarity(
        ObjectKind::Flash,
        11,
        Nm::ZERO,
        &[point(1.0, 1.0)],
        &[],
        true,
    );
    mask.add_object(ObjectKind::Flash, 12, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut board = Board::new();
    board.push(copper);
    board.push(mask);
    let mut profile = profile();
    profile.mask_expansion_min_nm = 25_000;
    profile.mask_expansion_max_nm = 0;
    let report = run(&board, &profile);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.expansion"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_legacy_mirrored_maximum_is_not_a_second_limit() {
    // A stage-1 profile copied 0.025 mm into both fields with a template
    // source. The file is unchanged, but the rule checks only the minimum.
    let mut legacy = profile();
    legacy.mask_expansion_min_nm = 25_000;
    legacy.mask_expansion_max_nm = 25_000;
    legacy.sources.insert(
        "mask_expansion_max_nm".to_owned(),
        ValueSource::Template {
            template: "rezonit".to_owned(),
            board_type: None,
            level: "advanced".to_owned(),
            foil_um: Some(18),
        },
    );
    let wide = run(&mask_and_copper(2_000_000), &legacy);
    assert!(
        !wide
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.expansion"),
        "{:?}",
        wide.findings
    );
    let narrow = run(&mask_and_copper(1_030_000), &legacy);
    assert!(
        narrow
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.expansion"),
        "the minimum still fires"
    );
}

#[test]
fn a_manual_maximum_equal_to_the_minimum_is_checked() {
    // The user wrote the value, so it is a real upper limit even when it
    // repeats the minimum.
    let mut manual = profile();
    manual.mask_expansion_min_nm = 25_000;
    manual.mask_expansion_max_nm = 25_000;
    manual
        .sources
        .insert("mask_expansion_max_nm".to_owned(), ValueSource::Manual);
    let report = run(&mask_and_copper(2_000_000), &manual);
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.expansion"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_pad_inside_its_opening_is_not_a_trace_clearance() {
    // The opening is 1.2 mm over a 1.0 mm pad: the pad is the copper the
    // opening exposes, so it must not be reported as a neighbour.
    let board = mask_and_copper(1_200_000);
    let report = run(&board, &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.copper"),
        "{:?}",
        report.findings
    );
}

#[test]
fn copper_short_of_an_opening_is_a_trace_clearance() {
    // A trace ending 0.05 mm outside the opening is what registration error
    // turns into an exposed trace.
    let mut board = mask_and_copper(1_200_000);
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(1.7, 1.0), point(2.5, 1.0)],
        &[],
    );
    board.push(copper);
    let report = run(&board, &profile());
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule == "mask.copper")
        .unwrap_or_else(|| panic!("trace clearance finding, got {:?}", report.findings));
    assert!(
        (finding.measured_nm - 50_000).abs() < 5_000,
        "measured {}",
        finding.measured_nm
    );
    assert_eq!(finding.count, 1);
}

#[test]
fn two_close_mask_openings_are_reported() {
    let mut layer = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    // 1.0 mm openings 1.05 mm apart leave a 0.05 mm web.
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(2.05, 1.0)], &[]);
    let mut board = Board::new();
    board.push(layer);
    let report = run(&board, &profile());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.web")
    );
}

#[test]
fn overlapping_mask_openings_are_one_opening() {
    // Two openings 0.9 mm apart with a 1.0 mm diameter overlap: there is no
    // web to print, and the reference engine calls the pair one opening.
    let mut layer = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);
    layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.9, 1.0)], &[]);
    let mut board = Board::new();
    board.push(layer);
    let report = run(&board, &profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.web")
    );
}

#[test]
fn a_rounding_gap_to_unattributed_copper_is_not_a_mask_violation() {
    // The opening exposes a pad the extractor left without a net. A trace of a
    // known net stops 0.5 µm outside the opening: within the 2 µm allowance the
    // extraction cannot prove two nets, so this is connectivity, not clearance.
    let mut board = mask_and_copper(1_200_000);
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(1.6505, 1.0), point(2.5, 1.0)],
        &[],
    );
    board.push(copper);
    let mut nets = NetMap::new();
    nets.insert((0, 1), 7);
    let report = run_with_nets(&board, &profile(), Some(Nets::extracted(&nets)));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "mask.copper"),
        "{:?}",
        report.findings
    );
}
