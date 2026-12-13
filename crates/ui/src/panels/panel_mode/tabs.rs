//! The Place tab tool: its arm, its selection and its undoable edits.
//!
//! A placed tab is not board geometry: it lives in `PanelSpec`, and the panel
//! is rebuilt from that specification. The tool therefore edits the spec and
//! records the two specifications as one history step; the panel board is a
//! derived document and is rebuilt once when the step is applied.
//!
//! A placement writes a `CellTab` pattern, not one absolute tab: the point is
//! stored in cell coordinates and the build repeats it in every named cell, so
//! one click holds every board. `Cell::Index` is the escape hatch for a tab
//! one board needs and its neighbours do not.

use etcharion_model::BBox;
use etcharion_ops::{
    Cell, CellTab, Channel, History, PanelSpec, Tab, TabKey, nearest_cell, snap_tab,
};

/// What the tab tool has selected: a hand-placed tab, a pattern copy, or a
/// derived one.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum TabSelection {
    /// Index into `PanelSpec::placed_tabs`, an absolute legacy entry.
    Placed(usize),
    /// Index into `PanelSpec::cell_tabs`, with the cell of the clicked copy.
    Pattern(usize, u32),
    /// Stable key of an automatic bridge.
    Generated(TabKey),
}

/// A tab the tool can hit-test, with what it belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PanelTab {
    /// What a click on this tab selects.
    pub(crate) selection: TabSelection,
    /// The tab as the build draws it.
    pub(crate) tab: Tab,
}

/// A staged pattern and the copy the click landed on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StagedTab {
    /// The pattern that joins the specification on confirmation.
    pub(crate) pattern: CellTab,
    /// The copy the owner clicked, for the second click that takes it out.
    pub(crate) copy: Tab,
}

/// Whether two tabs occupy the same spot, so a box cannot stage a duplicate.
fn same_place(a: &Tab, b: &Tab) -> bool {
    (a.at[0] - b.at[0]).abs() < 1e-6 && (a.at[1] - b.at[1]).abs() < 1e-6
}

/// Whether a bridge's contour or its centre falls inside the box.
///
/// The contour is the real waist-and-fillet ring, so a wide bridge whose
/// corners are outside the box is still picked when its body crosses it.
fn tab_in_box(tab: &Tab, from: [f64; 2], to: [f64; 2]) -> bool {
    let (x0, x1) = (from[0].min(to[0]), from[0].max(to[0]));
    let (y0, y1) = (from[1].min(to[1]), from[1].max(to[1]));
    let inside =
        |point: &[f64; 2]| point[0] >= x0 && point[0] <= x1 && point[1] >= y0 && point[1] <= y1;
    inside(&tab.at) || etcharion_ops::tab_contour(tab).iter().any(inside)
}

/// The pattern a tab becomes: its point local to the cell it was placed in.
///
/// The cell is the one nearest the tab's centre, so a tab that sits half a
/// millimetre outside the board's outline still lands in the board's own cell.
/// `None` means there are no cells to place in.
fn cell_tab_from(tab: &Tab, cells: &[BBox]) -> Option<CellTab> {
    let point = etcharion_model::Point::new(
        etcharion_model::Nm::new((tab.at[0] * 1e6).round() as i64),
        etcharion_model::Nm::new((tab.at[1] * 1e6).round() as i64),
    );
    let cell = nearest_cell(cells, point)?;
    let bounds = cells.get(cell)?;
    Some(CellTab {
        cell: Cell::All,
        at: [
            tab.at[0] - bounds.min().x.get() as f64 / 1e6,
            tab.at[1] - bounds.min().y.get() as f64 / 1e6,
        ],
        angle_deg: tab.angle_deg,
        depth_mm: tab.depth_mm,
        width_mm: tab.width_mm,
        holes: tab.holes,
        pitch_mm: tab.pitch_mm,
        hole_mm: tab.hole_mm,
        copper_free: tab.copper_free,
        rows: tab.rows,
    })
}

