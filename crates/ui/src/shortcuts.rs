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

mod bindings;

pub(crate) use bindings::{BINDINGS, Binding, Shortcut};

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

/// Whether the platform command key is held.
///
/// The spec calls it `Ctrl` everywhere: the physical Ctrl on Linux and
/// Windows, the Cmd key on macOS. [`egui::Modifiers::command`] is derived from
/// that key but is not set by every integration that still reports `ctrl`, so
/// both are read; matching on `command` alone let `Ctrl+F` fall through to the
/// plain `F`.
fn command_held(modifiers: egui::Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        modifiers.mac_cmd || modifiers.command
    } else {
        modifiers.ctrl || modifiers.command
    }
}

impl KeySpec {
    fn matches(self, pressed: &impl Fn(egui::Key) -> bool, modifiers: egui::Modifiers) -> bool {
        pressed(self.key) && self.modifiers_match(modifiers)
    }

    /// Whether the pressed modifiers are exactly the ones the spec names.
    ///
    /// A modifier the spec does not name has to be up, so `F` never fits the
    /// board while Ctrl is held and `Ctrl+F` never fires on a bare `F`. The
    /// other platform's command key (`Cmd` on Linux, physical Ctrl on macOS)
    /// still counts as held, as does Super.
    fn modifiers_match(self, modifiers: egui::Modifiers) -> bool {
        let stray_command = if cfg!(target_os = "macos") {
            modifiers.ctrl
        } else {
            modifiers.mac_cmd
        };
        // The plus and minus keys are typed with or without Shift depending on
        // the layout; the reference has always accepted both.
        let shift_free = matches!(
            self.key,
            egui::Key::Plus | egui::Key::Minus | egui::Key::Equals
        );
        command_held(modifiers) == self.command
            && !stray_command
            && modifiers.alt == self.alt
            && (shift_free || modifiers.shift == self.shift)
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
        if command_held(*modifiers) {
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

/// One action of the reference, already resolved against the overrides.
///
/// The row keeps the index into [`BINDINGS`] rather than the binding itself, so
/// a test can compare two lists without borrowing the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReferenceRow {
    /// Index into [`BINDINGS`].
    pub index: usize,
    /// Keys in force now, one plate each.
    pub current: Vec<String>,
    /// Keys from the table, one plate each.
    pub default: Vec<String>,
    /// Whether the current keys differ from the table.
    pub rebound: bool,
    /// Shortcut key of the other action on this chord, if any.
    pub conflict: Option<&'static str>,
}

/// One group of the reference, in table order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReferenceGroup {
    /// Localisation key of the group heading.
    pub group: &'static str,
    /// The actions of this group that are shown.
    pub rows: Vec<ReferenceRow>,
}

/// The fixed width of the key column, in points.
pub(crate) const KEY_COLUMN_WIDTH: f32 = 140.0;

/// The height of one action row, in points.
pub(crate) const ROW_HEIGHT: f32 = 28.0;

/// The height of a group header row, in points.
pub(crate) const HEADER_HEIGHT: f32 = 30.0;

/// The left inset of the action column, in points.
const TABLE_LEFT: f32 = 10.0;

/// The right inset of the key column, in points.
const TABLE_RIGHT: f32 = 6.0;

/// The clearance between the action text and the key column.
const COLUMN_GAP: f32 = 12.0;

/// The edges of the two columns of a row, measured from its left edge.
///
/// The key column has one width at every window size, and the action text starts
/// at one x in every row. The window's width only decides how much of the action
/// column is available; it never moves either edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RowColumns {
    /// Where the action text starts.
    pub action_x: f32,
    /// Where the action text has to stop.
    pub action_right: f32,
    /// Where the fixed key column starts.
    pub keys_left: f32,
    /// Where the fixed key column ends.
    pub keys_right: f32,
    /// The key column's width: always [`KEY_COLUMN_WIDTH`].
    pub keys_width: f32,
}

impl RowColumns {
    /// Computes the columns of a row `width` points wide.
    #[must_use]
    pub(crate) fn for_width(width: f32) -> Self {
        let minimum = TABLE_LEFT + KEY_COLUMN_WIDTH + COLUMN_GAP + TABLE_RIGHT;
        let keys_right = width.max(minimum) - TABLE_RIGHT;
        let keys_left = keys_right - KEY_COLUMN_WIDTH;
        Self {
            action_x: TABLE_LEFT,
            action_right: keys_left - COLUMN_GAP,
            keys_left,
            keys_right,
            keys_width: KEY_COLUMN_WIDTH,
        }
    }
}

