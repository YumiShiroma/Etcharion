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
    pub(crate) const ALL: [Self; 48] = [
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
        Self::Tool(Tool::Trim),
        Self::Tool(Tool::Via),
        Self::Tool(Tool::FocusCopper),
        Self::Tool(Tool::FocusSilk),
        Self::Tool(Tool::FocusMask),
        Self::Tool(Tool::DrawTrace),
        Self::Tool(Tool::Pour),
        Self::Tool(Tool::GeneratePaste),
        Self::Tool(Tool::NewAperture),
        Self::Tool(Tool::StencilAperture),
        Self::Tool(Tool::FiducialLayer),
        Self::Tool(Tool::CollectFiducials),
        Self::Tool(Tool::ApertureLibrary),
        Self::Tool(Tool::Collect),
        Self::Tool(Tool::NewFootprint),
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
            // Trim runs in CAM, DFM and Stencil and offers both its object and
            // its line gesture there. Panel is derived and rebuilt, so a trim
            // of the built panel would vanish; the tab tools own that mode.
            Self::Tool(Tool::Trim) => !matches!(mode, Mode::Panelize),
            // The datum and the measure tool act on whatever board is in front,
            // and every mode has one. The layer align edits the source board,
            // which the rebuilt panel does not have.
            //
            // Measure is the exception: DFM is a report, and a measurement
            // drawn into its checklist column is not one of its rows. The
            // predicate is a hint for the ribbon factory; the menus and the
            // palette are not restricted by it.
            Self::Measure => !matches!(mode, Mode::Dfm),
            Self::Origins => true,
            Self::Align => !matches!(mode, Mode::Panelize),
            Self::Oversize | Self::QuickPart | Self::Report | Self::Tool(Tool::NewFootprint) => {
                matches!(mode, Mode::Cam)
            }
            // These edit what is in front: a board object in CAM, DFM and
            // Stencil, a placed tab in Panel. Copy and mirror write the source
            // board, which the rebuilt panel does not have, so Panel keeps only
            // the rotate and delete rows that arm its own tab tools.
            Self::Copy | Self::Mirror => !matches!(mode, Mode::Panelize),
            Self::Rotate => true,
            Self::Tool(Tool::Move) => !matches!(mode, Mode::Panelize),
            Self::Tool(Tool::Delete) => true,
            Self::Tool(Tool::Pour) => matches!(mode, Mode::Cam | Mode::Dfm),
            Self::Tool(Tool::Stackup) => matches!(mode, Mode::Cam),
            Self::Tool(Tool::Dfm) => matches!(mode, Mode::Dfm | Mode::Panelize),
            Self::Tool(
                Tool::Checklist
                | Tool::ExtractNets
                | Tool::Net
                | Tool::Connect
                | Tool::Via
                | Tool::FocusCopper
                | Tool::FocusSilk
                | Tool::FocusMask
                | Tool::DrawTrace,
            ) => matches!(mode, Mode::Dfm),
            Self::Tool(
                Tool::GeneratePaste
                | Tool::NewAperture
                | Tool::StencilAperture
                | Tool::FiducialLayer
                | Tool::CollectFiducials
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
        }
    }
}

/// The name a separator is stored under in a mode's list.
const SEPARATOR_KEY: &str = "separator";

/// One stored entry of a mode's ribbon: a command or a divider.
///
/// Separators are ordinary entries. The editor adds, moves and removes them
/// like a command, and a mode keeps its own across restarts. A list never
/// starts or ends with one and never holds two in a row; every read and every
/// edit passes through [`normalize`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum RibbonEntry {
    /// A command.
    Action(RibbonAction),
    /// A divider the owner placed between two groups.
    Separator,
}

/// A stored divider is not a command; an action compares as the command it
/// carries, which lets a test compare a stored list with a command list.
impl PartialEq<RibbonAction> for RibbonEntry {
    fn eq(&self, other: &RibbonAction) -> bool {
        self.action() == Some(*other)
    }
}

impl RibbonEntry {
    /// The stable name the layout stores.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Action(action) => action.key(),
            Self::Separator => SEPARATOR_KEY,
        }
    }

    /// The entry a stored name stands for, if this build has one.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        if key == SEPARATOR_KEY {
            Some(Self::Separator)
        } else {
            RibbonAction::from_key(key).map(Self::Action)
        }
    }

    /// The command, or nothing for a separator.
    pub(crate) const fn action(self) -> Option<RibbonAction> {
        match self {
            Self::Action(action) => Some(action),
            Self::Separator => None,
        }
    }
}

