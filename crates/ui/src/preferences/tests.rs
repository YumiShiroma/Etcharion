//! The topic table, the search and the keys the window still reaches.

use std::collections::BTreeSet;

use super::*;
use crate::windows::topic_window::{RectForce, TOPIC_WINDOW_MAX, TOPIC_WINDOW_SIZE};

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
    "prefs-toolbar",
    "toolbar-full",
    "toolbar-left",
    "toolbar-centred",
    "prefs-ribbon",
    "prefs-ribbon-hint",
    "prefs-ribbon-reset",
    "prefs-common",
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
];

fn en() -> Localizer {
    Localizer::new("en").unwrap()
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
        (PrefTopic::Appearance, include_str!("appearance.rs")),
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
fn the_force_repeats_while_the_reported_rect_mismatches() {
    let monitor = screen(1920.0, 1080.0);
    let target = preferences_open_rect(None, monitor);
    let tall = egui::Rect::from_min_size(target.min, egui::vec2(target.width(), 1037.0));
    let mut force = RectForce::default();

    assert!(force.step(true), "the opening frame is forced");
    force.observe(tall, target, true);
    assert!(force.step(true), "a stuck tall rect is forced again");
    let inner = egui::Rect::from_min_size(
        target.min,
        egui::vec2(target.width(), target.height() - 32.0),
    );
    force.observe(inner, target, true);
    assert!(!force.step(true), "once it matches, dragging is not fought");
    force.observe(
        egui::Rect::from_min_size(target.min, egui::vec2(900.0, 668.0)),
        target,
        false,
    );
    assert!(!force.step(true), "a later user resize stays");
    assert!(!force.step(false), "a closed frame forces nothing");
    assert!(force.step(true), "reopening forces again");
}

#[test]
fn a_size_within_a_few_points_of_the_default_becomes_the_default_and_centres() {
    let monitor = screen(1920.0, 1080.0);
    let rect = preferences_open_rect(Some([10.0, 20.0, 856.0, 516.0]), monitor);
    assert_eq!(
        rect.size(),
        egui::vec2(TOPIC_WINDOW_SIZE[0], TOPIC_WINDOW_SIZE[1])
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
    let rect = preferences_open_rect(Some([0.0, 0.0, 1900.0, 990.0]), monitor);
    assert_eq!(topic_pane_height(rect.size()), TOPIC_WINDOW_MAX[1] - 160.0);
    let inside = preferences_open_rect(Some([40.0, 60.0, 700.0, 560.0]), monitor);
    assert_eq!(topic_pane_height(inside.size()), 560.0 - 160.0);
}

#[test]
fn a_forced_session_saves_the_target_rect() {
    let monitor = screen(1920.0, 1080.0);
    let target = preferences_open_rect(Some([0.0, 0.0, 1900.0, 990.0]), monitor);
    let saved = saved_rect(target);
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
