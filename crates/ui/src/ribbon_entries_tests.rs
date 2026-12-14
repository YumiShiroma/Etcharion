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

#[test]
fn the_new_catalogue_keys_are_adopted_at_the_end_once() {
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
    let before: Vec<(Mode, Vec<RibbonAction>)> = Mode::ALL
        .into_iter()
        .map(|mode| (mode, actions(&order(&layout, mode))))
        .collect();

    assert!(adopt(&mut layout), "the new commands were not adopted");
    for (mode, old) in before {
        let now = actions(&order(&layout, mode));
        assert_eq!(
            &now[..old.len()],
            &old[..],
            "{mode:?}: adoption moved an owner's entry"
        );
        let expected: Vec<RibbonAction> = NEW_ENTRIES
            .into_iter()
            .filter(|action| action.applies(mode))
            .collect();
        assert_eq!(&now[old.len()..], &expected[..], "{mode:?} tail");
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
