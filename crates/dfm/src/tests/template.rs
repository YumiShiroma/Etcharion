//! Template and creation tests.

use super::*;
use etcharion_model::{Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};

#[test]
fn no_template_is_available_without_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.json");
    let error = crate::Template::read(&missing).expect_err("a missing file is not a template");
    assert!(
        error.to_string().contains("cannot read the template"),
        "{error}"
    );
}

#[test]
fn the_example_imports_as_user_data_with_its_rows() {
    let template = crate::tests::example_template();
    assert_eq!(template.id, "rezonit");
    assert!(!template.rows.is_empty());
    assert!(template.row("trace_width").is_some());
    assert_eq!(
        template.source,
        "https://www.rezonit.ru/directory/tekhnologicheskie-osobennosti-proizvodstva/?active_tab=capabilities&type[]=urgent"
    );
    assert_eq!(template.retrieved, "2026-12-10");
}

#[test]
fn a_template_without_a_source_is_refused_by_field() {
    let text = r#"{
        "id": "unattributed",
        "name": "No provenance",
        "source": "  ",
        "retrieved": "2026-11-28",
        "note": "",
        "level_note": "",
        "rows": []
    }"#;
    let error = crate::Template::from_json(text).expect_err("a source is the point");
    assert!(error.to_string().contains("`source`"), "{error}");
}

#[test]
fn a_bad_level_or_foil_value_names_the_row_and_field() {
    let text = r#"{
        "id": "bad",
        "name": "Bad",
        "source": "https://example.invalid/table",
        "retrieved": "2026-11-28",
        "note": "",
        "level_note": "",
        "rows": [
            {
                "parameter": "trace_width",
                "label": "Trace",
                "unit": "mm",
                "values": [{ "foil_um": 0, "levels": [0.1, -0.1, 0.1] }]
            }
        ]
    }"#;
    let error = crate::Template::from_json(text).expect_err("zero foil is wrong");
    assert!(
        error.to_string().contains("rows[0].values[0].foil_um"),
        "{error}"
    );

    let text = text.replace("0, \"levels\"", "35, \"levels\"");
    let error = crate::Template::from_json(&text).expect_err("a negative level is wrong");
    assert!(
        error.to_string().contains("rows[0].values[0].levels[1]"),
        "{error}"
    );
}

#[test]
fn the_35_um_basic_profile_has_the_published_values() {
    let profile =
        crate::tests::example_template().create_profile("mine", "Mine", crate::Level::Basic, 35, 2);
    assert_eq!(profile.trace_width_nm, 200_000);
    assert_eq!(profile.trace_width_multilayer_nm, Some(200_000));
    assert_eq!(profile.spacing_nm, 200_000);
    assert_eq!(profile.spacing_multilayer_nm, Some(200_000));
    assert_eq!(profile.copper_to_edge_nm, 250_000);
    assert_eq!(profile.scored_edge_clearance_nm, 400_000);
    assert_eq!(profile.drill_min_nm, 300_000);
    assert_eq!(profile.drill_max_nm, 5_000_000);
    assert_eq!(profile.annular_nm, 200_000);
    assert_eq!(profile.annular_multilayer_nm, Some(200_000));
    assert!((profile.aspect_max - 7.0).abs() < f32::EPSILON);
    assert_eq!(profile.mask_expansion_min_nm, 25_000);
    assert_eq!(
        profile.mask_expansion_max_nm, 0,
        "the published allowance is a minimum; the upper side is unset"
    );
    assert_eq!(profile.mask_web_nm, 100_000);
    assert_eq!(profile.mask_trace_clearance_nm, 100_000);
    assert_eq!(profile.silkscreen_width_nm, 150_000);
    assert_eq!(profile.silkscreen_clearance_nm, 150_000);
    assert_eq!(profile.hole_spacing_nm, 200_000);
    assert_eq!(profile.via_min_nm, 300_000);
    assert_eq!(profile.via_max_nm, 500_000);
    assert_eq!(profile.pth_clearance_inner_nm, 250_000);
    assert_eq!(profile.npth_clearance_nm, 200_000);
    assert_eq!(profile.ipc_class, 2);
    // IPC fills the area-ratio floor and the microvia aspect; the table
    // publishes no stencil wall, board size, microvia range or text metrics.
    assert_eq!(profile.paste_wall_nm, 0);
    assert!((profile.paste_area_ratio_min - 0.66).abs() < f32::EPSILON);
    assert!((profile.microvia_aspect_max - 0.75).abs() < f32::EPSILON);
    assert_eq!(profile.board_min_nm, [0, 0]);
    assert_eq!(profile.board_max_nm, [0, 0]);
    assert_eq!(profile.microvia_min_nm, None);
    assert_eq!(profile.microvia_max_nm, None);
    assert_eq!(profile.silk_text_height_nm, 0);
    assert_eq!(profile.mask_text_laminate_nm, 0);
}

