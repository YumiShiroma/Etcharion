//! Tests for the layout file: geometry, defaults and what survives a restart.
use super::*;

#[test]
fn the_visible_rect_excludes_the_chrome() {
    let layout = Layout::default();
    let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
    let visible = layout.visible_rect(screen);
    assert_eq!(visible.min.x, LEFT_WIDTH + 2.0 * CHROME_MARGIN);
    assert_eq!(
        visible.min.y,
        CHROME_MARGIN + layout.topbar_h + CHROME_GAP + layout.toolbar_band_h() + CHROME_GAP
    );
    assert_eq!(visible.max.x, 1600.0 - (RIGHT_WIDTH + 2.0 * CHROME_MARGIN));
    assert_eq!(visible.max.y, 900.0 - 12.0);
}
#[test]
fn a_mode_without_a_ribbon_gets_its_band_back() {
    let layout = Layout::default();
    let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
    let without = layout.visible_rect_with(screen, false, false);
    assert_eq!(without.min.y, CHROME_MARGIN + layout.topbar_h + CHROME_GAP);
    assert_eq!(
        layout.visible_rect(screen).min.y - without.min.y,
        layout.toolbar_band_h() + CHROME_GAP
    );
}

#[test]
fn the_tool_strip_band_appears_only_with_a_tool_and_keeps_the_stage_put() {
    let layout = Layout::default();
    let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
    let bare = layout.visible_rect(screen);
    assert_eq!(layout.visible_rect_with(screen, true, false), bare);
    assert_eq!(layout.strip_band(false), 0.0);
    assert_eq!(layout.strip_band(true), layout.strip_h + CHROME_GAP);

    let armed = layout.visible_rect_with(screen, true, true);
    assert_eq!(
        armed.height(),
        bare.height() - layout.strip_h - CHROME_GAP,
        "arming a tool reserves the strip's band instead of drawing over the board"
    );
    // A mode with no ribbon has no strip above it either.
    assert_eq!(
        layout.visible_rect_with(screen, false, true),
        layout.visible_rect_with(screen, false, false)
    );
}

#[test]
fn a_card_hangs_at_the_bottom_centre_of_the_stage() {
    let stage = egui::Rect::from_min_max(egui::pos2(324.0, 100.0), egui::pos2(1240.0, 888.0));
    let card = card_rect(stage, egui::vec2(260.0, 90.0), CARD_MARGIN);
    assert_eq!(card.center().x, stage.center().x);
    assert_eq!(card.max.y, stage.max.y - CARD_MARGIN);
    assert!(card.min.y >= stage.min.y + CARD_MARGIN);
    assert!(card.min.x >= stage.min.x && card.max.x <= stage.max.x);
}

#[test]
fn a_narrow_stage_keeps_the_card_inside() {
    let stage = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(200.0, 400.0));
    let card = card_rect(stage, egui::vec2(160.0, 60.0), CARD_MARGIN);
    assert_eq!(card.min.x, stage.min.x + CARD_MARGIN);
    assert!(card.max.x <= stage.max.x);
}

#[test]
fn a_card_taller_than_the_stage_stops_above_the_hint_line() {
    let stage = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(800.0, 300.0));
    let card = card_rect(stage, egui::vec2(260.0, 420.0), CARD_MARGIN);
    assert_eq!(card.max.y, stage.max.y - CARD_MARGIN);
    assert!(card.min.y < stage.min.y);
}

#[test]
fn the_hud_hangs_at_the_stage_top_left() {
    let stage = egui::Rect::from_min_max(egui::pos2(324.0, 118.0), egui::pos2(1240.0, 888.0));
    let hud = hud_rect(stage, HUD_SIZE, CHROME_GAP);
    assert_eq!(hud.min, stage.min + egui::vec2(CHROME_GAP, CHROME_GAP));
    assert_eq!(hud.size(), HUD_SIZE);
}

#[test]
fn a_stage_narrower_than_the_hud_keeps_it_inside() {
    let stage = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(200.0, 400.0));
    let hud = hud_rect(stage, HUD_SIZE, CHROME_GAP);
    assert!(hud.min.x >= stage.min.x && hud.max.x <= stage.max.x);
    assert!(hud.width() < HUD_SIZE.x, "the box shrinks to the stage");
}

