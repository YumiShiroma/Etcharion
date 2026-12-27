//! The topic table, the search and the keys the window still reaches.

use std::collections::BTreeSet;

use super::*;
use crate::icons::{Icon, IconPack};
use crate::windows::topic_window::{
    RectForce, TOPIC_WINDOW, TOPIC_WINDOW_MAX, TOPIC_WINDOW_MIN, TOPIC_WINDOW_SIZE,
    keep_window_rect,
};

use super::icon_grid::{IconState, cells as icon_cells, pack_count, visible as visible_icons};

#[path = "tests_tools.rs"]
mod tools_tests;

#[path = "footer_tests.rs"]
mod footer_tests;

/// Every label the one-column window drew, in the order it drew them.
///
/// This is the anti-regression list: a redesign may move a setting, but it may
/// not drop one, and it may not invent one that was never there.
const KEYS_BEFORE: &[&str] = &[
    "prefs-appearance",
    "prefs-language",
    "prefs-theme",
    "theme-dark",
    "theme-midnight",
    "theme-light",
    "prefs-density",
    "density-labels",
    "density-icons",
    "density-compact",
    "prefs-icon-size",
    "icon-size-small",
    "icon-size-normal",
    "icon-size-large",
    "prefs-toolbar",
    "toolbar-full",
    "toolbar-left",
    "toolbar-centred",
    "prefs-ribbon",
    "prefs-ribbon-hint",
    "prefs-ribbon-reset",
    "prefs-recent-count",
    "prefs-recent-count-hint",
    "prefs-project-folder",
    "prefs-project-folder-default",
    "prefs-project-folder-hint",
    "prefs-typography",
    "prefs-ui-scale",
    "prefs-ui-scale-down",
    "prefs-ui-scale-up",
    "prefs-ui-scale-reset",
    "prefs-ui-scale-hint",
    "prefs-layer-colours",
    "prefs-layer-colours-hint",
    "prefs-layer-colours-list",
    "prefs-layer-colours-reset",
    "prefs-layer-colours-reset-hint",
    "prefs-layer-colours-reset-one",
    "prefs-layer-colours-apply",
    "prefs-layer-colours-apply-hint",
    "layer-flash-colour",
    "layer-draw-colour",
    "colour-slot-top-copper",
    "colour-slot-bottom-copper",
    "colour-slot-inner-copper",
    "colour-slot-solder-mask",
    "colour-slot-silkscreen",
    "colour-slot-paste",
    "colour-slot-drill",
    "colour-slot-outline",
    "colour-slot-mechanical",
    "colour-slot-other",
    "prefs-shortcuts",
    "prefs-shortcuts-conflict",
    "prefs-shortcuts-reset",
    "help-shortcuts",
    "prefs-shortcuts-hint",
    "prefs-shortcuts-list",
    "prefs-shortcuts-press",
    "prefs-shortcuts-invalid",
    "prefs-shortcuts-default",
    "prefs-shortcuts-reset-one",
    "prefs-view",
    "camera-hud",
    "action-labels",
    "zoom-anchor",
    "zoom-anchor-cursor",
    "zoom-anchor-centre",
    "zoom-anchor-origin",
    "prefs-selection-width",
    "prefs-selection-width-hint",
    "prefs-input",
    "input-mouse",
    "input-touchpad",
    "prefs-pointer-helper",
    "prefs-pointer-helper-enable",
    "prefs-pointer-helper-hint",
    "prefs-performance",
    "view-vsync",
    "view-vsync-hint",
    "prefs-panel-cache",
    "prefs-panel-cache-hint",
    "prefs-icons",
    "prefs-icons-hint",
    "prefs-icons-no-folder",
    "prefs-icons-none",
    "prefs-icons-active",
    "prefs-icons-remove",
    "prefs-icons-path-hint",
    "prefs-icons-import",
    "prefs-icons-replaced",
    "prefs-icons-filter",
    "prefs-icons-state-pack",
    "prefs-icons-state-built-in",
    "prefs-icons-state-missing",
    "prefs-snapping",
    "prefs-snap-grid",
    "prefs-snap-object",
    "prefs-grid-step",
    "prefs-shortcut-search",
    "prefs-recent-projects",
    "prefs-no-recent",
    "prefs-clear-recent",
    "prefs-remove-recent",
    "prefs-folders",
    "prefs-export-folder",
    "prefs-import-folder",
    "prefs-no-import-folder",
    "prefs-export-defaults",
    "prefs-export-defaults-hint",
    "prefs-autosave",
    "prefs-autosave-every",
    "prefs-autosave-keep",
    "prefs-autosave-hint",
    "prefs-autosave-latest",
    "prefs-autosave-none",
    "prefs-autosave-restore",
    "prefs-updates",
    "prefs-updates-enable",
    "prefs-updates-hint",
    "prefs-updates-available",
    "prefs-updates-current",
    "recovery-title",
    "recovery-subtitle",
    "recovery-status-set",
    "recovery-status-unset",
    "recovery-set",
    "recovery-change",
    "recovery-remove",
    "recovery-saved",
    "recovery-removed",
    "recovery-failed",
    "share-password",
    "share-confirm",
    "share-password-hint",
    "share-too-short",
    "share-mismatch",
    "prefs-rendering",
    "prefs-render-scale",
    "prefs-render-scale-hint",
    "prefs-msaa",
    "prefs-msaa-off",
    "prefs-msaa-2x",
    "prefs-msaa-4x",
    "prefs-msaa-hint",
    "prefs-adapter",
    "prefs-adapter-hint",
    "prefs-gpu",
    "prefs-gpu-discrete",
    "prefs-gpu-integrated",
    "prefs-gpu-software",
    "prefs-gpu-restart",
    "prefs-frame",
    "prefs-frame-time",
    "prefs-frame-none",
    "prefs-fps",
    "prefs-objects",
    "prefs-drawn",
    "prefs-undo-depth",
];