#[test]
fn every_example_parses_with_a_unit_a_source_and_a_board_type() {
    use crate::BoardType;
    let cases = [
        ("rezonit-rigid", "rezonit", BoardType::Rigid),
        ("rezonit-flex", "rezonit-flex", BoardType::Flex),
        ("jlcpcb-rigid", "jlcpcb", BoardType::Rigid),
        ("jlcpcb-flex", "jlcpcb-flex", BoardType::Flex),
        ("jlcpcb-hdi", "jlcpcb-hdi", BoardType::Hdi),
    ];
    for (file, id, board_type) in cases {
        let template = crate::tests::named_template(file);
        assert_eq!(template.id, id, "{file}");
        assert_eq!(template.board_type, Some(board_type), "{file}");
        assert!(!template.name.is_empty(), "{file}");
        assert!(
            template.source.starts_with("https://"),
            "{file} has no source"
        );
        assert_eq!(template.retrieved.len(), 10, "{file} has no date");
        assert!(
            !template.level_note.is_empty(),
            "{file} does not say what its levels mean"
        );
        assert!(!template.rows.is_empty(), "{file} has no rows");
        for row in &template.rows {
            assert!(
                matches!(row.unit.as_str(), "mm" | "µm" | "um" | "ratio"),
                "{file}: {} has no usable unit",
                row.parameter
            );
            assert!(
                row.values
                    .iter()
                    .any(|values| values.levels.iter().any(Option::is_some)),
                "{file}: {} carries no value",
                row.parameter
            );
        }
    }
}

#[test]
fn a_table_with_no_tiers_publishes_one_level() {
    let rigid = crate::tests::jlcpcb_template();
    assert_eq!(rigid.levels(), vec![crate::Level::Basic]);
    assert_eq!(
        crate::tests::named_template("jlcpcb-flex").levels(),
        vec![crate::Level::Basic]
    );
    assert_eq!(
        crate::tests::named_template("jlcpcb-hdi").levels(),
        vec![crate::Level::Basic]
    );
    // The flex sheet prints a dash for most of the advanced column but does
    // publish the via diameter there, so all three are offered.
    assert_eq!(
        crate::tests::named_template("rezonit-flex").levels(),
        crate::Level::ALL
    );
    // The rigid sheet sells all three.
    assert_eq!(crate::tests::example_template().levels(), crate::Level::ALL);
}

#[test]
fn an_old_template_without_board_type_or_notes_still_loads() {
    let text = r#"{
        "id": "old",
        "name": "Old sheet",
        "source": "https://example.invalid/table",
        "retrieved": "2026-01-01",
        "note": "",
        "level_note": "",
        "rows": [
            {
                "parameter": "trace_width",
                "label": "Trace",
                "unit": "mm",
                "values": [{ "levels": [0.2, 0.15, 0.1] }]
            }
        ]
    }"#;
    let template = crate::Template::from_json(text).expect("the old shape loads");
    assert_eq!(template.board_type, None);
    assert!(template.notes.is_empty());
    assert_eq!(template.levels(), crate::Level::ALL);
}

#[test]
fn a_board_type_round_trips_and_an_old_source_still_reads() {
    use crate::{BoardType, ValueSource};
    let source = ValueSource::Template {
        template: "jlcpcb-flex".to_owned(),
        board_type: Some(BoardType::Flex),
        level: "basic".to_owned(),
        foil_um: Some(18),
    };
    let json = serde_json::to_string(&source).expect("serialise");
    let read: ValueSource = etcharion_model::json::from_str(&json).expect("read back");
    assert_eq!(read, source);

    let old: ValueSource = etcharion_model::json::from_str(
        r#"{"kind":"template","template":"old","level":"basic","foil_um":35}"#,
    )
    .expect("an old source has no board type");
    assert!(matches!(
        old,
        ValueSource::Template {
            board_type: None,
            ..
        }
    ));
}

