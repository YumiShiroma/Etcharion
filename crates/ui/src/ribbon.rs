//! The ribbon's entries, one arrangement per mode.
//!
//! The ribbon is data: CAM, DFM, Panel and Stencil each keep their own ordered
//! list and hidden set, so a command added to CAM does not appear in DFM. Every
//! mode draws [`actions_for`] from its own arrangement and skips the entries it
//! cannot run, so an entry that does not apply can stay in the list.
//!
//! [`order`] is one mode's list and [`catalogue`] is every command the build
//! knows, which is what the Preferences editor shows on its two panes.

use crate::icons::Icon;
use crate::shortcuts::Shortcut;
use crate::*;

/// One entry of the ribbon.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum RibbonAction {
    /// Start an empty project.
    New,
    /// Save the project.
    Save,
    /// Open a file.
    Open,
    /// Import sources into a new project.
    Import,
    /// Arm one of the origins.
    Origins,
    /// Duplicate the selection.
    Copy,
    /// Rotate the selection a quarter turn.
    Rotate,
    /// Mirror the selection about an axis.
    Mirror,
    /// Toggle the measure tool.
    Measure,
    /// Align objects across layers.
    Align,
    /// Grow or shrink the selection.
    Oversize,
    /// Turn the selection into a part.
    QuickPart,
    /// Open the reports window.
    Report,
    /// A command the tool table owns.
    Tool(Tool),
}

impl RibbonAction {
    /// Every entry, in the order a fresh session sees them.
    pub(crate) const ALL: [Self; 44] = [
        Self::New,
        Self::Save,
        Self::Open,
        Self::Import,
        Self::Origins,
        Self::Tool(Tool::Undo),
        Self::Tool(Tool::Redo),
        Self::Tool(Tool::Move),
        Self::Copy,
        Self::Rotate,
        Self::Mirror,
        Self::Tool(Tool::Delete),
        Self::Measure,
        Self::Align,
        Self::Oversize,
        Self::QuickPart,
        Self::Report,
        Self::Tool(Tool::Fit),
        Self::Tool(Tool::FitWindow),
        Self::Tool(Tool::Stackup),
        Self::Tool(Tool::Dfm),
        Self::Tool(Tool::Checklist),
        Self::Tool(Tool::ExtractNets),
        Self::Tool(Tool::Net),
        Self::Tool(Tool::Connect),
        Self::Tool(Tool::Cut),
        Self::Tool(Tool::Via),
        Self::Tool(Tool::FocusCopper),
        Self::Tool(Tool::FocusSilk),
        Self::Tool(Tool::FocusMask),
        Self::Tool(Tool::DrawTrace),
        Self::Tool(Tool::Pour),
        Self::Tool(Tool::GeneratePaste),
        Self::Tool(Tool::NewAperture),
        Self::Tool(Tool::ApertureLibrary),
        Self::Tool(Tool::Collect),
        Self::Tool(Tool::Apply),
        Self::Tool(Tool::SaveRecipe),
        Self::Tool(Tool::BuildPanel),
        Self::Tool(Tool::PlaceTab),
        Self::Tool(Tool::SelectTabs),
        Self::Tool(Tool::RotateTabs),
        Self::Tool(Tool::DeleteTabs),
        Self::Tool(Tool::Labels),
    ];

