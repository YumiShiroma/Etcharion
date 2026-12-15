//! The palette's catalogue: one row per command, and the coverage gate.

use super::*;

/// The edit commands one palette row can arm.
fn commands_of(action: PaletteAction) -> Vec<Command> {
    match action {
        PaletteAction::RotateCcw => vec![Command::Rotate(-90.0)],
        PaletteAction::Arm(command) => vec![command],
        PaletteAction::Ribbon(action) => match action {
            RibbonAction::Copy => vec![Command::Copy],
            RibbonAction::Rotate => vec![Command::Rotate(90.0)],
            RibbonAction::Align => vec![Command::Align],
            RibbonAction::Oversize => vec![Command::Oversize],
            RibbonAction::QuickPart => vec![Command::QuickPart],
            RibbonAction::DrawFlash => vec![Command::DrawFlash],
            RibbonAction::Tool(Tool::Delete) => vec![Command::Delete],
            RibbonAction::Tool(Tool::Net) => vec![Command::Net],
            RibbonAction::Tool(Tool::Via) => vec![Command::Via],
            RibbonAction::Tool(Tool::Connect) => vec![Command::Connect],
            RibbonAction::Tool(Tool::Trim) => {
                vec![
                    Command::Trim(TrimMode::Object),
                    Command::Trim(TrimMode::Line),
                ]
            }
            RibbonAction::Tool(Tool::StencilAperture) => vec![Command::StencilAperture],
            RibbonAction::Tool(Tool::CollectFiducials) => vec![Command::CollectFiducials],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

#[test]
fn every_ribbon_entry_is_a_row_or_an_expanded_submenu() {
    let rows = catalogue();
    for action in RibbonAction::ALL {
        let rowed = rows
            .iter()
            .filter(|row| row.action == PaletteAction::Ribbon(action))
            .count();
        if rowed > 0 {
            assert_eq!(rowed, 1, "{} has {rowed} rows", action.key());
            continue;
        }
        let (_, children) = SUBMENU_CHILDREN
            .iter()
            .find(|(header, _)| *header == action)
            .unwrap_or_else(|| {
                panic!(
                    "{} has no palette row and is no submenu header",
                    action.key()
                )
            });
        assert!(!children.is_empty(), "{} expanded to nothing", action.key());
        for key in *children {
            assert!(
                rows.iter().any(|row| row.key == *key),
                "{} is a child of {} and not a row",
                key,
                action.key()
            );
        }
    }
    for (header, _) in SUBMENU_CHILDREN {
        assert!(
            RibbonAction::ALL.contains(header),
            "{} is not a ribbon entry",
            header.key()
        );
        assert!(
            !rows
                .iter()
                .any(|row| row.action == PaletteAction::Ribbon(*header)),
            "{} is a header and must not run from the palette",
            header.key()
        );
    }
}

#[test]
fn every_row_names_a_label_key_in_both_locales() {
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).expect("the test locale loads");
        for row in catalogue() {
            assert!(
                localizer.has(row.label_key),
                "{locale} is missing {} ({})",
                row.label_key,
                row.key
            );
        }
    }
}

#[test]
fn palette_labels_are_unique_in_both_locales() {
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).expect("the test locale loads");
        let mut seen = Vec::new();
        for row in catalogue() {
            let label = localizer.tr(row.label_key);
            assert!(
                !seen.contains(&label),
                "{locale} prints {label:?} twice ({} and another row)",
                row.key
            );
            seen.push(label);
        }
    }
}

#[test]
fn the_catalogue_action_matches_the_ribbon_action_for_its_key() {
    let rows = catalogue();
    for action in RibbonAction::ALL {
        if is_header(action) {
            continue;
        }
        let row = rows
            .iter()
            .find(|row| row.key == action.key())
            .expect("every runnable ribbon action has a row");
        assert_eq!(
            row.action,
            PaletteAction::Ribbon(action),
            "{} runs something else in the palette",
            action.key()
        );
        assert_eq!(
            row.label_key,
            action.label_key(),
            "{} changed its name",
            action.key()
        );
        assert_eq!(
            row.shortcut,
            action.shortcut(),
            "{} prints a different binding",
            action.key()
        );
    }
}

#[test]
fn the_search_reads_the_label_the_key_and_the_binding() {
    let row = PaletteRow {
        key: "stencil_aperture",
        label_key: "action-new-stencil-aperture",
        shortcut: Some(Shortcut::Measure),
        mode: None,
        action: PaletteAction::Ribbon(RibbonAction::Tool(Tool::StencilAperture)),
    };
    assert!(matches(&row, "New stencil aperture", "", "stencil"));
    assert!(
        matches(&row, "New stencil aperture", "", "STENCIL_AP"),
        "the tool key is searchable"
    );
    assert!(
        matches(&row, "New stencil aperture", "Ctrl+M", "ctrl+m"),
        "the binding is searchable"
    );
    assert!(matches(&row, "New stencil aperture", "", "  "));
    assert!(!matches(&row, "New stencil aperture", "Ctrl+M", "viacut"));
}

#[test]
fn every_edit_command_has_a_row() {
    let rows = catalogue();
    for &command in Command::ALL {
        assert!(
            rows.iter()
                .any(|row| commands_of(row.action).contains(&command)),
            "{command:?} is in Command::ALL but has no palette row"
        );
    }
}

