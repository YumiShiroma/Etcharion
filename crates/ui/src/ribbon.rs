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
    pub(crate) const ALL: [Self; 45] = [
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
        Self::Tool(Tool::TrimLine),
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
            // Trim line is a whole-board gesture, so every mode that shows a
            // board can run it: CAM, DFM, Panel and Stencil alike.
            Self::Tool(Tool::TrimLine) => true,
            Self::Origins
            | Self::Measure
            | Self::Align
            | Self::Oversize
            | Self::QuickPart
            | Self::Report => matches!(mode, Mode::Cam),
            // These edit what is in front: a board object in CAM or DFM, a
            // placed tab or a placement in Panel. Copy duplicates the picked
            // tab or placement, so it belongs to the panel's row too.
            Self::Copy | Self::Rotate | Self::Mirror => matches!(mode, Mode::Cam | Mode::Panelize),
            Self::Tool(Tool::Move | Tool::Delete) => {
                matches!(mode, Mode::Cam | Mode::Dfm | Mode::Panelize)
            }
            Self::Tool(Tool::Pour) => matches!(mode, Mode::Cam | Mode::Dfm),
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

/// Appends every command `mode` can run but its list does not carry.
///
/// A list saved against an older applicability table can be missing a command
/// that has since become applicable here: the name is in no mode's `order` for
/// this mode and `ribbon_seen` already records it, so [`adopt`] would otherwise
/// leave the row skipped forever. The mode's hidden set is the record of a
/// deliberate removal, so a name listed there stays out.
fn fill(layout: &mut Layout, mode: Mode) -> bool {
    let listed = order(layout, mode);
    let missing: Vec<RibbonAction> = catalogue()
        .into_iter()
        .filter(|action| action.applies(mode))
        .filter(|action| !listed.contains(action) && !hidden(layout, mode, *action))
        .collect();
    let mut changed = false;
    for action in missing {
        changed |= add(layout, mode, action);
    }
    changed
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
    // A command the catalogue already knew can still be missing from a mode it
    // has since become applicable to: that mode's list was saved against the
    // older table, and `ribbon_seen` cannot tell the gap from a removal. The
    // mode's hidden set is the record of a deliberate removal, so an entry
    // listed there is left out instead of being restored.
    for mode in Mode::ALL {
        changed |= fill(layout, mode);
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
        Tool::TrimLine => "trim_line",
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
        Tool::Move | Tool::Delete | Tool::TrimLine => "edit",
    }
}

#[cfg(test)]
#[path = "ribbon_tests.rs"]
mod tests;