fn en() -> Localizer {
    crate::test_support::english()
}

#[test]
fn a_preference_key_belongs_to_exactly_one_topic() {
    let mut seen = BTreeSet::new();
    for topic in PrefTopic::ALL {
        for key in topic.keys() {
            assert!(
                seen.insert(*key),
                "`{key}` is listed in more than one topic"
            );
        }
    }
    for topic in PrefTopic::ALL {
        assert!(!topic.keys().is_empty(), "{topic:?} has no settings");
    }
}

#[test]
fn the_window_offers_exactly_the_settings_it_offered_before() {
    let before = KEYS_BEFORE.iter().copied().collect::<BTreeSet<_>>();
    let after = PrefTopic::ALL
        .iter()
        .flat_map(|topic| topic.keys().iter().copied())
        .collect::<BTreeSet<_>>();
    assert_eq!(after, before, "a preference key was dropped or invented");
}

/// The saved topic is an index, so the order is a contract.
#[test]
fn the_topic_order_is_stable() {
    let keys = PrefTopic::ALL
        .iter()
        .map(|topic| topic.title_key())
        .collect::<Vec<_>>();
    assert_eq!(
        keys,
        [
            "prefs-appearance",
            "prefs-topic-interface",
            "prefs-topic-editing",
            "prefs-topic-tools",
            "prefs-topic-files",
            "prefs-performance",
        ]
    );
}

/// Each page still draws the settings its table claims, except the title the
/// content pane draws for it.
#[test]
fn every_setting_is_still_drawn_by_its_topic() {
    for (topic, body) in [
        (
            PrefTopic::Appearance,
            concat!(include_str!("appearance.rs"), include_str!("icon_grid.rs")),
        ),
        (PrefTopic::Interface, include_str!("interface.rs")),
        (PrefTopic::Editing, include_str!("editing.rs")),
        (PrefTopic::Tools, include_str!("tools.rs")),
        (PrefTopic::Files, include_str!("files.rs")),
        (PrefTopic::Performance, include_str!("performance.rs")),
    ] {
        let body = if topic == PrefTopic::Tools {
            concat!(include_str!("tools.rs"), include_str!("ribbon_editor.rs"))
        } else {
            body
        };
        for key in topic.keys() {
            if *key == topic.title_key() {
                continue;
            }
            assert!(
                body.contains(&format!("\"{key}\"")),
                "{topic:?} no longer draws `{key}`"
            );
        }
    }
}

#[test]
fn an_empty_search_lists_every_topic() {
    assert_eq!(matching_topics(&en(), "   "), PrefTopic::ALL.to_vec());
}

