//! Template and creation tests.

use super::*;
use etcharion_model::{Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};

#[test]
fn the_35_um_basic_profile_has_the_published_values() {
    let profile =
        crate::Template::rezonit().create_profile("mine", "Mine", crate::Level::Basic, 35, 2);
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
    let profile =
        crate::Template::rezonit().create_profile("mine", "Mine", crate::Level::Advanced, 18, 2);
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

    let profile = crate::Template::rezonit().create_profile("mine", "Mine", Level::Extreme, 35, 1);
    assert_eq!(profile.ipc_class, 1, "the user's override is stored");
}

#[test]
fn every_mapped_field_records_its_template_level_and_foil() {
    let profile =
        crate::Template::rezonit().create_profile("mine", "Mine", crate::Level::Basic, 35, 2);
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
    let mut template = crate::Template::rezonit();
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