#[test]
fn a_stage_shorter_than_the_hud_stops_above_the_bottom() {
    let stage = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(800.0, 60.0));
    let hud = hud_rect(stage, HUD_SIZE, CHROME_GAP);
    assert!(
        hud.max.y <= stage.max.y,
        "the hud does not cross the bottom"
    );
    assert!(hud.min.y >= stage.min.y);
}

#[test]
fn the_frame_line_grows_the_hud_by_one_text_line() {
    let stage = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
    let four = hud_rect(stage, HUD_SIZE, CHROME_GAP);
    let three = hud_rect(stage, HUD_SIZE - egui::vec2(0.0, HUD_LINE), CHROME_GAP);
    assert_eq!(four.height() - three.height(), HUD_LINE);
    assert_eq!(HUD_SIZE.y, 88.0);
}

#[test]
fn a_collapsed_side_gives_its_space_back() {
    let mut layout = Layout::default();
    layout.left.collapsed = true;
    let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
    assert_eq!(layout.visible_rect(screen).min.x, 12.0);
}

#[test]
fn a_side_width_is_clamped_to_the_splitter_range() {
    let mut side = Side {
        width: 900.0,
        ..Side::default()
    };
    assert_eq!(side.effective_width(), SIDE_MAX);
    side.width = 10.0;
    assert_eq!(side.effective_width(), SIDE_MIN);
    side.collapsed = true;
    assert_eq!(side.effective_width(), 0.0);
}

#[test]
fn an_oversized_side_leaves_the_stage_on_screen() {
    let mut layout = Layout::default();
    layout.right.width = 900.0;
    let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
    assert_eq!(
        layout.visible_rect(screen).max.x,
        1600.0 - (CHROME_MARGIN + SIDE_MAX + CHROME_GAP)
    );
}

#[test]
fn the_tool_strip_is_the_cap_wide_and_centred() {
    let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
    let (x, width) = strip_span(screen, 695.0, CHROME_MARGIN);
    assert_eq!(width, 695.0);
    assert_eq!(x, screen.center().x - 695.0 / 2.0);
    assert_eq!(x + width - screen.center().x, width / 2.0);
}

#[test]
fn a_screen_narrower_than_the_strip_keeps_the_margin() {
    let screen = egui::Rect::from_min_max(egui::pos2(20.0, 0.0), egui::pos2(520.0, 400.0));
    let (x, width) = strip_span(screen, 695.0, CHROME_MARGIN);
    assert_eq!(width, screen.width() - CHROME_MARGIN * 2.0);
    assert_eq!(x, screen.min.x + CHROME_MARGIN);
    assert_eq!(x + width, screen.max.x - CHROME_MARGIN);
}

#[test]
fn the_strip_width_is_the_cap_to_the_point() {
    let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
    for cap in [1.0, 333.25, 979.5] {
        let (x, width) = strip_span(screen, cap, CHROME_MARGIN);
        assert_eq!(
            width, cap,
            "the area is the cap, not its row's measured width"
        );
        assert_eq!(x, screen.center().x - cap / 2.0);
    }
}

#[test]
fn a_layout_without_a_profile_is_a_mouse_layout() {
    // Layouts saved before the input profiles existed must keep working.
    let layout = Layout::default();
    let mut json = serde_json::to_value(&layout).unwrap();
    json.as_object_mut().unwrap().remove("input");
    let back: Layout = serde_json::from_value(json).unwrap();
    assert_eq!(back.input, InputProfile::Mouse);
}

#[test]
fn a_layout_without_a_selection_width_uses_one_and_a_half_pixels() {
    let layout = Layout::default();
    let mut json = serde_json::to_value(&layout).unwrap();
    json.as_object_mut().unwrap().remove("selection_px");
    let back: Layout = serde_json::from_value(json).unwrap();
    assert!((back.selection_px - 1.5).abs() < f32::EPSILON);
}

#[test]
fn the_units_a_user_chose_survive_a_restart() {
    let layout = Layout {
        units_mil: true,
        ..Layout::default()
    };
    let json = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&json).unwrap();
    assert!(back.units_mil);

    // A layout written before the field existed reads in millimetres.
    let mut json = serde_json::to_value(Layout::default()).unwrap();
    json.as_object_mut().unwrap().remove("units_mil");
    let old: Layout = serde_json::from_value(json).unwrap();
    assert!(!old.units_mil);
}

