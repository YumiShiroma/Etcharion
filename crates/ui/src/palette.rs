//! Command palette: the entry list and the actions it runs.

use super::*;
use crate::shortcuts::Shortcut;

/// A command reachable from the palette.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum PaletteAction {
    /// Switch the workspace mode.
    Mode(Mode),
    /// Fit the free area.
    Fit,
    /// Fit the whole window.
    FitWindow,
    /// Pour the active copper layer.
    Pour,
    /// Run design-rule checks.
    Dfm,
    /// Open the stackup editor.
    Stackup,
    /// Open the tables window.
    Tables,
    /// Open the file dialog.
    OpenFile,
    /// Save the project archive.
    Save,
    /// Toggle D-code labels.
    Labels,
    /// Toggle measurement mode.
    Measure,
    /// Open this help window.
    Help,
    /// Collapse or reopen the left stack.
    Left,
    /// Collapse or reopen the right stack.
    Right,
    /// Open the workspace manager.
    Workspaces,
}

impl Shell {
    /// Every command the palette can run, with its shortcut.
    pub(crate) fn palette_entries(&self) -> Vec<(String, String, PaletteAction)> {
        let hint = |shortcut: Option<Shortcut>| self.shortcut_hint_or_blank(shortcut);
        let mut entries = Mode::ALL
            .iter()
            .map(|mode| {
                (
                    self.localizer.tr(mode.key()),
                    String::new(),
                    PaletteAction::Mode(*mode),
                )
            })
            .collect::<Vec<_>>();
        entries.extend([
            (
                self.localizer.tr("action-fit"),
                hint(Some(Shortcut::Fit)),
                PaletteAction::Fit,
            ),
            (
                self.localizer.tr("action-fit-window"),
                hint(Some(Shortcut::FitWindow)),
                PaletteAction::FitWindow,
            ),
            (
                self.localizer.tr("action-pour"),
                String::new(),
                PaletteAction::Pour,
            ),
            (
                self.localizer.tr("action-dfm"),
                String::new(),
                PaletteAction::Dfm,
            ),
            (
                self.localizer.tr("action-stackup"),
                String::new(),
                PaletteAction::Stackup,
            ),
            (
                self.localizer.tr("action-tables"),
                String::new(),
                PaletteAction::Tables,
            ),
            (
                self.localizer.tr("action-open"),
                hint(Some(Shortcut::OpenFile)),
                PaletteAction::OpenFile,
            ),
            (
                self.localizer.tr("action-save"),
                hint(Some(Shortcut::Save)),
                PaletteAction::Save,
            ),
            (
                self.localizer.tr("action-labels"),
                hint(Some(Shortcut::Labels)),
                PaletteAction::Labels,
            ),
            (
                self.localizer.tr("panel-measure"),
                hint(Some(Shortcut::Measure)),
                PaletteAction::Measure,
            ),
            (
                self.localizer.tr("action-help"),
                hint(Some(Shortcut::Help)),
                PaletteAction::Help,
            ),
            (
                self.localizer.tr("action-collapse-left"),
                hint(Some(Shortcut::LeftStack)),
                PaletteAction::Left,
            ),
            (
                self.localizer.tr("action-collapse-right"),
                hint(Some(Shortcut::RightStack)),
                PaletteAction::Right,
            ),
            (
                self.localizer.tr("action-workspaces"),
                String::new(),
                PaletteAction::Workspaces,
            ),
        ]);
        if !windows::measure_available(self.mode) {
            entries.retain(|(_, _, action)| *action != PaletteAction::Measure);
        }
        entries
    }

    /// Runs one palette command.
    pub(crate) fn run_palette_action(&mut self, action: PaletteAction) {
        match action {
            PaletteAction::Mode(mode) => self.set_mode(mode),
            PaletteAction::Fit => self.fit(),
            PaletteAction::FitWindow => self.fit_window(),
            PaletteAction::Pour => self.pour(),
            PaletteAction::Dfm => self.run_dfm(),
            PaletteAction::Stackup => self.menus.show_stackup = true,
            PaletteAction::Tables => self.menus.show_tables = true,
            PaletteAction::OpenFile => self.start_dialog(FileDialog::Open),
            PaletteAction::Save => self.save_project(),
            PaletteAction::Labels => self.show_labels = !self.show_labels,
            PaletteAction::Measure => {
                self.tool_mode = if self.tool_mode == ToolMode::Measure {
                    ToolMode::Select
                } else {
                    ToolMode::Measure
                };
            }
            PaletteAction::Help => self.menus.show_help = true,
            PaletteAction::Left => self.layout.left.collapsed = !self.layout.left.collapsed,
            PaletteAction::Right => self.layout.right.collapsed = !self.layout.right.collapsed,
            PaletteAction::Workspaces => self.menus.show_workspaces = true,
        }
    }
}
