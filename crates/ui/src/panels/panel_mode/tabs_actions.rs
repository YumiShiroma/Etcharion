//! The shell side of the Place tab tool: arming, placing, dragging and undo.
//!
//! The tool's own state and its pure edits live in [`super::tabs`]. This module
//! is where a stage click, a key and the panel rebuild meet the shell, so the
//! derived panel board is replaced exactly once per tab edit.

use super::*;
use crate::documents::DocumentId;
use crate::view::View;
use etcharion_ops::{Channel, GeneratedTab, Tab};

/// Pushes a tab's real contour and a cross at every hole.
///
/// The contour is the ring the build cuts — router waist and fillets included —
/// so a selected, staged or dragged tab is the shape that will exist on the
/// panel, not its bounding rectangle. Arc edges are subdivided for the current
/// zoom instead of being stroked as their samples. A snapped drag target is
/// dashed: the overlay has one line colour, so the dashes are made of short
/// segments instead of a stroke style.
fn push_tab(lines: &mut Vec<([f32; 2], [f32; 2])>, tab: &Tab, dashed: bool, scale: f32) {
    let contour = etcharion_ops::tab_contour_arcs(tab);
    let points = &contour.points;
    if points.is_empty() {
        return;
    }
    let mut arc = 0;
    let mut index = 0;
    for _ in 0..points.len() {
        if let Some(edge) = contour
            .arcs
            .get(arc)
            .filter(|edge| edge.edge as usize == index)
        {
            push_contour_arc(lines, points, edge, scale, dashed);
            index = edge.to as usize;
            arc += 1;
        } else {
            let next = (index + 1) % points.len();
            push_segment(lines, points[index], points[next], dashed);
            index = next;
        }
        if index == 0 {
            break;
        }
    }
    const TICK: f32 = 0.15;
    for hole in etcharion_ops::tab_hole_centres(tab) {
        let at = [hole[0] as f32, hole[1] as f32];
        lines.push(([at[0] - TICK, at[1]], [at[0] + TICK, at[1]]));
        lines.push(([at[0], at[1] - TICK], [at[0], at[1] + TICK]));
    }
}

/// Subdivides one sampled arc by its length and the current zoom.
///
/// Two pixels per segment is smooth at every scale, and the 8..=96 clamp keeps
/// a tiny fillet from disappearing and a long zoomed-in arc from flooding the
/// overlay. The samples are already on the circle; this only replaces the
/// chords between them.
fn push_contour_arc(
    lines: &mut Vec<([f32; 2], [f32; 2])>,
    points: &[[f64; 2]],
    edge: &etcharion_model::ArcEdge,
    scale: f32,
    dashed: bool,
) {
    let centre = [
        edge.spec.centre.x.get() as f64 / 1e6,
        edge.spec.centre.y.get() as f64 / 1e6,
    ];
    let start = points[edge.edge as usize];
    let end = points[edge.to as usize];
    let radius = (start[0] - centre[0]).hypot(start[1] - centre[1]);
    if radius <= f64::EPSILON {
        return;
    }
    let start_angle = (start[1] - centre[1]).atan2(start[0] - centre[0]);
    let end_angle = (end[1] - centre[1]).atan2(end[0] - centre[0]);
    let ccw = (end_angle - start_angle).rem_euclid(std::f64::consts::TAU);
    let sweep = if edge.spec.clockwise {
        -(std::f64::consts::TAU - ccw)
    } else {
        ccw
    };
    let segments = arc_segments(radius * sweep.abs(), scale);
    let mut previous = [start[0] as f32, start[1] as f32];
    for step in 1..=segments {
        let angle = start_angle + sweep * step as f64 / segments as f64;
        let point = if step == segments {
            [end[0] as f32, end[1] as f32]
        } else {
            [
                (centre[0] + radius * angle.cos()) as f32,
                (centre[1] + radius * angle.sin()) as f32,
            ]
        };
        if dashed {
            push_dashed(lines, previous, point);
        } else {
            lines.push((previous, point));
        }
        previous = point;
    }
}

/// How many chords one arc gets at `scale` pixels per millimetre.
///
/// The rule is `clamp(ceil(arc_length * scale / 2), 8, 96)`: a 3 mm arc at
/// 20 px/mm already needs 30 segments, and the floor keeps a 0.1 mm fillet a
/// visible arc instead of a single corner.
fn arc_segments(arc_length_mm: f64, scale: f32) -> usize {
    let length = arc_length_mm.max(0.0);
    let raw = (length * f64::from(scale.max(0.0)) / 2.0).ceil();
    raw.clamp(8.0, 96.0) as usize
}

