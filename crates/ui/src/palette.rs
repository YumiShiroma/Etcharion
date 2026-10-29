//! Command palette: the entry list and the actions it runs.

use super::*;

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
    /// Cycle the palette theme.
    Theme,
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
    pub(crate) fn palette_entries(&self) -> Vec<(String, &'static str, PaletteAction)> {
        let mut entries = Mode::ALL
            .iter()
            .map(|mode| {
                (
                    self.localizer.tr(mode.key()),
                    "",
                    PaletteAction::Mode(*mode),
                )
            })
            .collect::<Vec<_>>();
        entries.extend([
            (self.localizer.tr("action-fit"), "F", PaletteAction::Fit),
            (
                self.localizer.tr("action-fit-window"),
                "Shift+F",
                PaletteAction::FitWindow,
            ),
            (self.localizer.tr("action-pour"), "", PaletteAction::Pour),
            (self.localizer.tr("action-dfm"), "", PaletteAction::Dfm),
            (
                self.localizer.tr("action-stackup"),
                "",
                PaletteAction::Stackup,
            ),
            (
                self.localizer.tr("action-tables"),
                "",
                PaletteAction::Tables,
            ),
            (
                self.localizer.tr("action-open"),
                "Ctrl+O",
                PaletteAction::OpenFile,
            ),
            (
                self.localizer.tr("action-save"),
                "Ctrl+S",
                PaletteAction::Save,
            ),
            (
                self.localizer.tr("action-labels"),
                "L",
                PaletteAction::Labels,
            ),
            (
                self.localizer.tr("panel-measure"),
                "M",
                PaletteAction::Measure,
            ),
            (self.localizer.tr("action-theme"), "", PaletteAction::Theme),
            (self.localizer.tr("action-help"), "F1", PaletteAction::Help),
            (
                self.localizer.tr("action-collapse-left"),
                "[",
                PaletteAction::Left,
            ),
            (
                self.localizer.tr("action-collapse-right"),
                "]",
                PaletteAction::Right,
            ),
            (
                self.localizer.tr("action-workspaces"),
                "",
                PaletteAction::Workspaces,
            ),
        ]);
        entries
    }

    /// Runs one palette command.
    pub(crate) fn run_palette_action(&mut self, action: PaletteAction) {
        match action {
            PaletteAction::Mode(mode) => self.mode = mode,
            PaletteAction::Fit => self.fit(),
            PaletteAction::FitWindow => self.fit_window(),
            PaletteAction::Pour => self.pour(),
            PaletteAction::Dfm => self.run_dfm(),
            PaletteAction::Stackup => self.show_stackup = true,
            PaletteAction::Tables => self.show_tables = true,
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
            PaletteAction::Theme => self.theme = self.theme.next(),
            PaletteAction::Help => self.show_help = true,
            PaletteAction::Left => self.layout.left.collapsed = !self.layout.left.collapsed,
            PaletteAction::Right => self.layout.right.collapsed = !self.layout.right.collapsed,
            PaletteAction::Workspaces => self.show_workspaces = true,
        }
    }
}

impl Theme {
    /// Board interior, filled under the artwork.
    #[must_use]
    pub(crate) fn substrate(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x0c, 0x16, 0x13),
            Self::Midnight => egui::Color32::from_rgb(0x0b, 0x15, 0x14),
            Self::Light => egui::Color32::from_rgb(0xcf, 0xd9, 0xd2),
        }
    }
}
