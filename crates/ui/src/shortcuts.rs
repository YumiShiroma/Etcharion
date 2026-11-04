//! Keyboard bindings as data.
//!
//! Every binding used to be its own `if` in `Shell::ui`, each one reading the
//! input state again. Nothing could test them: the shortest path to a test was
//! to open a window and press the key. The table is now a pure function over
//! "is this key down" and the modifiers, so the bindings are checked without a
//! window, a GPU or a shell.

use super::*;
use eframe::egui;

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
    /// Toggle D-code labels.
    Labels,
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
        keys: &["L"],
        help: "help-labels",
        group: "shortcut-group-view",
        shortcut: Shortcut::Labels,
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
        keys: &["H"],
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
        keys: &["Delete", "Backspace"],
        help: "help-delete",
        group: "shortcut-group-edit",
        shortcut: Shortcut::Delete,
    },
    Binding {
        keys: &["Ctrl+R"],
        help: "help-rotate",
        group: "shortcut-group-edit",
        shortcut: Shortcut::RotateClockwise,
    },
    Binding {
        keys: &["Shift+Ctrl+R"],
        help: "help-rotate",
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
    const fn bit(self) -> u64 {
        1 << (self as u32)
    }
}

/// The bindings pressed in one frame.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Shortcuts(u64);

impl Shortcuts {
    /// Adds a binding.
    fn insert(&mut self, shortcut: Shortcut) {
        self.0 |= shortcut.bit();
    }

    /// Whether this frame pressed `shortcut`.
    #[must_use]
    pub(crate) fn has(self, shortcut: Shortcut) -> bool {
        self.0 & shortcut.bit() != 0
    }

    /// Inserts `shortcut` when `condition` holds.
    fn insert_if(&mut self, shortcut: Shortcut, condition: bool) {
        if condition {
            self.insert(shortcut);
        }
    }
}

/// Resolves the keys pressed in this frame.
///
/// `pressed` answers "was this key pressed this frame"; `typing` is true when a
/// text field owns the keyboard, which suppresses everything except closing a
/// window and opening the palette — a user searching in a box still expects
/// `Esc` and `Ctrl+P` to work.
pub(crate) fn shortcuts(
    pressed: impl Fn(egui::Key) -> bool,
    modifiers: egui::Modifiers,
    typing: bool,
) -> Shortcuts {
    use egui::Key;

    let mut keys = Shortcuts::default();
    let command = modifiers.command;
    let shift = modifiers.shift;

    if (pressed(Key::P) || pressed(Key::K)) && command {
        keys.insert(Shortcut::Palette);
    }
    if pressed(Key::F1) {
        if shift {
            keys.insert(Shortcut::Shortcuts);
        } else {
            keys.insert(Shortcut::Help);
        }
    }
    if pressed(Key::Escape) {
        keys.insert(Shortcut::CloseWindows);
    }
    keys.insert_if(Shortcut::Save, pressed(Key::S) && command && !shift);
    keys.insert_if(Shortcut::SaveAs, pressed(Key::S) && command && shift);
    keys.insert_if(Shortcut::OpenFile, pressed(Key::O) && command);
    keys.insert_if(Shortcut::NewProject, pressed(Key::N) && command);
    keys.insert_if(Shortcut::Import, pressed(Key::I) && command);
    keys.insert_if(Shortcut::Preferences, pressed(Key::Comma) && command);
    if typing {
        return keys;
    }

    // Only one stack per frame: pressing both brackets is a mistake, not a
    // request to collapse everything.
    if pressed(Key::OpenBracket) {
        keys.insert(Shortcut::LeftStack);
    } else if pressed(Key::CloseBracket) {
        keys.insert(Shortcut::RightStack);
    }

    if pressed(Key::F) && !command {
        if shift {
            keys.insert(Shortcut::FitWindow);
        } else {
            keys.insert(Shortcut::Fit);
        }
    }
    if pressed(Key::L) {
        keys.insert(Shortcut::Labels);
    }
    if pressed(Key::M) && shift {
        keys.insert(Shortcut::Measure);
    }
    if pressed(Key::V) {
        keys.insert(Shortcut::SelectTool);
    }
    if pressed(Key::H) {
        keys.insert(Shortcut::PanTool);
    }

    if pressed(Key::Z) && command && !shift {
        keys.insert(Shortcut::Undo);
    }
    if pressed(Key::U) && command {
        keys.insert(Shortcut::Redo);
    }
    keys.insert_if(Shortcut::Move, pressed(Key::M) && !command && !shift);
    keys.insert_if(
        Shortcut::ApertureEditor,
        pressed(Key::A) && !command && !shift,
    );
    keys.insert_if(Shortcut::Copy, pressed(Key::C) && !command && !shift);
    keys.insert_if(Shortcut::Find, pressed(Key::F) && command);
    if pressed(Key::Delete) || pressed(Key::Backspace) {
        keys.insert(Shortcut::Delete);
    }
    if pressed(Key::Tab) {
        if shift {
            keys.insert(Shortcut::CycleBackward);
        } else {
            keys.insert(Shortcut::CycleForward);
        }
    }
    if command {
        if pressed(Key::R) {
            if shift {
                keys.insert(Shortcut::RotateAnticlockwise);
            } else {
                keys.insert(Shortcut::RotateClockwise);
            }
        }
        if pressed(Key::T) {
            if shift {
                keys.insert(Shortcut::MirrorY);
            } else {
                keys.insert(Shortcut::MirrorX);
            }
        }
    }

    for (key, shortcut) in [
        (Key::ArrowLeft, Shortcut::NudgeLeft),
        (Key::ArrowRight, Shortcut::NudgeRight),
        (Key::ArrowUp, Shortcut::NudgeUp),
        (Key::ArrowDown, Shortcut::NudgeDown),
    ] {
        if pressed(key) {
            keys.insert(shortcut);
        }
    }
    if pressed(Key::Plus) || pressed(Key::Equals) {
        keys.insert(Shortcut::Widen);
    }
    if pressed(Key::Minus) {
        keys.insert(Shortcut::Narrow);
    }

    keys
}