/// Draws one contour line solid or dashed.
fn push_segment(lines: &mut Vec<([f32; 2], [f32; 2])>, a: [f64; 2], b: [f64; 2], dashed: bool) {
    let a = [a[0] as f32, a[1] as f32];
    let b = [b[0] as f32, b[1] as f32];
    if dashed {
        push_dashed(lines, a, b);
    } else {
        lines.push((a, b));
    }
}

/// One side of a dashed rectangle, in millimetres.
fn push_dashed(lines: &mut Vec<([f32; 2], [f32; 2])>, a: [f32; 2], b: [f32; 2]) {
    const DASH: f32 = 0.55;
    const GAP: f32 = 0.3;
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length <= f32::EPSILON {
        return;
    }
    let (ux, uy) = (dx / length, dy / length);
    let mut start = 0.0;
    while start < length {
        let end = (start + DASH).min(length);
        lines.push((
            [a[0] + ux * start, a[1] + uy * start],
            [a[0] + ux * end, a[1] + uy * end],
        ));
        start += DASH + GAP;
    }
}

/// Whether a document switch leaves the panel and must cancel its tool first.
///
/// The reverse switch arms nothing; cancelling on it would drop a pick set the
/// panel still needs.
pub(crate) fn switch_cancels_panel_tool(target: DocumentId, active: DocumentId) -> bool {
    target == DocumentId::Source && crate::documents::panel_in_front(active)
}

impl Shell {
    /// Whether the tab tools own the keys and the menu right now.
    pub(crate) fn tab_tools_in_front(&self) -> bool {
        crate::documents::panel_in_front(self.ui.documents.active)
    }

    /// Arms a panel editing tool on the panel in front.
    ///
    /// A tab lives in the panel specification and is drawn on the derived
    /// board, so there has to be a panel: the status line says to build one
    /// rather than arming a tool no document would show. Arming drops the old
    /// selection first, so a tool can never apply to what was picked before it.
    pub(crate) fn arm_panel_tool(&mut self, tool: super::PanelTool) {
        // A tab lives in the panel specification and is drawn on the derived
        // board, so a tool needs a build and not merely Panel mode in front.
        if !self.tab_tools_in_front() || self.editors.panel_build.metrics.is_none() {
            self.saved = Some(self.localizer.tr("tab-needs-panel"));
            return;
        }
        self.disarm_all();
        self.clear_selection();
        self.ui.tab.arm_tool(tool);
        self.refresh_overlay();
    }

    /// Arms the Place tab tool on the panel in front.
    pub(crate) fn arm_place_tab(&mut self) {
        self.arm_panel_tool(super::PanelTool::Place);
    }

    /// The routed channels a manual tab may snap to.
    fn tab_channels(&self) -> Vec<Channel> {
        let Some(metrics) = self.editors.panel_build.metrics else {
            return Vec::new();
        };
        etcharion_ops::channels(&self.editors.panel_spec, &metrics)
    }

    /// The automatic bridges the current specification derives.
    ///
    /// The ring mode anchors its tabs on the source board's real outline, so
    /// that mode is read from the board the panel is built from; every other
    /// mode derives them from the cell size. Both paths end in the call the
    /// build itself makes, so the overlay, a pick and the panel agree.
    pub(super) fn generated_tabs_at(&self, metrics: PanelMetrics) -> Vec<GeneratedTab> {
        if !self.editors.panel_spec.inner_rails.enabled() {
            return etcharion_ops::generated_tabs(&self.editors.panel_spec, &metrics);
        }
        let Some(source) = self.panel_source() else {
            return Vec::new();
        };
        etcharion_ops::generated_tabs_for(source, &self.editors.panel_spec)
    }

    /// The bridges the built panel has, for the tool that edits them.
    fn generated_tabs(&self) -> Vec<GeneratedTab> {
        let Some(metrics) = self.editors.panel_build.metrics else {
            return Vec::new();
        };
        self.generated_tabs_at(metrics)
    }

    /// The cells the panel's instances occupy, in panel millimetres.
    ///
    /// The order is the build's, `row * columns + column`, so a cell index in a
    /// pattern, a hint or a test names the same board everywhere.
    pub(super) fn panel_cell_boxes(&self) -> Vec<etcharion_model::BBox> {
        let Some(source) = self.panel_source() else {
            return Vec::new();
        };
        etcharion_ops::panel_cells(source, &self.editors.panel_spec).unwrap_or_default()
    }