    /// The stable name the layout stores.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Save => "save",
            Self::Open => "open",
            Self::Import => "import",
            Self::Origins => "origins",
            Self::Copy => "copy",
            Self::Rotate => "rotate",
            Self::Mirror => "mirror",
            Self::Measure => "measure",
            Self::Align => "align",
            Self::Oversize => "oversize",
            Self::QuickPart => "quick_part",
            Self::Report => "report",
            Self::Tool(tool) => tool_key(tool),
        }
    }

    /// The entry a stored name stands for, if this build has one.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|action| action.key() == key)
    }

    /// The picture the ribbon draws.
    pub(crate) const fn icon(self) -> Icon {
        match self {
            Self::New => Icon::New,
            Self::Save => Icon::Save,
            Self::Open => Icon::Open,
            Self::Import => Icon::Import,
            Self::Origins => Icon::Origins,
            Self::Copy => Icon::Copy,
            Self::Rotate => Icon::Rotate,
            Self::Mirror => Icon::Mirror,
            Self::Measure => Icon::Ruler,
            Self::Align => Icon::Align,
            Self::Oversize => Icon::Oversize,
            Self::QuickPart => Icon::Part,
            Self::Report => Icon::Report,
            Self::Tool(tool) => tool.icon(),
        }
    }

    /// The localisation key of its name.
    pub(crate) const fn label_key(self) -> &'static str {
        match self {
            Self::New => "action-new-project",
            Self::Save => "action-save",
            Self::Open => "action-open",
            Self::Import => "action-import",
            Self::Origins => "menu-origins",
            Self::Copy => "action-copy",
            Self::Rotate => "action-rotate",
            Self::Mirror => "action-mirror",
            Self::Measure => "panel-measure",
            Self::Align => "action-align",
            Self::Oversize => "action-oversize",
            Self::QuickPart => "action-quick-part",
            Self::Report => "action-reports",
            Self::Tool(tool) => tool.key(),
        }
    }

    /// The binding its tooltip prints, when it has one.
    pub(crate) const fn shortcut(self) -> Option<Shortcut> {
        match self {
            Self::New => Some(Shortcut::NewProject),
            Self::Save => Some(Shortcut::Save),
            Self::Open => Some(Shortcut::OpenFile),
            Self::Import => Some(Shortcut::Import),
            Self::Origins => None,
            Self::Copy => Some(Shortcut::Copy),
            Self::Rotate => Some(Shortcut::RotateClockwise),
            Self::Mirror => None,
            Self::Measure => Some(Shortcut::Measure),
            Self::Align => None,
            Self::Oversize => None,
            Self::QuickPart => None,
            Self::Report => None,
            Self::Tool(tool) => tool_shortcut(tool),
        }
    }

    /// The group a separator is drawn between.
    pub(crate) const fn group(self) -> &'static str {
        match self {
            Self::New | Self::Save | Self::Open | Self::Import => "file",
            Self::Origins => "origin",
            Self::Copy | Self::Rotate | Self::Mirror => "edit",
            Self::Measure | Self::Align | Self::Oversize => "review",
            Self::QuickPart | Self::Report => "output",
            Self::Tool(tool) => tool_group(tool),
        }
    }

    /// Whether this command exists in `mode`.
    ///
    /// An entry that does not apply is skipped when the row is drawn; it stays
    /// in the stored order and hidden set, so every mode reads one arrangement.
    pub(crate) const fn applies(self, mode: Mode) -> bool {
        match self {
            Self::New | Self::Save | Self::Open | Self::Import => true,
            Self::Tool(Tool::Undo | Tool::Redo | Tool::Fit | Tool::FitWindow) => true,
            Self::Origins
            | Self::Copy
            | Self::Rotate
            | Self::Mirror
            | Self::Measure
            | Self::Align
            | Self::Oversize
            | Self::QuickPart
            | Self::Report => matches!(mode, Mode::Cam),
            Self::Tool(Tool::Move | Tool::Delete | Tool::Pour) => {
                matches!(mode, Mode::Cam | Mode::Dfm)
            }
            Self::Tool(Tool::Stackup) => matches!(mode, Mode::Cam),
            Self::Tool(Tool::Dfm) => matches!(mode, Mode::Dfm | Mode::Panelize),
            Self::Tool(
                Tool::Checklist
                | Tool::ExtractNets
                | Tool::Net
                | Tool::Connect
                | Tool::Cut
                | Tool::Via
                | Tool::FocusCopper
                | Tool::FocusSilk
                | Tool::FocusMask
                | Tool::DrawTrace,
            ) => matches!(mode, Mode::Dfm),
            Self::Tool(
                Tool::GeneratePaste
                | Tool::NewAperture
                | Tool::ApertureLibrary
                | Tool::Collect
                | Tool::Apply
                | Tool::SaveRecipe
                | Tool::Labels,
            ) => matches!(mode, Mode::Stencil),
            Self::Tool(
                Tool::BuildPanel
                | Tool::PlaceTab
                | Tool::SelectTabs
                | Tool::RotateTabs
                | Tool::DeleteTabs,
            ) => matches!(mode, Mode::Panelize),
            Self::Tool(_) => false,
        }
    }
}

/// Every command the build knows, in the catalogue's order.
pub(crate) fn catalogue() -> Vec<RibbonAction> {
    RibbonAction::ALL.to_vec()
}

