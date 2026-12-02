//! Command palette: the catalogue and the actions it runs.
//!
//! The rows are built from [`RibbonAction::ALL`] plus the few window commands
//! the ribbon does not carry, so a command added to the ribbon is reachable by
//! its name without a second hand-written list. The catalogue is pure data: the
//! window translates it and `Shell` runs one row through the same path a ribbon
//! button uses.

use super::*;
use crate::ribbon::RibbonAction;
use crate::shortcuts::Shortcut;

/// A command reachable from the palette.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum PaletteAction {
    /// A command the ribbon already names.
    Ribbon(RibbonAction),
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
}

/// One row: its stable name, the label key, the binding and what it runs.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct PaletteRow {
    /// The tool or action key, matched by the search beside the label.
    pub(crate) key: &'static str,
    /// The Fluent key the window translates.
    pub(crate) label_key: &'static str,
    /// The binding the row prints, when the table has one.
    pub(crate) shortcut: Option<Shortcut>,
    /// The command a click runs.
    pub(crate) action: PaletteAction,
}

/// The rows the ribbon does not carry.
const EXTRA_ROWS: [PaletteRow; 4] = [
    PaletteRow {
        key: "help",
        label_key: "action-help",
        shortcut: Some(Shortcut::Help),
        action: PaletteAction::Help,
    },
    PaletteRow {
        key: "left",
        label_key: "action-collapse-left",
        shortcut: Some(Shortcut::LeftStack),
        action: PaletteAction::Left,
    },
    PaletteRow {
        key: "right",
        label_key: "action-collapse-right",
        shortcut: Some(Shortcut::RightStack),
        action: PaletteAction::Right,
    },
    PaletteRow {
        key: "workspaces",
        label_key: "action-workspaces",
        shortcut: None,
        action: PaletteAction::Workspaces,
    },
];

/// Every command, one row each: the modes, the ribbon catalogue and the window
/// commands.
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
            action: PaletteAction::Mode(*mode),
        })
        .collect();
    rows.extend(RibbonAction::ALL.into_iter().map(|action| PaletteRow {
        key: action.key(),
        label_key: action.label_key(),
        shortcut: action.shortcut(),
        action: PaletteAction::Ribbon(action),
    }));
    rows.extend(EXTRA_ROWS);
    rows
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

impl Shell {
    /// Translates one row into the pair the window draws.
    pub(crate) fn palette_label(&self, row: PaletteRow) -> (String, String) {
        (
            self.localizer.tr(row.label_key),
            self.shortcut_hint_or_blank(row.shortcut),
        )
    }

    /// Runs one palette command through the ribbon's own path.
    pub(crate) fn run_palette_action(&mut self, action: PaletteAction) {
        match action {
            PaletteAction::Ribbon(action) => self.run_ribbon_action(action),
            PaletteAction::Mode(mode) => self.set_mode(mode),
            PaletteAction::Help => self.menus.show_help = true,
            PaletteAction::Left => self.layout.left.collapsed = !self.layout.left.collapsed,
            PaletteAction::Right => self.layout.right.collapsed = !self.layout.right.collapsed,
            PaletteAction::Workspaces => self.menus.show_workspaces = true,
        }
    }
}

#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
