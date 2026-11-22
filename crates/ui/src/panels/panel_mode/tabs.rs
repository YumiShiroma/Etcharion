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

/// The armed tool and the tab it has selected.
#[derive(Default)]
pub(crate) struct TabTool {
    /// The tool waits for a click on the stage.
    pub(crate) armed: bool,
    /// The tab the overlay and the fields describe.
    pub(crate) selected: Option<TabSelection>,
    /// The specification a drag started from, kept for its one undo step.
    drag: Option<PanelSpec>,
    /// Where a snapped drag would land, drawn dashed until the release.
    ghost: Option<Tab>,
    /// A rebuild is owed to the stage; taken once per edit.
    rebuild: bool,
}

impl TabTool {
    /// Arms the tool: the next left click places a tab, the right one confirms.
    pub(crate) fn arm(&mut self) {
        self.armed = true;
    }

    /// The hand-placed tab under a panel-space point, topmost first.
    #[must_use]
    pub(crate) fn hit(tabs: &[Tab], at: [f64; 2]) -> Option<usize> {
        tabs.iter()
            .rposition(|tab| etcharion_ops::tab_contains(tab, at))
    }

    /// Places the default tab on the nearest channel within 2 mm.
    ///
    /// Returns whether the specification changed; the caller rebuilds once
    /// when a step was recorded. A click away from every channel places
    /// nothing, because a bridge that does not reach the copper is the defect
    /// this template exists to remove.
    pub(crate) fn place(
        &mut self,
        spec: &mut PanelSpec,
        history: &mut History,
        channels: &[Channel],
        at: [f64; 2],
    ) -> bool {
        let Some(tab) = snap_tab(&Tab::default_at(at), at, channels) else {
            return false;
        };
        let before = spec.clone();
        spec.placed_tabs.push(tab);
        self.selected = Some(TabSelection::Placed(spec.placed_tabs.len() - 1));
        history.push(etcharion_ops::Commit::tabs(
            "place tab",
            before,
            spec.clone(),
        ));
        self.rebuild = true;
        true
    }

    /// Turns the selected hand-placed tab a quarter turn, as one undo step.
    pub(crate) fn rotate(&mut self, spec: &mut PanelSpec, history: &mut History) -> bool {
        let Some(TabSelection::Placed(index)) = self.selected else {
            return false;
        };
        if spec.placed_tabs.get(index).is_none() {
            self.selected = None;
            return false;
        }
        let before = spec.clone();
        let tab = &mut spec.placed_tabs[index];
        tab.angle_deg = (tab.angle_deg + 90.0).rem_euclid(360.0);
        history.push(etcharion_ops::Commit::tabs(
            "rotate tab",
            before,
            spec.clone(),
        ));
        self.rebuild = true;
        true
    }

    /// Takes the selected tab out, as one undo step.
    ///
    /// A generated bridge is not a board object either: its key goes into the
    /// suppression list and the rebuild derives the panel without it. Undo
    /// restores the earlier specification, which drops the key again.
    pub(crate) fn remove(&mut self, spec: &mut PanelSpec, history: &mut History) -> bool {
        let Some(selection) = self.selected else {
            return false;
        };
        let before = spec.clone();
        match selection {
            TabSelection::Placed(index) => {
                if index >= spec.placed_tabs.len() {
                    self.selected = None;
                    return false;
                }
                spec.placed_tabs.remove(index);
            }
            TabSelection::Generated(key) => {
                if !spec.suppressed_tabs.contains(&key) {
                    spec.suppressed_tabs.push(key);
                }
            }
        }
        self.selected = None;
        self.ghost = None;
        history.push(etcharion_ops::Commit::tabs(
            "delete tab",
            before,
            spec.clone(),
        ));
        self.rebuild = true;
        true
    }

    /// Selects the tab under `at`: a hand-placed one above a derived one.
    pub(crate) fn pick(
        &mut self,
        spec: &PanelSpec,
        generated: &[GeneratedTab],
        at: [f64; 2],
    ) -> bool {
        if let Some(index) = Self::hit(&spec.placed_tabs, at) {
            self.selected = Some(TabSelection::Placed(index));
            return true;
        }
        if let Some(generated) = generated
            .iter()
            .rev()
            .find(|generated| etcharion_ops::tab_contains(&generated.tab, at))
        {
            self.selected = Some(TabSelection::Generated(generated.key));
            return true;
        }
        false
    }