/// The factory order for `mode`: the commands it can run, in work order.
///
/// This is what a mode with no stored arrangement draws and what the editor
/// compares a row against to decide whether it has been changed.
pub(crate) fn default_order(mode: Mode) -> Vec<RibbonAction> {
    RibbonAction::ALL
        .into_iter()
        .filter(|action| action.applies(mode))
        .collect()
}

/// The entries `mode` draws: its own order, hidden entries dropped and the
/// commands the mode cannot run left out.
pub(crate) fn actions_for(layout: &Layout, mode: Mode) -> Vec<RibbonAction> {
    order(layout, mode)
        .into_iter()
        .filter(|action| action.applies(mode) && !hidden(layout, mode, *action))
        .collect()
}

/// One mode's list, in its stored order.
///
/// An unknown name is dropped and a repeated one is kept once. A mode with no
/// map entry falls back to its own factory list, or to the one list an older
/// file stored for every mode.
pub(crate) fn order(layout: &Layout, mode: Mode) -> Vec<RibbonAction> {
    if let Some(stored) = layout.ribbons.get(&mode) {
        return read_order(&stored.order);
    }
    if layout.ribbon_order.is_empty() {
        default_order(mode)
    } else {
        read_order(&layout.ribbon_order)
    }
}

/// Reads stored names in order, dropping unknown and repeated ones.
fn read_order(stored: &[String]) -> Vec<RibbonAction> {
    let mut actions: Vec<RibbonAction> = Vec::new();
    for key in stored {
        if let Some(action) = RibbonAction::from_key(key)
            && !actions.contains(&action)
        {
            actions.push(action);
        }
    }
    actions
}

/// Whether `mode` has this entry switched off.
pub(crate) fn hidden(layout: &Layout, mode: Mode, action: RibbonAction) -> bool {
    match layout.ribbons.get(&mode) {
        Some(stored) => stored.hidden.iter().any(|key| key == action.key()),
        None => layout.ribbon_hidden.iter().any(|key| key == action.key()),
    }
}

/// Whether any mode's arrangement differs from its factory one.
pub(crate) fn is_customised(layout: &Layout) -> bool {
    Mode::ALL.into_iter().any(|mode| {
        let uses_defaults = order(layout, mode) == default_order(mode);
        let hidden = layout
            .ribbons
            .get(&mode)
            .is_some_and(|stored| !stored.hidden.is_empty())
            || (layout.ribbons.is_empty() && !layout.ribbon_hidden.is_empty());
        !uses_defaults || hidden
    })
}

/// Puts every mode back to its factory list, in one place.
pub(crate) fn reset(layout: &mut Layout) {
    layout.ribbon_order.clear();
    layout.ribbon_hidden.clear();
    for mode in Mode::ALL {
        layout.ribbons.insert(mode, factory(mode));
    }
    layout.save();
}

/// Puts one mode back, leaving the other three alone.
pub(crate) fn reset_mode(layout: &mut Layout, mode: Mode) {
    layout.ribbons.insert(mode, factory(mode));
    layout.save();
}

/// The arrangement a freshly reset mode gets.
fn factory(mode: Mode) -> RibbonArrangement {
    RibbonArrangement {
        order: default_order(mode)
            .iter()
            .map(|action| action.key().to_owned())
            .collect(),
        hidden: Vec::new(),
    }
}

/// Adds `action` to the end of `mode`'s list, unless it is already there.
///
/// Returns whether the arrangement changed. An entry that is present but hidden
/// is shown again rather than added a second time.
pub(crate) fn add(layout: &mut Layout, mode: Mode, action: RibbonAction) -> bool {
    let stored = ensure(layout, mode);
    if stored.order.iter().any(|key| key == action.key()) {
        let before = stored.hidden.len();
        stored.hidden.retain(|key| key != action.key());
        return stored.hidden.len() != before;
    }
    stored.order.push(action.key().to_owned());
    stored.hidden.retain(|key| key != action.key());
    true
}

/// Removes `action` from `mode`'s list and remembers that it was switched off.
pub(crate) fn remove(layout: &mut Layout, mode: Mode, action: RibbonAction) -> bool {
    let stored = ensure(layout, mode);
    let before = stored.order.len();
    stored.order.retain(|key| key != action.key());
    if !stored.hidden.iter().any(|key| key == action.key()) {
        stored.hidden.push(action.key().to_owned());
    }
    stored.order.len() != before
}

