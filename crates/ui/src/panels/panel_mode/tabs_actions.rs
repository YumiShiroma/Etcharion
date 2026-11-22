//! The shell side of the Place tab tool: arming, placing, dragging and undo.
//!
//! The tool's own state and its pure edits live in [`super::tabs`]. This module
//! is where a stage click, a key and the panel rebuild meet the shell, so the
//! derived panel board is replaced exactly once per tab edit.

use super::*;
use crate::documents::DocumentId;
use crate::view::View;
use etcharion_ops::FrameAttachment;

impl Shell {
    /// Arms the Place tab tool on the panel in front.
    ///
    /// A tab lives in the panel specification and is drawn on the derived
    /// board, so there has to be a panel: the status line says to build one
    /// rather than placing a tab that no document would show.
    pub(crate) fn arm_place_tab(&mut self) {
        if self.ui.documents.active != DocumentId::Panel || !self.has_panel() {
            self.saved = Some(self.localizer.tr("tab-needs-panel"));
            return;
        }
        self.leave_trace();
        self.leave_polygon();
        self.leave_round();
        self.leave_flash_place();
        if self.text_armed() {
            self.leave_text_tool();
        }
        self.ui.cut.armed = false;
        self.ui.cut.pending = None;
        self.ui.cut.region_ready = false;
        self.origins_ui.pending = None;
        self.pending = None;
        self.cancel_move();
        self.tool_mode = ToolMode::Select;
        self.clear_selection();
        self.ui.tab.armed = true;
        self.refresh_overlay();
    }

    /// The cut lines a tab may snap to: the scribe for V-cut, the routed seams
    /// for Mixed, and none for a purely routed array.
    fn tab_cut_lines(&self) -> Vec<etcharion_ops::CutLine> {
        let Some(metrics) = self.editors.panel_build.metrics else {
            return Vec::new();
        };
        let spec = &self.editors.panel_spec;
        let [w, h] = [metrics.panel_w_nm, metrics.panel_h_nm];
        let [cw, ch] = [metrics.cell_w_nm, metrics.cell_h_nm];
        match spec.attachment {
            FrameAttachment::VCut => etcharion_ops::scribe_lines(spec, w, h, cw, ch),
            FrameAttachment::Mixed => etcharion_ops::vcut_lines(spec, w, h, cw, ch),
            FrameAttachment::Tabs => Vec::new(),
        }
    }

    /// Places one default tab at the snapped panel-space point.
    pub(crate) fn place_tab_at(&mut self, point: [f32; 2]) {
        if self.editors.panel_build.metrics.is_none() {
            self.saved = Some(self.localizer.tr("tab-needs-panel"));
            return;
        }
        let lines = self.tab_cut_lines();
        let at = [f64::from(point[0]), f64::from(point[1])];
        if self
            .ui
            .tab
            .place(&mut self.editors.panel_spec, &mut self.history, &lines, at)
        {
            self.finish_tab_edit();
        }
    }

    /// Selects the placed tab under a panel-space point.
    ///
    /// The board picker never sees a placed tab: its geometry on `Mouse-bite`
    /// is the build's drawing, not a pickable object. The hit test is in panel
    /// millimetres, against the tab's own rectangle.
    pub(crate) fn select_tab_at(&mut self, point: [f32; 2]) -> bool {
        if self.mode != Mode::Panelize {
            return false;
        }
        let at = [f64::from(point[0]), f64::from(point[1])];
        if self.ui.tab.pick(&self.editors.panel_spec, at) {
            self.selection = None;
            self.multi_selection.clear();
            self.refresh_overlay();
            return true;
        }
        if self.ui.tab.selected.take().is_some() {
            self.refresh_overlay();
        }
        false
    }

    /// Rotates the selected tab a quarter turn, as one undo step.
    pub(crate) fn rotate_selected_tab(&mut self) {
        if self.mode != Mode::Panelize {
            return;
        }
        if self
            .ui
            .tab
            .rotate(&mut self.editors.panel_spec, &mut self.history)
        {
            self.finish_tab_edit();
        }
    }

    /// Removes the selected tab, as one undo step.
    pub(crate) fn delete_selected_tab(&mut self) {
        if self.mode != Mode::Panelize {
            return;
        }
        if self
            .ui
            .tab
            .remove(&mut self.editors.panel_spec, &mut self.history)
        {
            self.finish_tab_edit();
        }
    }