#[test]
fn a_topic_name_finds_its_page() {
    for (topic, query) in [
        (PrefTopic::Appearance, "look"),
        (PrefTopic::Editing, "editing"),
        (PrefTopic::Tools, "tools"),
        (PrefTopic::Files, "files"),
        (PrefTopic::Performance, "performance"),
    ] {
        assert_eq!(
            matching_topics(&en(), query),
            vec![topic],
            "{query} should find {topic:?}"
        );
    }
    // "Interface scale" is a setting on the Appearance page, so the word is
    // honestly found on both pages.
    assert_eq!(
        matching_topics(&en(), "interface"),
        vec![PrefTopic::Appearance, PrefTopic::Interface]
    );
}

#[test]
fn the_search_ignores_case_and_surrounding_space() {
    assert_eq!(matching_topics(&en(), "  TOOLS "), vec![PrefTopic::Tools]);
}

#[test]
fn a_label_finds_the_topic_that_owns_it() {
    for (query, topic) in [
        ("ribbon", PrefTopic::Tools),
        ("v-sync", PrefTopic::Performance),
        ("recent", PrefTopic::Files),
        ("shortcut", PrefTopic::Editing),
        ("pack", PrefTopic::Appearance),
        ("layer colours", PrefTopic::Appearance),
        ("zoom anchor", PrefTopic::Editing),
    ] {
        assert_eq!(
            matching_topics(&en(), query),
            vec![topic],
            "{query} should find {topic:?}"
        );
    }
}

#[test]
fn a_russian_label_finds_the_topic_that_owns_it() {
    let ru = Localizer::new("ru").unwrap();
    assert_eq!(matching_topics(&ru, "файлы"), vec![PrefTopic::Files]);
    assert_eq!(matching_topics(&ru, "состав ленты"), vec![PrefTopic::Tools]);
}

#[test]
fn nonsense_finds_no_topic() {
    assert!(matching_topics(&en(), "qqqq").is_empty());
}

#[test]
fn the_card_grid_opens_the_chosen_topic_or_the_first_match() {
    assert_eq!(
        cards::opened_topic(&en(), "", PrefTopic::Files),
        Some(PrefTopic::Files)
    );
    assert_eq!(
        cards::opened_topic(&en(), "tools", PrefTopic::Files),
        Some(PrefTopic::Tools)
    );
    assert_eq!(
        cards::opened_topic(&en(), "  TOOLS  ", PrefTopic::Files),
        Some(PrefTopic::Tools)
    );
    assert_eq!(cards::opened_topic(&en(), "qqqq", PrefTopic::Files), None);
}

#[test]
fn the_card_search_filters_cards_and_rows() {
    assert_eq!(cards::visible(&en(), "").len(), PrefTopic::ALL.len());
    assert!(cards::visible(&en(), "qqqq").is_empty());
    let rail = cards::visible(&en(), "ribbon");
    assert_eq!(rail.len(), 1, "only Tools carries a ribbon setting");
    assert_eq!(rail[0].topic, PrefTopic::Tools);
    let rows = cards::matching_rows(&en(), PrefTopic::Tools, "ribbon");
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|key| en().tr(key).contains("ibbon")));
    assert_eq!(
        cards::matching_rows(&en(), PrefTopic::Tools, "qqqq"),
        Vec::<&'static str>::new()
    );
    assert_eq!(
        cards::matching_rows(&en(), PrefTopic::Tools, "").len(),
        PrefTopic::Tools.keys().len()
    );
}

#[test]
fn every_card_has_a_title_a_summary_and_an_icon() {
    let localizer = en();
    assert_eq!(cards::CARDS.len(), PrefTopic::ALL.len());
    for card in cards::CARDS {
        assert!(PrefTopic::ALL.contains(&card.topic), "{card:?}");
        assert!(!localizer.tr(card.title_key).starts_with('⟦'));
        assert!(!localizer.tr(card.summary_key).starts_with('⟦'));
    }
}

fn screen(width: f32, height: f32) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, height))
}

#[test]
fn a_window_with_no_remembered_rect_starts_at_the_default_size_centred() {
    let monitor = screen(1920.0, 1080.0);
    let rect = preferences_open_rect(None, monitor);
    assert_eq!(
        rect.size(),
        egui::vec2(TOPIC_WINDOW_SIZE[0], TOPIC_WINDOW_SIZE[1])
    );
    assert_eq!(rect.center(), monitor.center());
}

