//! Command palette: the catalogue and the actions it runs.
//!
//! The rows are built from [`RibbonAction::ALL`] plus the few window commands
//! the ribbon does not carry, so a command added to the ribbon is reachable by
//! its name without a second hand-written list. The catalogue is pure data: the
//! window translates it and `Shell` runs one row through the same path a ribbon
//! button uses.

use super::*;
use crate::origins_ui::origin_key;
use crate::ribbon::RibbonAction;
use crate::shortcuts::Shortcut;

/// A command reachable from the palette.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum PaletteAction {
    /// A command the ribbon already names.
    Ribbon(RibbonAction),
    /// Arm one of the origins.
    Origin(OriginKind),
    /// Arm an edit command over the objects picked afterwards.
    Arm(Command),
    /// Rotate the collected objects anticlockwise.
    RotateCcw,
    /// Switch the workspace mode.
    Mode(Mode),
    /// Open this help window.
    Help,
    /// Collapse or reopen the left stack.
    Left,
    /// Collapse or reopen the right stack.
    Right,
    /// Open the workspace manager.
    Workspaces,
    /// Drop whatever owns the next click.
    Cancel,
}

/// One row: its stable name, the label key, the binding and what it runs.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct PaletteRow {
    /// The tool or action key, matched by the search beside the label.
    pub(crate) key: &'static str,
    /// The Fluent key the window translates.
    pub(crate) label_key: &'static str,
    /// The binding the row prints, when the table has one.
    pub(crate) shortcut: Option<Shortcut>,
    /// The one mode that lists this row, or every mode when absent.
    pub(crate) mode: Option<Mode>,
    /// The command a click runs.
    pub(crate) action: PaletteAction,
}

/// The submenu headers the palette does not run, and the children that replace
/// them.
///
/// A header is right on the ribbon, where it opens a menu, but a palette row
/// that runs nothing is a dead entry. Expanding it here keeps both tables
/// together: a new header added to the ribbon fails the coverage test until its
/// children are rows.
pub(crate) const SUBMENU_CHILDREN: &[(RibbonAction, &[&str])] = &[
    (
        RibbonAction::Origins,
        &[
            "origin-space",
            "origin-grid",
            "origin-film-box",
            "origin-panel-array",
            "origin-stencil",
        ],
    ),
    (RibbonAction::Mirror, &["mirror_x", "mirror_y"]),
];

/// The origins the Origins submenu offers, the Stencil datum included.
const ORIGIN_KINDS: [OriginKind; 5] = [
    OriginKind::Space,
    OriginKind::Grid,
    OriginKind::FilmBox,
    OriginKind::PanelArray,
    OriginKind::Stencil,
];

/// The rows the ribbon does not carry: window commands, the expanded mirror
/// axes, the anticlockwise turn and the two menu commands.
const EXTRA_ROWS: [PaletteRow; 9] = [
    PaletteRow {
        key: "help",
        label_key: "action-help",
        shortcut: Some(Shortcut::Help),
        mode: None,
        action: PaletteAction::Help,
    },
    PaletteRow {
        key: "left",
        label_key: "action-collapse-left",
        shortcut: Some(Shortcut::LeftStack),
        mode: None,
        action: PaletteAction::Left,
    },
    PaletteRow {
        key: "right",
        label_key: "action-collapse-right",
        shortcut: Some(Shortcut::RightStack),
        mode: None,
        action: PaletteAction::Right,
    },
    PaletteRow {
        key: "workspaces",
        label_key: "action-workspaces",
        shortcut: None,
        mode: None,
        action: PaletteAction::Workspaces,
    },
    PaletteRow {
        key: "mirror_x",
        label_key: "action-mirror-x",
        shortcut: Some(Shortcut::MirrorX),
        mode: None,
        action: PaletteAction::Arm(Command::MirrorX),
    },
    PaletteRow {
        key: "mirror_y",
        label_key: "action-mirror-y",
        shortcut: Some(Shortcut::MirrorY),
        mode: None,
        action: PaletteAction::Arm(Command::MirrorY),
    },
    PaletteRow {
        key: "rotate_ccw",
        label_key: "action-rotate-ccw",
        shortcut: Some(Shortcut::RotateAnticlockwise),
        mode: None,
        action: PaletteAction::RotateCcw,
    },
    PaletteRow {
        key: "delete_part",
        label_key: "action-delete-part",
        shortcut: None,
        mode: None,
        action: PaletteAction::Arm(Command::DeletePart),
    },
    PaletteRow {
        key: "draw_flash",
        label_key: "action-draw-flash",
        shortcut: None,
        mode: None,
        action: PaletteAction::Arm(Command::DrawFlash),
    },
];