/// Every command the build knows, in the catalogue's order.
pub(crate) fn catalogue() -> Vec<RibbonAction> {
    RibbonAction::ALL.to_vec()
}

/// One mode's factory ribbon: its entries, separators included, and the
/// commands it starts switched off, both as comma-separated stable names.
struct Factory {
    order: &'static str,
    hidden: &'static str,
}

/// The owner's arrangement, which a fresh install starts from in CAM.
const CAM_FACTORY: Factory = Factory {
    order: concat!(
        "new,save,open,import,undo,redo,separator,move,copy,",
        "rotate,mirror,delete,separator,origins,measure,trim_line,",
        "align,oversize,quick_part,separator,report,stackup,pour"
    ),
    hidden: "fit,fit_window,new_footprint",
};

/// The owner's arrangement, which a fresh install starts from in DFM.
const DFM_FACTORY: Factory = Factory {
    order: concat!(
        "dfm,checklist,extract_nets,net,connect,draw_trace,trim_line,via,",
        "focus_copper,focus_silk,focus_mask"
    ),
    hidden: concat!(
        "new,save,open,import,origins,undo,redo,move,copy,rotate,",
        "mirror,delete,align,fit,fit_window,pour"
    ),
};

/// The owner's arrangement, which a fresh install starts from in Panel.
const PANEL_FACTORY: Factory = Factory {
    order: concat!(
        "undo,redo,rotate,delete,separator,origins,measure,separator,",
        "build_panel,place_tab,select_tabs,rotate_tabs,delete_tabs"
    ),
    // Select tabs stays visible: the ribbon is the one catalogue every mode
    // exposes, the rest of the tab tools already sit here, and this tool has
    // no key of its own, so hiding it would leave the tab set unreachable on
    // a fresh install.
    hidden: "new,save,open,import,fit,fit_window,dfm",
};

/// The owner's arrangement, which a fresh install starts from in Stencil.
const STENCIL_FACTORY: Factory = Factory {
    order: concat!(
        "undo,redo,separator,move,copy,rotate,mirror,delete,separator,",
        "origins,measure,align,trim_line,separator,generate_paste,",
        "collect_fiducials,stencil_aperture,aperture_library,collect,apply,save_recipe,labels"
    ),
    // The layer tool is the collection: the hidden entry is for a worker who
    // wants the empty row without picking, and remains in the catalogue.
    hidden: "new,save,open,import,fit,fit_window,new_aperture,fiducial_layer",
};

/// The table a mode's factory ribbon is read from.
fn factory_table(mode: Mode) -> &'static Factory {
    match mode {
        Mode::Cam => &CAM_FACTORY,
        Mode::Dfm => &DFM_FACTORY,
        Mode::Panelize => &PANEL_FACTORY,
        Mode::Stencil => &STENCIL_FACTORY,
    }
}