    /// Applies a drag frame to the selected tab.
    pub(crate) fn drag_tab(
        &mut self,
        response: &egui::Response,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        if self.mode != Mode::Panelize || self.ui.tab.selected.is_none() {
            return;
        }
        let view = View::new(*self.camera, rect, pixels_per_point);
        if response.drag_started_by(egui::PointerButton::Primary) {
            let Some(press) = response.interact_pointer_pos() else {
                return;
            };
            let at = view.world(press);
            let at = [f64::from(at[0]), f64::from(at[1])];
            let hit = self
                .ui
                .tab
                .selected
                .and_then(|index| self.editors.panel_spec.placed_tabs.get(index))
                .is_some_and(|tab| etcharion_ops::tab_contains(tab, at));
            if hit {
                self.ui.tab.begin_drag(&self.editors.panel_spec);
            }
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && self.ui.tab.dragging()
            && let Some(now) = response.interact_pointer_pos()
        {
            let raw = view.world(now);
            let (_, snapped) = self.snap_point(raw);
            let lines = self.tab_cut_lines();
            self.ui.tab.drag_to(
                &mut self.editors.panel_spec,
                &lines,
                [f64::from(snapped[0]), f64::from(snapped[1])],
            );
            self.refresh_overlay();
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) && self.ui.tab.dragging() {
            if self
                .ui
                .tab
                .finish_drag(&self.editors.panel_spec, &mut self.history)
            {
                self.finish_tab_edit();
            } else {
                self.refresh_overlay();
            }
        }
    }

    /// The selected tab's rectangle and hole row, in world millimetres.
    ///
    /// The overlay carries lines, so the row is drawn as its centre line plus
    /// a small cross at every hole: the same geometry the drill will use.
    pub(crate) fn tab_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        if self.mode != Mode::Panelize {
            return;
        }
        let Some(tab) = self
            .ui
            .tab
            .selected
            .and_then(|index| self.editors.panel_spec.placed_tabs.get(index))
        else {
            return;
        };
        let corners = etcharion_ops::tab_corners(tab);
        for index in 0..4 {
            let a = corners[index];
            let b = corners[(index + 1) % 4];
            lines.push(([a[0] as f32, a[1] as f32], [b[0] as f32, b[1] as f32]));
        }
        let holes = etcharion_ops::tab_hole_centres(tab);
        const TICK: f32 = 0.15;
        for hole in &holes {
            let at = [hole[0] as f32, hole[1] as f32];
            lines.push(([at[0] - TICK, at[1]], [at[0] + TICK, at[1]]));
            lines.push(([at[0], at[1] - TICK], [at[0], at[1] + TICK]));
        }
        if let (Some(first), Some(last)) = (holes.first(), holes.last()) {
            lines.push((
                [first[0] as f32, first[1] as f32],
                [last[0] as f32, last[1] as f32],
            ));
        }
    }

    /// Records a changed field row as one history step and one rebuild.
    pub(crate) fn apply_tab_fields(&mut self, before: etcharion_ops::PanelSpec) {
        if before == self.editors.panel_spec {
            return;
        }
        self.history.push(etcharion_ops::Commit::tabs(
            "edit tab",
            before,
            self.editors.panel_spec.clone(),
        ));
        self.finish_tab_edit();
    }

    /// Closes one tab edit: the panel rebuilds once and the overlay follows.
    fn finish_tab_edit(&mut self) {
        self.ui
            .tab
            .clamp_selection(self.editors.panel_spec.placed_tabs.len());
        if self.ui.tab.take_rebuild() {
            self.rebuild_panel_board();
        } else {
            self.refresh_overlay();
        }
    }

    /// Rebuilds the panel in front from the current specification, in place.
    ///
    /// Unlike Build, this keeps the camera, the open steps and the document:
    /// the owner is editing the panel, not asking for a new one.
    pub(crate) fn rebuild_panel_board(&mut self) {
        if self.ui.documents.active != DocumentId::Panel {
            return;
        }
        let spec = self.editors.panel_spec.clone();
        let Some(source) = self.ui.documents.source.as_ref() else {
            return;
        };
        let revision = source.revision();
        let built = etcharion_ops::panelize(source, &spec);
        let metrics = etcharion_ops::measure_panel(source, &spec).ok();
        match built {
            Ok((board, summary)) => {
                self.board = crate::shared::SharedBoard::new(board);
                self.editors.panel_build.summary = Some(summary);
                self.editors.panel_build.metrics = metrics;
                self.ui.documents.panel_revision = revision;
                self.ui.documents.built_spec = Some(spec);
                self.rebuild();
            }
            Err(error) => self.saved = Some(format!("panel: {error}")),
        }
    }

    /// Undo in the panel restores a tab step; elsewhere it is the board history.
    pub(crate) fn undo_last(&mut self) {
        if self.ui.documents.active == DocumentId::Panel {
            if self
                .history
                .undo_tabs(&mut self.board, &mut self.editors.panel_spec)
                .is_some()
            {
                self.finish_tab_edit();
            }
            return;
        }
        if self.panel_read_only() {
            return;
        }
        if self.history.undo(&mut self.board).is_some() {
            self.rebuild();
        }
    }

    /// Redo in the panel restores a tab step; elsewhere it is the board history.
    pub(crate) fn redo_last(&mut self) {
        if self.ui.documents.active == DocumentId::Panel {
            if self
                .history
                .redo_tabs(&mut self.board, &mut self.editors.panel_spec)
                .is_some()
            {
                self.finish_tab_edit();
            }
            return;
        }
        if self.panel_read_only() {
            return;
        }
        if self.history.redo(&mut self.board).is_some() {
            self.rebuild();
        }
    }
}
