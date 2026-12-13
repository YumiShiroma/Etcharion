//! The Place tab tool: its arm, its selection and its undoable edits.
//!
//! A placed tab is not board geometry: it lives in `PanelSpec`, and the panel
//! is rebuilt from that specification. The tool therefore edits the spec and
//! records the two specifications as one history step; the panel board is a
//! derived document and is rebuilt once when the step is applied.

use etcharion_ops::{Channel, GeneratedTab, History, PanelSpec, Tab, TabKey, snap_tab};

/// What the tab tool has selected: a hand-placed tab or a derived one.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum TabSelection {
    /// Index into `PanelSpec::placed_tabs`.
    Placed(usize),
    /// Stable key of an automatic bridge.
    Generated(TabKey),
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

/// A panel editing tool, armed before it touches the specification.
///
/// Every one follows the same order: arm, pick tabs, confirm with the right
/// button. Nothing in the specification changes before the confirmation, so
/// `Esc` can always leave the panel as it was.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum PanelTool {
    /// Place a tab on a cut line.
    Place,
    /// Drag a run of a cut path that stays uncut.
    Bridge,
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
    pub(crate) const ALL: [Self; 5] = [
        Self::Place,
        Self::Bridge,
        Self::Select,
        Self::Rotate,
        Self::Delete,
    ];

    /// The Fluent key that names this tool while it is armed.
    pub(crate) const fn hint_key(self) -> &'static str {
        match self {
            Self::Place => "tab-place-armed",
            Self::Bridge => "bridge-armed",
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
    /// Tabs the Place tool has staged; they join the spec on confirmation.
    staged: Vec<Tab>,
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

    /// The staged tabs the Place tool will add on confirmation.
    #[must_use]
    pub(crate) fn staged(&self) -> &[Tab] {
        &self.staged
    }

    /// The hand-placed tab under a panel-space point, topmost first.
    #[must_use]
    pub(crate) fn hit(tabs: &[Tab], at: [f64; 2]) -> Option<usize> {
        tabs.iter()
            .rposition(|tab| etcharion_ops::tab_contains(tab, at))
    }

    /// Stages a tab on the nearest channel, or removes one already staged.
    ///
    /// A click away from every channel stages nothing, because a bridge that
    /// does not reach the copper is the defect this template exists to remove.
    pub(crate) fn stage(&mut self, spec: &PanelSpec, channels: &[Channel], at: [f64; 2]) -> bool {
        if self.remove_staged_at(at) {
            return true;
        }
        let Some(tab) = snap_tab(&etcharion_ops::tab_template(spec, at), at, channels) else {
            return false;
        };
        self.push_staged(tab)
    }

    /// Stages a tab the caller has already placed, or removes it again.
    ///
    /// The ring mode places a tab on the board's real outline, which the tool
    /// cannot measure itself; the shell computes the tab and hands it over, and
    /// a second click on it takes it back out of the staged set.
    pub(crate) fn stage_tab(&mut self, tab: Tab) -> bool {
        if self.remove_staged_at(tab.at) {
            return true;
        }
        self.push_staged(tab)
    }

    /// Drops the staged tab under `at`, if there is one.
    fn remove_staged_at(&mut self, at: [f64; 2]) -> bool {
        let Some(position) = self
            .staged
            .iter()
            .position(|tab| etcharion_ops::tab_contains(tab, at))
        else {
            return false;
        };
        self.staged.remove(position);
        true
    }

    /// Adds one tab to the staged set, unless it is already there.
    fn push_staged(&mut self, tab: Tab) -> bool {
        if self.staged.iter().any(|staged| same_place(staged, &tab)) {
            return false;
        }
        self.staged.push(tab);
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
            if !self.staged.iter().any(|staged| same_place(staged, &tab)) {
                self.staged.push(tab);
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
    pub(crate) fn pick_toggle(
        &mut self,
        spec: &PanelSpec,
        generated: &[GeneratedTab],
        at: [f64; 2],
    ) -> bool {
        let Some(selection) = Self::selection_at(spec, generated, at) else {
            return false;
        };
        self.toggle(selection);
        true
    }

    /// Adds every tab a box catches to the armed tool's pick set.
    pub(crate) fn pick_box(
        &mut self,
        spec: &PanelSpec,
        generated: &[GeneratedTab],
        from: [f64; 2],
        to: [f64; 2],
    ) -> usize {
        let mut added = 0;
        for (index, tab) in spec.placed_tabs.iter().enumerate() {
            if tab_in_box(tab, from, to) {
                let selection = TabSelection::Placed(index);
                if !self.picked.contains(&selection) {
                    self.picked.push(selection);
                    self.selected = Some(selection);
                    added += 1;
                }
            }
        }
        for generated in generated {
            if tab_in_box(&generated.tab, from, to) {
                let selection = TabSelection::Generated(generated.key);
                if !self.picked.contains(&selection) {
                    self.picked.push(selection);
                    self.selected = Some(selection);
                    added += 1;
                }
            }
        }
        added
    }

    /// Selects the tab under `at` without a tool, for the fields and a drag.
    pub(crate) fn pick(
        &mut self,
        spec: &PanelSpec,
        generated: &[GeneratedTab],
        at: [f64; 2],
    ) -> bool {
        let Some(selection) = Self::selection_at(spec, generated, at) else {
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
        generated: &[GeneratedTab],
        at: [f64; 2],
    ) -> bool {
        if !self.pick(spec, generated, at) {
            return false;
        }
        if let Some(TabSelection::Placed(index)) = self.selected
            && spec
                .placed_tabs
                .get(index)
                .is_some_and(|tab| etcharion_ops::tab_contains(tab, at))
        {
            self.begin_drag(spec);
        }
        true
    }

    /// The topmost tab under a panel-space point: placed above generated.
    fn selection_at(
        spec: &PanelSpec,
        generated: &[GeneratedTab],
        at: [f64; 2],
    ) -> Option<TabSelection> {
        if let Some(index) = Self::hit(&spec.placed_tabs, at) {
            return Some(TabSelection::Placed(index));
        }
        generated
            .iter()
            .rev()
            .find(|generated| etcharion_ops::tab_contains(&generated.tab, at))
            .map(|generated| TabSelection::Generated(generated.key))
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
            PanelTool::Bridge => false,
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

    /// Adds the staged tabs to the specification as one step.
    fn commit_staged(&mut self, spec: &mut PanelSpec, history: &mut History) -> bool {
        if self.staged.is_empty() {
            return false;
        }
        let before = spec.clone();
        let placed = self.staged.len();
        spec.placed_tabs.append(&mut self.staged);
        self.changed = placed;
        history.push(etcharion_ops::Commit::tabs(
            "place tab",
            before,
            spec.clone(),
        ));
        self.rebuild = true;
        true
    }

    /// Turns every picked hand-placed tab, skipping derived bridges.
    fn rotate_picked(&mut self, spec: &mut PanelSpec, history: &mut History) -> bool {
        let mut targets: Vec<usize> = self
            .picked
            .iter()
            .filter_map(|selection| match selection {
                TabSelection::Placed(index) => Some(*index),
                TabSelection::Generated(_) => None,
            })
            .collect();
        targets.sort_unstable();
        targets.dedup();
        let before = spec.clone();
        let mut turned = 0;
        for index in targets {
            if let Some(tab) = spec.placed_tabs.get_mut(index) {
                tab.angle_deg = (tab.angle_deg + 90.0).rem_euclid(360.0);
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
        let mut placed: Vec<usize> = self
            .picked
            .iter()
            .filter_map(|selection| match selection {
                TabSelection::Placed(index) => Some(*index),
                TabSelection::Generated(_) => None,
            })
            .collect();
        placed.sort_unstable_by(|a, b| b.cmp(a));
        placed.dedup();
        let mut removed = 0;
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
    pub(crate) fn dragging_tab(&self) -> Option<Tab> {
        let TabSelection::Placed(index) = self.selected? else {
            return None;
        };
        self.drag.as_ref()?.placed_tabs.get(index).copied()
    }

    /// Lands a drag on a snapped tab, or puts the original back.
    ///
    /// A target that is `None` means no channel or outline was near enough:
    /// the tab returns to where the drag began, because a bridge "almost on a
    /// cut" is not accepted. The target is also kept as the dashed ghost.
    pub(crate) fn land_drag(&mut self, spec: &mut PanelSpec, snapped: Option<Tab>) {
        let Some(TabSelection::Placed(index)) = self.selected else {
            return;
        };
        let Some(original) = self
            .drag
            .as_ref()
            .and_then(|spec| spec.placed_tabs.get(index))
            .copied()
        else {
            return;
        };
        let Some(tab) = snapped else {
            if let Some(tab) = spec.placed_tabs.get_mut(index) {
                *tab = original;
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

    /// Drops placed selections the specification no longer has, after an undo.
    pub(crate) fn clamp_selection(&mut self, len: usize) {
        self.picked.retain(|selection| match selection {
            TabSelection::Placed(index) => *index < len,
            TabSelection::Generated(_) => true,
        });
        if let Some(TabSelection::Placed(index)) = self.selected
            && index >= len
        {
            self.selected = self.picked.last().copied();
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