/// Moves `action` one place up or down inside `mode`'s list.
pub(crate) fn move_entry(
    layout: &mut Layout,
    mode: Mode,
    action: RibbonAction,
    delta: isize,
) -> bool {
    let stored = ensure(layout, mode);
    let Some(at) = stored.order.iter().position(|key| key == action.key()) else {
        return false;
    };
    let to = at.saturating_add_signed(delta);
    if to >= stored.order.len() || to == at {
        return false;
    }
    stored.order.swap(at, to);
    true
}

/// Moves `action` to `to`, the index of the row it should sit before.
///
/// The index is read as a gap in the list as it stands, so dropping a row lower
/// than its old place lands after the target; `to == len` appends.
pub(crate) fn move_to(layout: &mut Layout, mode: Mode, action: RibbonAction, to: usize) -> bool {
    let stored = ensure(layout, mode);
    let Some(at) = stored.order.iter().position(|key| key == action.key()) else {
        return false;
    };
    if to > stored.order.len() {
        return false;
    }
    let key = stored.order.remove(at);
    let to = if at < to { to - 1 } else { to };
    stored.order.insert(to.min(stored.order.len()), key);
    true
}

/// Whether `action` sits in a different place from the factory order.
///
/// A command the factory list does not carry is changed wherever it sits.
pub(crate) fn changed(layout: &Layout, mode: Mode, action: RibbonAction) -> bool {
    let Some(at) = order(layout, mode)
        .iter()
        .position(|entry| *entry == action)
    else {
        return false;
    };
    match default_order(mode)
        .iter()
        .position(|entry| *entry == action)
    {
        Some(factory) => factory != at,
        None => true,
    }
}

/// How many of `mode`'s stored entries are shown.
pub(crate) fn shown_count(layout: &Layout, mode: Mode) -> usize {
    order(layout, mode)
        .into_iter()
        .filter(|action| !hidden(layout, mode, *action))
        .count()
}

/// How many commands `mode` can run, which is the denominator of "N of M".
pub(crate) fn applicable_count(mode: Mode) -> usize {
    default_order(mode).len()
}

/// Gives `mode` its own arrangement, seeding it from the shared one if needed.
fn ensure(layout: &mut Layout, mode: Mode) -> &mut RibbonArrangement {
    let seeded = if layout.ribbons.contains_key(&mode) {
        None
    } else if !layout.ribbon_order.is_empty() || !layout.ribbon_hidden.is_empty() {
        Some(RibbonArrangement {
            order: layout.ribbon_order.clone(),
            hidden: layout.ribbon_hidden.clone(),
        })
    } else {
        Some(factory(mode))
    };
    match layout.ribbons.entry(mode) {
        std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
        std::collections::btree_map::Entry::Vacant(entry) => match seeded {
            Some(seeded) => entry.insert(seeded),
            None => entry.insert(factory(mode)),
        },
    }
}

/// Copies a pre-per-mode ribbon into every mode once.
///
/// Returns whether the layout changed. A file that already has a map, or has no
/// shared list at all, is left alone; the old fields are then cleared so they
/// are not read a second time.
pub(crate) fn migrate(layout: &mut Layout) -> bool {
    if !layout.ribbons.is_empty()
        || (layout.ribbon_order.is_empty() && layout.ribbon_hidden.is_empty())
    {
        return false;
    }
    let order = std::mem::take(&mut layout.ribbon_order);
    let hidden = std::mem::take(&mut layout.ribbon_hidden);
    for mode in Mode::ALL {
        layout.ribbons.insert(
            mode,
            RibbonArrangement {
                order: if order.is_empty() {
                    factory(mode).order
                } else {
                    order.clone()
                },
                hidden: hidden.clone(),
            },
        );
    }
    true
}