#[test]
fn an_oversized_remembered_rect_is_clamped_and_centred() {
    let monitor = screen(1920.0, 1080.0);
    let rect = preferences_open_rect(Some([0.0, 0.0, 1900.0, 990.0]), monitor);
    assert_eq!(
        rect.size(),
        egui::vec2(TOPIC_WINDOW_MAX[0], TOPIC_WINDOW_MAX[1])
    );
    assert_eq!(rect.center(), monitor.center());
}

#[test]
fn a_remembered_rect_inside_the_bounds_is_kept_as_is() {
    let monitor = screen(1920.0, 1080.0);
    let rect = preferences_open_rect(Some([40.0, 60.0, 700.0, 560.0]), monitor);
    assert_eq!(
        rect,
        egui::Rect::from_min_size(egui::pos2(40.0, 60.0), egui::vec2(700.0, 560.0))
    );
}

#[test]
fn the_force_stops_after_two_frames_and_a_resize_stays() {
    let monitor = screen(1920.0, 1080.0);
    let target = preferences_open_rect(None, monitor);
    let mut force = RectForce::default();

    assert!(
        force.step(true, target),
        "the first opening frame is forced"
    );
    assert!(
        force.step(true, target),
        "the second opening frame is forced"
    );
    assert!(!force.step(true, target), "two frames are the whole force");
    // A dragged edge after those frames is a new target, not a fight.
    let dragged = [
        target.min.x,
        target.min.y,
        target.width() + 40.0,
        target.height() + 30.0,
    ];
    let keep = keep_window_rect(
        &mut force,
        TOPIC_WINDOW,
        Some(dragged),
        target,
        false,
        monitor,
    );
    assert_eq!(keep, dragged, "the user resize was overwritten");
    let next = preferences_open_rect(Some(keep), monitor);
    assert!(!force.step(true, next), "the kept size is fought");
    assert!(!force.step(false, target), "a closed frame forces nothing");
    assert!(force.step(true, target), "reopening forces again");
    assert!(force.step(true, target));
}

#[test]
fn a_size_within_a_few_points_of_the_default_becomes_the_default_and_centres() {
    let monitor = screen(1920.0, 1080.0);
    let rect = preferences_open_rect(Some([10.0, 20.0, 856.0, 696.0]), monitor);
    assert_eq!(
        rect.size(),
        egui::vec2(TOPIC_WINDOW_SIZE[0], TOPIC_WINDOW_SIZE[1])
    );
    assert_eq!(rect.center(), monitor.center());
}

#[test]
fn a_remembered_old_860_by_520_default_becomes_the_tall_default_and_centres() {
    let monitor = screen(1920.0, 1080.0);
    let rect = preferences_open_rect(Some([10.0, 20.0, 860.0, 520.0]), monitor);
    assert_eq!(
        rect.size(),
        egui::vec2(TOPIC_WINDOW_SIZE[0], TOPIC_WINDOW_SIZE[1]),
        "the short default from an older save was kept"
    );
    assert_eq!(rect.center(), monitor.center());
}

#[test]
fn a_remembered_rect_below_the_minimum_is_clamped_and_centred() {
    let monitor = screen(1920.0, 1080.0);
    let rect = preferences_open_rect(Some([40.0, 60.0, 300.0, 200.0]), monitor);
    assert_eq!(
        rect.size(),
        egui::vec2(TOPIC_WINDOW_MIN[0], TOPIC_WINDOW_MIN[1])
    );
    assert_eq!(rect.center(), monitor.center());
    // A screen smaller than the minimum still wins over it.
    let small = screen(400.0, 300.0);
    let rect = preferences_open_rect(Some([0.0, 0.0, 700.0, 560.0]), small);
    assert_eq!(rect.size(), egui::vec2(400.0, 300.0));
    assert_eq!(rect.center(), small.center());
}

#[test]
fn the_pane_height_follows_the_produced_window_size() {
    let monitor = screen(1920.0, 1080.0);
    let default = preferences_open_rect(None, monitor);
    assert_eq!(
        topic_pane_height(default.size()),
        TOPIC_WINDOW_SIZE[1] - 160.0,
        "the default pane is not the default height less the fixed rows"
    );
    let rect = preferences_open_rect(Some([0.0, 0.0, 1900.0, 990.0]), monitor);
    assert_eq!(topic_pane_height(rect.size()), TOPIC_WINDOW_MAX[1] - 160.0);
    assert!(
        topic_pane_height(rect.size()) > topic_pane_height(default.size()),
        "the pane did not grow with the taller window"
    );
    let inside = preferences_open_rect(Some([40.0, 60.0, 700.0, 560.0]), monitor);
    assert_eq!(topic_pane_height(inside.size()), 560.0 - 160.0);
}