    /// Remembers the specification a drag starts from.
    pub(crate) fn begin_drag(&mut self, spec: &PanelSpec) {
        self.drag = Some(spec.clone());
        self.ghost = None;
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

    /// Drops a placed selection the specification no longer has, after an undo.
    pub(crate) fn clamp_selection(&mut self, len: usize) {
        if let Some(TabSelection::Placed(index)) = self.selected
            && index >= len
        {
            self.selected = None;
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

    #[test]
    fn a_placement_within_two_millimetres_snaps_across_the_channel() {
        let mut spec = spec();
        let channels = channels();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        // The first internal channel is at x = 5 + 2 + 20 + 1.5 = 28.5 mm.
        assert!(tool.place(&mut spec, &mut history, &channels, [30.0, 22.0]));
        assert_eq!(spec.placed_tabs.len(), 1);
        let tab = spec.placed_tabs[0];
        assert_eq!(tab.at, [28.5, 22.0], "1.5 mm off lands on the channel");
        assert_eq!(tab.depth_mm, 3.0, "the depth is the gap");
        assert_eq!(tab.width_mm, 3.0, "the template width survives");
        assert_eq!(tab.angle_deg, 90.0, "the long axis runs along the seam");
        assert_eq!(tab.rows, etcharion_ops::TabRows::Both);
        assert_eq!(history.depth(), 1, "one placement is one undo step");
    }

    #[test]
    fn a_placement_further_than_two_millimetres_places_nothing() {
        let mut spec = spec();
        let channels = channels();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        assert!(!tool.place(&mut spec, &mut history, &channels, [32.0, 25.0]));
        assert!(spec.placed_tabs.is_empty());
        assert_eq!(history.depth(), 0);
    }

    #[test]
    fn a_drag_outside_the_snap_reverts_and_a_snapped_one_keeps_a_ghost() {
        let mut spec = spec();
        let channels = channels();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.place(&mut spec, &mut history, &channels, [28.5, 20.0]);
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
    fn one_placement_asks_for_exactly_one_rebuild() {
        let mut spec = spec();
        let channels = channels();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.place(&mut spec, &mut history, &channels, [28.5, 20.0]);
        assert!(tool.take_rebuild(), "the placement owes a rebuild");
        assert!(!tool.take_rebuild(), "the same placement does not owe two");
    }

    #[test]
    fn turning_a_tab_swaps_the_hole_rows_and_undo_restores_it() {
        let mut spec = spec();
        let channels = channels();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.place(&mut spec, &mut history, &channels, [28.5, 20.0]);
        let across = etcharion_ops::tab_hole_centres(&spec.placed_tabs[0]);
        assert!(across.iter().all(|point| (point[0] - 28.5).abs() > 0.99));
        assert!(tool.rotate(&mut spec, &mut history));
        let along = etcharion_ops::tab_hole_centres(&spec.placed_tabs[0]);
        assert!(along.iter().any(|point| (point[1] - 20.0).abs() > 0.99));
        assert!(history.undo_tabs(&mut Board::new(), &mut spec).is_some());
        let again = etcharion_ops::tab_hole_centres(&spec.placed_tabs[0]);
        assert!(again.iter().all(|point| (point[0] - 28.5).abs() > 0.99));
    }

    #[test]
    fn delete_takes_a_placed_tab_out_and_undo_puts_it_back() {
        let mut spec = spec();
        let channels = channels();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.place(&mut spec, &mut history, &channels, [28.5, 20.0]);
        assert!(tool.remove(&mut spec, &mut history));
        assert!(spec.placed_tabs.is_empty());
        assert_eq!(tool.selected, None);
        assert_eq!(
            history.undo_tabs(&mut Board::new(), &mut spec).as_deref(),
            Some("delete tab")
        );
        assert_eq!(spec.placed_tabs.len(), 1, "undo restores the tab");
    }

    #[test]
    fn delete_suppresses_one_generated_bridge_and_undo_restores_it() {
        let mut spec = spec();
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        let metrics = etcharion_ops::measure_panel(&board(), &spec).unwrap();
        let generated = etcharion_ops::generated_tabs(&spec, &metrics);
        let key = generated[0].key;
        assert!(tool.pick(&spec, &generated, generated[0].tab.at));
        assert_eq!(tool.selected, Some(TabSelection::Generated(key)));
        assert!(tool.remove(&mut spec, &mut history));
        assert_eq!(spec.suppressed_tabs, vec![key]);
        let after = etcharion_ops::generated_tabs(&spec, &metrics);
        assert_eq!(after.len(), generated.len() - 1);
        assert!(!after.iter().any(|tab| tab.key == key));
        assert_eq!(
            history.undo_tabs(&mut Board::new(), &mut spec).as_deref(),
            Some("delete tab")
        );
        assert!(spec.suppressed_tabs.is_empty());
        assert_eq!(
            etcharion_ops::generated_tabs(&spec, &metrics).len(),
            generated.len()
        );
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