    /// Every tab a click can name: absolute entries, pattern copies and the
    /// automatic bridges, in the order the overlay draws them.
    fn panel_tabs(&self) -> Vec<super::PanelTab> {
        let cells = self.panel_cell_boxes();
        let mut tabs = Vec::new();
        for (index, tab) in self.editors.panel_spec.placed_tabs.iter().enumerate() {
            tabs.push(super::PanelTab {
                selection: super::TabSelection::Placed(index),
                tab: *tab,
            });
        }
        for copy in etcharion_ops::cell_tab_copies(&self.editors.panel_spec, &cells) {
            tabs.push(super::PanelTab {
                selection: super::TabSelection::Pattern(copy.pattern, copy.cell),
                tab: copy.tab,
            });
        }
        for generated in self.generated_tabs() {
            tabs.push(super::PanelTab {
                selection: super::TabSelection::Generated(generated.key),
                tab: generated.tab,
            });
        }
        tabs
    }

    /// The board a panel is built from: the source, parked while it is behind.
    fn panel_source(&self) -> Option<&etcharion_model::Board> {
        if crate::documents::panel_in_front(self.ui.documents.active) {
            self.ui.documents.source.as_deref()
        } else {
            Some(&self.board)
        }
    }

    /// Stages one tab at a snapped panel-space point; a second click drops it.
    ///
    /// The ring mode has no straight channel: the click is projected onto the
    /// board's real outline and the tab is built on the ring's scale there, so
    /// the preview and the built panel show the same bridge.
    pub(crate) fn place_tab_at(&mut self, point: [f32; 2]) {
        if self.editors.panel_build.metrics.is_none() {
            self.saved = Some(self.localizer.tr("tab-needs-panel"));
            return;
        }
        let at = [f64::from(point[0]), f64::from(point[1])];
        let cells = self.panel_cell_boxes();
        let staged = if self.editors.panel_spec.inner_rails.enabled() {
            let template = etcharion_ops::tab_template(&self.editors.panel_spec, at);
            match self.on_outline(&template, at) {
                Some(tab) => self.ui.tab.stage_tab(&cells, tab),
                None => false,
            }
        } else {
            let channels = self.tab_channels();
            self.ui
                .tab
                .stage(&self.editors.panel_spec, &channels, &cells, at)
        };
        if staged {
            self.refresh_overlay();
        }
    }

    /// A tab placed on the source outline, or nothing outside the ring mode.
    fn on_outline(&self, tab: &Tab, at: [f64; 2]) -> Option<Tab> {
        let source = self.panel_source()?;
        etcharion_ops::snap_tab_to_outline(source, &self.editors.panel_spec, tab, at)
    }

    /// Stages one tab on every cut line the rubber band crosses.
    ///
    /// The ring mode has no straight cut line to cross — its cut follows the
    /// outline — so a box there stages nothing rather than putting tabs at cell
    /// channels that are not the cut.
    pub(crate) fn stage_tab_box(&mut self, from: [f32; 2], to: [f32; 2]) -> bool {
        if self.editors.panel_spec.inner_rails.enabled() {
            return false;
        }
        let channels = self.tab_channels();
        let cells = self.panel_cell_boxes();
        let from = [f64::from(from[0]), f64::from(from[1])];
        let to = [f64::from(to[0]), f64::from(to[1])];
        let staged = self
            .ui
            .tab
            .stage_box(&self.editors.panel_spec, &channels, &cells, from, to);
        if staged {
            self.refresh_overlay();
        }
        staged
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
        let tabs = self.panel_tabs();
        if self.ui.tab.pick(&tabs, at) {
            // A tab click is not a board click: the board's own picks stay.
            self.refresh_overlay();
            return true;
        }
        if self.ui.tab.selected.take().is_some() {
            self.refresh_overlay();
        }
        false
    }

    /// Adds or drops the tab under a panel-space point for the armed tool.
    pub(crate) fn pick_panel_tab_at(&mut self, point: [f32; 2]) -> bool {
        let at = [f64::from(point[0]), f64::from(point[1])];
        let tabs = self.panel_tabs();
        let picked = self.ui.tab.pick_toggle(&tabs, at);
        if picked {
            self.refresh_overlay();
            return true;
        }
        false
    }

    /// Adds every tab a panel-space box catches to the armed tool's set.
    pub(crate) fn pick_panel_tab_box(&mut self, from: [f32; 2], to: [f32; 2]) -> usize {
        let from = [f64::from(from[0]), f64::from(from[1])];
        let to = [f64::from(to[0]), f64::from(to[1])];
        let tabs = self.panel_tabs();
        let added = self.ui.tab.pick_box(&tabs, from, to);
        if added > 0 {
            self.refresh_overlay();
        }
        added
    }

