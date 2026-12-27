//! The settings file a load could not use; it is kept, never overwritten.

use super::tests::current_ribbons;
use super::*;

#[test]
fn a_broken_layout_is_kept_before_the_defaults_are_written() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    let broken = "{ this is not a layout";
    std::fs::write(&path, broken).unwrap();

    let loaded = Layout::load_from(Some(&path), &Privacy::default());
    let note = loaded
        .load_note
        .clone()
        .expect("the broken file is reported");
    assert!(note.moved, "the broken file was not set aside");
    assert!(
        note.kept
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("layout.json.broken-"),
        "wrong backup name: {}",
        note.kept.display()
    );
    assert!(note.kept.exists(), "the old file is gone");
    assert_eq!(
        std::fs::read_to_string(&note.kept).unwrap(),
        broken,
        "the old contents changed"
    );
    assert!(
        path.exists(),
        "the defaults were not written after the old file was safe"
    );
    let localizer = crate::test_support::english();
    let text = note.text(&localizer);
    assert!(text.contains("could not be read"), "{text}");
    assert!(
        text.contains(&note.kept.display().to_string()),
        "the window does not say where the old file went: {text}"
    );

    let mut cleared = loaded;
    cleared.load_note = None;
    assert_eq!(cleared, Layout::default());
}

#[test]
fn an_older_layout_is_kept_and_the_defaults_say_so() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    let old = Layout {
        version: 0,
        theme: "light".to_owned(),
        ..Layout::default()
    };
    let text = serde_json::to_string(&old).unwrap();
    std::fs::write(&path, &text).unwrap();

    let loaded = Layout::load_from(Some(&path), &Privacy::default());
    let note = loaded
        .load_note
        .clone()
        .expect("the old version is reported");
    assert!(note.moved, "the old file was not set aside");
    assert_eq!(
        note.reason,
        crate::layout_io::LayoutLoadReason::OldVersion(0),
        "the note does not say which version"
    );
    assert!(note.kept.exists());
    assert_eq!(std::fs::read_to_string(&note.kept).unwrap(), text);
    let mut cleared = loaded;
    cleared.load_note = None;
    assert_eq!(cleared, Layout::default());
}

#[test]
fn a_hand_arranged_ribbon_survives_a_restart_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    let mut layout = Layout::default();
    current_ribbons(&mut layout);
    assert!(crate::ribbon::move_to(&mut layout, Mode::Dfm, 0, 4));
    assert!(crate::ribbon::insert_separator(
        &mut layout,
        Mode::Dfm,
        Some(1)
    ));
    let hand = crate::ribbon::order(&layout, Mode::Dfm);
    layout.save_to(&path).unwrap();

    let back = Layout::load_from(Some(&path), &Privacy::default());
    assert_eq!(
        crate::ribbon::order(&back, Mode::Dfm),
        hand,
        "the hand-arranged order changed across a restart"
    );
    assert_eq!(
        serde_json::to_string(&back.ribbons).unwrap(),
        serde_json::to_string(&layout.ribbons).unwrap(),
        "the stored ribbon map changed across a restart"
    );
}

#[test]
fn a_refused_automatic_save_is_reported_and_keeps_the_persisted_copy() {
    let dir = tempfile::tempdir().unwrap();
    // A path under a regular file: `create_dir_all` refuses it, so the write
    // fails without relying on a read-only folder, which root would bypass.
    let blocker = dir.path().join("blocked");
    std::fs::write(&blocker, "not a folder").unwrap();
    let path = blocker.join("layout.json");
    let mut layout = Layout::default();
    layout.left.width = 512.0;
    let mut persisted = Layout::default();

    let error = crate::layout_io::save_automatically(&layout, &mut persisted, Some(&path))
        .expect_err("a path under a file cannot be written");

    assert!(
        error.contains("blocked"),
        "the reason names the path: {error}"
    );
    assert_eq!(
        persisted,
        Layout::default(),
        "a refused write must not claim the change is on disk"
    );
}

#[test]
fn a_written_automatic_save_moves_the_persisted_copy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    let mut layout = Layout::default();
    layout.left.width = 300.0;
    let mut persisted = Layout::default();

    crate::layout_io::save_automatically(&layout, &mut persisted, Some(&path))
        .expect("the folder is writable");

    assert_eq!(
        persisted, layout,
        "a written save is the new persisted copy"
    );
    assert_eq!(
        Layout::load_from(Some(&path), &Privacy::default())
            .left
            .width,
        300.0,
        "the written copy is on disk"
    );
}

#[test]
fn a_missing_configuration_folder_is_not_a_failed_save() {
    let mut layout = Layout::default();
    layout.left.width = 300.0;
    let mut persisted = Layout::default();
    crate::layout_io::save_automatically(&layout, &mut persisted, None)
        .expect("nowhere to write is not a refusal");
    assert_eq!(persisted, layout);
}

