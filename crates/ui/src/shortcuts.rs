//! Keyboard bindings as data.
//!
//! Every binding used to be its own `if` in `Shell::ui`, each one reading the
//! input state again. Nothing could test them: the shortest path to a test was
//! to open a window and press the key. The table is now a pure function over
//! "is this key down" and the modifiers, so the bindings are checked without a
//! window, a GPU or a shell.

use std::collections::BTreeMap;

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
            Self::Labels => "labels",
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
        }
    }

    /// Bindings that still work while a text field owns the keyboard.
    const fn works_while_typing(self) -> bool {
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
        )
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

    /// Removes a binding inserted earlier in the same frame.
    fn remove(&mut self, shortcut: Shortcut) {
        self.0 &= !shortcut.bit();
    }
}

/// Resolves the keys pressed in this frame.
///
/// `pressed` answers "was this key pressed this frame"; `typing` is true when a
/// text field owns the keyboard, which suppresses everything except closing a
/// window and opening the palette — a user searching in a box still expects
/// `Esc` and `Ctrl+P` to work.
/// The key spec of one binding after modifiers are split off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct KeySpec {
    key: egui::Key,
    command: bool,
    shift: bool,
    alt: bool,
}

impl KeySpec {
    fn matches(self, pressed: &impl Fn(egui::Key) -> bool, modifiers: egui::Modifiers) -> bool {
        // The plus and minus keys are typed with or without Shift depending on
        // the layout; the reference has always accepted both.
        let shift = if matches!(
            self.key,
            egui::Key::Plus | egui::Key::Minus | egui::Key::Equals
        ) {
            true
        } else {
            modifiers.shift == self.shift
        };
        pressed(self.key) && modifiers.command == self.command && shift && modifiers.alt == self.alt
    }
}

/// Parses one key spec such as `Ctrl+Shift+R` or `←`.
fn parse_spec(text: &str) -> Option<KeySpec> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let (mut command, mut shift, mut alt) = (false, false, false);
    let key_text = if text == "+" {
        "+"
    } else {
        let mut parts = text.split('+');
        let last = parts.next_back()?;
        for part in parts {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "cmd" | "command" => command = true,
                "shift" => shift = true,
                "alt" | "option" => alt = true,
                _ => return None,
            }
        }
        last
    };
    let key = match key_text {
        "←" => egui::Key::ArrowLeft,
        "→" => egui::Key::ArrowRight,
        "↑" => egui::Key::ArrowUp,
        "↓" => egui::Key::ArrowDown,
        other => egui::Key::from_name(other)
            .or_else(|| egui::Key::from_name(&other.to_ascii_uppercase()))?,
    };
    Some(KeySpec {
        key,
        command,
        shift,
        alt,
    })
}

/// Parses the text of one binding, alternatives separated by `/`.
fn parse_keys(text: &str) -> Vec<KeySpec> {
    text.split('/').filter_map(parse_spec).collect()
}

/// What a key press means while a binding is being recorded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Capture {
    /// `Esc` was pressed: keep the old binding.
    Cancel,
    /// The key spec to store.
    Bind(String),
}

/// The name shown for a key in the binding text.
fn display_key(key: egui::Key) -> &'static str {
    match key {
        egui::Key::ArrowLeft => "←",
        egui::Key::ArrowRight => "→",
        egui::Key::ArrowUp => "↑",
        egui::Key::ArrowDown => "↓",
        other => other.name(),
    }
}

/// Whether Shift changes the character a key produces.
///
/// Shift is part of the key for these, not a modifier of it, so it is not
/// recorded as one; the resolver already accepts them with or without it.
fn shift_is_the_key(key: egui::Key) -> bool {
    matches!(key, egui::Key::Plus | egui::Key::Minus | egui::Key::Equals)
}

/// Reads this frame's key events, ignoring repeats and modifiers alone.
///
/// The first real key wins; the caller only listens while a row is armed.
pub(crate) fn capture(events: &[egui::Event]) -> Option<Capture> {
    for event in events {
        let egui::Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } = event
        else {
            continue;
        };
        if *key == egui::Key::Escape {
            return Some(Capture::Cancel);
        }
        let mut parts: Vec<&str> = Vec::new();
        if modifiers.command {
            parts.push("Ctrl");
        }
        if modifiers.shift && !shift_is_the_key(*key) {
            parts.push("Shift");
        }
        if modifiers.alt {
            parts.push("Alt");
        }
        parts.push(display_key(*key));
        return Some(Capture::Bind(parts.join("+")));
    }
    None
}

/// The keys a row prints for an action: the default or what the user chose.
///
/// A menu that spells "Ctrl+Z" out in a literal keeps saying so after the
/// binding is changed in the preferences, which is a lie the shortcut reference
/// does not tell.
pub(crate) fn label(shortcut: Shortcut, overrides: &BTreeMap<String, String>) -> String {
    BINDINGS
        .iter()
        .find(|binding| binding.shortcut == shortcut)
        .map_or_else(String::new, |binding| effective_text(binding, overrides))
}

/// The effective text of a binding, default or override.
pub(crate) fn effective_text(binding: &Binding, overrides: &BTreeMap<String, String>) -> String {
    overrides
        .get(binding.shortcut.key())
        .cloned()
        .unwrap_or_else(|| binding.keys.join(" / "))
}