    /// Confirms the armed panel tool: its set lands as one undo step.
    pub(crate) fn confirm_panel_tool(&mut self) {
        let tool = self.ui.tab.armed_tool();
        let changed = self
            .ui
            .tab
            .confirm(&mut self.editors.panel_spec, &mut self.history);
        if changed {
            let count = self.ui.tab.changed_count();
            match tool {
                Some(super::PanelTool::Rotate) => {
                    self.saved = Some(
                        self.localizer
                            .tr_args("status-tabs-rotated", &[("count", count.to_string())]),
                    );
                }
                Some(super::PanelTool::Delete) => {
                    self.saved = Some(
                        self.localizer
                            .tr_args("status-tabs-deleted", &[("count", count.to_string())]),
                    );
                }
                _ => {}
            }
            self.finish_tab_edit();
        } else {
            self.refresh_overlay();
        }
    }

    /// Leaves the armed panel tool, restoring a drag and dropping every pick.
    pub(crate) fn cancel_panel_tool(&mut self) {
        self.ui.tab.cancel(&mut self.editors.panel_spec);
        if self.ui.tab.take_rebuild() {
            self.rebuild_panel_board();
        } else {
            self.refresh_overlay();
        }
    }

    /// Arms Rotate over a cleared pick set instead of turning a stale tab.
    pub(crate) fn rotate_selected_tab(&mut self) {
        self.arm_panel_tool(super::PanelTool::Rotate);
    }

    /// Arms Delete over a cleared pick set, as every panel tool does.
    pub(crate) fn delete_selected_tab(&mut self) {
        self.arm_panel_tool(super::PanelTool::Delete);
    }