/// One line of the reference table, in draw order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TableLine<'a> {
    /// The heading of a group.
    Header(&'static str),
    /// One action and its keys.
    Row(&'a ReferenceRow),
}

/// Flattens the groups into the lines the window draws.
///
/// The header is a line of the list, not space above it: the first group gets
/// one too, and a filtered group still says what it is.
#[must_use]
pub(crate) fn table_lines(groups: &[ReferenceGroup]) -> Vec<TableLine<'_>> {
    let mut lines = Vec::with_capacity(groups.len() * 2);
    for group in groups {
        lines.push(TableLine::Header(group.group));
        lines.extend(group.rows.iter().map(TableLine::Row));
    }
    lines
}

/// Splits a key text into the plates the reference draws.
fn plates(text: &str) -> Vec<String> {
    text.split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Builds the grouped reference from the table and the overrides.
///
/// `query` matches the action name or one of its keys, case-insensitively. An
/// override that names no action in the table is ignored: the table is the only
/// list of what exists, and a stale key in the layout must not invent a row.
pub(crate) fn reference(
    query: &str,
    overrides: &BTreeMap<String, String>,
    name: impl Fn(&'static str) -> String,
) -> Vec<ReferenceGroup> {
    let needle = query.trim().to_lowercase();
    let pairs = conflicts(overrides);
    let mut groups: Vec<ReferenceGroup> = Vec::new();
    for (index, binding) in BINDINGS.iter().enumerate() {
        let default_text = binding.keys.join(" / ");
        let current_text = effective_text(binding, overrides);
        let action = name(binding.help);
        let hit = needle.is_empty()
            || action.to_lowercase().contains(&needle)
            || current_text.to_lowercase().contains(&needle)
            || default_text.to_lowercase().contains(&needle);
        if !hit {
            continue;
        }
        let key = binding.shortcut.key();
        let row = ReferenceRow {
            index,
            current: plates(&current_text),
            default: plates(&default_text),
            rebound: current_text != default_text,
            conflict: conflict_partner(key, &pairs),
        };
        match groups.last_mut() {
            Some(group) if group.group == binding.group => group.rows.push(row),
            _ => groups.push(ReferenceGroup {
                group: binding.group,
                rows: vec![row],
            }),
        }
    }
    groups
}

/// The other action of the first pair that names `key`.
fn conflict_partner(key: &str, pairs: &[(&'static str, &'static str)]) -> Option<&'static str> {
    pairs.iter().find_map(|(first, second)| {
        if *first == key {
            Some(*second)
        } else if *second == key {
            Some(*first)
        } else {
            None
        }
    })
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
            || self.menus.show_dfm
            || self.menus.show_film
            || self.ui.oversize.open
            || self.ui.align.open
            || self.ui.quick.open
            || self.ui.quick.warning
            || self.ui.reports.open
            || self.ui.export.open
            || self.ui.trim_object.open
            || self.files.dialog != FileDialog::None
            || self.origins_ui.show;
        self.menus.palette_open = false;
        self.menus.show_help = false;
        self.menus.show_shortcuts = false;
        self.menus.shortcuts_shown = false;
        self.menus.show_workspaces = false;
        self.editors.aperture_state.editor_open = false;
        self.editors.aperture_state.manager_open = false;
        self.editors.aperture_state.import_open = false;
        self.ui.parts_open = false;
        self.editors.show_footprint_editor = false;
        self.menus.show_about = false;
        self.preferences.open = false;
        self.menus.show_stackup = false;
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
        if self.ui.trim_object.open {
            self.ui.trim_object.open = false;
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
        if self.ui.tab.armed_tool().is_some() {
            // The armed panel tool has changed nothing yet; Esc drops every
            // pick and any staged tab, so the panel stays exactly as it was.
            self.cancel_panel_tool();
        } else if self.ui.tab.selected.take().is_some() {
            // The tab selection is its own; Esc drops it before the board's.
            self.refresh_overlay();
        } else if self.ui.flash.armed() {
            self.leave_flash_place();
        } else if self.ui.text.layer.is_some() {
            self.leave_text_tool();
        } else if self.round_armed() {
            self.leave_round();
        } else if self.polygon_armed() {
            self.leave_polygon();
        } else if self.ui.dfm.locate.is_some() {
            self.leave_locate();
        } else if self.trace_armed() {
            self.leave_trace();
        } else if self.ui.trim_object.armed {
            self.leave_trim_object();
            self.refresh_overlay();
        } else if self.origins_ui.pending.is_some() {
            // The armed origin leaves the way its status line says it does.
            self.origins_ui.pending = None;
        } else if self.pending == Some(Pending::Trim(TrimMode::Line)) {
            // The line has changed nothing yet; Esc drops the tool and both
            // ends, so a later arm starts from a clean click.
            self.pending = None;
            self.leave_trim();
        } else if self.pending == Some(Pending::StencilAperture) {
            // The opening was never built, so the collected pads have no use
            // left: the tool and the set leave together.
            self.pending = None;
            self.clear_selection();
        } else if self.pending.is_some() {
            self.pending = None;
        } else if self.tool_mode == ToolMode::Measure {
            // The line promises that Esc leaves the tool; the pair goes with it
            // so the next press does not measure from a stale point.
            self.tool_mode = ToolMode::Select;
            self.measure.clear();
            self.ui.measure_ui.popup = false;
        } else if self.tool_mode == ToolMode::Pan {
            self.tool_mode = ToolMode::Select;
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
        if keys.has(Shortcut::RebuildGpu) {
            // The rebuild needs the context and a frame; the request is
            // consumed once in `frame_start`, so holding the key cannot rebuild
            // on every frame.
            self.rebuild_request = true;
        }
        if keys.has(Shortcut::RestartRenderer) {
            // The operator's escape hatch is also one action per press; the
            // frame that consumes it spawns the child and closes this window.
            self.launch.restart_request = true;
        }
        if keys.has(Shortcut::Labels) {
            self.layout.show_labels = !self.layout.show_labels;
        }
        if keys.has(Shortcut::PartReferences) {
            self.layout.show_part_references = !self.layout.show_part_references;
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
        if keys.has(Shortcut::Undo) {
            self.undo_last();
        }
        if keys.has(Shortcut::Redo) {
            self.redo_last();
        }
        if keys.has(Shortcut::Delete) {
            // The key follows the same rule as the menu item: a command stands
            // before the objects, so Delete arms its tool and collects the
            // marks. Panel mode is the exception: there Delete removes the tab
            // the panel has selected, and a tab is not a board object.
            if self.mode == Mode::Panelize {
                self.delete_current();
            } else {
                self.arm_command(crate::commands::Command::Delete);
            }
        }
        self.apply_selection_shortcuts(keys);
        if keys.has(Shortcut::CycleForward) {
            self.cycle_selection(true);
        }
        if keys.has(Shortcut::CycleBackward) {
            self.cycle_selection(false);
        }
        if self.mode == Mode::Panelize
            && (keys.has(Shortcut::RotateTab)
                || keys.has(Shortcut::RotateClockwise)
                || keys.has(Shortcut::RotateAnticlockwise))
        {
            // Panel rotation always arms the tool: the picked set is what
            // turns, and only the right button turns it.
            self.rotate_selected_tab();
        } else {
            if keys.has(Shortcut::RotateClockwise) {
                self.arm_command(Command::Rotate(90.0));
            }
            if keys.has(Shortcut::RotateAnticlockwise) {
                self.arm_command(Command::Rotate(-90.0));
            }
        }
        if keys.has(Shortcut::MirrorX) {
            self.arm_command(Command::MirrorX);
        }
        if keys.has(Shortcut::MirrorY) {
            self.arm_command(Command::MirrorY);
        }
        // While a finding is located, the left and right arrows walk the list
        // instead of nudging: the board is a report at that point, not a drawing.
        self.apply_nudge_shortcuts(keys, modifiers);
    }

    /// Deletes the selection now, or arms the Panel tab tool.
    ///
    /// Objects first: a part is made of pads, so when both are highlighted the
    /// newer board click wins. With neither, this is a no-op — it never arms a
    /// board command or opens a dialog. The Edit menu calls the same method, so
    /// the item and the key cannot drift apart.
    pub(crate) fn delete_current(&mut self) {
        if self.mode == Mode::Panelize {
            self.delete_selected_tab();
            return;
        }
        match delete::key_target(
            self.selection_count(),
            self.editors.component_selection.is_some(),
        ) {
            delete::DeleteTarget::Objects => {
                self.delete_selected_objects();
            }
            delete::DeleteTarget::Part => {
                self.delete_selected_part();
            }
            delete::DeleteTarget::None => {}
        }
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
            self.arm_move();
        }
        if keys.has(Shortcut::Copy) {
            self.arm_command(Command::Copy);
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