#[test]
fn the_export_folder_a_user_used_survives_a_restart() {
    let layout = Layout {
        export_folder: "/tmp/gerbers".to_owned(),
        ..Layout::default()
    };
    let json = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&json).unwrap();
    assert_eq!(back.export_folder, "/tmp/gerbers");
    let mut json = serde_json::to_value(Layout::default()).unwrap();
    json.as_object_mut().unwrap().remove("export_folder");
    let old: Layout = serde_json::from_value(json).unwrap();
    assert!(old.export_folder.is_empty());
}

#[test]
fn a_layout_without_vsync_keeps_vsync_on() {
    let layout = Layout::default();
    let mut json = serde_json::to_value(&layout).unwrap();
    json.as_object_mut().unwrap().remove("vsync");
    let back: Layout = serde_json::from_value(json).unwrap();
    assert!(back.vsync);
}

#[test]
fn part_references_start_hidden_and_survive_a_restart() {
    assert!(!Layout::default().show_part_references);

    let layout = Layout {
        show_part_references: true,
        ..Layout::default()
    };
    let json = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&json).unwrap();
    assert!(back.show_part_references);

    // A layout written before the switch existed keeps labels off.
    let mut json = serde_json::to_value(Layout::default()).unwrap();
    json.as_object_mut().unwrap().remove("show_part_references");
    let old: Layout = serde_json::from_value(json).unwrap();
    assert!(!old.show_part_references);
}

#[test]
fn every_view_switch_survives_a_restart() {
    let mut layout = Layout {
        show_labels: true,
        show_pin_numbers: true,
        show_padstack: true,
        show_net_names: true,
        show_part_centroids: false,
        show_part_references: true,
        show_top_parts: false,
        show_bottom_parts: false,
        show_hud: false,
        ..Layout::default()
    };
    layout
        .layer_visibility
        .insert("top_copper".to_owned(), false);
    let json = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&json).unwrap();
    assert!(back.show_labels);
    assert!(back.show_pin_numbers);
    assert!(back.show_padstack);
    assert!(back.show_net_names);
    assert!(!back.show_part_centroids);
    assert!(back.show_part_references);
    assert!(!back.show_top_parts);
    assert!(!back.show_bottom_parts);
    assert!(!back.show_hud);
    assert_eq!(back.layer_visibility.get("top_copper"), Some(&false));
}

#[test]
fn a_layout_without_the_view_switches_uses_the_fresh_defaults() {
    let mut json = serde_json::to_value(Layout::default()).unwrap();
    let object = json.as_object_mut().unwrap();
    for key in [
        "show_labels",
        "show_pin_numbers",
        "show_padstack",
        "show_net_names",
        "show_part_centroids",
        "show_part_references",
        "show_top_parts",
        "show_bottom_parts",
        "show_hud",
        "layer_visibility",
    ] {
        object.remove(key);
    }
    let old: Layout = serde_json::from_value(json).unwrap();
    assert!(!old.show_labels);
    assert!(!old.show_pin_numbers);
    assert!(!old.show_padstack);
    assert!(!old.show_net_names);
    assert!(old.show_part_centroids);
    assert!(!old.show_part_references);
    assert!(old.show_top_parts);
    assert!(old.show_bottom_parts);
    assert!(!old.show_hud);
    assert!(old.layer_visibility.is_empty());
}

#[test]
fn the_section_line_survives_a_restart() {
    let layout = Layout {
        section_y: Some(42.5),
        ..Layout::default()
    };
    let text = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&text).unwrap();
    assert_eq!(back.section_y, Some(42.5));

    // A layout written before the line was stored opens on the default cut.
    let mut json = serde_json::to_value(Layout::default()).unwrap();
    json.as_object_mut().unwrap().remove("section_y");
    let old: Layout = serde_json::from_value(json).unwrap();
    assert_eq!(old.section_y, None);
}

#[test]
fn a_stale_selection_filter_in_the_layout_is_not_carried_to_another_board() {
    let mut json = serde_json::to_value(Layout::default()).unwrap();
    json["selection_filter"] = serde_json::json!({
        "kinds": [true, false, true, true, true, true, true, true],
        "layers": [true, false, true], "apertures_off": [12], "nets_off": [3],
    });
    let layout: Layout = serde_json::from_value(json).unwrap();
    let text = serde_json::to_string(&layout).unwrap();
    assert!(!text.contains("selection_filter"), "{text}");
}