#[test]
fn the_jlcpcb_rigid_profile_has_the_two_layer_values() {
    let profile =
        crate::tests::jlcpcb_template().create_profile("mine", "Mine", crate::Level::Basic, 35, 2);
    assert_eq!(profile.trace_width_nm, 100_000);
    assert_eq!(profile.trace_width_multilayer_nm, Some(100_000));
    assert_eq!(profile.spacing_nm, 100_000);
    assert_eq!(profile.drill_min_nm, 150_000);
    assert_eq!(profile.drill_max_nm, 6_300_000);
    assert_eq!(profile.annular_nm, 180_000);
    assert_eq!(profile.copper_to_edge_nm, 200_000);
    assert_eq!(profile.scored_edge_clearance_nm, 400_000);
    assert_eq!(profile.hole_spacing_nm, 200_000);
    assert_eq!(profile.via_min_nm, 150_000);
    assert_eq!(
        profile.via_max_nm, 0,
        "no maximum via diameter is published"
    );
    assert_eq!(profile.pth_clearance_inner_nm, 300_000);
    assert_eq!(profile.npth_clearance_nm, 200_000);
    assert_eq!(profile.mask_expansion_min_nm, 0);
    assert_eq!(profile.mask_web_nm, 100_000);
    assert_eq!(profile.mask_trace_clearance_nm, 90_000);
    assert_eq!(profile.silkscreen_width_nm, 150_000);
    assert_eq!(profile.silkscreen_clearance_nm, 150_000);
    assert_eq!(
        profile.aspect_max, 0.0,
        "the rigid sheet publishes no aspect ratio"
    );
    assert_eq!(
        profile.source_text("drill_max_nm"),
        "template jlcpcb, rigid, level basic, foil 35 µm"
    );
}

#[test]
fn the_jlcpcb_rigid_two_ounce_column_is_used() {
    let profile =
        crate::tests::jlcpcb_template().create_profile("mine", "Mine", crate::Level::Basic, 70, 2);
    assert_eq!(profile.trace_width_nm, 160_000);
    assert_eq!(profile.spacing_nm, 160_000);
    assert_eq!(profile.annular_nm, 254_000);
    assert_eq!(profile.mask_web_nm, 200_000);
}

#[test]
fn the_jlcpcb_hdi_profile_has_the_laser_column() {
    let template = crate::tests::named_template("jlcpcb-hdi");
    let profile = template.create_profile("mine", "Mine", crate::Level::Basic, 35, 2);
    assert_eq!(profile.trace_width_nm, 76_200, "3 mil");
    assert_eq!(profile.spacing_nm, 76_200);
    assert_eq!(profile.drill_min_nm, 75_000, "laser blind via");
    assert_eq!(profile.via_min_nm, 75_000);
    assert_eq!(profile.annular_nm, 75_000);
    assert_eq!(profile.hole_spacing_nm, 130_000);
    assert_eq!(profile.pth_clearance_inner_nm, 150_000);
    assert!((profile.aspect_max - 16.0).abs() < f32::EPSILON);
    assert_eq!(
        profile.mask_web_nm, 0,
        "the HDI table publishes no mask web"
    );
    assert_eq!(
        profile.source_text("trace_width_nm"),
        "template jlcpcb-hdi, hdi, level basic, foil 35 µm"
    );
}

#[test]
fn the_jlcpcb_flex_profile_follows_the_copper_weight() {
    let template = crate::tests::named_template("jlcpcb-flex");
    for (foil, expected) in [(12, 76_200), (18, 88_900), (35, 101_600)] {
        let profile = template.create_profile("mine", "Mine", crate::Level::Basic, foil, 2);
        assert_eq!(profile.trace_width_nm, expected, "{foil} um");
        assert_eq!(profile.spacing_nm, expected, "{foil} um");
        assert_eq!(profile.copper_to_edge_nm, 300_000);
        assert_eq!(profile.mask_expansion_min_nm, 100_000);
        assert_eq!(profile.mask_trace_clearance_nm, 150_000);
        assert_eq!(profile.mask_web_nm, 500_000);
        assert_eq!(profile.drill_max_nm, 6_500_000);
        assert_eq!(profile.via_min_nm, 300_000);
        assert_eq!(profile.annular_nm, 180_000);
    }
}

#[test]
fn the_rezonit_flex_profile_has_the_columns_it_publishes() {
    let template = crate::tests::named_template("rezonit-flex");
    let basic = template.create_profile("mine", "Mine", crate::Level::Basic, 18, 2);
    assert_eq!(basic.trace_width_nm, 100_000);
    assert_eq!(basic.drill_min_nm, 200_000);
    assert_eq!(basic.via_min_nm, 300_000);

    let extreme = template.create_profile("mine", "Mine", crate::Level::Extreme, 35, 2);
    assert_eq!(extreme.trace_width_nm, 125_000);
    assert_eq!(extreme.drill_min_nm, 100_000);
    assert_eq!(extreme.via_min_nm, 100_000);
    assert_eq!(extreme.via_max_nm, 500_000);
    assert!((extreme.aspect_max - 15.0).abs() < f32::EPSILON);

    let empty = template.create_profile("mine", "Mine", crate::Level::Advanced, 18, 2);
    assert_eq!(
        empty.trace_width_nm, 0,
        "the advanced column is a dash, not a value"
    );
    assert_eq!(
        empty.via_min_nm, 200_000,
        "the advanced via diameter is published"
    );
    assert!(!empty.sources.contains_key("trace_width_nm"));
}

