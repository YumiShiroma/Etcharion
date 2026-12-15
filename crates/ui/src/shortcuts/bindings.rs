//! The binding table: what exists, what it is called and which keys open it.
//!
//! The enum, the rows and the table are data. Resolving a frame's keys, the
//! override text and the conflict scan stay in `shortcuts.rs`, so a row here can
//! be read without following any handling code.

/// One binding.
///
/// The values are bit positions, so a frame can carry several pressed keys
/// without allocating.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Shortcut {
    /// Open the command palette.
    Palette,
    /// Open the help window.
    Help,
    /// Open the shortcut reference.
    Shortcuts,
    /// Open the preferences window.
    Preferences,
    /// Start an empty project.
    NewProject,
    /// Save under a new name.
    SaveAs,
    /// Import sources into a new project.
    Import,
    /// Save the project to its current path.
    Save,
    /// Open the file dialog.
    OpenFile,
    /// Close every floating window.
    CloseWindows,
    /// Collapse or reopen the left stack.
    LeftStack,
    /// Collapse or reopen the right stack.
    RightStack,
    /// Fit the free area.
    Fit,
    /// Fit the whole window.
    FitWindow,
    /// Rebuild the GPU resources from the current board.
    RebuildGpu,
    /// Start a new process on the same board and close this one.
    RestartRenderer,
    /// Toggle D-code labels.
    Labels,
    /// Toggle part reference designators.
    PartReferences,
    /// Toggle the measure tool.
    Measure,
    /// Select tool.
    SelectTool,
    /// Pan tool.
    PanTool,
    /// Undo the last edit.
    Undo,
    /// Redo the last undone edit.
    Redo,
    /// Delete the selection.
    Delete,
    /// Arm the move tool.
    Move,
    /// Open the aperture editor.
    ApertureEditor,
    /// Duplicate the selection in place.
    Copy,
    /// Focus the filter field.
    Find,
    /// Select the next object under the cursor.
    CycleForward,
    /// Select the previous object under the cursor.
    CycleBackward,
    /// Rotate the selected placed tab a quarter turn.
    RotateTab,
    /// Rotate the selection clockwise.
    RotateClockwise,
    /// Rotate the selection anticlockwise.
    RotateAnticlockwise,
    /// Mirror the selection in X.
    MirrorX,
    /// Mirror the selection in Y.
    MirrorY,
    /// Nudge left.
    NudgeLeft,
    /// Nudge right.
    NudgeRight,
    /// Nudge up.
    NudgeUp,
    /// Nudge down.
    NudgeDown,
    /// Widen the selection.
    Widen,
    /// Narrow the selection.
    Narrow,
    /// Put the middle of the visible geometry under the pointer.
    CentreCursor,
}

/// One row of the shortcut reference.
///
/// The reference is generated from this table, not from a literal list in a
/// window: a binding that changes here changes in the reference, and a test
/// presses each key spec to prove the table and `shortcuts` agree.
pub(crate) struct Binding {
    /// Keys as the user types them, alternatives included.
    pub keys: &'static [&'static str],
    /// Localisation key of what the binding does.
    pub help: &'static str,
    /// Localisation key of the group it belongs to.
    pub group: &'static str,
    /// The binding itself: the reference window does not need it, the test
    /// that presses each row does.
    #[cfg_attr(not(test), allow(dead_code))]
    pub shortcut: Shortcut,
}

