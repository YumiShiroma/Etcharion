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
        if let Some(position) = self
            .staged
            .iter()
            .position(|tab| etcharion_ops::tab_contains(tab, at))
        {
            self.staged.remove(position);
            return true;
        }
        let Some(tab) = snap_tab(&etcharion_ops::tab_template(spec, at), at, channels) else {
            return false;
        };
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

    /// Moves the selected placed tab to the nearest channel.
    ///
    /// Outside the snap radius the tab goes back to where the drag began: a
    /// bridge "almost on a channel" is not accepted. The target tab is also
    /// kept as the dashed ghost.
    pub(crate) fn drag_to(&mut self, spec: &mut PanelSpec, channels: &[Channel], at: [f64; 2]) {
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
        let Some(tab) = snap_tab(&original, at, channels) else {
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
mod tests {
    use super::*;
    use etcharion_model::Board;

    fn spec() -> PanelSpec {
        PanelSpec {
            columns: 2,
            rows: 2,
            gap_mm: 3.0,
            rail_mm: 5.0,
            rail_gap_mm: 2.0,
            attachment: etcharion_ops::FrameAttachment::Tabs,
            tab_mm: 3.0,
            tabs_per_edge: 1,
            tab_holes: 3,
            mouse_bite_mm: 0.5,
            ..PanelSpec::default()
        }
    }

    fn channels() -> Vec<Channel> {
        etcharion_ops::channels(
            &spec(),
            &etcharion_ops::measure_panel(&board(), &spec()).unwrap(),
        )
    }

    fn board() -> Board {
        let mut layer = etcharion_model::Layer::new(
            "F.CU",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        );
        layer.add_object(
            etcharion_model::ObjectKind::Trace,
            0,
            etcharion_model::Nm::new(200_000),
            &[
                etcharion_model::Point::new(etcharion_model::Nm::ZERO, etcharion_model::Nm::ZERO),
                etcharion_model::Point::new(
                    etcharion_model::Nm::new(20_000_000),
                    etcharion_model::Nm::new(10_000_000),
                ),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    fn generated() -> Vec<GeneratedTab> {
        let metrics = etcharion_ops::measure_panel(&board(), &spec()).unwrap();
        etcharion_ops::generated_tabs(&spec(), &metrics)
    }

    fn staged_at(tool: &mut TabTool, at: [f64; 2]) {
        assert!(
            tool.stage(&spec(), &channels(), at),
            "a channel is under the click"
        );
    }

    #[test]
    fn every_tool_arms_over_an_empty_set_and_an_untouched_specification() {
        let spec = spec();
        let before = serde_json::to_vec(&spec).unwrap();
        for tool in PanelTool::ALL {
            let mut tabs = TabTool {
                selected: Some(TabSelection::Placed(0)),
                ..TabTool::default()
            };
            tabs.staged.push(Tab::default_at([1.0, 2.0]));
            tabs.arm_tool(tool);
            assert_eq!(tabs.armed_tool(), Some(tool));
            assert_eq!(tabs.pick_count(), 0, "{tool:?} kept a stale pick");
            assert_eq!(tabs.selected, None, "{tool:?} kept a stale tab");
            assert_eq!(
                serde_json::to_vec(&spec).unwrap(),
                before,
                "{tool:?} changed the specification on arming"
            );
        }
    }

    #[test]
    fn a_second_click_drops_a_staged_tab_before_anything_is_committed() {
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Place);
        staged_at(&mut tool, [28.5, 20.0]);
        assert_eq!(tool.pick_count(), 1);
        assert!(tool.stage(&spec(), &channels(), [28.5, 20.0]));
        assert_eq!(tool.pick_count(), 0, "the second click takes it back out");
        assert!(tool.staged().is_empty());
    }

    #[test]
    fn a_point_pick_and_a_box_pick_add_the_right_tabs() {
        let mut spec = spec();
        spec.placed_tabs = vec![Tab::default_at([10.0, 10.0]), Tab::default_at([20.0, 10.0])];
        let generated = generated();
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Select);
        assert!(tool.pick_toggle(&spec, &generated, [10.2, 10.1]));
        assert_eq!(tool.pick_count(), 1);
        assert_eq!(tool.selected, Some(TabSelection::Placed(0)));

        let added = tool.pick_box(&spec, &generated, [9.0, 9.0], [21.0, 11.0]);
        assert_eq!(added, 1, "the box adds the second placed tab only");
        assert_eq!(tool.pick_count(), 2);
        assert!(tool.picked.contains(&TabSelection::Placed(1)));
    }

    #[test]
    fn a_box_pick_reaches_derived_bridges_by_their_key() {
        let generated = generated();
        let bridge = &generated[0];
        let at = bridge.tab.at;
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Delete);
        let added = tool.pick_box(
            &spec(),
            &generated,
            [at[0] - 2.0, at[1] - 2.0],
            [at[0] + 2.0, at[1] + 2.0],
        );
        assert_eq!(added, 1);
        assert_eq!(tool.selected, Some(TabSelection::Generated(bridge.key)));
    }

    #[test]
    fn a_confirmation_places_every_staged_tab_in_one_step() {
        let mut spec = spec();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Place);
        staged_at(&mut tool, [28.5, 20.0]);
        staged_at(&mut tool, [28.5, 22.0]);
        assert_eq!(
            spec.placed_tabs.len(),
            0,
            "nothing lands before the confirm"
        );
        assert!(tool.confirm(&mut spec, &mut history));
        assert_eq!(spec.placed_tabs.len(), 2);
        assert_eq!(history.depth(), 1, "the staged set is one undo step");
        assert!(tool.take_rebuild(), "the panel rebuilds once");
        assert!(!tool.take_rebuild(), "and only once");
        assert_eq!(tool.armed_tool(), None);
    }

    #[test]
    fn rotate_applies_to_the_picked_set_in_one_step() {
        let mut spec = spec();
        spec.placed_tabs = vec![
            Tab::default_at([10.0, 10.0]),
            Tab::default_at([20.0, 10.0]),
            Tab::default_at([30.0, 10.0]),
        ];
        let generated = generated();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Rotate);
        assert!(tool.pick_toggle(&spec, &generated, [10.2, 10.1]));
        tool.pick_box(&spec, &generated, [9.0, 9.0], [21.0, 11.0]);
        assert_eq!(tool.pick_count(), 2);
        assert!(tool.confirm(&mut spec, &mut history));
        assert_eq!(spec.placed_tabs[0].angle_deg, 90.0);
        assert_eq!(spec.placed_tabs[1].angle_deg, 90.0);
        assert_eq!(spec.placed_tabs[2].angle_deg, 0.0, "an unpicked tab stays");
        assert_eq!(history.depth(), 1, "both turns are one undo step");
        assert_eq!(tool.changed_count(), 2, "the report counts both tabs");
        assert!(tool.take_rebuild(), "the whole set rebuilds once");
        assert!(!tool.take_rebuild(), "and not twice");
        assert_eq!(
            history.undo_tabs(&mut Board::new(), &mut spec).as_deref(),
            Some("rotate tabs")
        );
        assert!(spec.placed_tabs.iter().all(|tab| tab.angle_deg == 0.0));
    }

    #[test]
    fn delete_applies_to_the_picked_set_including_generated_bridges() {
        let mut spec = spec();
        spec.placed_tabs = vec![Tab::default_at([10.0, 10.0]), Tab::default_at([20.0, 10.0])];
        let generated = generated();
        assert!(!generated.is_empty(), "the test panel derives bridges");
        let key = generated[0].key;
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Delete);
        assert!(tool.pick_toggle(&spec, &generated, [10.1, 10.0]));
        tool.pick_box(&spec, &generated, [18.0, 9.0], [22.0, 11.0]);
        let at = generated[0].tab.at;
        tool.pick_box(
            &spec,
            &generated,
            [at[0] - 2.0, at[1] - 2.0],
            [at[0] + 2.0, at[1] + 2.0],
        );
        assert!(tool.picked.contains(&TabSelection::Generated(key)));
        assert!(tool.confirm(&mut spec, &mut history));
        assert!(spec.placed_tabs.is_empty(), "both placed tabs went");
        assert_eq!(spec.suppressed_tabs, vec![key]);
        assert_eq!(history.depth(), 1, "one undo step for the whole set");
        assert_eq!(
            tool.changed_count(),
            3,
            "two placed tabs and one suppressed bridge were changed"
        );
        assert!(tool.take_rebuild(), "the whole set rebuilds once");
        assert!(!tool.take_rebuild(), "and not twice");
        assert_eq!(
            history.undo_tabs(&mut Board::new(), &mut spec).as_deref(),
            Some("delete tabs")
        );
        assert_eq!(spec.placed_tabs.len(), 2);
        assert!(spec.suppressed_tabs.is_empty());
    }

    #[test]
    fn esc_leaves_the_specification_byte_identical() {
        let mut spec = spec();
        let channels = channels();
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Place);
        tool.stage(&spec, &channels, [28.5, 20.0]);
        let before = serde_json::to_vec(&spec).unwrap();
        tool.cancel(&mut spec);
        assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
        assert!(tool.staged().is_empty());
        assert_eq!(tool.armed_tool(), None);
    }

    #[test]
    fn a_placement_within_two_millimetres_snaps_across_the_channel() {
        let channels = channels();
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Place);
        assert!(tool.stage(&spec(), &channels, [30.0, 22.0]));
        let tab = tool.staged()[0];
        assert_eq!(tab.at, [28.5, 22.0], "1.5 mm off lands on the channel");
        assert_eq!(tab.depth_mm, 3.0, "the depth is the gap");
        assert_eq!(tab.width_mm, 3.0, "the template width survives");
        assert_eq!(tab.angle_deg, 90.0, "the long axis runs along the seam");
        assert_eq!(tab.rows, etcharion_ops::TabRows::Both);
    }

    #[test]
    fn a_placement_takes_its_holes_and_width_from_the_specification() {
        let channels = channels();
        for (holes, width) in [(5, 4.5), (3, 3.0)] {
            let mut spec = spec();
            spec.tab_holes = holes;
            let mut tool = TabTool::default();
            tool.arm_tool(PanelTool::Place);
            assert!(tool.stage(&spec, &channels, [28.5, 20.0]));
            let tab = tool.staged()[0];
            assert_eq!(tab.holes, holes, "{holes} holes requested");
            assert_eq!(tab.width_mm, width, "the row's computed width");
            assert_eq!(
                etcharion_ops::tab_hole_centres(&tab).len(),
                holes as usize * 2,
                "two rows of {holes} holes"
            );
        }
    }

    #[test]
    fn changing_the_hole_setting_changes_only_tabs_staged_afterwards() {
        let channels = channels();
        let mut spec = spec();
        spec.tab_holes = 5;
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Place);
        assert!(tool.stage(&spec, &channels, [28.5, 20.0]));
        let first = tool.staged()[0];
        assert_eq!(first.holes, 5);
        assert_eq!(first.width_mm, 4.5);

        spec.tab_holes = 3;
        assert!(tool.stage(&spec, &channels, [28.5, 24.0]));
        let second = tool.staged()[1];
        assert_eq!(second.holes, 3);
        assert_eq!(second.width_mm, 3.0);
        assert_eq!(tool.staged()[0], first, "the earlier tab keeps its own row");
    }

    #[test]
    fn a_placement_further_than_two_millimetres_stages_nothing() {
        let channels = channels();
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Place);
        assert!(!tool.stage(&spec(), &channels, [32.0, 25.0]));
        assert!(tool.staged().is_empty());
    }

    #[test]
    fn a_box_stages_one_tab_on_every_cut_line_it_crosses() {
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Place);
        assert!(tool.stage_box(&spec(), &channels(), [0.0, 0.0], [60.0, 40.0]));
        assert!(tool.pick_count() >= 2, "the box crossed several channels");
        let placed = tool.staged().to_vec();
        assert!(
            placed
                .windows(2)
                .all(|pair| !same_place(&pair[0], &pair[1])),
            "no channel is staged twice"
        );
    }

    #[test]
    fn a_drag_outside_the_snap_reverts_and_a_snapped_one_keeps_a_ghost() {
        let mut spec = spec();
        let channels = channels();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Place);
        tool.stage(&spec, &channels, [28.5, 20.0]);
        tool.confirm(&mut spec, &mut history);
        tool.arm_tool(PanelTool::Select);
        tool.selected = Some(TabSelection::Placed(0));
        let placed = spec.placed_tabs[0];
        tool.begin_drag(&spec);
        tool.drag_to(&mut spec, &channels, [33.0, 26.0]);
        assert_eq!(spec.placed_tabs[0], placed, "outside the snap it reverts");
        assert_eq!(tool.ghost(), None);
        tool.drag_to(&mut spec, &channels, [28.5, 22.0]);
        let ghost = tool.ghost().expect("the snapped target is drawn dashed");
        assert_eq!(ghost.at, [28.5, 22.0]);
        assert!(tool.finish_drag(&spec, &mut history), "the snap is a move");
        assert!(tool.ghost().is_none(), "the ghost goes on release");
        assert_eq!(spec.placed_tabs[0].at, [28.5, 22.0]);
    }

    #[test]
    fn cancelling_a_drag_puts_the_tab_back() {
        let mut spec = spec();
        let channels = channels();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Place);
        tool.stage(&spec, &channels, [28.5, 20.0]);
        tool.confirm(&mut spec, &mut history);
        tool.arm_tool(PanelTool::Select);
        tool.selected = Some(TabSelection::Placed(0));
        let before = serde_json::to_vec(&spec).unwrap();
        tool.begin_drag(&spec);
        tool.drag_to(&mut spec, &channels, [28.5, 22.0]);
        assert_ne!(serde_json::to_vec(&spec).unwrap(), before);
        assert!(tool.cancel(&mut spec));
        assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
    }

    #[test]
    fn a_press_on_an_unselected_tab_selects_it_and_arms_the_drag() {
        // The first press used to only select, so the owner had to release and
        // press again before the tab would follow the pointer. One gesture now
        // selects, arms and moves it, and the release is still one step.
        let mut spec = spec();
        let channels = channels();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Place);
        tool.stage(&spec, &channels, [28.5, 20.0]);
        tool.confirm(&mut spec, &mut history);
        tool.arm_tool(PanelTool::Select);
        assert_eq!(tool.selected, None, "the tool starts over an empty pick");

        let origin = spec.placed_tabs[0].at;
        assert!(tool.begin_drag_at(&spec, &generated(), origin));
        assert_eq!(tool.selected, Some(TabSelection::Placed(0)));
        assert!(tool.dragging(), "the same press armed the drag");

        tool.drag_to(&mut spec, &channels, [28.5, 22.0]);
        assert!(tool.finish_drag(&spec, &mut history));
        assert_eq!(spec.placed_tabs[0].at, [28.5, 22.0]);
        assert_eq!(history.depth(), 2, "placement plus one move step");
    }

    #[test]
    fn a_click_without_motion_selects_a_tab_and_writes_nothing() {
        let mut spec = spec();
        let channels = channels();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.arm_tool(PanelTool::Place);
        tool.stage(&spec, &channels, [28.5, 20.0]);
        tool.confirm(&mut spec, &mut history);
        tool.arm_tool(PanelTool::Select);

        let before = spec.clone();
        let origin = spec.placed_tabs[0].at;
        assert!(tool.pick(&spec, &generated(), origin));
        assert_eq!(tool.selected, Some(TabSelection::Placed(0)));
        assert!(!tool.dragging(), "a click does not arm a drag");
        assert_eq!(spec, before, "selecting is not an edit");
        assert_eq!(history.depth(), 1, "only the placement is a step");
    }

    #[test]
    fn the_hit_test_picks_the_tab_under_the_cursor_and_not_one_five_millimetres_away() {
        let near = Tab::default_at([10.0, 10.0]);
        let far = Tab::default_at([20.0, 10.0]);
        let tabs = [near, far];
        assert_eq!(TabTool::hit(&tabs, [10.4, 10.2]), Some(0));
        assert_eq!(TabTool::hit(&tabs, [20.2, 9.8]), Some(1));
        assert_eq!(TabTool::hit(&tabs, [15.0, 10.0]), None);
    }
}
