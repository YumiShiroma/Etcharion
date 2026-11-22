//! The Place tab tool: its arm, its selection and its undoable edits.
//!
//! A placed tab is not board geometry: it lives in `PanelSpec`, and the panel
//! is rebuilt from that specification. The tool therefore edits the spec and
//! records the two specifications as one history step; the panel board is a
//! derived document and is rebuilt once when the step is applied.

use etcharion_ops::{CutLine, History, PanelSpec, Tab};

/// The armed tool and the tab it has selected.
#[derive(Default)]
pub(crate) struct TabTool {
    /// The tool waits for a click on the stage.
    pub(crate) armed: bool,
    /// The placed tab the overlay and the fields describe.
    pub(crate) selected: Option<usize>,
    /// The specification a drag started from, kept for its one undo step.
    drag: Option<PanelSpec>,
    /// A rebuild is owed to the stage; taken once per edit.
    rebuild: bool,
}

impl TabTool {
    /// Arms the tool: the next left click places a tab, the right one confirms.
    pub(crate) fn arm(&mut self) {
        self.armed = true;
    }

    /// The tab under a panel-space point, topmost first.
    #[must_use]
    pub(crate) fn hit(tabs: &[Tab], at: [f64; 2]) -> Option<usize> {
        tabs.iter()
            .rposition(|tab| etcharion_ops::tab_contains(tab, at))
    }

    /// Places the default tab at `at`, snapped to a cut line within 1 mm.
    ///
    /// Returns whether the specification changed; the caller rebuilds once
    /// when a step was recorded.
    pub(crate) fn place(
        &mut self,
        spec: &mut PanelSpec,
        history: &mut History,
        lines: &[CutLine],
        at: [f64; 2],
    ) -> bool {
        let before = spec.clone();
        let at = etcharion_ops::snap_to_seam(lines, at);
        spec.placed_tabs.push(Tab::default_at(at));
        self.selected = Some(spec.placed_tabs.len() - 1);
        history.push(etcharion_ops::Commit::tabs(
            "place tab",
            before,
            spec.clone(),
        ));
        self.rebuild = true;
        true
    }

    /// Turns the selected tab a quarter turn, as one undo step.
    pub(crate) fn rotate(&mut self, spec: &mut PanelSpec, history: &mut History) -> bool {
        let Some(index) = self.selected else {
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
    pub(crate) fn remove(&mut self, spec: &mut PanelSpec, history: &mut History) -> bool {
        let Some(index) = self.selected else {
            return false;
        };
        if index >= spec.placed_tabs.len() {
            self.selected = None;
            return false;
        }
        let before = spec.clone();
        spec.placed_tabs.remove(index);
        self.selected = None;
        history.push(etcharion_ops::Commit::tabs(
            "delete tab",
            before,
            spec.clone(),
        ));
        self.rebuild = true;
        true
    }

    /// Selects the tab under `at`; false leaves the previous selection alone.
    pub(crate) fn pick(&mut self, spec: &PanelSpec, at: [f64; 2]) -> bool {
        let Some(index) = Self::hit(&spec.placed_tabs, at) else {
            return false;
        };
        self.selected = Some(index);
        true
    }

    /// Remembers the specification a drag starts from.
    pub(crate) fn begin_drag(&mut self, spec: &PanelSpec) {
        self.drag = Some(spec.clone());
    }

    /// Moves the selected tab to `at`, snapped to a cut line.
    pub(crate) fn drag_to(&mut self, spec: &mut PanelSpec, lines: &[CutLine], at: [f64; 2]) {
        let Some(index) = self.selected else {
            return;
        };
        let Some(tab) = spec.placed_tabs.get_mut(index) else {
            return;
        };
        tab.at = etcharion_ops::snap_to_seam(lines, at);
        self.rebuild = true;
    }

    /// Closes a drag with one undo step, or none when the tab did not move.
    pub(crate) fn finish_drag(&mut self, spec: &PanelSpec, history: &mut History) -> bool {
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

    /// Drops a selection the specification no longer has, after an undo.
    pub(crate) fn clamp_selection(&mut self, len: usize) {
        if self.selected.is_some_and(|index| index >= len) {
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
            ..PanelSpec::default()
        }
    }

    fn seams(spec: &PanelSpec) -> Vec<CutLine> {
        etcharion_ops::scribe_lines(spec, 100_000_000, 100_000_000, 10_000_000, 10_000_000)
    }

    #[test]
    fn a_placement_snaps_to_the_seam_within_a_millimetre_and_keeps_the_other_axis() {
        let mut spec = spec();
        let lines = seams(&spec);
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        // The first internal scribe is at x = 5 + (10 + 3) - 1.5 = 16.5 mm.
        assert!(tool.place(&mut spec, &mut history, &lines, [16.9, 40.0]));
        assert_eq!(spec.placed_tabs.len(), 1);
        assert_eq!(spec.placed_tabs[0].at, [16.5, 40.0]);
        assert_eq!(history.depth(), 1, "one placement is one undo step");
    }

    #[test]
    fn one_placement_asks_for_exactly_one_rebuild() {
        let mut spec = spec();
        let lines = seams(&spec);
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.place(&mut spec, &mut history, &lines, [16.9, 40.0]);
        assert!(tool.take_rebuild(), "the placement owes a rebuild");
        assert!(!tool.take_rebuild(), "the same placement does not owe two");
    }

    #[test]
    fn turning_a_tab_swaps_the_hole_row_and_undo_restores_it() {
        let mut spec = spec();
        let lines = seams(&spec);
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.place(&mut spec, &mut history, &lines, [16.5, 40.0]);
        let horizontal = etcharion_ops::tab_hole_centres(&spec.placed_tabs[0]);
        assert!(
            horizontal
                .iter()
                .all(|point| (point[1] - 40.0).abs() < 1e-9)
        );
        assert!(tool.rotate(&mut spec, &mut history));
        let vertical = etcharion_ops::tab_hole_centres(&spec.placed_tabs[0]);
        assert!(vertical.iter().all(|point| (point[0] - 16.5).abs() < 1e-9));
        assert!(history.undo_tabs(&mut Board::new(), &mut spec).is_some());
        let again = etcharion_ops::tab_hole_centres(&spec.placed_tabs[0]);
        assert!(again.iter().all(|point| (point[1] - 40.0).abs() < 1e-9));
    }

    #[test]
    fn delete_takes_the_tab_out_and_undo_puts_it_back() {
        let mut spec = spec();
        let lines = seams(&spec);
        let mut history = History::new(8);
        let mut tool = TabTool::default();
        tool.place(&mut spec, &mut history, &lines, [16.5, 40.0]);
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
    fn the_hit_test_picks_the_tab_under_the_cursor_and_not_one_five_millimetres_away() {
        let near = Tab::default_at([10.0, 10.0]);
        let far = Tab::default_at([20.0, 10.0]);
        let tabs = [near, far];
        assert_eq!(TabTool::hit(&tabs, [10.4, 10.2]), Some(0));
        assert_eq!(TabTool::hit(&tabs, [20.2, 9.8]), Some(1));
        assert_eq!(TabTool::hit(&tabs, [15.0, 10.0]), None);
    }
}
