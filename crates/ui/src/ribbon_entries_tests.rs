//! Ribbon entries added from the menus: names, keys, states, adoption.

use super::*;

fn actions(entries: &[RibbonEntry]) -> Vec<RibbonAction> {
    entries.iter().filter_map(|entry| entry.action()).collect()
}

/// The entries added after the owner could not find Draw to flash in the
/// Preferences ribbon catalogue.
const NEW_ENTRIES: [RibbonAction; 16] = [
    RibbonAction::DrawFlash,
    RibbonAction::AddFlash,
    RibbonAction::AddText,
    RibbonAction::AddPolygon,
    RibbonAction::AddCircle,
    RibbonAction::AddEllipse,
    RibbonAction::AddArc,
    RibbonAction::Recognise,
    RibbonAction::Parts,
    RibbonAction::Film,
    RibbonAction::Find,
    RibbonAction::SaveAs,
    RibbonAction::Export,
    RibbonAction::Print,
    RibbonAction::Workspaces,
    RibbonAction::Preferences,
];

#[test]
fn the_menu_commands_are_in_the_catalogue_with_names_icons_and_hints() {
    let hints: [(RibbonAction, &str, Option<&str>); 16] = [
        (
            RibbonAction::DrawFlash,
            "draw_flash",
            Some("hint-tool-pick"),
        ),
        (RibbonAction::AddFlash, "add_flash", Some("flash-hint")),
        (RibbonAction::AddText, "add_text", Some("text-hint")),
        (
            RibbonAction::AddPolygon,
            "add_polygon",
            Some("polygon-hint"),
        ),
        (RibbonAction::AddCircle, "add_circle", Some("circle-hint")),
        (
            RibbonAction::AddEllipse,
            "add_ellipse",
            Some("ellipse-hint"),
        ),
        (RibbonAction::AddArc, "add_arc", Some("arc-hint")),
        (RibbonAction::Recognise, "recognise", Some("recognise-hint")),
        (RibbonAction::Parts, "parts", None),
        (RibbonAction::Film, "film", None),
        (RibbonAction::Find, "find", None),
        (RibbonAction::SaveAs, "save_as", None),
        (RibbonAction::Export, "export", None),
        (RibbonAction::Print, "print", None),
        (RibbonAction::Workspaces, "workspaces", None),
        (RibbonAction::Preferences, "preferences", None),
    ];
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).expect("the test locale loads");
        for (action, key, hint) in hints {
            assert_eq!(action.key(), key, "{action:?}");
            assert_eq!(RibbonAction::from_key(key), Some(action), "{key}");
            assert!(catalogue().contains(&action), "{key} left the catalogue");
            assert!(
                localizer.has(action.label_key()),
                "{locale} is missing {}",
                action.label_key()
            );
            assert!(
                Icon::ALL.contains(&action.icon()),
                "{key} has an icon outside the set"
            );
            if let Some(hint) = hint {
                assert_eq!(action.hint_key(), Some(hint), "{key} hint");
                assert!(localizer.has(hint), "{locale} is missing {hint}");
            }
        }
    }
    for action in [
        RibbonAction::AddFlash,
        RibbonAction::AddText,
        RibbonAction::AddPolygon,
        RibbonAction::AddCircle,
        RibbonAction::AddEllipse,
        RibbonAction::AddArc,
    ] {
        assert!(action.applies(Mode::Cam));
        assert!(action.applies(Mode::Panelize));
        assert!(action.applies(Mode::Stencil));
        assert!(!action.applies(Mode::Dfm), "{} in DFM", action.key());
    }
    for action in NEW_ENTRIES {
        if !matches!(
            action,
            RibbonAction::AddFlash
                | RibbonAction::AddText
                | RibbonAction::AddPolygon
                | RibbonAction::AddCircle
                | RibbonAction::AddEllipse
                | RibbonAction::AddArc
        ) {
            for mode in Mode::ALL {
                assert!(action.applies(mode), "{} skipped in {mode:?}", action.key());
            }
        }
    }
}