/// Every binding, in the order the reference shows it.
pub(crate) const BINDINGS: &[Binding] = &[
    Binding {
        keys: &["Ctrl+N"],
        help: "action-new-project",
        group: "shortcut-group-file",
        shortcut: Shortcut::NewProject,
    },
    Binding {
        keys: &["Ctrl+O"],
        help: "help-open",
        group: "shortcut-group-file",
        shortcut: Shortcut::OpenFile,
    },
    Binding {
        keys: &["Ctrl+S"],
        help: "help-save",
        group: "shortcut-group-file",
        shortcut: Shortcut::Save,
    },
    Binding {
        keys: &["Shift+Ctrl+S"],
        help: "action-save-as",
        group: "shortcut-group-file",
        shortcut: Shortcut::SaveAs,
    },
    Binding {
        keys: &["Ctrl+I"],
        help: "action-import",
        group: "shortcut-group-file",
        shortcut: Shortcut::Import,
    },
    Binding {
        keys: &["Ctrl+,"],
        help: "help-preferences",
        group: "shortcut-group-file",
        shortcut: Shortcut::Preferences,
    },
    Binding {
        keys: &["F"],
        help: "help-fit",
        group: "shortcut-group-view",
        shortcut: Shortcut::Fit,
    },
    Binding {
        keys: &["Shift+F"],
        help: "help-fit-window",
        group: "shortcut-group-view",
        shortcut: Shortcut::FitWindow,
    },
    Binding {
        // The hand tool moved to P, since the owner pans with the wheel: H is
        // the one-key way to stand the cursor on the middle of the geometry.
        keys: &["H"],
        help: "help-center-cursor",
        group: "shortcut-group-view",
        shortcut: Shortcut::CentreCursor,
    },
    Binding {
        keys: &["Shift+Ctrl+G"],
        help: "action-rebuild-gpu",
        group: "shortcut-group-view",
        shortcut: Shortcut::RebuildGpu,
    },
    Binding {
        // Ctrl+Shift+R is already rotate-anticlockwise; Ctrl+Alt+R is free.
        keys: &["Ctrl+Alt+R"],
        help: "action-restart-renderer",
        group: "shortcut-group-view",
        shortcut: Shortcut::RestartRenderer,
    },
    Binding {
        keys: &["L"],
        help: "help-labels",
        group: "shortcut-group-view",
        shortcut: Shortcut::Labels,
    },
    Binding {
        keys: &["Shift+L"],
        help: "help-part-references",
        group: "shortcut-group-view",
        shortcut: Shortcut::PartReferences,
    },
    Binding {
        keys: &["["],
        help: "help-collapse",
        group: "shortcut-group-view",
        shortcut: Shortcut::LeftStack,
    },
    Binding {
        keys: &["]"],
        help: "help-collapse",
        group: "shortcut-group-view",
        shortcut: Shortcut::RightStack,
    },
    Binding {
        keys: &["V"],
        help: "help-select",
        group: "shortcut-group-tools",
        shortcut: Shortcut::SelectTool,
    },
    Binding {
        keys: &["P"],
        help: "help-pan",
        group: "shortcut-group-tools",
        shortcut: Shortcut::PanTool,
    },
    Binding {
        keys: &["Shift+M"],
        help: "help-measure",
        group: "shortcut-group-tools",
        shortcut: Shortcut::Measure,
    },
    Binding {
        keys: &["M"],
        help: "action-move",
        group: "shortcut-group-tools",
        shortcut: Shortcut::Move,
    },
    Binding {
        keys: &["C"],
        help: "action-copy",
        group: "shortcut-group-tools",
        shortcut: Shortcut::Copy,
    },
    Binding {
        keys: &["A"],
        help: "aperture-editor",
        group: "shortcut-group-tools",
        shortcut: Shortcut::ApertureEditor,
    },
    Binding {
        keys: &["Tab"],
        help: "help-cycle",
        group: "shortcut-group-tools",
        shortcut: Shortcut::CycleForward,
    },
    Binding {
        keys: &["Shift+Tab"],
        help: "help-cycle",
        group: "shortcut-group-tools",
        shortcut: Shortcut::CycleBackward,
    },
    Binding {
        keys: &["Ctrl+F"],
        help: "help-find",
        group: "shortcut-group-tools",
        shortcut: Shortcut::Find,
    },
    Binding {
        keys: &["Ctrl+Z"],
        help: "help-undo",
        group: "shortcut-group-edit",
        shortcut: Shortcut::Undo,
    },
    Binding {
        keys: &["Ctrl+U"],
        help: "help-redo",
        group: "shortcut-group-edit",
        shortcut: Shortcut::Redo,
    },
    Binding {
        keys: &["Delete"],
        help: "help-delete",
        group: "shortcut-group-edit",
        shortcut: Shortcut::Delete,
    },
    Binding {
        keys: &["R"],
        help: "help-rotate-tab",
        group: "shortcut-group-edit",
        shortcut: Shortcut::RotateTab,
    },
    Binding {
        keys: &["Ctrl+R"],
        help: "help-rotate-cw",
        group: "shortcut-group-edit",
        shortcut: Shortcut::RotateClockwise,
    },
    Binding {
        keys: &["Shift+Ctrl+R"],
        help: "help-rotate-ccw",
        group: "shortcut-group-edit",
        shortcut: Shortcut::RotateAnticlockwise,
    },
    Binding {
        keys: &["Ctrl+T"],
        help: "help-mirror",
        group: "shortcut-group-edit",
        shortcut: Shortcut::MirrorX,
    },
    Binding {
        keys: &["Shift+Ctrl+T"],
        help: "help-mirror",
        group: "shortcut-group-edit",
        shortcut: Shortcut::MirrorY,
    },
    Binding {
        keys: &["←"],
        help: "help-nudge",
        group: "shortcut-group-edit",
        shortcut: Shortcut::NudgeLeft,
    },
    Binding {
        keys: &["→"],
        help: "help-nudge",
        group: "shortcut-group-edit",
        shortcut: Shortcut::NudgeRight,
    },
    Binding {
        keys: &["↑"],
        help: "help-nudge",
        group: "shortcut-group-edit",
        shortcut: Shortcut::NudgeUp,
    },
    Binding {
        keys: &["↓"],
        help: "help-nudge",
        group: "shortcut-group-edit",
        shortcut: Shortcut::NudgeDown,
    },
    Binding {
        keys: &["+", "="],
        help: "help-widen",
        group: "shortcut-group-edit",
        shortcut: Shortcut::Widen,
    },
    Binding {
        keys: &["−", "-"],
        help: "help-widen",
        group: "shortcut-group-edit",
        shortcut: Shortcut::Narrow,
    },
    Binding {
        keys: &["Ctrl+P", "Ctrl+K"],
        help: "help-palette",
        group: "shortcut-group-windows",
        shortcut: Shortcut::Palette,
    },
    Binding {
        keys: &["F1"],
        help: "help-help",
        group: "shortcut-group-windows",
        shortcut: Shortcut::Help,
    },
    Binding {
        keys: &["Shift+F1"],
        help: "help-shortcuts",
        group: "shortcut-group-windows",
        shortcut: Shortcut::Shortcuts,
    },
    Binding {
        keys: &["Esc"],
        help: "help-escape",
        group: "shortcut-group-windows",
        shortcut: Shortcut::CloseWindows,
    },
];