    /// Applies a drag frame to the selected hand-placed tab.
    pub(crate) fn drag_tab(
        &mut self,
        response: &egui::Response,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        if self.mode != Mode::Panelize || self.ui.tab.armed_tool() != Some(super::PanelTool::Select)
        {
            return;
        }
        let view = View::new(*self.camera, rect, pixels_per_point);
        if response.drag_started_by(egui::PointerButton::Primary) {
            let Some(press) = response.interact_pointer_pos() else {
                return;
            };
            let at = view.world(press);
            let at = [f64::from(at[0]), f64::from(at[1])];
            // The press picks the tab and arms its drag in one gesture, so the
            // first motion moves a tab that was not selected yet. The board's
            // own picks stay: a tab belongs to the panel, not to that set.
            let tabs = self.panel_tabs();
            if self
                .ui
                .tab
                .begin_drag_at(&self.editors.panel_spec, &tabs, at)
            {
                self.refresh_overlay();
                // The tab is painted before this gesture is applied, so the
                // first ghost needs one frame of its own even without motion.
                response.ctx.request_repaint();
            }
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && self.ui.tab.dragging()
            && let Some(now) = response.interact_pointer_pos()
        {
            let raw = view.world(now);
            let (_, snapped) = self.snap_point(raw);
            let at = [f64::from(snapped[0]), f64::from(snapped[1])];
            // A placed tab in the ring mode rides the outline; elsewhere it
            // snaps to the straight channels it was placed on.
            let cells = self.panel_cell_boxes();
            let landed = match self.ui.tab.dragging_tab(&cells) {
                Some(original) if self.editors.panel_spec.inner_rails.enabled() => {
                    self.on_outline(&original, at)
                }
                Some(original) => etcharion_ops::snap_tab(&original, at, &self.tab_channels()),
                None => None,
            };
            self.ui
                .tab
                .land_drag(&mut self.editors.panel_spec, &cells, landed);
            self.refresh_overlay();
            // The ghost and the snapped spec are applied after the board was
            // painted; the frame that draws them is the next one.
            response.ctx.request_repaint();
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
            response.ctx.request_repaint();
        }
    }

    /// The selected tab's rectangle and hole rows, in world millimetres.
    ///
    /// A snapped drag shows a dashed target with its holes; the tab itself is
    /// already at that target, so the solid outline is skipped while dragging.
    pub(crate) fn tab_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        if self.mode != Mode::Panelize {
            return;
        }
        if self.ui.tab.dragging()
            && let Some(ghost) = self.ui.tab.ghost()
        {
            push_tab(lines, &ghost, true, self.camera.scale);
            return;
        }
        let cells = self.panel_cell_boxes();
        // A staged pattern exists only in the tool until the right button
        // confirms, so its copies are drawn here instead of on the derived
        // board: the owner sees the whole array before it is written.
        for staged in self.ui.tab.staged() {
            for copy in etcharion_ops::expand_cell_tab(&staged.pattern, &cells) {
                push_tab(lines, &copy, true, self.camera.scale);
            }
        }
        if self.ui.tab.armed_tool() == Some(super::PanelTool::Place) {
            return;
        }
        let tabs = self.panel_tabs();
        let find = |selection: &super::TabSelection| {
            tabs.iter()
                .find(|panel_tab| panel_tab.selection == *selection)
                .map(|panel_tab| panel_tab.tab)
        };
        // Every picked tab is outlined, not only the last one: a Delete or
        // Rotate set of several bridges must read as a set before the right
        // button confirms it.
        let mut highlighted = false;
        for selection in self.ui.tab.picked() {
            if let Some(tab) = find(selection) {
                push_tab(lines, &tab, false, self.camera.scale);
                highlighted = true;
            }
        }
        if highlighted {
            return;
        }
        if let Some(tab) = self.ui.tab.selected.as_ref().and_then(find) {
            push_tab(lines, &tab, false, self.camera.scale);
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
        self.ui.tab.clamp_selection(
            self.editors.panel_spec.placed_tabs.len(),
            self.editors.panel_spec.cell_tabs.len(),
        );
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
        if !crate::documents::panel_in_front(self.ui.documents.active) {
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
        if crate::documents::panel_in_front(self.ui.documents.active)
            && self
                .history
                .undo_tabs(&mut self.board, &mut self.editors.panel_spec)
                .is_some()
        {
            self.finish_spec_step();
            return;
        }
        if let Some(label) = self
            .history
            .undo_with_film(&mut self.board, &mut self.ui.documents.film)
        {
            if label == "film" {
                self.editors.film = None;
            }
            self.rebuild();
        }
    }

    /// Redo in the panel restores a tab step; elsewhere it is the board history.
    pub(crate) fn redo_last(&mut self) {
        if crate::documents::panel_in_front(self.ui.documents.active)
            && self
                .history
                .redo_tabs(&mut self.board, &mut self.editors.panel_spec)
                .is_some()
        {
            self.finish_spec_step();
            return;
        }
        if let Some(label) = self
            .history
            .redo_with_film(&mut self.board, &mut self.ui.documents.film)
        {
            if label == "film" {
                self.editors.film = None;
            }
            self.rebuild();
        }
    }

    /// Closes an undo or redo that restored the specification.
    ///
    /// A step may have been made by any panel tool; either way the panel board
    /// is derived from the whole `PanelSpec`, so it is
    /// rebuilt once rather than trusting the tab tool's own rebuild flag.
    fn finish_spec_step(&mut self) {
        self.ui.tab.clamp_selection(
            self.editors.panel_spec.placed_tabs.len(),
            self.editors.panel_spec.cell_tabs.len(),
        );
        let _ = self.ui.tab.take_rebuild();
        self.rebuild_panel_board();
    }
}

#[cfg(test)]
mod tests {
    use super::arc_segments;

    #[test]
    fn picking_a_tab_stays_in_the_tab_tool() {
        // The board's own set lives on the shell and a tab lives in the panel
        // specification: the tab picker has no handle on the former, which is
        // what keeps a tab click from wiping it.
        let spec = etcharion_ops::PanelSpec {
            placed_tabs: vec![etcharion_ops::Tab::default_at([10.0, 10.0])],
            ..etcharion_ops::PanelSpec::default()
        };
        let tabs = [super::super::PanelTab {
            selection: super::super::TabSelection::Placed(0),
            tab: spec.placed_tabs[0],
        }];
        let mut tool = super::super::TabTool::default();
        assert!(tool.pick(&tabs, [10.1, 10.0]));
        assert_eq!(tool.selected, Some(super::super::TabSelection::Placed(0)));
        assert_eq!(tool.pick_count(), 0, "a plain selection is not a tool pick");
    }

    #[test]
    fn the_adaptive_sampler_uses_more_segments_at_a_higher_zoom() {
        let length = std::f64::consts::PI;
        let near = arc_segments(length, 4.0);
        let far = arc_segments(length, 80.0);
        assert!(far > near, "{far} at 80 px/mm is not more than {near} at 4");
        assert_eq!(near, 8, "a short arc keeps the floor");
    }

    #[test]
    fn every_arc_keeps_at_least_eight_segments_and_stops_at_ninety_six() {
        for scale in [0.0, 0.5, 4.0, 40.0, 4_000.0] {
            let segments = arc_segments(0.001, scale);
            assert!(
                (8..=96).contains(&segments),
                "{segments} segments at {scale} px/mm"
            );
        }
        assert_eq!(arc_segments(0.0, 100.0), 8);
        assert_eq!(arc_segments(1_000.0, 100.0), 96);
    }
}