#[test]
fn the_18_um_advanced_profile_has_the_other_column() {
    let profile = crate::tests::example_template().create_profile(
        "mine",
        "Mine",
        crate::Level::Advanced,
        18,
        2,
    );
    assert_eq!(profile.trace_width_nm, 100_000);
    assert_eq!(profile.spacing_nm, 100_000);
    assert_eq!(profile.drill_min_nm, 200_000);
    assert_eq!(profile.annular_nm, 150_000);
    assert_eq!(profile.via_min_nm, 200_000);
    assert_eq!(profile.npth_clearance_nm, 200_000);
    assert!((profile.aspect_max - 10.0).abs() < f32::EPSILON);
    assert_eq!(profile.mask_trace_clearance_nm, 75_000);
    assert_eq!(profile.mask_web_nm, 100_000);
}

#[test]
fn the_template_level_sets_the_wizard_ipc_class() {
    use crate::Level;
    assert_eq!(Level::Basic.default_ipc_class(), 2);
    assert_eq!(Level::Advanced.default_ipc_class(), 2);
    assert_eq!(Level::Extreme.default_ipc_class(), 3);

    let profile =
        crate::tests::example_template().create_profile("mine", "Mine", Level::Extreme, 35, 1);
    assert_eq!(profile.ipc_class, 1, "the user's override is stored");
}

#[test]
fn every_mapped_field_records_its_template_level_and_foil() {
    let profile =
        crate::tests::example_template().create_profile("mine", "Mine", crate::Level::Basic, 35, 2);
    let source = profile.sources.get("trace_width_nm").expect("a source");
    match source {
        crate::ValueSource::Template {
            template,
            board_type,
            level,
            foil_um,
        } => {
            assert_eq!(template, "rezonit");
            assert_eq!(*board_type, Some(crate::BoardType::Rigid));
            assert_eq!(level, "basic");
            assert_eq!(*foil_um, Some(35));
        }
        crate::ValueSource::Manual => panic!("a created value is not manual"),
        crate::ValueSource::Ipc { .. } => panic!("a template row is not IPC-sourced"),
        crate::ValueSource::Guideline { .. } => panic!("a template row is not a guideline"),
    }
    assert!(
        !profile.sources.contains_key("silk_text_height_nm"),
        "a field without a rule has no source"
    );
    assert!(matches!(
        profile.sources.get("paste_area_ratio_min"),
        Some(crate::ValueSource::Ipc { class: 2, .. })
    ));
}

#[test]
fn a_missing_foil_value_stays_unset_and_a_generic_row_is_the_fallback() {
    let mut template = crate::tests::example_template();
    {
        let row = template
            .rows
            .iter_mut()
            .find(|row| row.parameter == "trace_width")
            .expect("the trace row");
        row.values.retain(|values| values.foil_um != Some(35));
    }
    assert_eq!(template.value("trace_width", crate::Level::Basic, 35), None);
    let row = template
        .rows
        .iter_mut()
        .find(|row| row.parameter == "trace_width")
        .expect("the trace row");
    row.values.push(crate::FoilValues {
        foil_um: None,
        levels: [Some(0.9), Some(0.8), Some(0.7)],
    });
    assert_eq!(
        template.value("trace_width", crate::Level::Basic, 35),
        Some(0.9),
        "a row without a foil covers the foil the table omits"
    );
}

fn ncab_template() -> crate::Template {
    let mut rows = Vec::new();
    for (parameter, label, levels) in [
        (
            "microvia_capture_min",
            "Capture land",
            [0.325, 0.250, 0.250],
        ),
        ("microvia_target_min", "Target land", [0.300, 0.250, 0.250]),
        (
            "microvia_diameter_min",
            "Min diameter",
            [0.080, 0.080, 0.080],
        ),
        (
            "microvia_diameter_max",
            "Max diameter",
            [0.100, 0.100, 0.100],
        ),
    ] {
        rows.push(crate::TemplateRow {
            parameter: parameter.to_owned(),
            label: label.to_owned(),
            unit: "mm".to_owned(),
            note: String::new(),
            values: vec![crate::FoilValues {
                foil_um: None,
                levels: levels.map(Some),
            }],
        });
    }
    crate::Template {
        id: "ncab".to_owned(),
        name: "NCAB".to_owned(),
        source: "https://www.ncabgroup.com/microvias".to_owned(),
        retrieved: "2026-11-28".to_owned(),
        note: String::new(),
        level_note: String::new(),
        board_type: None,
        notes: String::new(),
        rows,
    }
}