#[test]
fn a_forced_session_saves_the_target_rect() {
    let monitor = screen(1920.0, 1080.0);
    let target = preferences_open_rect(Some([0.0, 0.0, 1900.0, 990.0]), monitor);
    let saved = TOPIC_WINDOW.saved(target);
    assert_eq!(saved[2], TOPIC_WINDOW_MAX[0]);
    assert_eq!(saved[3], TOPIC_WINDOW_MAX[1]);
    assert_eq!(saved[0], target.min.x);
    assert_eq!(saved[1], target.min.y);
}

#[test]
fn a_topic_switch_or_a_search_does_not_change_the_window_size() {
    let monitor = screen(1920.0, 1080.0);
    let mut layout = Layout::default();
    layout
        .windows
        .insert("preferences".to_owned(), [40.0, 40.0, 700.0, 560.0]);
    let mut ui = PreferencesUi {
        query: "ribbon".to_owned(),
        ..PreferencesUi::default()
    };
    let before = preferences_open_rect(size_input(&layout), monitor);
    let pane_before = topic_pane_height(before.size());

    ui.query = "v-sync".to_owned();
    layout.preferences_topic = 4;

    assert_eq!(ui.query, "v-sync");
    assert_eq!(preferences_open_rect(size_input(&layout), monitor), before);
    assert_eq!(topic_pane_height(before.size()), pane_before);
}

#[test]
fn every_topic_name_exists_in_both_languages() {
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).unwrap();
        for topic in PrefTopic::ALL {
            for key in [topic.title_key(), topic.group_key()] {
                assert!(
                    !localizer.tr(key).starts_with('⟦'),
                    "{locale}: {key} is missing"
                );
            }
        }
        for key in ["help-search", "help-no-match"] {
            assert!(
                !localizer.tr(key).starts_with('⟦'),
                "{locale}: {key} is missing"
            );
        }
    }
}

#[test]
fn the_icon_grid_names_each_key_as_pack_built_in_or_missing() {
    let builtin = [Icon::Fit, Icon::Run, Icon::Via];
    let manifest = ["fit", "run"];
    let loaded = ["fit"];
    let cells = icon_cells(
        &builtin,
        |key| manifest.contains(&key),
        |icon| loaded.contains(&icon.name()),
    );
    assert_eq!(cells.len(), builtin.len());
    assert_eq!(cells[0].state, IconState::Pack);
    assert_eq!(cells[1].state, IconState::Missing);
    assert_eq!(cells[2].state, IconState::BuiltIn);
    assert_eq!(pack_count(&cells), 1);
}

#[test]
fn the_icon_search_filters_the_grid_by_key() {
    let builtin = [Icon::Fit, Icon::Run, Icon::Via];
    let cells = icon_cells(&builtin, |_| false, |_| false);
    assert_eq!(visible_icons(&cells, "").len(), builtin.len());
    assert_eq!(visible_icons(&cells, "  FIT "), vec![cells[0]]);
    assert_eq!(visible_icons(&cells, "i"), vec![cells[0], cells[2]]);
    assert!(visible_icons(&cells, "qqqq").is_empty());
}

/// One archive of `members`, in a scratch folder of this test's own.
fn test_pack(_name: &str, members: &[(&str, &[u8])]) -> (tempfile::TempDir, IconPack) {
    use std::io::Write as _;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("icons.zip");
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (member, data) in members {
            writer.start_file(*member, options).expect("a member");
            writer.write_all(data).expect("the bytes");
        }
        writer.finish().expect("a finished archive");
    }
    std::fs::write(&path, cursor.into_inner()).expect("the archive file");
    (dir, IconPack::at(Some(path)))
}