#[test]
fn opening_a_board_starts_with_every_selection_gate_open() {
    let mut filter = crate::SelectionFilter::default();
    filter.kinds[1] = false;
    filter.layers = vec![true, false, true];
    filter.apertures_off.insert(12);
    filter.nets_off.insert(3);
    assert!(filter.is_active());

    filter.reset_for_board(4);
    assert!(!filter.is_active());
    assert_eq!(filter.layers, vec![true; 4]);
    assert!(filter.allows(etcharion_model::LayerKind::SolderMask));
    assert!(filter.allows_layer(1, etcharion_model::LayerKind::Copper));
    assert!(filter.allows_aperture(12));
    assert!(filter.allows_net(Some(3)));
    filter.fit_layers(2);
    assert_eq!(filter.layers, vec![true; 2]);
}

#[test]
fn the_snap_mode_survives_a_restart() {
    for (grid, object) in [(true, false), (false, true), (false, false)] {
        let layout = Layout {
            snap_grid: grid,
            snap_object: object,
            snap_step_mm: 0.25,
            ..Layout::default()
        };
        let json = serde_json::to_string(&layout).unwrap();
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert_eq!(back.snap_grid, grid);
        assert_eq!(back.snap_object, object);
        assert!((back.snap_step_mm - 0.25).abs() < f32::EPSILON);
    }

    // A layout before snapping keeps both switches on and the 1 mm step.
    let mut json = serde_json::to_value(Layout::default()).unwrap();
    let object = json.as_object_mut().unwrap();
    for key in ["snap_grid", "snap_object", "snap_step_mm"] {
        object.remove(key);
    }
    let old: Layout = serde_json::from_value(json).unwrap();
    assert!(old.snap_grid);
    assert!(old.snap_object);
    assert!((old.snap_step_mm - 1.0).abs() < f32::EPSILON);
}

#[test]
fn recent_paths_are_unique_newest_first_and_capped() {
    let mut recent = Vec::new();
    remember(&mut recent, "/a", 5);
    remember(&mut recent, "/b", 5);
    remember(&mut recent, "/a", 5);
    assert_eq!(recent, vec!["/a".to_owned(), "/b".to_owned()]);
    for index in 0..20 {
        remember(&mut recent, &format!("/{index}"), 5);
    }
    assert_eq!(recent.len(), 5);
    assert_eq!(recent[0], "/19");
}

#[test]
fn the_recent_limit_is_clamped_to_the_menu_range() {
    let mut recent = Vec::new();
    for index in 0..10 {
        remember(&mut recent, &format!("/{index}"), 1);
    }
    assert_eq!(recent.len(), 3);
    for index in 0..30 {
        remember(&mut recent, &format!("/{index}"), 99);
    }
    assert_eq!(recent.len(), 20);
}

#[test]
fn a_layout_without_a_ratio_tolerance_uses_fifteen_percent() {
    let layout = Layout::default();
    let mut json = serde_json::to_value(&layout).unwrap();
    json.as_object_mut()
        .unwrap()
        .remove("panel_ratio_tolerance");
    let back: Layout = serde_json::from_value(json).unwrap();
    assert!((back.panel_ratio_tolerance - 15.0).abs() < f64::EPSILON);
}

#[test]
fn the_stencil_target_survives_a_restart() {
    let mut layout = Layout::default();
    assert_eq!(
        layout.stencil_target,
        crate::documents::StencilTarget::Source
    );
    layout.stencil_target = crate::documents::StencilTarget::Panel;
    let json = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&json).unwrap();
    assert_eq!(back.stencil_target, crate::documents::StencilTarget::Panel);
}

#[test]
fn the_language_survives_a_restart() {
    let mut layout = Layout::default();
    assert!(layout.language.is_empty(), "the command line seeds it");
    layout.language = "ru".to_owned();
    let json = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&json).unwrap();
    assert_eq!(back.language, "ru");
}

#[test]
fn layer_defaults_survive_a_round_trip() {
    let mut layout = Layout::default();
    let colours = etcharion_model::LayerColors {
        flash: [1, 2, 3, 255],
        draw: [4, 5, 6, 128],
    };
    layout
        .layer_defaults
        .insert("top_copper".to_owned(), colours);
    layout.layer_theme = "nord".to_owned();
    let json = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&json).unwrap();
    assert_eq!(
        back.layer_defaults.get("top_copper").copied(),
        Some(colours)
    );
    assert_eq!(back.layer_theme, "nord");
    assert_eq!(back.layer_theme(), etcharion_model::LayerTheme::Nord);
}
#[test]
fn a_layout_without_a_ui_scale_uses_the_native_size() {
    let layout = Layout::default();
    let mut json = serde_json::to_value(&layout).unwrap();
    json.as_object_mut().unwrap().remove("ui_scale");
    let back: Layout = serde_json::from_value(json).unwrap();
    assert!((back.ui_scale - 1.0).abs() < f32::EPSILON);
}

