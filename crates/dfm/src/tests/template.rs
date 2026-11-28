//! Template and creation tests.

use super::*;
use etcharion_model::{Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};

#[test]
fn no_template_is_available_without_a_file() {
    let missing = std::env::temp_dir().join(format!(
        "etcharion-template-missing-{}.json",
        std::process::id()
    ));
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
        "https://www.rezonit.ru/directory/tekhnologicheskie-osobennosti-proizvodstva/"
    );
    assert_eq!(template.retrieved, "2026-11-26");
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
            level,
            foil_um,
        } => {
            assert_eq!(template, "rezonit");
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