#[test]
fn a_manifest_key_without_a_file_is_missing_rather_than_a_crash() {
    let manifest: &[u8] = br#"{"name":"Gappy","version":1,"keys":["fit","run"]}"#;
    let svg: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><rect x="2" y="2" width="20" height="20" fill="#fff"/></svg>"##;
    let (_dir, pack) = test_pack(
        "missing-file",
        &[("manifest.json", manifest), ("icons/fit.svg", svg)],
    );
    let cells = pack.grid_cells();
    let state = |icon: Icon| {
        cells
            .iter()
            .find(|cell| cell.icon == icon)
            .map(|cell| cell.state)
    };
    assert_eq!(state(Icon::Fit), Some(IconState::Pack));
    assert_eq!(state(Icon::Run), Some(IconState::Missing));
    assert_eq!(state(Icon::Via), Some(IconState::BuiltIn));
    assert_eq!(pack_count(&cells), 1);
}

#[test]
fn the_window_body_and_cards_are_painted_from_the_theme() {
    let ctx = egui::Context::default();
    for theme in [Theme::Dark, Theme::Midnight, Theme::Light] {
        theme.apply(&ctx);
        let visuals = &ctx.style_of(egui::Theme::Dark).visuals;
        assert_eq!(visuals.window_fill, theme.panel());
        assert_eq!(visuals.panel_fill, theme.panel());
        assert_eq!(cards::grid_fill(theme), theme.panel());
        assert_eq!(cards::card_fill(theme), theme.field());
        assert_eq!(cards::card_hover(theme), theme.hover());
        assert_eq!(cards::card_open(theme), theme.accent_soft());
        assert_eq!(cards::card_line(theme), theme.panel_stroke());
    }
}

#[test]
fn the_ribbon_panes_reserve_the_scrollbar_width() {
    use super::ribbon_editor::{OVERLAY_CLEARANCE, pane_fit, pane_widths};

    let mut floating = egui::style::ScrollStyle::floating();
    floating.bar_width = 6.0;
    floating.bar_inner_margin = 4.0;
    let (content, inset) = pane_fit(400.0, &floating);
    assert!((content - (400.0 - floating.bar_width - floating.bar_inner_margin)).abs() < 1e-6);
    assert_eq!(inset, 0.0);

    // A solid bar already takes its own width out of the content.
    let solid = egui::style::ScrollStyle::solid();
    let (content, inset) = pane_fit(400.0, &solid);
    assert!((content - (400.0 - solid.allocated_width())).abs() < 1e-6);
    assert_eq!(inset, 0.0);

    // Too narrow to reserve the bar: it overlays, and the actions keep the
    // overlay clearance plus the bar's own width.
    let (content, inset) = pane_fit(floating.bar_width + floating.bar_inner_margin, &floating);
    assert_eq!(content, floating.bar_width + floating.bar_inner_margin);
    assert!(
        (inset - (floating.bar_width + floating.bar_inner_margin + OVERLAY_CLEARANCE)).abs() < 1e-6
    );

    // Equal panes, and a narrow window still leaves them side by side.
    for available in [400.0, 120.0, 40.0] {
        let (left, right) = pane_widths(available);
        assert_eq!(left, right, "the panes are equal at {available}");
        assert!(
            left + right <= available,
            "the panes overlap at {available}"
        );
    }
}

#[test]
fn the_last_rows_remove_button_is_not_under_the_bar() {
    use super::ribbon_editor::pane_fit;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    const ROW: f32 = 24.0;
    const PANE: f32 = 240.0;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(PANE, 200.0))
        .build_ui(|ui| {
            egui::ScrollArea::vertical()
                .id_salt("ribbon-order")
                .max_height(140.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let (content, inset) = pane_fit(ui.available_width(), &ui.spacing().scroll);
                    ui.set_width(content);
                    for row in 0..3 {
                        let width = ui.available_width();
                        ui.allocate_ui_with_layout(
                            egui::vec2(width, ROW),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.label(format!("row {row}"));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.add_space(inset);
                                        ui.add(egui::Button::new("x").frame(false));
                                    },
                                );
                            },
                        );
                    }
                    // Overflow the pane while the last row stays visible.
                    ui.add_space(140.0);
                });
        });
    harness.run();
    let remove = harness
        .get_all_by_label("x")
        .last()
        .expect("the last row has a remove button")
        .rect();
    let scroll = harness.ctx.style_of(egui::Theme::Dark).spacing.scroll;
    let bar_left = PANE - crate::widgets::scroll_bar_width(&scroll);
    assert!(
        remove.right() <= bar_left + 1e-3,
        "the remove button ends at {} but the bar starts at {bar_left}",
        remove.right()
    );
}