/// One pattern's copy in the cell at `index`, if the pattern names it.
fn pattern_copy(pattern: &CellTab, cells: &[BBox], index: u32) -> Option<Tab> {
    let named = match pattern.cell {
        Cell::All => true,
        Cell::Index(only) => only == index,
    };
    if !named {
        return None;
    }
    let bounds = cells.get(index as usize)?;
    Some(Tab {
        at: [
            bounds.min().x.get() as f64 / 1e6 + pattern.at[0],
            bounds.min().y.get() as f64 / 1e6 + pattern.at[1],
        ],
        angle_deg: pattern.angle_deg,
        depth_mm: pattern.depth_mm,
        width_mm: pattern.width_mm,
        holes: pattern.holes,
        pitch_mm: pattern.pitch_mm,
        hole_mm: pattern.hole_mm,
        copper_free: pattern.copper_free,
        rows: pattern.rows,
    })
}

/// A panel editing tool, armed before it touches the specification.
///
/// Every one follows the same order: arm, pick tabs, confirm with the right
/// button. Nothing in the specification changes before the confirmation, so
/// `Esc` can always leave the panel as it was.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum PanelTool {
    /// Place a tab on a cut line.
    Place,
    /// Pick tabs to inspect or drag.
    Select,
    /// Turn the picked tabs a quarter turn.
    Rotate,
    /// Remove the picked tabs, generated bridges included.
    Delete,
}

impl PanelTool {
    /// Every tool, for the arming and hint tests.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 4] = [Self::Place, Self::Select, Self::Rotate, Self::Delete];

    /// The Fluent key that names this tool while it is armed.
    pub(crate) const fn hint_key(self) -> &'static str {
        match self {
            Self::Place => "tab-place-armed",
            Self::Select => "tab-select-armed",
            Self::Rotate => "tab-rotate-armed",
            Self::Delete => "tab-delete-armed",
        }
    }
}

/// The armed tool and the tabs it has picked.
#[derive(Default)]
pub(crate) struct TabTool {
    /// The tool that owns the next click, if any.
    tool: Option<PanelTool>,
    /// The tab the overlay and the fields describe; the last pick.
    pub(crate) selected: Option<TabSelection>,
    /// Every tab the armed tool has picked.
    picked: Vec<TabSelection>,
    /// Patterns the Place tool has staged; they join the spec on confirmation.
    staged: Vec<StagedTab>,
    /// The specification a drag started from, kept for its one undo step.
    drag: Option<PanelSpec>,
    /// The specification a numeric field drag started from, kept until the
    /// release so the live value is committed once.
    field_before: Option<PanelSpec>,
    /// Where a snapped drag would land, drawn dashed until the release.
    ghost: Option<Tab>,
    /// A rebuild is owed to the stage; taken once per edit.
    rebuild: bool,
    /// How many tabs the last confirmation changed.
    changed: usize,
}

impl TabTool {
    /// Arms `tool` over an empty pick set and an untouched specification.
    pub(crate) fn arm_tool(&mut self, tool: PanelTool) {
        self.tool = Some(tool);
        self.selected = None;
        self.picked.clear();
        self.staged.clear();
        self.drag = None;
        self.field_before = None;
        self.ghost = None;
        self.changed = 0;
    }

    /// The tool that owns the next stage click.
    #[must_use]
    pub(crate) fn armed_tool(&self) -> Option<PanelTool> {
        self.tool
    }

    /// Every tab the armed tool has picked, for the overlay.
    #[must_use]
    pub(crate) fn picked(&self) -> &[TabSelection] {
        &self.picked
    }

    /// How many tabs the armed tool has picked or staged.
    #[must_use]
    pub(crate) fn pick_count(&self) -> usize {
        if self.tool == Some(PanelTool::Place) {
            self.staged.len()
        } else {
            self.picked.len()
        }
    }

    /// How many tabs the last confirmation changed.
    #[must_use]
    pub(crate) fn changed_count(&self) -> usize {
        self.changed
    }

    /// The patterns the Place tool will add on confirmation.
    #[must_use]
    pub(crate) fn staged(&self) -> &[StagedTab] {
        &self.staged
    }

