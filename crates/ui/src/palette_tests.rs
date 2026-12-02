//! The palette's catalogue: one row per command, and the coverage gate.

use super::*;

/// The edit commands the catalogue deliberately does not give a row of their
/// own, and why. A command added to [`Command::ALL`] without a row must be
/// recorded here, so the gap is a decision rather than an omission.
const NOT_A_ROW: &[(Command, &str)] = &[
    (
        Command::Rotate(-90.0),
        "the anticlockwise turn is the shortcut of the Rotate row, not a second button",
    ),
    (
        Command::MirrorX,
        "the Mirror row opens both mirror axes as one menu",
    ),
    (
        Command::MirrorY,
        "the Mirror row opens both mirror axes as one menu",
    ),
    (
        Command::DeletePart,
        "the parts table deletes the part set it owns",
    ),
    (
        Command::DrawFlash,
        "the Edit menu arms it; the ribbon catalogue names no Draw flash row",
    ),
];

/// The edit commands one ribbon row can arm.
fn commands_of(action: RibbonAction) -> Vec<Command> {
    match action {
        RibbonAction::Copy => vec![Command::Copy],
        RibbonAction::Rotate => vec![Command::Rotate(90.0)],
        RibbonAction::Align => vec![Command::Align],
        RibbonAction::Oversize => vec![Command::Oversize],
        RibbonAction::QuickPart => vec![Command::QuickPart],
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
        _ => Vec::new(),
    }
}

#[test]
fn every_ribbon_action_has_exactly_one_palette_row() {
    let rows = catalogue();
    for action in RibbonAction::ALL {
        let matching = rows
            .iter()
            .filter(|row| row.action == PaletteAction::Ribbon(action) && row.key == action.key())
            .count();
        assert_eq!(matching, 1, "{} has {matching} rows", action.key());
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
        let row = rows
            .iter()
            .find(|row| row.key == action.key())
            .expect("every ribbon action has a row");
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
fn every_edit_command_has_a_row_or_a_recorded_reason() {
    let rows = catalogue();
    for &command in Command::ALL {
        let rowed = rows.iter().any(|row| match row.action {
            PaletteAction::Ribbon(action) => commands_of(action).contains(&command),
            _ => false,
        });
        let excused = NOT_A_ROW
            .iter()
            .find(|(other, _)| *other == command)
            .map(|(_, reason)| {
                assert!(!reason.is_empty(), "{command:?} has an empty reason");
            })
            .is_some();
        assert!(
            rowed || excused,
            "{command:?} is in Command::ALL but has no palette row and no reason"
        );
    }
    for (command, _) in NOT_A_ROW {
        assert!(
            Command::ALL.contains(command),
            "{command:?} is listed as not a row but is not a command"
        );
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
        PaletteAction::Workspaces,
    ] {
        assert!(
            rows.iter().any(|row| row.action == action),
            "{action:?} has no row"
        );
    }
}