impl Shell {
    /// Ctrl+F: focus the active mode's search field.
    pub(crate) fn focus_find(&mut self) {
        if self.mode == Mode::Dfm {
            self.ui.dfm.search_focus = true;
            self.layout.right.collapsed = false;
        } else {
            self.filters.focus_table = true;
        }
    }

    /// Escape: close whatever is floating, then the armed command, then the
    /// selection.
    fn close_floating(&mut self) {
        let floating = self.palette_open
            || self.show_help
            || self.show_shortcuts
            || self.show_workspaces
            || self.aperture_state.editor_open
            || self.aperture_state.manager_open
            || self.aperture_state.import_open
            || self.ui.parts_open
            || self.show_footprint_editor
            || self.show_about
            || self.show_preferences
            || self.show_stackup
            || self.show_tables
            || self.show_dfm
            || self.show_film
            || self.ui.oversize.open
            || self.ui.align.open
            || self.ui.quick.open
            || self.ui.quick.warning
            || self.ui.reports.open
            || self.ui.export.open
            || self.ui.cut.open
            || self.files.dialog != FileDialog::None
            || self.origins_ui.show;
        self.palette_open = false;
        self.show_help = false;
        self.show_shortcuts = false;
        self.show_workspaces = false;
        self.aperture_state.editor_open = false;
        self.aperture_state.manager_open = false;
        self.aperture_state.import_open = false;
        self.ui.parts_open = false;
        self.show_footprint_editor = false;
        self.show_about = false;
        self.show_preferences = false;
        self.show_stackup = false;
        self.show_tables = false;
        self.show_dfm = false;
        self.show_film = false;
        self.ui.oversize.open = false;
        self.ui.align.open = false;
        self.ui.measure_ui.popup = false;
        self.ui.text = windows::TextUi::default();
        self.ui.quick.open = false;
        self.ui.quick.warning = false;
        self.ui.reports.open = false;
        self.ui.export.open = false;
        if self.ui.cut.open {
            self.ui.cut.open = false;
            self.refresh_overlay();
        }
        if self.files.dialog != FileDialog::None {
            self.files.dialog = FileDialog::None;
        }
        if floating {
            return;
        }
        // A clear view: the first press leaves the command, the next drops the
        // selection.
        if self.ui.flash.armed() {
            self.leave_flash_place();
        } else if self.ui.text.layer.is_some() {
            self.leave_text_tool();
        } else if self.polygon_armed() {
            self.leave_polygon();
        } else if self.ui.dfm.locate.is_some() {
            self.leave_locate();
        } else if self.trace_armed() {
            self.leave_trace();
        } else if self.ui.cut.armed {
            self.ui.cut.armed = false;
            self.ui.cut.pending = None;
            self.ui.cut.region_ready = false;
            self.refresh_overlay();
        } else if self.pending.is_some() {
            self.pending = None;
        } else if self.cursor.move_mode || self.cursor.move_from.is_some() {
            self.cancel_move();
        } else {
            self.clear_selection();
        }
    }