/// Gives every command added since this file was written a place.
///
/// A per-mode list is a snapshot: when the modes split, each one copied the
/// shared order it knew, so a command added to the catalogue afterwards sits
/// in no mode's `order` and every ribbon skips it — no button, no hint and
/// nothing in Preferences to switch on. This appends each catalogue command
/// the layout has not seen to every mode it applies to, in catalogue order,
/// and records it in [`Layout::ribbon_seen`]. The record is what keeps the
/// repair from repeating: a second load finds the command listed (or its
/// deliberate removal recorded) and changes nothing.
pub(crate) fn adopt(layout: &mut Layout) -> bool {
    let seen: Vec<RibbonAction> = layout
        .ribbon_seen
        .iter()
        .filter_map(|key| RibbonAction::from_key(key))
        .collect();
    let unlisted: Vec<RibbonAction> = catalogue()
        .into_iter()
        .filter(|action| !seen.contains(action))
        .filter(|action| {
            !Mode::ALL
                .into_iter()
                .any(|mode| order(layout, mode).contains(action) || hidden(layout, mode, *action))
        })
        .collect();
    let mut changed = false;
    for action in unlisted {
        for mode in Mode::ALL {
            if action.applies(mode) {
                changed |= add(layout, mode, action);
            }
        }
    }
    // Mark every catalogue command, listed or adopted, so the scan runs once.
    // Marking only the adopted ones would rescan on every load and resurrect a
    // command the owner has removed from every mode.
    for action in catalogue() {
        if !layout.ribbon_seen.iter().any(|key| key == action.key()) {
            layout.ribbon_seen.push(action.key().to_owned());
            changed = true;
        }
    }
    changed
}

/// The stable name of a tool in the layout.
const fn tool_key(tool: Tool) -> &'static str {
    match tool {
        Tool::Fit => "fit",
        Tool::FitWindow => "fit_window",
        Tool::Pour => "pour",
        Tool::Dfm => "dfm",
        Tool::Stackup => "stackup",
        Tool::Labels => "labels",
        Tool::Undo => "undo",
        Tool::Redo => "redo",
        Tool::BuildPanel => "build_panel",
        Tool::PlaceTab => "place_tab",
        Tool::SelectTabs => "select_tabs",
        Tool::RotateTabs => "rotate_tabs",
        Tool::DeleteTabs => "delete_tabs",
        Tool::Collect => "collect",
        Tool::NewAperture => "new_aperture",
        Tool::ApertureLibrary => "aperture_library",
        Tool::NewFootprint => "new_footprint",
        Tool::Apply => "apply",
        Tool::GeneratePaste => "generate_paste",
        Tool::SaveRecipe => "save_recipe",
        Tool::ExtractNets => "extract_nets",
        Tool::Move => "move",
        Tool::Delete => "delete",
        Tool::Net => "net",
        Tool::Via => "via",
        Tool::Connect => "connect",
        Tool::Cut => "cut",
        Tool::Checklist => "checklist",
        Tool::FocusCopper => "focus_copper",
        Tool::FocusSilk => "focus_silk",
        Tool::FocusMask => "focus_mask",
        Tool::DrawTrace => "draw_trace",
    }
}

/// The binding a tool shows in its ribbon tooltip.
const fn tool_shortcut(tool: Tool) -> Option<Shortcut> {
    match tool {
        Tool::Fit => Some(Shortcut::Fit),
        Tool::FitWindow => Some(Shortcut::FitWindow),
        Tool::Labels => Some(Shortcut::Labels),
        Tool::Undo => Some(Shortcut::Undo),
        Tool::Redo => Some(Shortcut::Redo),
        Tool::Move => Some(Shortcut::Move),
        Tool::Delete => Some(Shortcut::Delete),
        Tool::RotateTabs => Some(Shortcut::RotateTab),
        Tool::DeleteTabs => Some(Shortcut::Delete),
        Tool::NewAperture => Some(Shortcut::ApertureEditor),
        _ => None,
    }
}