/// Every command, one row each: the modes, the ribbon catalogue, the submenu
/// children and the window commands.
///
/// No `Shell` and no GPU: a test checks coverage over this table alone. A
/// ribbon row reads its key, label and binding from the ribbon entry, so a
/// palette row and a ribbon button cannot name the same command differently.
pub(crate) fn catalogue() -> Vec<PaletteRow> {
    let mut rows: Vec<PaletteRow> = Mode::ALL
        .iter()
        .map(|mode| PaletteRow {
            key: mode.key(),
            label_key: mode.key(),
            shortcut: None,
            mode: None,
            action: PaletteAction::Mode(*mode),
        })
        .collect();
    rows.extend(
        RibbonAction::ALL
            .into_iter()
            .filter(|action| !is_header(*action))
            .map(|action| PaletteRow {
                key: action.key(),
                label_key: action.label_key(),
                shortcut: action.shortcut(),
                mode: None,
                action: PaletteAction::Ribbon(action),
            }),
    );
    rows.extend(EXTRA_ROWS);
    rows.extend(ORIGIN_KINDS.into_iter().map(|kind| PaletteRow {
        key: origin_key(kind),
        label_key: origin_key(kind),
        shortcut: None,
        mode: None,
        action: PaletteAction::Origin(kind),
    }));
    rows
}

/// Every row the palette shows in `mode`.
pub(crate) fn catalogue_for(mode: Mode) -> Vec<PaletteRow> {
    catalogue()
        .into_iter()
        .filter(|row| row.mode.is_none_or(|only| only == mode))
        .collect()
}

/// Whether `action` is a submenu header the palette expands instead of running.
pub(crate) fn is_header(action: RibbonAction) -> bool {
    SUBMENU_CHILDREN.iter().any(|(header, _)| *header == action)
}

/// Whether `query` names a row by its label, its key or its binding.
///
/// Case is folded on both sides, so `copy`, `Ctrl+C` and the translated name
/// all find the same row.
pub(crate) fn matches(row: &PaletteRow, label: &str, hint: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || label.to_lowercase().contains(&query)
        || row.key.to_lowercase().contains(&query)
        || hint.to_lowercase().contains(&query)
}

/// Whether a palette row names the current owner of the next click.
///
/// The table is free of `Shell`, so the row labels and the ribbon's amber
/// state read the same [`Shell::armed`] answer through one mapping.
pub(crate) fn row_armed(action: PaletteAction, armed: Option<Armed>) -> bool {
    match action {
        PaletteAction::Ribbon(action) => crate::chrome::toolbar::armed_action(action, armed),
        PaletteAction::Arm(command) => armed == Some(Armed::Pending(command.pending())),
        PaletteAction::RotateCcw => armed == Some(Armed::Pending(Pending::Rotate(-90.0))),
        PaletteAction::Origin(kind) => armed == Some(Armed::Origin(kind)),
        PaletteAction::Mode(_)
        | PaletteAction::Help
        | PaletteAction::Left
        | PaletteAction::Right
        | PaletteAction::Workspaces
        | PaletteAction::Cancel => false,
    }
}

impl Shell {
    /// Translates one row into the pair the window draws.
    pub(crate) fn palette_label(&self, row: PaletteRow) -> (String, String) {
        let armed = self.armed();
        let mut label = self.localizer.tr(row.label_key);
        if row_armed(row.action, armed) {
            label = format!("{label} · {}", self.localizer.tr("palette-armed"));
        }
        (label, self.shortcut_hint_or_blank(row.shortcut))
    }

    /// Runs one palette command through the ribbon's own path.
    pub(crate) fn run_palette_action(&mut self, action: PaletteAction) {
        match action {
            PaletteAction::Ribbon(action) => self.run_ribbon_action(action),
            PaletteAction::Origin(kind) => self.arm_origin(kind),
            PaletteAction::RotateCcw => self.arm_rotate(-90.0),
            PaletteAction::Arm(command) => self.arm_command(command),
            PaletteAction::Mode(mode) => self.set_mode(mode),
            PaletteAction::Help => self.menus.show_help = true,
            PaletteAction::Left => self.layout.left.collapsed = !self.layout.left.collapsed,
            PaletteAction::Right => self.layout.right.collapsed = !self.layout.right.collapsed,
            PaletteAction::Workspaces => self.menus.show_workspaces = true,
            PaletteAction::Cancel => self.disarm_all(),
        }
    }
}

#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