#[test]
fn coords_sits_on_the_hint_however_short_the_layer_list_is() {
    let stage = egui::Rect::from_min_max(egui::pos2(12.0, 130.0), egui::pos2(312.0, 900.0));
    let stack = left_stack(stage, CHROME_GAP, 88.0, 168.0);
    assert_eq!(stack.status_y, 900.0 - 88.0);
    assert_eq!(
        stack.coords_y,
        900.0 - 88.0 - CHROME_GAP - 168.0,
        "Coords is anchored to the hint, not to the layer list"
    );
    assert_eq!(
        stack.layers,
        stack.coords_y - CHROME_GAP - stage.min.y,
        "the list may use everything above Coords"
    );
}

#[test]
fn a_short_stage_keeps_a_minimum_layer_list() {
    let stage = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(300.0, 260.0));
    let stack = left_stack(stage, CHROME_GAP, 88.0, 168.0);
    assert!(stack.layers >= MIN_LAYER_LIST);
    assert_eq!(stack.coords_y, MIN_LAYER_LIST + CHROME_GAP);
}

#[test]
fn the_layout_round_trips_through_json() {
    let layout = Layout {
        toolbar_width: ToolbarWidth::Centered,
        density: Density::Icons,
        input: InputProfile::Touchpad,
        ..Layout::default()
    };
    let text = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&text).unwrap();
    assert_eq!(back, layout);
}

#[test]
fn stencil_settings_survive_a_restart() {
    let mut layout = Layout {
        stencil_expansion_mm: 0.05,
        stencil_thickness_mm: 0.18,
        dfm_profile: "custom-2".to_owned(),
        ..Layout::default()
    };
    current_ribbons(&mut layout);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    layout.save_to(&path).unwrap();

    let back = Layout::load_from(Some(&path), &Privacy::default());
    assert_eq!(back, layout, "the layout changed on the way to disk");
    assert_eq!(back.stencil_expansion_mm, 0.05);
    assert_eq!(back.stencil_thickness_mm, 0.18);
    assert_eq!(back.dfm_profile, "custom-2", "the DFM profile was lost");
}

/// Every key `Layout` writes.
///
/// A new field must be added here, and to [`DEAD_FIELDS`] when nothing reads it;
/// the key-set assertion is what fails otherwise. `ribbon_order`, `ribbon_hidden`
/// and `load_note` are skipped by serde and therefore absent.
const CLASSIFIED_FIELDS: &[&str] = &[
    "toolbar_width",
    "density",
    "icon_scale",
    "topbar_h",
    "toolbar_h",
    "left",
    "right",
    "theme",
    "mode",
    "panel_spec",
    "version",
    "input",
    "pointer_helper",
    "zoom_anchor",
    "show_hud",
    "compositing",
    "show_padstack",
    "show_net_names",
    "show_pin_numbers",
    "show_part_centroids",
    "show_part_references",
    "show_labels",
    "snap_grid",
    "snap_object",
    "snap_step_mm",
    "layer_visibility",
    "rotate_angle_deg",
    "rotate_clockwise",
    "layer_locks",
    "vsync",
    "panel_scene_limit",
    "export_format",
    "export_options",
    "panel_camera",
    "selection_px",
    "windows",
    "section_y",
    "import_folders",
    "gpu",
    "recent",
    "recent_count",
    "autosave_minutes",
    "autosave_keep",
    "check_updates",
    "seen_update",
    "project_folder",
    "units_mil",
    "ribbons",
    "ribbon_fiducial_merged",
    "ribbon_seen",
    "strip_h",
    "strip_min_w",
    "tool_widths",
    "tool_apertures",
    "flash_code",
    "flash_draft",
    "width_presets",
    "polygon_mode",
    "export_folder",
    "ui_scale",
    "render_scale",
    "msaa_samples",
    "shortcut_overrides",
    "layer_theme",
    "layer_defaults",
    "stencil_target",
    "stencil_expansion_mm",
    "stencil_thickness_mm",
    "dfm_profile",
    "stencil_frame",
    "show_stencil_frame",
    "stencil_frame_colours",
    "language",
    "preferences_topic",
    "preferences_ribbon_mode",
    "panel_ratio_tolerance",
    "layer_colours",
    "layer_objects",
    "show_top_parts",
    "show_bottom_parts",
    "parts_order",
    "top_parts_colours",
    "bottom_parts_colours",
];