    /// Stages a tab on the nearest channel, or removes one already staged.
    ///
    /// A click away from every channel stages nothing, because a bridge that
    /// does not reach the copper is the defect this template exists to remove.
    pub(crate) fn stage(
        &mut self,
        spec: &PanelSpec,
        channels: &[Channel],
        cells: &[BBox],
        at: [f64; 2],
    ) -> bool {
        if self.remove_staged_at(cells, at) {
            return true;
        }
        let Some(tab) = snap_tab(&etcharion_ops::tab_template(spec, at), at, channels) else {
            return false;
        };
        let Some(pattern) = cell_tab_from(&tab, cells) else {
            return false;
        };
        self.push_staged(pattern, tab)
    }

    /// Stages a tab the caller has already placed, or removes it again.
    ///
    /// The ring mode places a tab on the board's real outline, which the tool
    /// cannot measure itself; the shell computes the tab and hands it over, and
    /// a second click on it takes it back out of the staged set.
    pub(crate) fn stage_tab(&mut self, cells: &[BBox], tab: Tab) -> bool {
        if self.remove_staged_at(cells, tab.at) {
            return true;
        }
        let Some(pattern) = cell_tab_from(&tab, cells) else {
            return false;
        };
        self.push_staged(pattern, tab)
    }

    /// Drops the staged tab under `at`, if there is one.
    fn remove_staged_at(&mut self, cells: &[BBox], at: [f64; 2]) -> bool {
        let mut found = None;
        for (position, staged) in self.staged.iter().enumerate() {
            let copies = etcharion_ops::expand_cell_tab(&staged.pattern, cells);
            if copies
                .iter()
                .any(|tab| etcharion_ops::tab_contains(tab, at))
            {
                found = Some(position);
                break;
            }
        }
        match found {
            Some(position) => {
                self.staged.remove(position);
                true
            }
            None => false,
        }
    }

    /// Adds one pattern to the staged set, unless it is already there.
    fn push_staged(&mut self, pattern: CellTab, copy: Tab) -> bool {
        if self
            .staged
            .iter()
            .any(|staged| same_place(&staged.copy, &copy))
        {
            return false;
        }
        self.staged.push(StagedTab { pattern, copy });
        true
    }

    /// Stages one tab on every channel the box crosses.
    ///
    /// A box is another way to say "here": a tab on each cut line inside it,
    /// at the box's centre along that line and never past its usable run. Each
    /// tab takes the spec's row template, so a later setting change only
    /// affects tabs staged afterwards.
    pub(crate) fn stage_box(
        &mut self,
        spec: &PanelSpec,
        channels: &[Channel],
        cells: &[BBox],
        from: [f64; 2],
        to: [f64; 2],
    ) -> bool {
        let (x0, x1) = (from[0].min(to[0]), from[0].max(to[0]));
        let (y0, y1) = (from[1].min(to[1]), from[1].max(to[1]));
        let mut staged = false;
        for channel in channels {
            let at = match channel.axis {
                etcharion_ops::ChannelAxis::Vertical => {
                    if channel.at < x0 || channel.at > x1 {
                        continue;
                    }
                    [channel.at, ((y0 + y1) / 2.0).clamp(channel.lo, channel.hi)]
                }
                etcharion_ops::ChannelAxis::Horizontal => {
                    if channel.at < y0 || channel.at > y1 {
                        continue;
                    }
                    [((x0 + x1) / 2.0).clamp(channel.lo, channel.hi), channel.at]
                }
            };
            let Some(tab) = snap_tab(&etcharion_ops::tab_template(spec, at), at, channels) else {
                continue;
            };
            let Some(pattern) = cell_tab_from(&tab, cells) else {
                continue;
            };
            if self.push_staged(pattern, tab) {
                staged = true;
            }
        }
        staged
    }

    /// Adds or removes one tab in the armed tool's pick set.
    fn toggle(&mut self, selection: TabSelection) {
        if let Some(position) = self.picked.iter().position(|other| *other == selection) {
            self.picked.remove(position);
            if self.selected == Some(selection) {
                self.selected = self.picked.last().copied();
            }
            return;
        }
        self.picked.push(selection);
        self.selected = Some(selection);
    }

    /// Picks the tab under `at` for the armed tool; a second click drops it.
    pub(crate) fn pick_toggle(&mut self, tabs: &[PanelTab], at: [f64; 2]) -> bool {
        let Some(selection) = Self::selection_at(tabs, at) else {
            return false;
        };
        self.toggle(selection);
        true
    }