    /// Applies the bindings resolved for this frame.
    pub(crate) fn apply_shortcuts(&mut self, keys: Shortcuts, modifiers: egui::Modifiers) {
        if keys.has(Shortcut::Palette) {
            self.palette_open = true;
            self.palette_focus = true;
            self.palette_query.clear();
            self.palette_selection = 0;
        }
        if keys.has(Shortcut::Help) {
            self.show_help = true;
        }
        if keys.has(Shortcut::Shortcuts) {
            self.show_shortcuts = true;
        }
        if keys.has(Shortcut::Preferences) {
            self.show_preferences = true;
        }
        self.apply_file_shortcuts(keys);
        if keys.has(Shortcut::CloseWindows) {
            self.close_floating();
        }
        if keys.has(Shortcut::LeftStack) {
            self.layout.left.collapsed = !self.layout.left.collapsed;
        }
        if keys.has(Shortcut::RightStack) {
            self.layout.right.collapsed = !self.layout.right.collapsed;
        }
        if keys.has(Shortcut::Fit) {
            self.fit();
        }
        if keys.has(Shortcut::FitWindow) {
            self.fit_window();
        }
        if keys.has(Shortcut::Labels) {
            self.show_labels = !self.show_labels;
        }
        if keys.has(Shortcut::Measure) && windows::measure_available(self.mode) {
            self.tool_mode = if self.tool_mode == ToolMode::Measure {
                ToolMode::Select
            } else {
                ToolMode::Measure
            };
        }
        if keys.has(Shortcut::SelectTool) {
            self.tool_mode = ToolMode::Select;
        }
        if keys.has(Shortcut::PanTool) {
            self.tool_mode = ToolMode::Pan;
        }
        if keys.has(Shortcut::Undo) && self.history.undo(&mut self.board).is_some() {
            self.rebuild();
        }
        if keys.has(Shortcut::Redo) && self.history.redo(&mut self.board).is_some() {
            self.rebuild();
        }
        if keys.has(Shortcut::Delete) {
            self.edit_selected(EditAction::Delete, 0.0);
        }
        self.apply_selection_shortcuts(keys);
        if keys.has(Shortcut::CycleForward) {
            self.cycle_selection(true);
        }
        if keys.has(Shortcut::CycleBackward) {
            self.cycle_selection(false);
        }
        if keys.has(Shortcut::RotateClockwise) {
            self.edit_selected(EditAction::Rotate(90.0), 0.0);
        }
        if keys.has(Shortcut::RotateAnticlockwise) {
            self.edit_selected(EditAction::Rotate(-90.0), 0.0);
        }
        if keys.has(Shortcut::MirrorX) {
            self.edit_selected(EditAction::MirrorX, 0.0);
        }
        if keys.has(Shortcut::MirrorY) {
            self.edit_selected(EditAction::MirrorY, 0.0);
        }
        // While a finding is located, the left and right arrows walk the list
        // instead of nudging: the board is a report at that point, not a drawing.
        let walking = self.ui.dfm.locate.is_some() && self.mode == Mode::Dfm;
        let nudge = if modifiers.shift { 1.0 } else { 0.1 };
        if keys.has(Shortcut::NudgeLeft) {
            if walking {
                if !self.step_site(-1) {
                    self.step_finding(-1);
                }
            } else {
                self.edit_selected(EditAction::Nudge(-nudge, 0.0), 0.0);
            }
        }
        if keys.has(Shortcut::NudgeRight) {
            if walking {
                if !self.step_site(1) {
                    self.step_finding(1);
                }
            } else {
                self.edit_selected(EditAction::Nudge(nudge, 0.0), 0.0);
            }
        }
        if keys.has(Shortcut::NudgeUp) {
            self.edit_selected(EditAction::Nudge(0.0, nudge), 0.0);
        }
        if keys.has(Shortcut::NudgeDown) {
            self.edit_selected(EditAction::Nudge(0.0, -nudge), 0.0);
        }
        if keys.has(Shortcut::Widen) {
            self.edit_selected(EditAction::Widen(1), 0.05);
        }
        if keys.has(Shortcut::Narrow) {
            self.edit_selected(EditAction::Widen(-1), 0.05);
        }
    }