/// Fields written but never read. Empty after the dead settings were removed.
const DEAD_FIELDS: &[&str] = &[];

#[test]
fn a_trimmed_layout_file_still_opens() {
    let value = serde_json::to_value(Layout::default()).unwrap();
    let object = value.as_object().unwrap();
    let keys = object
        .keys()
        .map(String::as_str)
        .collect::<std::collections::BTreeSet<_>>();
    let classified = CLASSIFIED_FIELDS
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        keys, classified,
        "a layout field is not classified in CLASSIFIED_FIELDS"
    );
    for dead in DEAD_FIELDS {
        assert!(
            classified.contains(dead),
            "DEAD_FIELDS names an unknown key"
        );
    }
    for key in &keys {
        if *key == "version" {
            continue;
        }
        let mut trimmed = object.clone();
        trimmed.remove(*key);
        let back = serde_json::from_value::<Layout>(serde_json::Value::Object(trimmed))
            .unwrap_or_else(|error| panic!("removing `{key}` broke the read: {error}"));
        // Missing chrome keeps the designed dimensions; the HUD stays off.
        match *key {
            "topbar_h" => assert_eq!(back.topbar_h, 44.0, "the top bar lost its height"),
            "toolbar_h" => assert_eq!(back.toolbar_h, 50.0, "the toolbar lost its height"),
            "show_hud" => assert!(!back.show_hud, "the HUD came on by itself"),
            _ => {}
        }
    }
}

#[test]
fn per_tool_strip_values_survive_a_restart() {
    let mut layout = Layout::default();
    layout.tool_widths.insert("trace".to_owned(), 0.35);
    layout.tool_widths.insert("polygon".to_owned(), 0.15);
    layout.tool_apertures.insert("trace".to_owned(), 12);
    layout.polygon_mode = crate::polygon::PolygonMode::Contour;
    layout.width_presets = [0.35, 0.2];
    layout.flash_code = Some(12);
    layout.flash_draft = crate::tool_strip::FlashDraft {
        shape: crate::tool_strip::FlashShape::Rectangle,
        width_mm: 1.6,
        height_mm: 0.8,
        rotation_deg: 25.0,
    };
    let text = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&text).unwrap();
    assert_eq!(back, layout);
    assert_eq!(back.tool_widths.get("trace"), Some(&0.35));
    assert_eq!(back.tool_apertures.get("trace"), Some(&12));
    assert_eq!(back.polygon_mode, crate::polygon::PolygonMode::Contour);
    assert_eq!(back.flash_code, Some(12));
    assert_eq!(back.flash_draft.width_mm, 1.6);
    assert_eq!(back.flash_draft.height_mm, 0.8);
    assert_eq!(back.flash_draft.rotation_deg, 25.0);
    assert_eq!(
        back.flash_draft.shape,
        crate::tool_strip::FlashShape::Rectangle
    );

    // A layout written before the strip existed opens on the fresh values.
    let mut value = serde_json::to_value(Layout::default()).unwrap();
    for key in [
        "strip_h",
        "strip_min_w",
        "tool_widths",
        "tool_apertures",
        "width_presets",
        "polygon_mode",
        "flash_code",
        "flash_draft",
    ] {
        value.as_object_mut().unwrap().remove(key);
    }
    let old: Layout = serde_json::from_value(value).unwrap();
    assert!(old.tool_widths.is_empty());
    assert!(old.tool_apertures.is_empty());
    assert_eq!(old.polygon_mode, crate::polygon::PolygonMode::Basic);
    assert_eq!(old.width_presets, [0.2, 0.25]);
    assert!((old.strip_h - 36.0).abs() < f32::EPSILON);
    assert!((old.strip_min_w - 360.0).abs() < f32::EPSILON);
    assert!(old.flash_code.is_none());
    assert_eq!(old.flash_draft, crate::tool_strip::FlashDraft::default());
}