    /// Adds every tab a box catches to the armed tool's pick set.
    pub(crate) fn pick_box(&mut self, tabs: &[PanelTab], from: [f64; 2], to: [f64; 2]) -> usize {
        let mut added = 0;
        for panel_tab in tabs {
            if !tab_in_box(&panel_tab.tab, from, to) {
                continue;
            }
            if !self.picked.contains(&panel_tab.selection) {
                self.picked.push(panel_tab.selection);
                self.selected = Some(panel_tab.selection);
                added += 1;
            }
        }
        added
    }

    /// Selects the tab under `at` without a tool, for the fields and a drag.
    pub(crate) fn pick(&mut self, tabs: &[PanelTab], at: [f64; 2]) -> bool {
        let Some(selection) = Self::selection_at(tabs, at) else {
            return false;
        };
        self.selected = Some(selection);
        true
    }

    /// Picks the tab under a press and arms its drag in the same gesture.
    ///
    /// The press must select an unselected tab and start the drag together,
    /// or the first motion only selects and the owner has to release and press
    /// again. Only a hand-placed tab can move; a generated bridge is selected
    /// but has no drag to arm.
    pub(crate) fn begin_drag_at(
        &mut self,
        spec: &PanelSpec,
        tabs: &[PanelTab],
        at: [f64; 2],
    ) -> bool {
        if !self.pick(tabs, at) {
            return false;
        }
        // The pick already proved the contour holds the press; only a placed
        // entry can move, while a generated bridge is selected without a drag.
        if matches!(
            self.selected,
            Some(TabSelection::Placed(_) | TabSelection::Pattern(..))
        ) {
            self.begin_drag(spec);
        }
        true
    }

    /// The topmost tab under a panel-space point.
    fn selection_at(tabs: &[PanelTab], at: [f64; 2]) -> Option<TabSelection> {
        tabs.iter()
            .rev()
            .find(|panel_tab| etcharion_ops::tab_contains(&panel_tab.tab, at))
            .map(|panel_tab| panel_tab.selection)
    }

    /// Applies the armed tool to its picked set as one undo step.
    ///
    /// The tool always ends here, whether or not it had anything to apply: the
    /// right button confirms the set, not the number of objects in it. Only a
    /// confirmation touches the specification.
    pub(crate) fn confirm(&mut self, spec: &mut PanelSpec, history: &mut History) -> bool {
        let Some(tool) = self.tool.take() else {
            return false;
        };
        self.drag = None;
        self.ghost = None;
        self.changed = 0;
        let changed = match tool {
            PanelTool::Place => self.commit_staged(spec, history),
            PanelTool::Select => false,
            PanelTool::Rotate => self.rotate_picked(spec, history),
            PanelTool::Delete => self.delete_picked(spec, history),
        };
        self.staged.clear();
        if tool != PanelTool::Select {
            self.picked.clear();
            self.selected = None;
        }
        changed
    }

    /// Adds the staged patterns to the specification as one step.
    fn commit_staged(&mut self, spec: &mut PanelSpec, history: &mut History) -> bool {
        if self.staged.is_empty() {
            return false;
        }
        let before = spec.clone();
        let placed = self.staged.len();
        spec.cell_tabs
            .extend(self.staged.iter().map(|staged| staged.pattern));
        self.changed = placed;
        history.push(etcharion_ops::Commit::tabs(
            "place tab",
            before,
            spec.clone(),
        ));
        self.rebuild = true;
        true
    }