/// The stable names in a factory list.
fn factory_keys(list: &'static str) -> impl Iterator<Item = &'static str> {
    list.split(',').map(str::trim)
}

/// The factory order for `mode`: the owner's arrangement, with separators
/// normalised and any command the mode cannot run left out.
///
/// This is what a mode with no stored arrangement draws and what the editor
/// compares a row against to decide whether it has been changed.
pub(crate) fn default_order(mode: Mode) -> Vec<RibbonEntry> {
    let mut entries: Vec<RibbonEntry> = factory_keys(factory_table(mode).order)
        .filter_map(RibbonEntry::from_key)
        .filter(|entry| entry.action().is_none_or(|action| action.applies(mode)))
        .collect();
    normalize(&mut entries);
    entries
}

/// The commands the factory starts with switched off in `mode`.
fn factory_hidden(mode: Mode) -> Vec<RibbonAction> {
    factory_keys(factory_table(mode).hidden)
        .filter_map(RibbonAction::from_key)
        .filter(|action| action.applies(mode))
        .collect()
}

/// The entries `mode` draws: its own order, hidden entries dropped and the
/// commands the mode cannot run left out. A separator left without a neighbour
/// on either side goes with them.
pub(crate) fn actions_for(layout: &Layout, mode: Mode) -> Vec<RibbonEntry> {
    let mut entries: Vec<RibbonEntry> = order(layout, mode)
        .into_iter()
        .filter(|entry| match *entry {
            RibbonEntry::Action(action) => action.applies(mode) && !hidden(layout, mode, action),
            RibbonEntry::Separator => true,
        })
        .collect();
    normalize(&mut entries);
    entries
}

/// One mode's list, in its stored order.
///
/// An unknown name is dropped and a repeated command is kept once. A mode with
/// no map entry falls back to its own factory list, or to the one list an older
/// file stored for every mode.
pub(crate) fn order(layout: &Layout, mode: Mode) -> Vec<RibbonEntry> {
    if let Some(stored) = layout.ribbons.get(&mode) {
        return read_order(&stored.order);
    }
    if layout.ribbon_order.is_empty() {
        default_order(mode)
    } else {
        read_order(&layout.ribbon_order)
    }
}

/// Reads stored names in order, dropping unknown and repeated commands.
fn read_order(stored: &[String]) -> Vec<RibbonEntry> {
    let mut entries: Vec<RibbonEntry> = Vec::new();
    for key in stored {
        let Some(entry) = RibbonEntry::from_key(key) else {
            continue;
        };
        if let Some(action) = entry.action()
            && entries.iter().any(|seen| seen.action() == Some(action))
        {
            continue;
        }
        entries.push(entry);
    }
    normalize(&mut entries);
    entries
}

/// Keeps separators meaningful: one between two commands, never at either end.
fn normalize(entries: &mut Vec<RibbonEntry>) {
    entries.dedup_by(|a, b| *a == RibbonEntry::Separator && *b == RibbonEntry::Separator);
    while entries.first() == Some(&RibbonEntry::Separator) {
        entries.remove(0);
    }
    while entries.last() == Some(&RibbonEntry::Separator) {
        entries.pop();
    }
}

/// Whether `mode` has this entry switched off.
pub(crate) fn hidden(layout: &Layout, mode: Mode, action: RibbonAction) -> bool {
    if let Some(stored) = layout.ribbons.get(&mode) {
        return stored.hidden.iter().any(|key| key == action.key());
    }
    if layout.ribbon_order.is_empty() && layout.ribbon_hidden.is_empty() {
        return factory_hidden(mode).contains(&action);
    }
    layout.ribbon_hidden.iter().any(|key| key == action.key())
}

/// Whether any mode's arrangement differs from its factory one.
pub(crate) fn is_customised(layout: &Layout) -> bool {
    Mode::ALL.into_iter().any(|mode| {
        let uses_defaults = order(layout, mode) == default_order(mode);
        let hidden_defaults = factory_hidden(mode);
        let hides_defaults = catalogue()
            .into_iter()
            .all(|action| hidden(layout, mode, action) == hidden_defaults.contains(&action));
        !uses_defaults || !hides_defaults
    })
}

/// Puts every mode back to its factory list, in one place.
///
/// The frame's end writes the change; only the confirmed reset action calls
/// this, so a mode switch or a menu click can never discard an arrangement.
pub(crate) fn reset_unsaved(layout: &mut Layout) {
    layout.ribbon_order.clear();
    layout.ribbon_hidden.clear();
    for mode in Mode::ALL {
        layout.ribbons.insert(mode, factory(mode));
    }
}

/// Puts one mode back, returning what was there before.
///
/// `None` means the mode had no stored arrangement and drew the shared or
/// factory list; restoring that state removes the entry instead of writing a
/// copy of it.
pub(crate) fn reset_mode_unsaved(layout: &mut Layout, mode: Mode) -> Option<RibbonArrangement> {
    let previous = layout.ribbons.get(&mode).cloned();
    layout.ribbons.insert(mode, factory(mode));
    previous
}

/// Puts a mode's stored arrangement back exactly as it was.
pub(crate) fn restore_mode(layout: &mut Layout, mode: Mode, previous: Option<RibbonArrangement>) {
    match previous {
        Some(arrangement) => {
            layout.ribbons.insert(mode, arrangement);
        }
        None => {
            layout.ribbons.remove(&mode);
        }
    }
}

/// A ribbon reset that only happens when the person confirms it.
///
/// Asking arms the question and leaves the arrangement alone. Confirming
/// applies the factory list and keeps the previous arrangement so [`Self::undo`]
/// can put it back; undoing restores the exact stored entry, including a mode
/// that had no entry at all.
#[derive(Debug, Default)]
pub(crate) struct RibbonReset {
    pending: Option<Mode>,
    undo: Option<(Mode, Option<RibbonArrangement>)>,
}

impl RibbonReset {
    /// Asks whether `mode`'s ribbon should be reset; changes nothing yet.
    pub(crate) fn ask(&mut self, mode: Mode) {
        self.pending = Some(mode);
    }

    /// The mode waiting for an answer, if any.
    pub(crate) fn pending(&self) -> Option<Mode> {
        self.pending
    }

    /// Drops the question without touching the layout.
    pub(crate) fn cancel(&mut self) {
        self.pending = None;
    }

    /// Resets the pending mode and records what stood there before.
    pub(crate) fn confirm(&mut self, layout: &mut Layout) -> Option<Mode> {
        let mode = self.pending.take()?;
        let previous = reset_mode_unsaved(layout, mode);
        self.undo = Some((mode, previous));
        Some(mode)
    }

    /// The mode a reset can still be undone for.
    pub(crate) fn undo_available(&self) -> Option<Mode> {
        self.undo.as_ref().map(|(mode, _)| *mode)
    }

    /// Puts the mode's previous arrangement back.
    pub(crate) fn undo(&mut self, layout: &mut Layout) -> Option<Mode> {
        let (mode, previous) = self.undo.take()?;
        restore_mode(layout, mode, previous);
        Some(mode)
    }
}

/// The arrangement a freshly reset mode gets.
pub(crate) fn factory(mode: Mode) -> RibbonArrangement {
    RibbonArrangement {
        order: default_order(mode)
            .iter()
            .map(|entry| entry.key().to_owned())
            .collect(),
        hidden: factory_hidden(mode)
            .iter()
            .map(|action| action.key().to_owned())
            .collect(),
    }
}

/// Writes a normalised entry list back into a mode's stored names.
fn write_entries(stored: &mut RibbonArrangement, entries: &[RibbonEntry]) {
    stored.order = entries.iter().map(|entry| entry.key().to_owned()).collect();
}

/// Adds `action` to the end of `mode`'s list, unless it is already there.
///
/// Returns whether the arrangement changed. An entry that is present but hidden
/// is shown again rather than added a second time.
pub(crate) fn add(layout: &mut Layout, mode: Mode, action: RibbonAction) -> bool {
    let stored = ensure(layout, mode);
    let mut entries = read_order(&stored.order);
    let hidden_before = stored.hidden.len();
    stored.hidden.retain(|key| key != action.key());
    if entries.iter().any(|entry| entry.action() == Some(action)) {
        return stored.hidden.len() != hidden_before;
    }
    entries.push(RibbonEntry::Action(action));
    write_entries(stored, &entries);
    true
}

/// Removes `action` from `mode`'s list and remembers that it was switched off.
///
/// A separator left without a neighbour goes with it.
pub(crate) fn remove(layout: &mut Layout, mode: Mode, action: RibbonAction) -> bool {
    let stored = ensure(layout, mode);
    let mut entries = read_order(&stored.order);
    let before = entries.len();
    entries.retain(|entry| entry.action() != Some(action));
    normalize(&mut entries);
    write_entries(stored, &entries);
    if !stored.hidden.iter().any(|key| key == action.key()) {
        stored.hidden.push(action.key().to_owned());
    }
    entries.len() != before
}

/// Removes the entry at `index`, remembering a command as switched off.
pub(crate) fn remove_at(layout: &mut Layout, mode: Mode, index: usize) -> bool {
    let stored = ensure(layout, mode);
    let mut entries = read_order(&stored.order);
    if index >= entries.len() {
        return false;
    }
    let removed = entries.remove(index);
    normalize(&mut entries);
    write_entries(stored, &entries);
    if let Some(action) = removed.action()
        && !stored.hidden.iter().any(|key| key == action.key())
    {
        stored.hidden.push(action.key().to_owned());
    }
    true
}

/// Inserts a separator into `mode`'s list.
///
/// `at` is the gap it is dropped into; without one it takes the place before
/// the last command, because a trailing separator is not a divider. A list of
/// fewer than two commands has nowhere to divide and refuses.
pub(crate) fn insert_separator(layout: &mut Layout, mode: Mode, at: Option<usize>) -> bool {
    let stored = ensure(layout, mode);
    let mut entries = read_order(&stored.order);
    if entries.len() < 2 {
        return false;
    }
    let at = at.unwrap_or(entries.len() - 1).min(entries.len() - 1);
    let before = entries.clone();
    entries.insert(at, RibbonEntry::Separator);
    normalize(&mut entries);
    if entries == before {
        return false;
    }
    write_entries(stored, &entries);
    true
}

/// Moves `action` one place up or down inside `mode`'s list.
pub(crate) fn move_entry(
    layout: &mut Layout,
    mode: Mode,
    action: RibbonAction,
    delta: isize,
) -> bool {
    let Some(at) = order(layout, mode)
        .iter()
        .position(|entry| entry.action() == Some(action))
    else {
        return false;
    };
    move_index(layout, mode, at, delta)
}

/// Moves the entry at `index` one place up or down.
pub(crate) fn move_index(layout: &mut Layout, mode: Mode, index: usize, delta: isize) -> bool {
    let to = index.saturating_add_signed(delta);
    let stored = ensure(layout, mode);
    let mut entries = read_order(&stored.order);
    if index >= entries.len() || to >= entries.len() || to == index {
        return false;
    }
    let before = entries.clone();
    entries.swap(index, to);
    normalize(&mut entries);
    if entries == before {
        return false;
    }
    write_entries(stored, &entries);
    true
}

/// Moves the entry at `from` to `to`, the gap in the list as it stands.
///
/// Dropping a row lower than its old place lands after the target; `to == len`
/// appends. The index is read before the row is lifted, so a drag that ends
/// where it started changes nothing.
pub(crate) fn move_to(layout: &mut Layout, mode: Mode, from: usize, to: usize) -> bool {
    let stored = ensure(layout, mode);
    let mut entries = read_order(&stored.order);
    if from >= entries.len() || to > entries.len() {
        return false;
    }
    let entry = entries.remove(from);
    let to = if from < to { to - 1 } else { to };
    entries.insert(to.min(entries.len()), entry);
    normalize(&mut entries);
    write_entries(stored, &entries);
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
        .filter(|action| {
            !listed.iter().any(|entry| entry.action() == Some(*action))
                && !hidden(layout, mode, *action)
        })
        .collect();
    let mut changed = false;
    for action in missing {
        changed |= add(layout, mode, action);
    }
    changed
}

/// Whether `action` sits in a different place from the factory order.
///
/// A command the factory list does not carry is changed wherever it sits.
pub(crate) fn changed(layout: &Layout, mode: Mode, action: RibbonAction) -> bool {
    let Some(at) = order(layout, mode)
        .iter()
        .position(|entry| entry.action() == Some(action))
    else {
        return false;
    };
    match default_order(mode)
        .iter()
        .position(|entry| entry.action() == Some(action))
    {
        Some(factory) => factory != at,
        None => true,
    }
}

/// How many of `mode`'s stored commands are shown.
pub(crate) fn shown_count(layout: &Layout, mode: Mode) -> usize {
    order(layout, mode)
        .into_iter()
        .filter_map(|entry| entry.action())
        .filter(|action| !hidden(layout, mode, *action))
        .count()
}

/// How many commands `mode` can run, which is the denominator of "N of M".
pub(crate) fn applicable_count(mode: Mode) -> usize {
    default_order(mode)
        .iter()
        .filter(|entry| entry.action().is_some())
        .count()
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
            !Mode::ALL.into_iter().any(|mode| {
                order(layout, mode)
                    .iter()
                    .any(|entry| entry.action() == Some(*action))
                    || hidden(layout, mode, *action)
            })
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
        Tool::StencilAperture => "stencil_aperture",
        Tool::FiducialLayer => "fiducial_layer",
        Tool::CollectFiducials => "collect_fiducials",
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
        Tool::Trim => "trim_line",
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
        // The contextual Delete key arms this tool on the panel, but it is the
        // same key the board Delete tool advertises. The tab tool keeps no
        // second hint of its own rather than claiming the board's binding.
        Tool::DeleteTabs => None,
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
        | Tool::StencilAperture
        | Tool::FiducialLayer
        | Tool::CollectFiducials
        | Tool::ApertureLibrary
        | Tool::Collect
        | Tool::Apply => "output",
        Tool::NewFootprint => "library",
        Tool::Undo | Tool::Redo => "history",
        Tool::Move | Tool::Delete | Tool::Trim => "edit",
    }
}

#[cfg(test)]
#[path = "ribbon_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ribbon_stencil_tests.rs"]
mod stencil_tests;