#[test]
fn a_template_land_records_ncab_and_a_hand_edit_records_manual() {
    let profile = ncab_template().create_profile("mine", "Mine", crate::Level::Basic, 35, 2);
    assert_eq!(profile.microvia_capture_min_nm, 325_000);
    assert_eq!(profile.microvia_target_min_nm, 300_000);
    assert_eq!(profile.microvia_diameter_min_nm, 80_000);
    assert_eq!(profile.microvia_diameter_max_nm, 100_000);
    assert_eq!(
        profile.source_text("microvia_capture_min_nm"),
        "NCAB, class 2"
    );

    let mut edited = profile;
    edited.microvia_capture_min_nm = 300_000;
    edited.sources.insert(
        "microvia_capture_min_nm".to_owned(),
        crate::ValueSource::Manual,
    );
    assert_eq!(edited.source_text("microvia_capture_min_nm"), "manual");
}

#[test]
fn an_empty_profile_checks_nothing() {
    let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(20_000_000), Nm::ZERO),
            Point::new(Nm::new(20_000_000), Nm::new(20_000_000)),
            Point::new(Nm::ZERO, Nm::new(20_000_000)),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(outline);
    let profile = Profile::empty("empty", "Empty");
    assert!(!profile.checks_anything());
    let report = run(&board, &profile);
    assert!(report.findings.is_empty(), "{:?}", report.findings);
}

#[test]
fn filling_an_empty_profile_writes_the_published_values_and_keeps_its_identity() {
    let template = crate::tests::example_template();
    let mut profile = crate::Profile::empty("custom-1", "Mine");
    let report = template.fill_profile(&mut profile, crate::Level::Basic, 35);
    assert!(report.filled > 0, "nothing was filled");
    assert_eq!(report.manual_kept, 0);
    assert_eq!(profile.trace_width_nm, 200_000);
    assert_eq!(profile.annular_nm, 200_000);
    assert_eq!(profile.id, "custom-1");
    assert_eq!(profile.name, "Mine");
    assert!(matches!(
        profile.sources.get("trace_width_nm"),
        Some(crate::ValueSource::Template { template, level, foil_um, .. })
            if template == "rezonit" && level == "basic" && *foil_um == Some(35)
    ));
}

#[test]
fn filling_keeps_two_manual_values_and_reports_them() {
    let template = crate::tests::example_template();
    let mut profile = crate::Profile::empty("custom-1", "Mine");
    profile.trace_width_nm = 123_000;
    profile
        .sources
        .insert("trace_width_nm".to_owned(), crate::ValueSource::Manual);
    profile.spacing_nm = 456_000;
    profile
        .sources
        .insert("spacing_nm".to_owned(), crate::ValueSource::Manual);
    let report = template.fill_profile(&mut profile, crate::Level::Basic, 35);
    assert_eq!(
        profile.trace_width_nm, 123_000,
        "a manual value was replaced"
    );
    assert_eq!(profile.spacing_nm, 456_000, "a manual value was replaced");
    assert_eq!(report.manual_kept, 2);
    assert!(report.filled > 0);
    assert_eq!(profile.annular_nm, 200_000, "an unset row stayed unset");
}

#[test]
fn a_second_fill_rewrites_only_the_templated_values() {
    let template = crate::tests::example_template();
    let mut profile = crate::Profile::empty("custom-1", "Mine");
    template.fill_profile(&mut profile, crate::Level::Basic, 35);
    assert_eq!(profile.trace_width_nm, 200_000);
    profile.mask_web_nm = 111_111;
    profile
        .sources
        .insert("mask_web_nm".to_owned(), crate::ValueSource::Manual);
    let report = template.fill_profile(&mut profile, crate::Level::Advanced, 35);
    assert_eq!(
        profile.trace_width_nm, 150_000,
        "a templated value did not move"
    );
    assert_eq!(
        profile.mask_web_nm, 111_111,
        "the manual value was replaced"
    );
    assert_eq!(report.manual_kept, 1);
    assert!(matches!(
        profile.sources.get("trace_width_nm"),
        Some(crate::ValueSource::Template { level, .. }) if level == "advanced"
    ));
}