#[test]
fn choosing_a_mode_selects_its_own_stored_list() {
    use super::ribbon_editor::select_mode;
    use crate::ribbon::{self, RibbonAction};

    let mut layout = Layout::default();
    layout.ribbons.insert(
        Mode::Dfm,
        RibbonArrangement {
            order: vec!["save".to_owned(), "new".to_owned()],
            hidden: Vec::new(),
        },
    );
    assert_eq!(layout.preferences_ribbon_mode, Mode::Cam);

    assert!(
        select_mode(&mut layout.preferences_ribbon_mode, Mode::Dfm),
        "clicking DFM selects it"
    );
    assert_eq!(layout.preferences_ribbon_mode, Mode::Dfm);
    assert_eq!(
        ribbon::order(&layout, layout.preferences_ribbon_mode),
        vec![RibbonAction::Save, RibbonAction::New],
        "the right pane reads Layout.ribbons[DFM]"
    );

    let before = ribbon::order(&layout, Mode::Dfm);
    assert!(
        !select_mode(&mut layout.preferences_ribbon_mode, Mode::Dfm),
        "clicking the active mode changes nothing"
    );
    assert_eq!(ribbon::order(&layout, Mode::Dfm), before);
}

#[test]
fn the_ribbon_mode_survives_a_restart_and_defaults_to_cam() {
    let layout = Layout {
        preferences_ribbon_mode: Mode::Dfm,
        ..Layout::default()
    };
    let text = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&text).unwrap();
    assert_eq!(back.preferences_ribbon_mode, Mode::Dfm);

    // A layout written before the editor remembered its mode opens on CAM.
    let mut value = serde_json::to_value(Layout::default()).unwrap();
    value
        .as_object_mut()
        .unwrap()
        .remove("preferences_ribbon_mode");
    let old: Layout = serde_json::from_value(value).unwrap();
    assert_eq!(old.preferences_ribbon_mode, Mode::Cam);
}

#[test]
fn the_card_grid_uses_two_columns_only_at_the_breakpoint() {
    assert_eq!(cards::grid_columns(cards::TWO_COLUMN_MIN - 0.5), 1);
    assert_eq!(cards::grid_columns(cards::TWO_COLUMN_MIN), 2);
    assert_eq!(cards::grid_columns(900.0), 2);
    assert_eq!(cards::grid_columns(300.0), 1);
}

#[test]
fn the_ribbon_panes_stack_below_their_breakpoint() {
    assert!(ribbon_editor::stacked(ribbon_editor::STACK_WIDTH - 0.5));
    assert!(!ribbon_editor::stacked(ribbon_editor::STACK_WIDTH));
    assert!(!ribbon_editor::stacked(860.0));
}

/// A probe that draws skeleton cards inside the real Preferences window frame.
struct WidthProbe {
    target: egui::Rect,
    force: RectForce,
    seen: Option<egui::Rect>,
    columns: usize,
}

fn width_probe(ui: &mut egui::Ui, state: &mut WidthProbe) {
    let target = state.target;
    let mut open = true;
    let forcing = state.force.step(open, target);
    let window = preferences_frame("preferences-width-probe", target, forcing).open(&mut open);
    let shown = window.show(ui.ctx(), |ui| {
        let inner = ui.available_width();
        ui.set_max_width(inner);
        let content = topic_content_height(target.size());
        ui.set_min_height(content);
        ui.set_max_height(content);
        let columns = cards::grid_columns(inner);
        state.columns = columns;
        let title = "a title long enough to run past a narrow card and keep going";
        let summary = "a summary long enough that it has to wrap inside the card instead of asking the window to grow wider for it";
        for _ in 0..6 {
            ui.columns(columns, |columns_ui| {
                for column in columns_ui {
                    cards::card_row(column, Theme::Dark, title, summary, 12, |ui| {
                        ui.add_space(25.0);
                    });
                }
            });
            ui.add_space(8.0);
        }
    });
    let _ = keep_window_rect(
        &mut state.force,
        TOPIC_WINDOW,
        window_rect(&shown),
        target,
        forcing,
        ui.ctx().content_rect(),
    );
    state.seen = shown.map(|inner| inner.response.rect);
}