    /// Turns every picked entry a quarter turn, skipping derived bridges.
    fn rotate_picked(&mut self, spec: &mut PanelSpec, history: &mut History) -> bool {
        let before = spec.clone();
        let mut placed: Vec<usize> = Vec::new();
        let mut patterns: Vec<usize> = Vec::new();
        for selection in &self.picked {
            match selection {
                TabSelection::Placed(index) => placed.push(*index),
                TabSelection::Pattern(index, _) => patterns.push(*index),
                TabSelection::Generated(_) => {}
            }
        }
        placed.sort_unstable();
        placed.dedup();
        patterns.sort_unstable();
        patterns.dedup();
        let mut turned = 0;
        for index in placed {
            if let Some(tab) = spec.placed_tabs.get_mut(index) {
                tab.angle_deg = (tab.angle_deg + 90.0).rem_euclid(360.0);
                turned += 1;
            }
        }
        for index in patterns {
            if let Some(pattern) = spec.cell_tabs.get_mut(index) {
                pattern.angle_deg = (pattern.angle_deg + 90.0).rem_euclid(360.0);
                turned += 1;
            }
        }
        if before == *spec {
            return false;
        }
        self.changed = turned;
        history.push(etcharion_ops::Commit::tabs(
            "rotate tabs",
            before,
            spec.clone(),
        ));
        self.rebuild = true;
        true
    }

    /// Removes every picked tab, suppressing generated bridges by key.
    fn delete_picked(&mut self, spec: &mut PanelSpec, history: &mut History) -> bool {
        let before = spec.clone();
        let mut placed: Vec<usize> = Vec::new();
        let mut patterns: Vec<usize> = Vec::new();
        for selection in &self.picked {
            match selection {
                TabSelection::Placed(index) => placed.push(*index),
                TabSelection::Pattern(index, _) => patterns.push(*index),
                TabSelection::Generated(_) => {}
            }
        }
        // Descending, so each removal leaves the indices below in place.
        placed.sort_unstable_by(|a, b| b.cmp(a));
        placed.dedup();
        patterns.sort_unstable_by(|a, b| b.cmp(a));
        patterns.dedup();
        let mut removed = 0;
        for index in patterns {
            if index < spec.cell_tabs.len() {
                spec.cell_tabs.remove(index);
                removed += 1;
            }
        }
        for index in placed {
            if index < spec.placed_tabs.len() {
                spec.placed_tabs.remove(index);
                removed += 1;
            }
        }
        let mut suppressed = 0;
        for selection in &self.picked {
            if let TabSelection::Generated(key) = selection
                && !spec.suppressed_tabs.contains(key)
            {
                spec.suppressed_tabs.push(*key);
                suppressed += 1;
            }
        }
        if before == *spec {
            return false;
        }
        self.changed = removed + suppressed;
        history.push(etcharion_ops::Commit::tabs(
            "delete tabs",
            before,
            spec.clone(),
        ));
        self.rebuild = true;
        true
    }

    /// Leaves the armed tool and restores a drag in progress.
    ///
    /// The edit does not exist before a confirmation, so dropping the staged
    /// set is enough for Place, Rotate and Delete; a drag has already moved
    /// the tab, so its opening specification is put back.
    pub(crate) fn cancel(&mut self, spec: &mut PanelSpec) -> bool {
        let armed = self.tool.take().is_some();
        self.picked.clear();
        self.staged.clear();
        self.selected = None;
        self.field_before = None;
        self.ghost = None;
        let restored = match self.drag.take() {
            Some(before) if before != *spec => {
                *spec = before;
                true
            }
            _ => false,
        };
        restored || armed
    }

    /// Remembers the specification a drag starts from.
    pub(crate) fn begin_drag(&mut self, spec: &PanelSpec) {
        self.drag = Some(spec.clone());
        self.ghost = None;
    }

    /// The snapshot a settled numeric field edit should commit, if any.
    ///
    /// `before` is the specification from the top of the frame, before the
    /// field rows drew. A drag stores that first frame's value and returns
    /// nothing until the pointer is released, so the live value on screen is
    /// not written to history every frame; a typed value or an arrow key has
    /// no drag and settles at once, as does a chip or a checkbox. The caller
    /// compares the returned snapshot with the current specification, so an
    /// unchanged frame records nothing.
    pub(crate) fn field_edit_commit(
        &mut self,
        before: &PanelSpec,
        edit: &crate::widgets::DragField,
    ) -> Option<PanelSpec> {
        if edit.began() {
            self.field_before = Some(before.clone());
        }
        if edit.dragging() && !edit.settled() {
            return None;
        }
        Some(self.field_before.take().unwrap_or_else(|| before.clone()))
    }