#[test]
fn the_mirror_axes_and_the_anticlockwise_turn_run_their_commands() {
    let rows = catalogue();
    for (key, shortcut, action) in [
        (
            "mirror_x",
            Shortcut::MirrorX,
            PaletteAction::Arm(Command::MirrorX),
        ),
        (
            "mirror_y",
            Shortcut::MirrorY,
            PaletteAction::Arm(Command::MirrorY),
        ),
        (
            "rotate_ccw",
            Shortcut::RotateAnticlockwise,
            PaletteAction::RotateCcw,
        ),
    ] {
        let row = rows
            .iter()
            .find(|row| row.key == key)
            .unwrap_or_else(|| panic!("{key} has no row"));
        assert_eq!(row.shortcut, Some(shortcut), "{key} prints another key");
        assert_eq!(row.action, action, "{key} runs something else");
    }
}

#[test]
fn the_palette_names_the_anticlockwise_turn_in_both_locales() {
    let rows = catalogue();
    let anticlockwise = rows
        .iter()
        .find(|row| row.key == "rotate_ccw")
        .expect("rotate_ccw has a row");
    assert_eq!(anticlockwise.label_key, "action-rotate-ccw");
    assert_eq!(anticlockwise.action, PaletteAction::RotateCcw);
    let clockwise = rows
        .iter()
        .find(|row| row.key == "rotate")
        .expect("the ribbon Rotate row exists");
    assert_eq!(clockwise.label_key, "action-rotate");
    for (locale, label) in [
        ("en", "Rotate 90° anticlockwise"),
        ("ru", "Повернуть на 90° против часовой"),
    ] {
        let localizer = Localizer::new(locale).expect("the test locale loads");
        assert_eq!(localizer.tr(anticlockwise.label_key), label);
        assert_ne!(
            localizer.tr(clockwise.label_key),
            label,
            "{locale} gives both palette rows the same name"
        );
    }
}

#[test]
fn the_stencil_datum_is_offered_in_every_mode() {
    let has_stencil = |rows: Vec<PaletteRow>| {
        rows.iter()
            .any(|row| row.action == PaletteAction::Origin(OriginKind::Stencil))
    };
    for mode in Mode::ALL {
        assert!(
            has_stencil(catalogue_for(mode)),
            "{mode:?} lacks the stencil datum"
        );
    }
    let stencil = catalogue()
        .into_iter()
        .find(|row| row.action == PaletteAction::Origin(OriginKind::Stencil))
        .expect("the stencil datum is in the static table");
    assert_eq!(stencil.mode, None);
}

#[test]
fn the_menu_commands_are_rows_without_a_binding() {
    let rows = catalogue();
    for (key, label_key) in [
        ("delete_part", "action-delete-part"),
        ("draw_flash", "action-draw-flash"),
    ] {
        let row = rows
            .iter()
            .find(|row| row.key == key)
            .unwrap_or_else(|| panic!("{key} has no row"));
        assert_eq!(row.label_key, label_key);
        assert_eq!(row.shortcut, None, "{key} printed a binding it lacks");
    }
}

#[test]
fn every_origin_child_is_a_row() {
    let rows = catalogue();
    for kind in ORIGIN_KINDS {
        let key = origin_key(kind);
        assert!(
            rows.iter()
                .any(|row| row.key == key && row.label_key == key),
            "{key} is missing from the origins expansion"
        );
    }
}

#[test]
fn the_armed_row_is_the_one_the_palette_marks() {
    let armed = Some(Armed::Pending(Pending::Copy));
    assert!(row_armed(PaletteAction::Ribbon(RibbonAction::Copy), armed));
    assert!(row_armed(PaletteAction::Arm(Command::Copy), armed));
    assert!(!row_armed(
        PaletteAction::Ribbon(RibbonAction::Tool(Tool::Move)),
        armed
    ));
    assert!(!row_armed(PaletteAction::Ribbon(RibbonAction::Copy), None));

    let rotate = Some(Armed::Panel(crate::panels::PanelTool::Rotate));
    assert!(row_armed(
        PaletteAction::Ribbon(RibbonAction::Rotate),
        rotate
    ));
    assert!(row_armed(
        PaletteAction::Ribbon(RibbonAction::Tool(Tool::RotateTabs)),
        rotate
    ));

    let origin = Some(Armed::Origin(OriginKind::Grid));
    assert!(row_armed(PaletteAction::Origin(OriginKind::Grid), origin));
    assert!(!row_armed(PaletteAction::Origin(OriginKind::Space), origin));
}

#[test]
fn the_cancel_and_armed_rows_have_both_locales() {
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).expect("the test locale loads");
        for key in ["palette-armed", "palette-cancel-armed"] {
            assert!(localizer.has(key), "{locale} is missing {key}");
        }
    }
}

#[test]
fn the_non_ribbon_rows_stay_reachable_by_name() {
    let rows = catalogue();
    for mode in Mode::ALL {
        assert!(
            rows.iter()
                .any(|row| row.action == PaletteAction::Mode(mode)),
            "{mode:?} has no row"
        );
    }
    for action in [
        PaletteAction::Help,
        PaletteAction::Left,
        PaletteAction::Right,
    ] {
        assert!(
            rows.iter().any(|row| row.action == action),
            "{action:?} has no row"
        );
    }
    assert!(
        rows.iter()
            .any(|row| row.action == PaletteAction::Ribbon(RibbonAction::Workspaces)),
        "Workspaces is a ribbon row now"
    );
}