#[test]
fn window_places_survive_a_restart() {
    let mut layout = Layout::default();
    assert!(layout.windows.is_empty(), "nothing has been moved yet");
    layout
        .windows
        .insert("reports".to_owned(), [12.0, 40.0, 720.0, 520.0]);
    let json = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&json).unwrap();
    assert_eq!(
        back.windows.get("reports").copied(),
        Some([12.0, 40.0, 720.0, 520.0])
    );
    // A layout written before windows had places still loads.
    let mut value = serde_json::to_value(Layout::default()).unwrap();
    value.as_object_mut().unwrap().remove("windows");
    let back: Layout = serde_json::from_value(value).unwrap();
    assert!(back.windows.is_empty());
}

#[test]
fn a_layout_without_a_panel_cache_gets_the_default() {
    let mut value = serde_json::to_value(Layout::default()).unwrap();
    value.as_object_mut().unwrap().remove("panel_scene_limit");
    let back: Layout = serde_json::from_value(value).unwrap();
    assert_eq!(back.panel_scene_limit, 500_000);
}

#[test]
fn the_preferences_topic_survives_a_restart_and_clamps_to_the_list() {
    let layout = Layout {
        preferences_topic: 4,
        ..Layout::default()
    };
    let back: Layout = serde_json::from_str(&serde_json::to_string(&layout).unwrap()).unwrap();
    assert_eq!(back.preferences_topic, 4);

    // A layout written before topic pages existed opens on the first one.
    let mut value = serde_json::to_value(Layout::default()).unwrap();
    value.as_object_mut().unwrap().remove("preferences_topic");
    let old: Layout = serde_json::from_value(value).unwrap();
    assert_eq!(old.preferences_topic, 0);

    // A file naming a page this build no longer has keeps the last page.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("topic.json");
    let future = Layout {
        preferences_topic: 99,
        ..Layout::default()
    };
    std::fs::write(&path, serde_json::to_string(&future).unwrap()).unwrap();
    let loaded = Layout::load_from(Some(&path), &Privacy::default());
    assert_eq!(
        loaded.preferences_topic,
        crate::preferences::PrefTopic::ALL.len() - 1
    );
}

#[test]
fn a_stale_recent_entry_under_a_private_root_disappears_on_load() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let private = root.join("job.etchio");
    let sibling = root
        .with_file_name(format!(
            "{}-archive",
            root.file_name().unwrap().to_string_lossy()
        ))
        .join("job.etchio");
    let path = root.join("layout.json");
    let saved = Layout {
        recent: vec![private.display().to_string(), sibling.display().to_string()],
        ..Layout::default()
    };
    std::fs::write(&path, serde_json::to_string(&saved).unwrap()).unwrap();

    let privacy = Privacy::new(false, vec![root.clone()]);
    let loaded = Layout::load_from(Some(&path), &privacy);

    assert!(
        !loaded
            .recent
            .iter()
            .any(|entry| entry == &private.display().to_string()),
        "{:?}",
        loaded.recent
    );
    assert!(
        loaded
            .recent
            .iter()
            .any(|entry| entry == &sibling.display().to_string()),
        "{:?}",
        loaded.recent
    );
}

#[test]
fn a_missing_layout_file_keeps_the_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.json");
    let layout = Layout::load_from(Some(&missing), &Privacy::default());
    assert_eq!(layout, Layout::default());
}

#[test]
fn a_two_mebibyte_settings_file_is_refused_by_size() {
    let text = " ".repeat(2 * 1024 * 1024);
    let error = Layout::from_json(&text).expect_err("too large");
    assert!(error.contains("limit"), "{error}");
}

#[test]
fn a_coordinate_beyond_the_nanometre_range_is_an_error() {
    let mut value = serde_json::to_value(Layout::default()).unwrap();
    value["origin_mm"] = serde_json::json!([1.0e13, 0.0]);
    let text = serde_json::to_string(&value).unwrap();
    let error = Layout::from_json(&text).expect_err("out of range");
    assert!(error.contains("origin_mm[0]"), "{error}");
    assert!(error.contains("10000000000000"), "{error}");
}

#[test]
fn a_valid_layout_document_loads() {
    let layout = Layout::default();
    let text = serde_json::to_string(&layout).unwrap();
    assert_eq!(Layout::from_json(&text).unwrap(), layout);
}

