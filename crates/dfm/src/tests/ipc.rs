//! IPC fallbacks, provenance and the report header.

use super::*;
use etcharion_model::{Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};

fn outline_board() -> Board {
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
    board
}

#[test]
fn every_class_fills_the_cited_ratios_and_records_the_edition() {
    for class in 1..=3 {
        let profile = crate::tests::example_template().create_profile(
            "mine",
            "Mine",
            crate::Level::Basic,
            35,
            class,
        );
        assert!((profile.paste_area_ratio_min - 0.66).abs() < f32::EPSILON);
        assert!((profile.microvia_aspect_max - 0.75).abs() < f32::EPSILON);
        for (field, standard, note) in [
            ("paste_area_ratio_min", "IPC-7525B", "area ratio"),
            ("microvia_aspect_max", "IPC-2226A", "aspect ratio"),
        ] {
            match profile.sources.get(field) {
                Some(crate::ValueSource::Ipc {
                    standard: filled,
                    class: filled_class,
                    note: filled_note,
                }) => {
                    assert_eq!(filled, standard);
                    assert_eq!(filled_note, note);
                    assert_eq!(*filled_class, class);
                }
                other => panic!("expected an IPC source for {field}, got {other:?}"),
            }
        }
    }
}

#[test]
fn class_three_adds_the_annular_floor_only_when_the_template_is_silent() {
    // A template profile keeps its larger annular ring.
    let template =
        crate::tests::example_template().create_profile("mine", "Mine", crate::Level::Basic, 35, 3);
    assert_eq!(template.annular_nm, 200_000);
    assert!(!matches!(
        template.sources.get("annular_nm"),
        Some(crate::ValueSource::Ipc { .. })
    ));

    // An empty profile at class 3 gets the IPC-6012 floor.
    let mut empty = Profile::empty("mine", "Mine");
    empty.ipc_class = 3;
    empty.apply_ipc();
    assert_eq!(empty.annular_nm, 50_000);
    assert_eq!(empty.annular_multilayer_nm, Some(25_000));
    let text = empty.source_text("annular_nm");
    assert!(text.contains("IPC-6012"), "{text}");
    assert!(text.contains("external"), "{text}");
    assert!(text.contains("secondary"), "{text}");
}

#[test]
fn the_dielectric_floor_is_filled_from_the_class_and_stays_secondary() {
    for class in 1..=3 {
        let mut profile = Profile::empty("mine", "Mine");
        profile.ipc_class = class;
        profile.apply_ipc();
        if class == 1 {
            assert_eq!(profile.dielectric_min_nm, 0);
            assert!(!profile.sources.contains_key("dielectric_min_nm"));
        } else {
            assert_eq!(profile.dielectric_min_nm, 65_000);
            let text = profile.source_text("dielectric_min_nm");
            assert!(text.contains("IPC-6012F"), "{text}");
            assert!(text.contains("secondary"), "{text}");
            assert!(text.contains(&format!("class {class}")), "{text}");
        }
    }
}

#[test]
fn changing_the_class_rewrites_the_ipc_value_and_leaves_manual_ones() {
    let mut profile =
        crate::tests::example_template().create_profile("mine", "Mine", crate::Level::Basic, 35, 2);
    profile.paste_area_ratio_min = 0.5;
    profile.ipc_class = 3;
    profile.refill_ipc();
    assert!((profile.paste_area_ratio_min - 0.66).abs() < f32::EPSILON);
    assert!(matches!(
        profile.sources.get("paste_area_ratio_min"),
        Some(crate::ValueSource::Ipc { class: 3, .. })
    ));

    profile.paste_area_ratio_min = 0.4;
    profile.sources.insert(
        "paste_area_ratio_min".to_owned(),
        crate::ValueSource::Manual,
    );
    profile.ipc_class = 1;
    profile.refill_ipc();
    assert!((profile.paste_area_ratio_min - 0.4).abs() < f32::EPSILON);
    assert_eq!(
        profile.sources.get("paste_area_ratio_min"),
        Some(&crate::ValueSource::Manual)
    );
}

#[test]
fn leaving_class_three_clears_the_ipc_annular_floor() {
    let mut profile = Profile::empty("mine", "Mine");
    profile.ipc_class = 3;
    profile.apply_ipc();
    assert_eq!(profile.annular_nm, 50_000);
    profile.ipc_class = 2;
    profile.refill_ipc();
    assert_eq!(profile.annular_nm, 0, "class 2 has no cited floor");
    assert!(!profile.sources.contains_key("annular_nm"));
}

#[test]
fn an_unset_field_stays_unset_when_the_class_changes() {
    let mut profile = Profile::empty("mine", "Mine");
    profile.paste_area_ratio_min = 0.0;
    profile.ipc_class = 3;
    profile.refill_ipc();
    assert_eq!(profile.paste_area_ratio_min, 0.0);
    assert!(!profile.sources.contains_key("paste_area_ratio_min"));
}

#[test]
fn the_report_header_names_the_template_the_level_and_the_class() {
    let profile = crate::tests::example_template().create_profile(
        "mine",
        "Mine",
        crate::Level::Advanced,
        35,
        2,
    );
    let report = run(&outline_board(), &profile);
    assert_eq!(report.ipc_class, 2);
    assert_eq!(report.level.as_deref(), Some("advanced"));
    assert_eq!(report.foil_um, Some(35));
    assert!(report.template.is_some());
    let text = report.to_markdown();
    assert!(text.contains("level advanced"), "{text}");
    assert!(text.contains("foil 35 µm"), "{text}");
    assert!(text.contains("IPC class: 2"), "{text}");
}

#[test]
fn an_empty_profile_reports_every_unset_field_instead_of_passing() {
    let profile = Profile::empty("empty", "Empty");
    let unchecked = profile.not_checked();
    assert!(unchecked.contains(&("via_min_nm", NotChecked::Unset)));
    assert!(unchecked.contains(&("board_min_nm", NotChecked::Fabricator)));
    assert!(unchecked.contains(&("silk_text_height_nm", NotChecked::NoTextMetrics)));
    assert!(unchecked.contains(&("paste_wall_nm", NotChecked::RatioNotWall)));
}

#[test]
fn a_checked_field_is_not_in_the_unchecked_list() {
    let mut profile = Profile::empty("mine", "Mine");
    profile.via_min_nm = 100_000;
    assert!(
        !profile
            .not_checked()
            .iter()
            .any(|item| item.0 == "via_min_nm")
    );
}