fn effective_specs(binding: &Binding, overrides: &BTreeMap<String, String>) -> Vec<KeySpec> {
    parse_keys(&effective_text(binding, overrides))
}

/// Whether a typed binding contains at least one key.
pub(crate) fn valid_text(text: &str) -> bool {
    !parse_keys(text).is_empty()
}

/// The action label key of a shortcut, for conflict text.
pub(crate) fn help_key(key: &'static str) -> &'static str {
    BINDINGS
        .iter()
        .find(|binding| binding.shortcut.key() == key)
        .map_or(key, |binding| binding.help)
}

/// Pairs of shortcuts that resolve to the same key spec.
pub(crate) fn conflicts(overrides: &BTreeMap<String, String>) -> Vec<(&'static str, &'static str)> {
    let mut seen: std::collections::HashMap<KeySpec, &'static str> =
        std::collections::HashMap::new();
    let mut out = Vec::new();
    for binding in BINDINGS {
        for spec in effective_specs(binding, overrides) {
            if let Some(previous) = seen.insert(spec, binding.shortcut.key())
                && previous != binding.shortcut.key()
                && !out.contains(&(previous, binding.shortcut.key()))
            {
                out.push((previous, binding.shortcut.key()));
            }
        }
    }
    out
}

/// Resolves the keys pressed in this frame against the table and overrides.
///
/// `pressed` answers "was this key pressed this frame"; `typing` is true when a
/// text field owns the keyboard, which suppresses everything except closing a
/// window, opening the palette and the file/preferences bindings.
pub(crate) fn shortcuts_with(
    overrides: &BTreeMap<String, String>,
    pressed: impl Fn(egui::Key) -> bool,
    modifiers: egui::Modifiers,
    typing: bool,
) -> Shortcuts {
    let mut keys = Shortcuts::default();
    for binding in BINDINGS {
        if typing && !binding.shortcut.works_while_typing() {
            continue;
        }
        if effective_specs(binding, overrides)
            .iter()
            .any(|spec| spec.matches(&pressed, modifiers))
        {
            keys.insert(binding.shortcut);
        }
    }
    // Only one stack per frame: pressing both brackets is a mistake.
    if keys.has(Shortcut::LeftStack) && keys.has(Shortcut::RightStack) {
        keys.remove(Shortcut::RightStack);
    }
    keys
}

/// Resolves with the built-in table, for callers without a layout.
#[cfg(test)]
pub(crate) fn shortcuts(
    pressed: impl Fn(egui::Key) -> bool,
    modifiers: egui::Modifiers,
    typing: bool,
) -> Shortcuts {
    shortcuts_with(&BTreeMap::new(), pressed, modifiers, typing)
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
        let floating = self.menus.palette_open
            || self.menus.show_help
            || self.menus.show_shortcuts
            || self.menus.show_workspaces
            || self.editors.aperture_state.editor_open
            || self.editors.aperture_state.manager_open
            || self.editors.aperture_state.import_open
            || self.ui.parts_open
            || self.editors.show_footprint_editor
            || self.menus.show_about
            || self.preferences.open
            || self.menus.show_stackup
            || self.menus.show_tables
            || self.menus.show_dfm
            || self.menus.show_film
            || self.ui.oversize.open
            || self.ui.align.open
            || self.ui.quick.open
            || self.ui.quick.warning
            || self.ui.reports.open
            || self.ui.export.open
            || self.ui.cut.open
            || self.files.dialog != FileDialog::None
            || self.origins_ui.show;
        self.menus.palette_open = false;
        self.menus.show_help = false;
        self.menus.show_shortcuts = false;
        self.menus.show_workspaces = false;
        self.editors.aperture_state.editor_open = false;
        self.editors.aperture_state.manager_open = false;
        self.editors.aperture_state.import_open = false;
        self.ui.parts_open = false;
        self.editors.show_footprint_editor = false;
        self.menus.show_about = false;
        self.preferences.open = false;
        self.menus.show_stackup = false;
        self.menus.show_tables = false;
        self.menus.show_dfm = false;
        self.menus.show_film = false;
        self.ui.oversize.open = false;
        self.ui.recognition.open = false;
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
            self.menus.palette_open = true;
            self.menus.palette_focus = true;
            self.menus.palette_query.clear();
            self.menus.palette_selection = 0;
        }
        if keys.has(Shortcut::Help) {
            self.menus.show_help = true;
        }
        if keys.has(Shortcut::Shortcuts) {
            self.menus.show_shortcuts = true;
        }
        if keys.has(Shortcut::Preferences) {
            self.preferences.open = true;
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
        if keys.has(Shortcut::Undo)
            && !self.panel_read_only()
            && self.history.undo(&mut self.board).is_some()
        {
            self.rebuild();
        }
        if keys.has(Shortcut::Redo)
            && !self.panel_read_only()
            && self.history.redo(&mut self.board).is_some()
        {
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
        self.apply_nudge_shortcuts(keys, modifiers);
    }

    /// The arrow nudges and the widen/narrow pair, with DFM list walking.
    fn apply_nudge_shortcuts(&mut self, keys: Shortcuts, modifiers: egui::Modifiers) {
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
#[path = "shortcuts_tests.rs"]
mod tests;