#[test]
fn the_new_arming_rows_light_the_state_the_menu_arms() {
    use crate::chrome::toolbar::armed_action;
    use crate::round::RoundKind;
    let cases = [
        (RibbonAction::DrawFlash, Armed::Pending(Pending::DrawFlash)),
        (RibbonAction::AddFlash, Armed::Flash),
        (RibbonAction::AddText, Armed::Text),
        (RibbonAction::AddPolygon, Armed::Polygon),
        (RibbonAction::AddCircle, Armed::Round(RoundKind::Circle)),
        (RibbonAction::AddEllipse, Armed::Round(RoundKind::Ellipse)),
        (RibbonAction::AddArc, Armed::Round(RoundKind::Arc)),
    ];
    for (action, armed) in cases {
        assert!(armed_action(action, Some(armed)), "{action:?} stays dark");
        assert!(
            !armed_action(action, None),
            "{action:?} lit with nothing armed"
        );
        assert!(
            !armed_action(action, Some(Armed::Move)),
            "{action:?} lit by another owner"
        );
    }
    assert!(!armed_action(
        RibbonAction::AddCircle,
        Some(Armed::Round(RoundKind::Ellipse))
    ));
    assert!(armed_action(
        RibbonAction::DrawFlash,
        Some(Armed::Pending(Pending::DrawFlash))
    ));
}

#[test]
fn the_window_rows_open_the_same_window_as_the_menu() {
    use crate::ribbon::RibbonWindow;
    for (action, window) in [
        (RibbonAction::Recognise, RibbonWindow::Recognition),
        (RibbonAction::Parts, RibbonWindow::Parts),
        (RibbonAction::Film, RibbonWindow::Film),
        (RibbonAction::Workspaces, RibbonWindow::Workspaces),
        (RibbonAction::Preferences, RibbonWindow::Preferences),
    ] {
        assert_eq!(action.window(), Some(window), "{}", action.key());
    }
    assert_eq!(RibbonAction::Find.window(), None);
    for source in [
        include_str!("chrome/top_bar.rs"),
        include_str!("chrome/view_menu.rs"),
        include_str!("chrome/menus.rs"),
        include_str!("chrome/toolbar.rs"),
    ] {
        assert!(
            source.contains("open_ribbon_window"),
            "a menu route bypasses the shared window flag"
        );
    }
}

/// A layout saved before the new catalogue entries existed: each mode has its
/// factory order and hidden set as they were, without the new keys, and
/// `ribbon_seen` lists only the old catalogue.
fn layout_before_new_entries() -> Layout {
    let mut layout = Layout::default();
    for mode in Mode::ALL {
        let mut arrangement = factory(mode);
        arrangement
            .hidden
            .retain(|key| !NEW_ENTRIES.iter().any(|action| action.key() == key));
        layout.ribbons.insert(mode, arrangement);
    }
    layout.ribbon_seen = catalogue()
        .iter()
        .filter(|action| !NEW_ENTRIES.contains(action))
        .map(|action| action.key().to_owned())
        .collect();
    layout
}

#[test]
fn an_existing_layout_gets_the_new_commands_hidden_not_visible() {
    let mut layout = layout_before_new_entries();
    let before_order: Vec<(Mode, Vec<RibbonEntry>)> = Mode::ALL
        .into_iter()
        .map(|mode| (mode, order(&layout, mode)))
        .collect();
    let before_visible: Vec<(Mode, Vec<RibbonAction>)> = Mode::ALL
        .into_iter()
        .map(|mode| (mode, actions(&actions_for(&layout, mode))))
        .collect();

    assert!(adopt(&mut layout), "the new commands were not adopted");
    for (mode, old) in before_order {
        assert_eq!(
            order(&layout, mode),
            old,
            "{mode:?}: adopt changed the order"
        );
        for action in NEW_ENTRIES {
            if action.applies(mode) {
                assert!(
                    hidden(&layout, mode, action),
                    "{} was not hidden in {mode:?}",
                    action.key()
                );
                assert!(
                    !actions(&order(&layout, mode)).contains(&action),
                    "{} was appended to {mode:?}",
                    action.key()
                );
            }
        }
    }
    for (mode, old) in before_visible {
        assert_eq!(
            actions(&actions_for(&layout, mode)),
            old,
            "{mode:?}: the visible ribbon changed"
        );
    }
    for action in NEW_ENTRIES {
        assert!(
            layout.ribbon_seen.iter().any(|key| key == action.key()),
            "{} was not recorded as seen",
            action.key()
        );
    }
    assert!(!adopt(&mut layout), "a second load adopted again");
}