#[test]
fn a_save_keeps_the_generation_before_it_beside_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    let mut first = Layout::default();
    first.left.width = 512.0;
    first.right.width = 288.0;
    first.save_to(&path).unwrap();

    let mut second = Layout::default();
    second.left.width = 300.0;
    second.save_to(&path).unwrap();

    let kept = crate::layout_io::previous_path(&path);
    assert!(kept.exists(), "the previous settings were not kept");
    let back = Layout::load_from(Some(&kept), &Privacy::default());
    assert_eq!(
        back.left.width, 512.0,
        "the kept file is not the generation before the save"
    );
    assert_eq!(back.right.width, 288.0, "the kept file lost the other side");
    let current = Layout::load_from(Some(&path), &Privacy::default());
    assert_eq!(
        current.left.width, 300.0,
        "the new settings were not written"
    );
}

#[test]
fn a_legacy_grid_origin_is_read_once_and_never_written() {
    let layout: Layout = serde_json::from_value(serde_json::json!({ "origin_mm": [12.0, 34.0] }))
        .expect("an old layout still opens");
    assert_eq!(layout.origin_mm, [12.0, 34.0]);
    let written = serde_json::to_value(&layout).expect("the layout is written");
    assert!(
        written.get("origin_mm").is_none(),
        "the field is not saved again"
    );
}

#[test]
fn a_stored_stencil_ribbon_loses_the_second_fiducial_tool_once() {
    // A file written before the field existed opens with the flag clear.
    let mut layout = Layout {
        ribbon_fiducial_merged: false,
        ..Layout::default()
    };
    layout.ribbons.insert(
        Mode::Stencil,
        RibbonArrangement {
            order: vec![
                "collect_fiducials".to_owned(),
                "fiducial_layer".to_owned(),
                "stencil_aperture".to_owned(),
            ],
            hidden: Vec::new(),
        },
    );
    assert!(merge_fiducial(&mut layout));
    let stencil = &layout.ribbons[&Mode::Stencil];
    assert_eq!(stencil.order, ["collect_fiducials", "stencil_aperture"]);
    assert!(stencil.hidden.iter().any(|key| key == "fiducial_layer"));
    assert!(
        !merge_fiducial(&mut layout),
        "the merge ran a second time on a re-added entry"
    );
    assert_eq!(
        layout.ribbons[&Mode::Stencil].order,
        ["collect_fiducials", "stencil_aperture"],
        "a deliberate re-add survives the next load"
    );
}

#[test]
fn export_options_survive_a_restart_and_a_file_without_them_opens_on_the_pinned_bytes() {
    let layout = Layout {
        export_options: crate::ExportOptions {
            gerber_names: crate::GerberNames::Protel,
            x2_attributes: false,
            gerber_units: crate::ExportUnits::Mil,
            gerber_precision: crate::GerberPrecision::Four,
            drill_units: crate::ExportUnits::Mil,
            drill_zeros: crate::DrillZeros::Leading,
            drill_format: crate::DrillFormat::TwoFour,
            drill_files: crate::DrillFiles::Single,
            drill_slots: crate::DrillSlots::G85,
            dxf_units: crate::ExportUnits::Mil,
        },
        ..Layout::default()
    };
    let text = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&text).unwrap();
    assert_eq!(back.export_options, layout.export_options);
    assert_eq!(back.export_options.gerber_units, crate::ExportUnits::Mil);

    // A layout written before the key existed opens on the bytes the writers
    // produced then: as-imported names, attributes on, millimetres, decimal
    // zeros, one file per drill layer and routed slots.
    let mut value = serde_json::to_value(Layout::default()).unwrap();
    value.as_object_mut().unwrap().remove("export_options");
    let old: Layout = serde_json::from_value(value).unwrap();
    let defaults = crate::ExportOptions::default();
    assert_eq!(old.export_options, defaults);
    assert_eq!(defaults.gerber_names, crate::GerberNames::AsIs);
    assert!(defaults.x2_attributes);
    assert_eq!(defaults.gerber_units, crate::ExportUnits::Mm);
    assert_eq!(defaults.gerber_precision, crate::GerberPrecision::Six);
    assert_eq!(defaults.drill_units, crate::ExportUnits::Mm);
    assert_eq!(defaults.drill_zeros, crate::DrillZeros::Decimal);
    assert_eq!(defaults.drill_format, crate::DrillFormat::Auto);
    assert_eq!(defaults.drill_files, crate::DrillFiles::Separate);
    assert_eq!(defaults.drill_slots, crate::DrillSlots::Routed);
    assert_eq!(defaults.dxf_units, crate::ExportUnits::Mm);

    // The stored names are the ones the file carries.
    let stored = serde_json::to_value(defaults).unwrap();
    assert_eq!(stored["gerber_names"], "as_is");
    assert_eq!(stored["gerber_units"], "mm");
    assert_eq!(stored["gerber_precision"], "six");
    assert_eq!(stored["drill_zeros"], "decimal");
    assert_eq!(stored["drill_format"], "auto");
    assert_eq!(stored["drill_files"], "separate");
    assert_eq!(stored["drill_slots"], "routed");
    assert_eq!(stored["dxf_units"], "mm");
}