fn width_probe_harness(size: [f32; 2]) -> egui_kittest::Harness<'static, WidthProbe> {
    egui_kittest::Harness::builder()
        .with_size([1000.0, 1000.0])
        .build_ui_state(
            width_probe,
            WidthProbe {
                target: egui::Rect::from_min_size(egui::pos2(40.0, 60.0), size.into()),
                force: RectForce::default(),
                seen: None,
                columns: 0,
            },
        )
}

#[test]
fn a_narrow_window_stays_narrow_while_the_grid_is_one_column() {
    let mut harness = width_probe_harness([620.0, 500.0]);
    for _ in 0..4 {
        harness.run();
    }
    let state = harness.state();
    let rect = state.seen.expect("the probe window was shown");
    let outer = state.force.outer_rect(rect);
    assert!(
        (outer.width() - 620.0).abs() <= 2.0,
        "the window grew to {} points wide",
        outer.width()
    );
    assert_eq!(state.columns, 1, "the grid did not drop to one column");
}

#[test]
fn a_wide_window_keeps_the_two_column_grid() {
    let mut harness = width_probe_harness([900.0, 500.0]);
    for _ in 0..4 {
        harness.run();
    }
    let state = harness.state();
    let rect = state.seen.expect("the probe window was shown");
    let outer = state.force.outer_rect(rect);
    assert!(
        (outer.width() - 900.0).abs() <= 2.0,
        "the window did not keep its width: {}",
        outer.width()
    );
    assert_eq!(state.columns, 2, "the grid did not use two columns");
}

#[test]
fn apply_is_enabled_only_while_the_applied_copy_differs() {
    let mut layout = Layout::default();
    let mut applied = layout.clone();
    assert!(!apply_enabled(&layout, &applied), "a fresh copy is clean");

    layout.theme = "light".to_owned();
    assert!(apply_enabled(&layout, &applied), "a changed theme is dirty");

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    let outcome = apply_layout(&layout, &mut applied, &path, 1_700_000_000);
    assert!(matches!(outcome, ApplyOutcome::Saved { .. }), "{outcome:?}");
    assert_eq!(applied, layout, "Apply moved the applied copy");
    assert!(
        !apply_enabled(&layout, &applied),
        "the dirty marker survived Apply"
    );
}

#[test]
fn apply_reads_back_the_confirmation_and_reports_a_failure() {
    let localizer = en();
    let saved = ApplyOutcome::Saved {
        at: "14:32".to_owned(),
    };
    assert_eq!(
        saved.text(&localizer).as_deref(),
        Some("Saved · 14:32"),
        "the window shows the same short confirmation"
    );

    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("not-a-folder");
    std::fs::write(&blocker, "this path is a file, not a folder").unwrap();
    let path = blocker.join("layout.json");
    let mut applied = Layout::default();
    let layout = Layout {
        units_mil: true,
        ..Layout::default()
    };

    let outcome = apply_layout(&layout, &mut applied, &path, 0);
    assert!(
        matches!(outcome, ApplyOutcome::Failed(_)),
        "a write under a file must fail"
    );
    assert_eq!(
        applied,
        Layout::default(),
        "a failed Apply must not claim the change was kept"
    );
    let text = outcome.text(&localizer).unwrap();
    assert!(text.starts_with("Could not save settings:"), "{text}");
    assert!(!text.contains('⟦'), "a key was missing: {text}");
}

#[test]
fn reset_all_settings_waits_for_the_confirmation_and_reverts() {
    let mut layout = Layout {
        theme: "light".to_owned(),
        units_mil: true,
        left: crate::layout::Side {
            width: 501.0,
            ..Default::default()
        },
        ..Layout::default()
    };
    let changed = layout.clone();
    let mut ask = Confirm::default();

    assert!(!ask.take(), "an unasked reset must never fire");
    assert_eq!(layout, changed, "the first click changed a setting");
    ask.ask();
    assert!(ask.armed(), "the first click only asks");
    assert_eq!(layout, changed, "asking changed a setting");
    if ask.take() {
        reset_settings(&mut layout);
    }
    assert_eq!(layout, Layout::default(), "Reset did not revert");
    assert!(!ask.armed(), "the question survived its answer");
}

#[test]
fn the_clock_confirmation_is_a_short_hh_mm() {
    assert_eq!(clock_hh_mm(0), "00:00");
    assert_eq!(clock_hh_mm(14 * 3600 + 32 * 60), "14:32");
    assert_eq!(clock_hh_mm(60), "00:01");
}