    /// The tab the current drag started from, for the caller's snap.
    ///
    /// The channel snap and the outline projection need different data, so the
    /// shell computes the target and hands it to [`Self::land_drag`].
    pub(crate) fn dragging_tab(&self, cells: &[BBox]) -> Option<Tab> {
        match self.selected? {
            TabSelection::Placed(index) => self.drag.as_ref()?.placed_tabs.get(index).copied(),
            TabSelection::Pattern(index, cell) => {
                let pattern = *self.drag.as_ref()?.cell_tabs.get(index)?;
                pattern_copy(&pattern, cells, cell)
            }
            TabSelection::Generated(_) => None,
        }
    }

    /// Lands a drag on a snapped tab, or puts the original back.
    ///
    /// A target that is `None` means no channel or outline was near enough:
    /// the tab returns to where the drag began, because a bridge "almost on a
    /// cut" is not accepted. A pattern's entry keeps its `at` in cell
    /// coordinates, so the landed tab is converted back through its cell. The
    /// target is also kept as the dashed ghost.
    pub(crate) fn land_drag(&mut self, spec: &mut PanelSpec, cells: &[BBox], snapped: Option<Tab>) {
        let Some(selection) = self.selected else {
            return;
        };
        let Some(before) = self.drag.as_ref() else {
            return;
        };
        match selection {
            TabSelection::Placed(index) => {
                let Some(original) = before.placed_tabs.get(index).copied() else {
                    return;
                };
                let Some(tab) = snapped else {
                    if let Some(slot) = spec.placed_tabs.get_mut(index) {
                        *slot = original;
                    }
                    self.ghost = None;
                    self.rebuild = true;
                    return;
                };
                if let Some(slot) = spec.placed_tabs.get_mut(index) {
                    *slot = tab;
                }
                self.ghost = Some(tab);
                self.rebuild = true;
            }
            TabSelection::Pattern(index, cell) => {
                let Some(original) = before.cell_tabs.get(index).copied() else {
                    return;
                };
                let Some(bounds) = cells.get(cell as usize) else {
                    return;
                };
                let Some(tab) = snapped else {
                    if let Some(slot) = spec.cell_tabs.get_mut(index) {
                        *slot = original;
                    }
                    self.ghost = None;
                    self.rebuild = true;
                    return;
                };
                if let Some(slot) = spec.cell_tabs.get_mut(index) {
                    slot.at = [
                        tab.at[0] - bounds.min().x.get() as f64 / 1e6,
                        tab.at[1] - bounds.min().y.get() as f64 / 1e6,
                    ];
                }
                self.ghost = Some(tab);
                self.rebuild = true;
            }
            TabSelection::Generated(_) => {}
        }
    }

    /// Closes a drag with one undo step, or none when the tab did not move.
    pub(crate) fn finish_drag(&mut self, spec: &PanelSpec, history: &mut History) -> bool {
        self.ghost = None;
        let Some(before) = self.drag.take() else {
            return false;
        };
        if before == *spec {
            self.rebuild = false;
            return false;
        }
        history.push(etcharion_ops::Commit::tabs(
            "move tab",
            before,
            spec.clone(),
        ));
        self.rebuild = true;
        true
    }

    /// Whether a drag is in progress.
    #[must_use]
    pub(crate) fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The snapped target while a drag is in progress.
    #[must_use]
    pub(crate) fn ghost(&self) -> Option<Tab> {
        self.ghost
    }

    /// Drops the selections the specification no longer has, after an undo.
    pub(crate) fn clamp_selection(&mut self, placed: usize, patterns: usize) {
        self.picked.retain(|selection| match selection {
            TabSelection::Placed(index) => *index < placed,
            TabSelection::Pattern(index, _) => *index < patterns,
            TabSelection::Generated(_) => true,
        });
        match self.selected {
            Some(TabSelection::Placed(index)) if index >= placed => {
                self.selected = self.picked.last().copied();
            }
            Some(TabSelection::Pattern(index, _)) if index >= patterns => {
                self.selected = self.picked.last().copied();
            }
            _ => {}
        }
    }

    /// Takes the rebuild the edit owes, so the caller runs it once.
    pub(crate) fn take_rebuild(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}

#[cfg(test)]
#[path = "tabs_tests.rs"]
mod tests;