#[test]
fn a_layout_without_canvas_quality_opens_native_and_multisampled() {
    let layout = Layout::default();
    let mut json = serde_json::to_value(&layout).unwrap();
    let object = json.as_object_mut().unwrap();
    object.remove("render_scale");
    object.remove("msaa_samples");
    let back: Layout = serde_json::from_value(json).unwrap();
    assert!((back.render_scale - 1.0).abs() < f32::EPSILON);
    assert_eq!(back.msaa_samples, 4);
}

#[test]
fn the_icon_step_defaults_to_normal_and_clamps_to_its_range() {
    let mut json = serde_json::to_value(Layout::default()).unwrap();
    json.as_object_mut().unwrap().remove("icon_scale");
    let back: Layout = serde_json::from_value(json).unwrap();
    assert!(
        (back.icon_scale - 1.0).abs() < f32::EPSILON,
        "a layout without the step did not open on Normal"
    );

    let dir = tempfile::tempdir().unwrap();
    for (stored, expected) in [(0.1_f32, ICON_SCALES[0]), (9.0, ICON_SCALES[2])] {
        let layout = Layout {
            icon_scale: stored,
            ..Layout::default()
        };
        let path = dir.path().join(format!("layout-{stored}.json"));
        layout.save_to(&path).unwrap();
        let back = Layout::load_from(Some(&path), &Privacy::default());
        assert!(
            (back.icon_scale - expected).abs() < 0.01,
            "a stored {stored} opened on {}, not {expected}",
            back.icon_scale
        );
    }
}

#[test]
fn an_install_keeps_a_compatible_layout_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    let layout = Layout {
        theme: "light".to_owned(),
        ..Layout::default()
    };
    layout.save_to(&path).unwrap();
    let before = std::fs::read_to_string(&path).unwrap();
    assert_eq!(Layout::adopt_installed_at(&path).unwrap(), "kept");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn an_install_replaces_old_broken_and_future_layouts_with_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let old = Layout {
        version: 0,
        theme: "light".to_owned(),
        ..Layout::default()
    };
    let future = Layout {
        version: u32::MAX,
        theme: "light".to_owned(),
        ..Layout::default()
    };
    for (name, text) in [
        ("old", serde_json::to_string(&old).unwrap()),
        ("broken", "{ this is not a layout".to_owned()),
        ("future", serde_json::to_string(&future).unwrap()),
    ] {
        let path = dir.path().join(format!("{name}.json"));
        let kept = crate::layout_io::previous_path(&path);
        std::fs::write(&path, &text).unwrap();
        std::fs::write(&kept, "stale previous copy").unwrap();
        assert_eq!(
            Layout::adopt_installed_at(&path).unwrap(),
            "reset",
            "{name} was not replaced"
        );
        assert!(!kept.exists(), "{name} left its previous copy behind");
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            Layout::from_json(&text).unwrap(),
            Layout::default(),
            "{name} did not become defaults"
        );
        assert!(!text.contains("light"));
    }
}

#[test]
fn update_preferences_survive_a_restart_and_default_off() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    let fresh = Layout::default();
    assert!(!fresh.check_updates);
    assert!(fresh.seen_update.is_empty());
    let mut layout = fresh;
    layout.check_updates = true;
    layout.seen_update = "0.1.2-0101".to_owned();
    layout.save_to(&path).unwrap();
    let back = Layout::load_from(Some(&path), &Privacy::default());
    assert!(back.check_updates);
    assert_eq!(back.seen_update, "0.1.2-0101");

    let mut value = serde_json::to_value(Layout::default()).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("check_updates");
    object.remove("seen_update");
    let old: Layout = serde_json::from_value(value).unwrap();
    assert!(
        !old.check_updates,
        "an old layout opts into no network check"
    );
    assert!(old.seen_update.is_empty());
}

#[test]
fn an_install_writes_defaults_when_no_layout_exists() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    assert_eq!(Layout::adopt_installed_at(&path).unwrap(), "defaults");
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(Layout::from_json(&text).unwrap(), Layout::default());
}