/// The separator group a tool belongs to.
const fn tool_group(tool: Tool) -> &'static str {
    match tool {
        Tool::Fit | Tool::FitWindow | Tool::Stackup | Tool::Labels => "view",
        Tool::FocusCopper | Tool::FocusSilk | Tool::FocusMask => "focus",
        Tool::Dfm
        | Tool::Checklist
        | Tool::ExtractNets
        | Tool::Net
        | Tool::Connect
        | Tool::Cut
        | Tool::Via
        | Tool::DrawTrace => "review",
        Tool::Pour
        | Tool::GeneratePaste
        | Tool::SaveRecipe
        | Tool::BuildPanel
        | Tool::PlaceTab
        | Tool::SelectTabs
        | Tool::RotateTabs
        | Tool::DeleteTabs
        | Tool::NewAperture
        | Tool::ApertureLibrary
        | Tool::Collect
        | Tool::Apply => "output",
        Tool::NewFootprint => "library",
        Tool::Undo | Tool::Redo => "history",
        Tool::Move | Tool::Delete => "edit",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(layout: &Layout, mode: Mode) -> Vec<String> {
        layout
            .ribbons
            .get(&mode)
            .map(|entry| entry.order.clone())
            .unwrap_or_default()
    }

    /// A layout whose four modes were saved before `missing` existed.
    fn saved_without(missing: &[RibbonAction]) -> Layout {
        let mut layout = Layout::default();
        for mode in Mode::ALL {
            let order = default_order(mode)
                .into_iter()
                .filter(|action| !missing.contains(action))
                .map(|action| action.key().to_owned())
                .collect();
            layout.ribbons.insert(
                mode,
                RibbonArrangement {
                    order,
                    hidden: Vec::new(),
                },
            );
        }
        layout
    }

    #[test]
    fn a_command_missing_from_every_order_is_adopted_once() {
        let build = RibbonAction::Tool(Tool::BuildPanel);
        let place = RibbonAction::Tool(Tool::PlaceTab);
        let mut layout = saved_without(&[build, place]);
        assert!(!actions_for(&layout, Mode::Panelize).contains(&place));

        assert!(adopt(&mut layout), "the missing commands were adopted");
        let panel = actions_for(&layout, Mode::Panelize);
        assert_eq!(
            &panel[panel.len() - 2..],
            &[build, place],
            "the two are appended in catalogue order"
        );
        assert_eq!(
            panel.iter().filter(|action| **action == place).count(),
            1,
            "each command is appended once"
        );
        assert!(
            !actions_for(&layout, Mode::Cam).contains(&place),
            "Place tab applies to Panel only"
        );

        let after = order(&layout, Mode::Panelize);
        assert!(!adopt(&mut layout), "a second load changes nothing");
        assert_eq!(order(&layout, Mode::Panelize), after);
    }

    #[test]
    fn the_panel_tab_tools_are_in_the_panel_arrangement_by_default() {
        let layout = Layout::default();
        let panel = actions_for(&layout, Mode::Panelize);
        assert_eq!(
            &panel[panel.len() - 5..],
            &[
                RibbonAction::Tool(Tool::BuildPanel),
                RibbonAction::Tool(Tool::PlaceTab),
                RibbonAction::Tool(Tool::SelectTabs),
                RibbonAction::Tool(Tool::RotateTabs),
                RibbonAction::Tool(Tool::DeleteTabs),
            ]
        );
        assert_eq!(panel, default_order(Mode::Panelize));
    }

    #[test]
    fn the_panel_row_reads_the_panel_list_not_a_shared_one() {
        let mut layout = Layout::default();
        let dfm = RibbonAction::Tool(Tool::Dfm);
        remove(&mut layout, Mode::Panelize, dfm);
        assert!(!actions_for(&layout, Mode::Panelize).contains(&dfm));
        assert!(actions_for(&layout, Mode::Dfm).contains(&dfm));
    }

    #[test]
    fn place_tab_names_itself_in_both_locales_with_an_icon_from_the_set() {
        let action = RibbonAction::Tool(Tool::PlaceTab);
        assert!(catalogue().contains(&action));
        assert!(action.applies(Mode::Panelize));
        for locale in ["en", "ru"] {
            let localizer = Localizer::new(locale).expect("the test locale loads");
            for key in [action.label_key(), "tool-hint-place-tab", "tab-armed"] {
                assert!(localizer.has(key), "{locale} is missing {key}");
            }
        }
        assert!(
            Icon::ALL.contains(&action.icon()),
            "the ribbon draws a bundled icon"
        );
    }

    #[test]
    fn the_move_entry_keeps_its_own_key_icon_and_hint() {
        let action = RibbonAction::Tool(Tool::Move);
        assert_eq!(action.key(), "move");
        assert_eq!(action.icon(), Icon::Move);
        assert_eq!(action.label_key(), "action-move");
        let localizer = Localizer::new("en").expect("the test locale loads");
        assert!(localizer.has("tool-hint-move"), "Move keeps its own hint");
        assert!(action.applies(Mode::Cam));
        assert!(action.applies(Mode::Dfm));
        assert_eq!(RibbonAction::from_key("move"), Some(action));

        let select = RibbonAction::Tool(Tool::SelectTabs);
        assert_eq!(select.key(), "select_tabs");
        assert_ne!(select.icon(), action.icon(), "Select tabs is not Move");
        assert_ne!(
            select.icon(),
            Icon::Move,
            "Select tabs draws its own cursor, not the move arrows"
        );
    }

    #[test]
    fn a_legacy_move_key_stays_move_through_migration_and_adoption() {
        let mut layout = Layout {
            ribbon_order: vec!["move".to_owned()],
            ..Layout::default()
        };
        assert!(migrate(&mut layout));
        for mode in Mode::ALL {
            assert_eq!(order(&layout, mode), vec![RibbonAction::Tool(Tool::Move)]);
        }
        assert!(adopt(&mut layout), "Select tabs is adopted into Panel");
        assert_eq!(
            RibbonAction::from_key("move"),
            Some(RibbonAction::Tool(Tool::Move)),
            "adoption must not rewrite the Move key"
        );
        assert!(!order(&layout, Mode::Cam).contains(&RibbonAction::Tool(Tool::SelectTabs)));
    }

    #[test]
    fn every_entry_has_a_unique_name_and_reads_back() {
        let mut keys = Vec::new();
        for action in RibbonAction::ALL {
            assert!(
                !keys.contains(&action.key()),
                "{} is used twice",
                action.key()
            );
            keys.push(action.key());
            assert_eq!(RibbonAction::from_key(action.key()), Some(action));
        }
        assert_eq!(keys.len(), RibbonAction::ALL.len());
        assert_eq!(RibbonAction::from_key("nonsense"), None);
    }

    #[test]
    fn a_mode_without_an_arrangement_gets_its_own_factory_list() {
        let layout = Layout::default();
        let cam = actions_for(&layout, Mode::Cam);
        assert_eq!(cam[0], RibbonAction::New);
        assert!(cam.contains(&RibbonAction::QuickPart));
        assert!(!cam.contains(&RibbonAction::Tool(Tool::BuildPanel)));
        let panel = actions_for(&layout, Mode::Panelize);
        assert!(panel.contains(&RibbonAction::Tool(Tool::BuildPanel)));
        assert!(!panel.contains(&RibbonAction::QuickPart));
    }

    #[test]
    fn changing_one_mode_leaves_the_other_three_alone() {
        let mut layout = Layout::default();
        remove(&mut layout, Mode::Cam, RibbonAction::Tool(Tool::Delete));
        add(&mut layout, Mode::Cam, RibbonAction::QuickPart);
        move_entry(&mut layout, Mode::Cam, RibbonAction::New, 3);
        let dfm = actions_for(&layout, Mode::Dfm);
        assert!(dfm.contains(&RibbonAction::Tool(Tool::Delete)));
        assert_eq!(
            order(&layout, Mode::Dfm),
            default_order(Mode::Dfm),
            "DFM followed CAM's edits"
        );
        assert!(!order(&layout, Mode::Cam).contains(&RibbonAction::Tool(Tool::Delete)));
        assert_eq!(
            stored(&layout, Mode::Cam).len(),
            order(&layout, Mode::Cam).len()
        );
    }

    #[test]
    fn a_legacy_shared_list_migrates_into_every_mode_once() {
        let mut layout = Layout {
            ribbon_order: vec!["report".to_owned(), "undo".to_owned()],
            ribbon_hidden: vec!["copy".to_owned()],
            ..Layout::default()
        };
        assert!(migrate(&mut layout));
        assert!(layout.ribbon_order.is_empty());
        assert!(layout.ribbon_hidden.is_empty());
        for mode in Mode::ALL {
            assert_eq!(
                order(&layout, mode)[..2],
                [RibbonAction::Report, RibbonAction::Tool(Tool::Undo)],
                "{mode:?} did not receive the legacy order"
            );
            assert!(hidden(&layout, mode, RibbonAction::Copy), "{mode:?}");
        }
        assert!(!migrate(&mut layout), "a migrated layout migrated again");
    }

    #[test]
    fn adding_an_entry_twice_is_refused() {
        let mut layout = Layout::default();
        assert!(!add(&mut layout, Mode::Dfm, RibbonAction::Tool(Tool::Undo)));
        assert!(add(&mut layout, Mode::Dfm, RibbonAction::Align));
        assert!(!add(&mut layout, Mode::Dfm, RibbonAction::Align));
        assert_eq!(
            order(&layout, Mode::Dfm)
                .iter()
                .filter(|action| **action == RibbonAction::Align)
                .count(),
            1
        );
    }

    #[test]
    fn the_catalogue_is_the_union_and_every_list_is_a_subset() {
        let mut layout = Layout::default();
        add(&mut layout, Mode::Dfm, RibbonAction::Align);
        add(
            &mut layout,
            Mode::Stencil,
            RibbonAction::Tool(Tool::Stackup),
        );
        let listed = catalogue();
        assert_eq!(listed, RibbonAction::ALL.to_vec());
        for action in &listed {
            assert!(
                Mode::ALL
                    .into_iter()
                    .any(|mode| actions_for(&layout, mode).contains(action)),
                "{} is in no mode's list and in no ribbon",
                action.key()
            );
        }
        for mode in Mode::ALL {
            for action in order(&layout, mode) {
                assert!(
                    listed.contains(&action),
                    "{mode:?} holds {} outside the catalogue",
                    action.key()
                );
            }
        }
    }

    #[test]
    fn a_mode_skips_a_command_it_lacks_without_dropping_it() {
        let mut layout = Layout::default();
        assert!(add(&mut layout, Mode::Dfm, RibbonAction::Align));
        let cam = actions_for(&layout, Mode::Cam);
        let dfm = actions_for(&layout, Mode::Dfm);
        assert!(cam.contains(&RibbonAction::Align));
        assert!(!dfm.contains(&RibbonAction::Align));
        assert!(order(&layout, Mode::Dfm).contains(&RibbonAction::Align));
    }

    #[test]
    fn a_hidden_entry_is_per_mode_and_survives_a_restart() {
        let mut layout = Layout::default();
        remove(&mut layout, Mode::Cam, RibbonAction::Copy);
        assert!(hidden(&layout, Mode::Cam, RibbonAction::Copy));
        assert!(!hidden(&layout, Mode::Dfm, RibbonAction::Copy));
        let json = serde_json::to_string(&layout).unwrap();
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert!(!actions_for(&back, Mode::Cam).contains(&RibbonAction::Copy));
        assert!(actions_for(&back, Mode::Dfm).contains(&RibbonAction::Tool(Tool::Undo)));
        assert!(is_customised(&back));
    }

    #[test]
    fn reset_puts_every_mode_back_and_one_mode_alone() {
        let mut layout = Layout::default();
        remove(&mut layout, Mode::Cam, RibbonAction::Copy);
        remove(&mut layout, Mode::Dfm, RibbonAction::Tool(Tool::Undo));
        reset_mode(&mut layout, Mode::Cam);
        assert_eq!(order(&layout, Mode::Cam), default_order(Mode::Cam));
        assert_ne!(order(&layout, Mode::Dfm), default_order(Mode::Dfm));
        reset(&mut layout);
        assert!(!is_customised(&layout));
        for mode in Mode::ALL {
            assert_eq!(order(&layout, mode), default_order(mode), "{mode:?}");
        }
    }

    #[test]
    fn a_row_changed_from_the_factory_order_is_marked() {
        let mut layout = Layout::default();
        assert!(!changed(&layout, Mode::Cam, RibbonAction::New));
        move_entry(&mut layout, Mode::Cam, RibbonAction::New, 2);
        assert!(changed(&layout, Mode::Cam, RibbonAction::New));
        add(&mut layout, Mode::Cam, RibbonAction::Tool(Tool::Stackup));
        // Stackup is in the CAM factory list, so the add is refused.
        assert!(!changed(
            &layout,
            Mode::Cam,
            RibbonAction::Tool(Tool::Stackup)
        ));
        add(&mut layout, Mode::Dfm, RibbonAction::Tool(Tool::BuildPanel));
        assert!(changed(
            &layout,
            Mode::Dfm,
            RibbonAction::Tool(Tool::BuildPanel)
        ));
    }
}