impl Shortcut {
    pub(super) const fn bit(self) -> u64 {
        1 << (self as u32)
    }

    /// Stable name used as the override key.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Palette => "palette",
            Self::Help => "help",
            Self::Shortcuts => "shortcuts",
            Self::Preferences => "preferences",
            Self::NewProject => "new_project",
            Self::SaveAs => "save_as",
            Self::Import => "import",
            Self::Save => "save",
            Self::OpenFile => "open_file",
            Self::CloseWindows => "close_windows",
            Self::LeftStack => "left_stack",
            Self::RightStack => "right_stack",
            Self::Fit => "fit",
            Self::FitWindow => "fit_window",
            Self::RebuildGpu => "rebuild_gpu",
            Self::RestartRenderer => "restart_renderer",
            Self::Labels => "labels",
            Self::PartReferences => "part_references",
            Self::Measure => "measure",
            Self::SelectTool => "select_tool",
            Self::PanTool => "pan_tool",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::Delete => "delete",
            Self::Move => "move",
            Self::ApertureEditor => "aperture_editor",
            Self::Copy => "copy",
            Self::Find => "find",
            Self::CycleForward => "cycle_forward",
            Self::CycleBackward => "cycle_backward",
            Self::RotateTab => "rotate_tab",
            Self::RotateClockwise => "rotate_clockwise",
            Self::RotateAnticlockwise => "rotate_anticlockwise",
            Self::MirrorX => "mirror_x",
            Self::MirrorY => "mirror_y",
            Self::NudgeLeft => "nudge_left",
            Self::NudgeRight => "nudge_right",
            Self::NudgeUp => "nudge_up",
            Self::NudgeDown => "nudge_down",
            Self::Widen => "widen",
            Self::Narrow => "narrow",
            Self::CentreCursor => "centre_cursor",
        }
    }

    /// Bindings that still work while a text field owns the keyboard.
    pub(super) const fn works_while_typing(self) -> bool {
        matches!(
            self,
            Self::Palette
                | Self::Help
                | Self::Shortcuts
                | Self::Preferences
                | Self::NewProject
                | Self::OpenFile
                | Self::Save
                | Self::SaveAs
                | Self::Import
                | Self::CloseWindows
                | Self::RestartRenderer
        )
    }
}
