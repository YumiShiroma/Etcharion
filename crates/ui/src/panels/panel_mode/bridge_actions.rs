//! The shell side of the Bridge tool: arming, the drag and the one commit.
//!
//! The tool's own state lives in [`super::bridge`]. This module joins it to the
//! canvas gesture, the panel specification and the history, so a finished drag
//! is exactly one `Commit::tabs` and one rebuild.

use super::*;
use crate::view::View;
use etcharion_model::BBox;

/// A world point in millimetres as the model's integer nanometres.
fn point(world: [f32; 2]) -> Point {
    Point::new(
        Nm::from_mm(f64::from(world[0])),
        Nm::from_mm(f64::from(world[1])),
    )
}

/// A model point as world millimetres.
fn millimetres(point: Point) -> [f32; 2] {
    [point.x.get() as f32 / 1e6, point.y.get() as f32 / 1e6]
}

impl Shell {
    /// Arms the Bridge tool on the panel in front.
    pub(crate) fn arm_bridge(&mut self) {
        self.arm_panel_tool(super::PanelTool::Bridge);
    }

    /// The placed cell boxes of the panel in front, column-major.
    ///
    /// The panel is derived from the source, so its grid is measured from the
    /// source board and the specification rather than read back from the board
    /// the build produced.
    fn panel_cell_boxes(&self) -> Vec<BBox> {
        let Some(source) = self.ui.documents.source.as_ref() else {
            return Vec::new();
        };
        etcharion_ops::panel_cells(source, &self.editors.panel_spec).unwrap_or_default()
    }

    /// Handles the press, the drag and the release of the Bridge tool.
    pub(crate) fn drag_bridge(
        &mut self,
        response: &egui::Response,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        if self.mode != Mode::Panelize || self.ui.tab.armed_tool() != Some(super::PanelTool::Bridge)
        {
            return;
        }
        let view = View::new(*self.camera, rect, pixels_per_point);
        if response.drag_started_by(egui::PointerButton::Primary) {
            self.begin_bridge(response, &view);
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && self.ui.bridge.dragging()
            && let Some(now) = response.interact_pointer_pos()
        {
            let cells = self.panel_cell_boxes();
            self.ui.bridge.drag_to(point(view.world(now)), &cells);
            self.refresh_overlay();
            response.ctx.request_repaint();
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) && self.ui.bridge.dragging() {
            if let Some(bridge) = self.ui.bridge.finish() {
                self.commit_bridge(bridge);
            } else {
                self.refresh_overlay();
            }
            response.ctx.request_repaint();
        }
    }

    /// Grabs the cut path under the press, or says why none was grabbed.
    fn begin_bridge(&mut self, response: &egui::Response, view: &View) {
        // The anchor is the press, not the frame the gesture was decided in:
        // egui starts a click-and-drag only after a few points of motion.
        let press = response
            .ctx
            .input(|input| input.pointer.press_origin())
            .or_else(|| response.interact_pointer_pos());
        let Some(press) = press else {
            return;
        };
        let at = point(view.world(press));
        let cells = self.panel_cell_boxes();
        match etcharion_ops::cut_path_at(&self.board, at, etcharion_ops::BRIDGE_GRAB) {
            Some(path) => {
                self.ui.bridge.begin(path, &cells);
                self.refresh_overlay();
                response.ctx.request_repaint();
            }
            None => {
                self.ui.bridge.cancel();
                // A quiet refusal: an arc, a region or a gap is not a mistake,
                // it is simply not a cut path.
                self.saved = Some(self.localizer.tr("bridge-not-a-cut-path"));
                self.refresh_overlay();
            }
        }
    }

    /// Adds the run to the specification as one history step and one rebuild.
    fn commit_bridge(&mut self, bridge: etcharion_ops::Bridge) {
        let before = self.editors.panel_spec.clone();
        self.editors.panel_spec.bridges.push(bridge);
        self.history.push(etcharion_ops::Commit::tabs(
            "draw bridge",
            before,
            self.editors.panel_spec.clone(),
        ));
        self.rebuild_panel_board();
        self.refresh_overlay();
    }

    /// Removes the bridge under a Delete click, one step and one rebuild.
    ///
    /// The tab hit test runs first in [`Shell::pick_panel_tab_at`], so a click
    /// that names both objects takes the tab and never reaches this.
    pub(crate) fn delete_bridge_at(&mut self, at: [f64; 2]) -> bool {
        if self.editors.panel_build.metrics.is_none() {
            return false;
        }
        let cells = self.panel_cell_boxes();
        let point = Point::new(Nm::from_mm(at[0]), Nm::from_mm(at[1]));
        let before = self.editors.panel_spec.clone();
        if etcharion_ops::take_bridge(
            &mut self.editors.panel_spec.bridges,
            &cells,
            point,
            etcharion_ops::BRIDGE_DELETE,
        )
        .is_none()
        {
            return false;
        }
        self.history.push(etcharion_ops::Commit::tabs(
            "delete bridge",
            before,
            self.editors.panel_spec.clone(),
        ));
        self.saved = Some(self.localizer.tr("bridge-deleted"));
        self.rebuild_panel_board();
        self.refresh_overlay();
        true
    }

    /// Draws the run in progress: the run solid with a tick at each end.
    pub(crate) fn bridge_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        let Some(run) = self.ui.bridge.run() else {
            return;
        };
        let a = millimetres(run.start);
        let b = millimetres(run.end);
        lines.push((a, b));
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        if length <= f32::EPSILON {
            return;
        }
        // Half a tick across the run, in millimetres.
        const TICK: f32 = 0.4;
        let (px, py) = (-dy / length * TICK, dx / length * TICK);
        lines.push(([a[0] - px, a[1] - py], [a[0] + px, a[1] + py]));
        lines.push(([b[0] - px, b[1] - py], [b[0] + px, b[1] + py]));
    }
}