#[test]
fn a_new_command_the_factory_shows_is_appended_not_hidden() {
    let mut layout = layout_before_new_entries();
    let action = RibbonAction::Tool(Tool::Stackup);
    let cam = layout.ribbons.get_mut(&Mode::Cam).expect("Cam arrangement");
    cam.order.retain(|key| key != action.key());
    layout.ribbon_seen.retain(|key| key != action.key());
    assert!(!hidden(&layout, Mode::Cam, action));
    assert!(!actions(&order(&layout, Mode::Cam)).contains(&action));

    assert!(adopt(&mut layout), "the shown command was not adopted");
    assert!(
        !hidden(&layout, Mode::Cam, action),
        "a shown command was hidden"
    );
    assert!(
        actions(&order(&layout, Mode::Cam)).contains(&action),
        "the shown command was not appended"
    );
    assert!(
        actions(&actions_for(&layout, Mode::Cam)).contains(&action),
        "the shown command is not visible"
    );
}

#[test]
fn a_saved_layout_listing_a_new_command_keeps_it_visible() {
    let mut layout = layout_before_new_entries();
    layout
        .ribbons
        .get_mut(&Mode::Cam)
        .expect("Cam arrangement")
        .order
        .push(RibbonAction::DrawFlash.key().to_owned());
    layout.ribbon_seen.retain(|key| key != "draw_flash");

    assert!(
        adopt(&mut layout),
        "the remaining commands were not adopted"
    );
    assert!(
        !hidden(&layout, Mode::Cam, RibbonAction::DrawFlash),
        "a listed command was hidden"
    );
    assert!(
        actions(&order(&layout, Mode::Cam)).contains(&RibbonAction::DrawFlash),
        "a listed command was dropped from the order"
    );
    assert!(
        actions(&actions_for(&layout, Mode::Cam)).contains(&RibbonAction::DrawFlash),
        "a listed command is no longer visible"
    );
}

#[test]
fn the_owners_cam_layout_shows_the_same_ribbon_after_adopt() {
    let mut layout = layout_before_new_entries();
    let owner_order = [
        "new",
        "save",
        "open",
        "import",
        "undo",
        "redo",
        "separator",
        "move",
        "copy",
        "rotate",
        "mirror",
        "delete",
        "separator",
        "origins",
        "measure",
        "trim_line",
        "align",
        "oversize",
        "quick_part",
        "separator",
        "report",
        "stackup",
        "new_footprint",
    ];
    let cam = layout.ribbons.get_mut(&Mode::Cam).expect("Cam arrangement");
    cam.order = owner_order.iter().map(|key| (*key).to_owned()).collect();
    cam.hidden = vec!["fit".to_owned(), "fit_window".to_owned(), "pour".to_owned()];
    let before_entries = order(&layout, Mode::Cam);
    let before_visible = actions(&actions_for(&layout, Mode::Cam));

    assert!(adopt(&mut layout), "the owner's layout was not repaired");
    assert_eq!(
        order(&layout, Mode::Cam),
        before_entries,
        "the owner's cam order was rewritten"
    );
    assert_eq!(
        actions(&actions_for(&layout, Mode::Cam)),
        before_visible,
        "the owner's cam ribbon gained a visible row"
    );
    for action in NEW_ENTRIES {
        assert!(
            hidden(&layout, Mode::Cam, action),
            "{} is not hidden in the owner's cam ribbon",
            action.key()
        );
    }
    assert!(!adopt(&mut layout), "a second load repaired again");
}