/// Width tests use a point of slack: only whole-point arithmetic is expected.
fn near(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 0.5,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn a_strip_starts_at_its_floor_and_grows_to_the_measurement() {
    use crate::tool_strip::StripTool;
    let tool = StripTool::Trace;
    // The first frame has no measurement: the estimate floor wins.
    near(
        next_strip_width(None, tool, 900.0, 613.0, 1600.0, 12.0),
        613.0,
    );
    // A row that measures wider than the floor widens the band in one frame.
    near(
        next_strip_width(Some((tool, 613.0)), tool, 700.0, 360.0, 1600.0, 12.0),
        700.0,
    );
}

#[test]
fn a_large_shrink_applies_in_one_step() {
    use crate::tool_strip::StripTool;
    let tool = StripTool::Flash;
    // 910 to 500 is not a transition: the row measured smaller, so the band is
    // 500 wide on the very next frame.
    near(
        next_strip_width(Some((tool, 910.0)), tool, 500.0, 360.0, 1600.0, 12.0),
        500.0,
    );
}

#[test]
fn a_large_growth_applies_in_one_step() {
    use crate::tool_strip::StripTool;
    let tool = StripTool::Polygon(crate::polygon::PolygonMode::Basic);
    near(
        next_strip_width(Some((tool, 360.0)), tool, 827.0, 360.0, 1600.0, 12.0),
        827.0,
    );
}

#[test]
fn a_one_point_difference_keeps_the_previous_width() {
    use crate::tool_strip::StripTool;
    let tool = StripTool::Flash;
    // A relayout can move the measurement by a fraction of a point; the band
    // holds its width below the hysteresis instead of flickering.
    near(
        next_strip_width(Some((tool, 910.0)), tool, 909.0, 360.0, 1600.0, 12.0),
        910.0,
    );
    near(
        next_strip_width(Some((tool, 910.0)), tool, 912.0, 360.0, 1600.0, 12.0),
        910.0,
    );
}

#[test]
fn the_strip_width_holds_the_screen_and_the_floor() {
    use crate::tool_strip::StripTool;
    let tool = StripTool::Polygon(crate::polygon::PolygonMode::Basic);
    // The screen less both margins is the ceiling, even for a wide row.
    near(
        next_strip_width(Some((tool, 1800.0)), tool, 1800.0, 360.0, 800.0, 12.0),
        776.0,
    );
    // A floor wider than the screen still loses to the margins.
    near(next_strip_width(None, tool, 0.0, 900.0, 400.0, 12.0), 376.0);
}

#[test]
fn another_tool_resets_the_strip_to_its_estimate() {
    use crate::tool_strip::StripTool;
    // The previous pair names the tool, so a different one means the reset.
    near(
        next_strip_width(
            Some((StripTool::Flash, 910.0)),
            StripTool::Trace,
            910.0,
            613.0,
            1600.0,
            12.0,
        ),
        613.0,
    );
}

/// A layout with all four factory ribbons stored and every command seen, the
/// state a current build writes, so a reload adopts nothing.
pub(super) fn current_ribbons(layout: &mut Layout) {
    for mode in Mode::ALL {
        layout.ribbons.insert(mode, crate::ribbon::factory(mode));
    }
    layout.ribbon_seen = crate::ribbon::catalogue()
        .iter()
        .map(|action| action.key().to_owned())
        .collect();
}

#[test]
fn apply_writes_every_field_and_a_fresh_layout_reads_it_back() {
    use crate::preferences::{ApplyOutcome, apply_layout};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    let mut layout = Layout::default();
    current_ribbons(&mut layout);
    assert!(crate::ribbon::move_to(&mut layout, Mode::Cam, 0, 3));
    assert!(crate::ribbon::insert_separator(
        &mut layout,
        Mode::Cam,
        Some(2)
    ));
    let mut applied = layout.clone();

    // The settings the owner set before pressing Apply.
    layout.theme = "midnight".to_owned();
    layout.units_mil = true;
    layout.left.width = 511.0;
    layout.right.width = 377.0;
    let outcome = apply_layout(&layout, &mut applied, &path, 1_700_000_000);
    assert!(
        matches!(outcome, ApplyOutcome::Saved { .. }),
        "Apply failed: {outcome:?}"
    );
    assert_eq!(applied, layout, "Apply did not update the applied copy");

    let back = Layout::load_from(Some(&path), &Privacy::default());
    assert_eq!(back, layout, "a fresh load lost or changed a setting");
    assert_eq!(back.ribbons, layout.ribbons, "a ribbon order changed");
    assert_eq!(back.theme, "midnight");
    assert!(back.units_mil);
    assert_eq!(back.left.width, 511.0);
    assert_eq!(back.right.width, 377.0);
}