    /// Selection commands: move, copy and find.
    fn apply_selection_shortcuts(&mut self, keys: Shortcuts) {
        if keys.has(Shortcut::ApertureEditor) {
            self.open_aperture_editor();
        }
        if keys.has(Shortcut::Move) {
            self.pending = None;
            self.cursor.move_mode = true;
            self.tool_mode = ToolMode::Select;
        }
        if keys.has(Shortcut::Copy) {
            self.copy_selected();
        }
        if keys.has(Shortcut::Find) {
            self.focus_find();
        }
    }

    /// File commands, kept out of the binding table's frame body.
    fn apply_file_shortcuts(&mut self, keys: Shortcuts) {
        if keys.has(Shortcut::Save) {
            self.save_project();
        }
        if keys.has(Shortcut::SaveAs) {
            self.start_dialog(FileDialog::Save);
        }
        if keys.has(Shortcut::NewProject) {
            self.new_project();
        }
        if keys.has(Shortcut::Import) {
            self.start_dialog(FileDialog::Import);
        }
        if keys.has(Shortcut::OpenFile) {
            self.start_dialog(FileDialog::Open);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Key, Modifiers};

    fn with(keys: &[Key], modifiers: Modifiers) -> Shortcuts {
        shortcuts(|key| keys.contains(&key), modifiers, false)
    }

    fn command() -> Modifiers {
        Modifiers {
            command: true,
            ..Modifiers::default()
        }
    }

    fn shift() -> Modifiers {
        Modifiers {
            shift: true,
            ..Modifiers::default()
        }
    }

    #[test]
    fn the_project_asks_for_two_palette_bindings() {
        // The reference implementation accepts both Ctrl+P and Ctrl+K.
        assert!(with(&[Key::P], command()).has(Shortcut::Palette));
        assert!(with(&[Key::K], command()).has(Shortcut::Palette));
        assert!(!with(&[Key::P], Modifiers::default()).has(Shortcut::Palette));
    }

    #[test]
    fn help_and_escape_work_while_a_field_has_focus() {
        let pressed: &[Key] = &[Key::F1, Key::Escape];
        let keys = shortcuts(|key| pressed.contains(&key), Modifiers::default(), true);
        assert!(keys.has(Shortcut::Help));
        assert!(keys.has(Shortcut::CloseWindows));
        // Everything else is suppressed while typing.
        assert!(!keys.has(Shortcut::Fit));
    }

    #[test]
    fn typing_suppresses_the_letter_bindings() {
        let keys = shortcuts(
            |key| matches!(key, Key::L | Key::M | Key::Delete | Key::Z),
            command(),
            true,
        );
        assert!(!keys.has(Shortcut::Labels));
        assert!(!keys.has(Shortcut::Measure));
        assert!(!keys.has(Shortcut::Delete));
        assert!(!keys.has(Shortcut::Undo));
    }

    #[test]
    fn brackets_collapse_one_stack_at_a_time() {
        let left = with(&[Key::OpenBracket], Modifiers::default());
        assert!(left.has(Shortcut::LeftStack));
        assert!(!left.has(Shortcut::RightStack));

        let both = with(&[Key::OpenBracket, Key::CloseBracket], Modifiers::default());
        assert!(both.has(Shortcut::LeftStack));
        assert!(!both.has(Shortcut::RightStack));
    }

    #[test]
    fn shift_changes_fit_zoom_rotate_and_nudge_not_the_key() {
        assert!(with(&[Key::F], Modifiers::default()).has(Shortcut::Fit));
        assert!(with(&[Key::F], shift()).has(Shortcut::FitWindow));
        assert!(with(&[Key::Z], command()).has(Shortcut::Undo));
        assert!(with(&[Key::U], command()).has(Shortcut::Redo));
        assert!(!with(&[Key::Z], command() | shift()).has(Shortcut::Redo));
        assert!(with(&[Key::R], command()).has(Shortcut::RotateClockwise));
        assert!(with(&[Key::R], command() | shift()).has(Shortcut::RotateAnticlockwise));
        assert!(with(&[Key::T], command()).has(Shortcut::MirrorX));
        assert!(with(&[Key::T], command() | shift()).has(Shortcut::MirrorY));
    }

    #[test]
    fn preferences_open_with_the_command_comma() {
        assert!(with(&[Key::Comma], command()).has(Shortcut::Preferences));
        assert!(!with(&[Key::Comma], Modifiers::default()).has(Shortcut::Preferences));
    }

    #[test]
    fn the_file_bindings_need_the_command_key() {
        assert!(with(&[Key::S], command()).has(Shortcut::Save));
        assert!(with(&[Key::S], command() | shift()).has(Shortcut::SaveAs));
        assert!(with(&[Key::N], command()).has(Shortcut::NewProject));
        assert!(with(&[Key::I], command()).has(Shortcut::Import));
        assert!(with(&[Key::O], command()).has(Shortcut::OpenFile));
        assert!(!with(&[Key::S], Modifiers::default()).has(Shortcut::Save));
        assert!(!with(&[Key::O], Modifiers::default()).has(Shortcut::OpenFile));
    }

    #[test]
    fn command_suppresses_the_edit_letters() {
        // Ctrl+R and Ctrl+X belong to other commands; rotating a pad instead
        // would be a surprise.
        assert!(!with(&[Key::X, Key::Y], command()).has(Shortcut::MirrorX));
        assert!(with(&[Key::R], command()).has(Shortcut::RotateClockwise));
        assert!(with(&[Key::T], command()).has(Shortcut::MirrorX));
    }

    /// Splits a reference row into the keys it presses and its modifiers.
    fn parse(spec: &str) -> (Vec<egui::Key>, egui::Modifiers) {
        let mut modifiers = egui::Modifiers::default();
        let mut pressed = Vec::new();
        if spec == "+" {
            return (vec![egui::Key::Plus], modifiers);
        }
        for part in spec.split('+') {
            match part {
                "Ctrl" => {
                    modifiers.ctrl = true;
                    modifiers.command = true;
                }
                "Shift" => modifiers.shift = true,
                "Alt" => modifiers.alt = true,
                "←" => pressed.push(egui::Key::ArrowLeft),
                "→" => pressed.push(egui::Key::ArrowRight),
                "↑" => pressed.push(egui::Key::ArrowUp),
                "↓" => pressed.push(egui::Key::ArrowDown),
                other => pressed.push(
                    egui::Key::from_name(other)
                        .unwrap_or_else(|| panic!("unknown key in {spec}: {other}")),
                ),
            }
        }
        (pressed, modifiers)
    }

    #[test]
    fn the_reference_table_matches_the_resolver() {
        for binding in BINDINGS {
            for spec in binding.keys {
                let (pressed, modifiers) = parse(spec);
                let keys = shortcuts(|key| pressed.contains(&key), modifiers, false);
                assert!(
                    keys.has(binding.shortcut),
                    "{spec} does not produce {:?}",
                    binding.shortcut
                );
                assert_eq!(
                    keys.0.count_ones(),
                    1,
                    "{spec} produces more than one binding"
                );
            }
        }
    }

    #[test]
    fn move_and_measure_no_longer_share_a_key() {
        assert!(with(&[Key::M], Modifiers::default()).has(Shortcut::Move));
        assert!(!with(&[Key::M], Modifiers::default()).has(Shortcut::Measure));
        assert!(with(&[Key::M], shift()).has(Shortcut::Measure));
        assert!(with(&[Key::F1], shift()).has(Shortcut::Shortcuts));
        assert!(!with(&[Key::F1], shift()).has(Shortcut::Help));
        assert!(with(&[Key::F1], Modifiers::default()).has(Shortcut::Help));
    }

    #[test]
    fn move_copy_and_find_follow_the_edit_menu() {
        assert!(with(&[Key::M], Modifiers::default()).has(Shortcut::Move));
        assert!(with(&[Key::C], Modifiers::default()).has(Shortcut::Copy));
        assert!(with(&[Key::F], command()).has(Shortcut::Find));
        assert!(!with(&[Key::F], Modifiers::default()).has(Shortcut::Find));
    }

    #[test]
    fn delete_accepts_the_backspace_key() {
        assert!(with(&[Key::Delete], Modifiers::default()).has(Shortcut::Delete));
        assert!(with(&[Key::Backspace], Modifiers::default()).has(Shortcut::Delete));
    }

    #[test]
    fn tab_cycles_the_selection_in_both_directions() {
        assert!(with(&[Key::Tab], Modifiers::default()).has(Shortcut::CycleForward));
        assert!(with(&[Key::Tab], shift()).has(Shortcut::CycleBackward));
        assert!(!with(&[Key::Tab], Modifiers::default()).has(Shortcut::CycleBackward));
    }

    #[test]
    fn arrows_nudge_and_the_operators_resize() {
        let keys = with(&[Key::ArrowLeft, Key::ArrowUp], Modifiers::default());
        assert!(keys.has(Shortcut::NudgeLeft));
        assert!(keys.has(Shortcut::NudgeUp));
        assert!(!keys.has(Shortcut::NudgeRight));
        assert!(with(&[Key::Equals], Modifiers::default()).has(Shortcut::Widen));
        assert!(with(&[Key::Plus], Modifiers::default()).has(Shortcut::Widen));
        assert!(with(&[Key::Minus], Modifiers::default()).has(Shortcut::Narrow));
    }

    #[test]
    fn an_unbound_key_does_nothing() {
        assert_eq!(with(&[Key::Q], Modifiers::default()), Shortcuts::default());
    }

    #[test]
    fn the_bindings_read_the_input_state_egui_produces() {
        use egui_kittest::Harness;

        // A key press is two events, down and up, and each is its own frame at
        // zero dt. The test records whether the binding fired in either frame.
        let mut harness = Harness::new_ui_state(
            |ui, seen: &mut (bool, bool)| {
                let typing = ui.ctx().egui_wants_keyboard_input();
                let keys = ui.ctx().input(|input| {
                    shortcuts(|key| input.key_pressed(key), input.modifiers, typing)
                });
                seen.0 |= keys.has(Shortcut::Labels);
                seen.1 |= keys.has(Shortcut::Narrow);
            },
            (false, false),
        );
        harness.run_steps(1);
        assert_eq!(*harness.state(), (false, false));

        harness.key_press(Key::L);
        harness.run_steps(2);
        assert_eq!(*harness.state(), (true, false));

        harness.key_press(Key::Minus);
        harness.run_steps(2);
        assert_eq!(*harness.state(), (true, true));
    }

    #[test]
    fn a_focused_text_field_suppresses_the_letter_bindings() {
        use egui_kittest::Harness;

        let mut harness = Harness::new_ui_state(
            |ui, seen: &mut bool| {
                let mut text = String::from("search");
                let id = ui.make_persistent_id("search-field");
                ui.add(egui::TextEdit::singleline(&mut text).id(id));
                ui.memory_mut(|memory| memory.request_focus(id));
                let typing = ui.ctx().egui_wants_keyboard_input();
                let keys = ui.ctx().input(|input| {
                    shortcuts(|key| input.key_pressed(key), input.modifiers, typing)
                });
                *seen |= keys.has(Shortcut::Labels);
            },
            false,
        );
        harness.run();

        harness.key_press(Key::L);
        harness.run_steps(2);
        assert!(!*harness.state(), "a search box must not toggle labels");
    }
}
