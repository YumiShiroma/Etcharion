//! Pointer arithmetic: snapping, picking and the selection gestures.

use super::*;
use crate::camera::snap_to_grid;
use crate::view::View;
use etcharion_render::Snap;

/// Pointer state: where it points and what it is attached to.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cursor {
    /// Pointer position before snapping, in world millimetres.
    pub(crate) raw: Option<[f32; 2]>,
    /// Snapped position in world millimetres.
    pub(crate) world: Option<[f32; 2]>,
    /// Object the position is attached to, when object snapping found one.
    pub(crate) snap: Option<Snap>,
    /// Move tool armed: dragging translates the selection.
    pub(crate) move_mode: bool,
    /// World point where the move drag started.
    pub(crate) move_from: Option<[f32; 2]>,
    /// Current move offset in world millimetres.
    pub(crate) move_delta: [f32; 2],
    /// A right-button press already confirmed an armed command; its release
    /// must not be read as a pick.
    pub(crate) confirm_release: bool,
    /// Ask the layer filter to take focus on the next frame.
    pub(crate) focus_filter: bool,
    /// A pointer warp asked for on the last frame, in points, waiting to be
    /// checked: a Wayland compositor refuses it silently.
    pub(crate) warp: crate::pointer::WarpGate,
    /// The coordinate card's edit: one warp per edit, on commit.
    pub(crate) goto_edit: crate::pointer::GotoEdit,
    /// The last pointer position the diagnostic trace wrote, for its delta.
    pub(crate) trace: crate::pointer_trace::Trace,
    /// The canvas rect of this frame, in points.
    ///
    /// A warp may only land on the board: over a panel or outside the window
    /// the pointer belongs to the window system, not to the next click.
    pub(crate) canvas: Option<egui::Rect>,
    /// Coordinate entry: the value in each field, and whether the field has it.
    pub(crate) goto_x: f32,
    /// The second half of the same entry.
    pub(crate) goto_y: f32,
    /// The figure a coordinate command committed, in world millimetres.
    ///
    /// The first click at that spot uses it exactly instead of the snapped
    /// point: a typed coordinate is an instruction, and a vertex a tenth of a
    /// millimetre away must not win over it.
    pub(crate) exact: Option<[f32; 2]>,
    /// The figure the coordinate card has typed but not committed, in
    /// world millimetres.
    ///
    /// The view and the pointer move once, on Enter or on the release that
    /// ends the edit; following every digit panned the board under the field
    /// while it was being typed.
    pub(crate) goto_world: Option<[f32; 2]>,
    /// Stack row being dragged in the layer table.
    pub(crate) drag_row: Option<StackRow>,
    /// Stack row the dragged row would land on.
    pub(crate) drop_row: Option<StackRow>,
    /// Layer visibility before a double click isolated one, so the second
    /// double click can put the stack back.
    ///
    pub(crate) layer_solo: Option<Vec<bool>>,
}

/// The stack of objects under the last click.
///
/// A click on a new spot picks the best object; a click on the same spot, with
/// the same camera, goes one deeper. That is how a pad, the trace under it and
/// the mask opening are reachable without moving the pointer.
#[derive(Debug, Default)]
pub(crate) struct PickCycle {
    /// World point of the last click.
    pub(crate) at: Option<[f32; 2]>,
    /// Camera the click was made with.
    pub(crate) camera: Option<Camera>,
    /// Index of the current object in the pick order.
    pub(crate) index: usize,
    /// Number of candidates at that point.
    pub(crate) len: usize,
}

impl PickCycle {
    /// One-based position and size of the stack, when there is more than one.
    pub(crate) fn position(&self) -> Option<(usize, usize)> {
        (self.len > 1).then_some((self.index + 1, self.len))
    }

    /// Whether `world` is the same click spot as the previous one.
    pub(crate) fn is_same(&self, world: [f32; 2], camera: Camera) -> bool {
        self.camera == Some(camera)
            && self.at.is_some_and(|at| {
                let dx = (at[0] - world[0]) * camera.scale;
                let dy = (at[1] - world[1]) * camera.scale;
                dx * dx + dy * dy <= 16.0
            })
    }
}

/// Index of the object to select for a click.
///
/// A new spot starts at the best hit; the same spot advances and wraps.
pub(crate) fn next_pick_index(same_spot: bool, previous: usize, len: usize) -> usize {
    if len == 0 {
        0
    } else if same_spot {
        (previous + 1) % len
    } else {
        0
    }
}

impl Shell {
    /// Applies object and grid snapping to a world position.
    ///
    /// Object snapping wins: a vertex or an edge within ten points is a stronger
    /// signal than a grid line. The returned [`Snap`] names the object so the
    /// marker and the status bar can say what the cursor is attached to.
    pub(crate) fn snap_point(&self, world: [f32; 2]) -> (Option<Snap>, [f32; 2]) {
        if self.layout.snap_object {
            let tolerance_mm = 10.0 / self.camera.scale.max(0.000_1);
            let point = Point::new(
                Nm::new((world[0] * 1e6) as i64),
                Nm::new((world[1] * 1e6) as i64),
            );
            let tolerance_nm = (tolerance_mm * 1e6) as i64;
            if let Some(snap) =
                self.index
                    .nearest_snap(&self.board, point, tolerance_nm, &self.visible_flags())
            {
                let hidden = self.board.layers.get(snap.hit.layer).is_some_and(|layer| {
                    layer
                        .objects
                        .get(snap.hit.object)
                        .is_some_and(|object| self.tool_hidden(&layer.name, object.aperture))
                });
                if !hidden {
                    let world = [
                        snap.point.x.get() as f32 / 1e6,
                        snap.point.y.get() as f32 / 1e6,
                    ];
                    return (Some(snap), world);
                }
            }
        }
        if self.layout.snap_grid && self.layout.snap_step_mm > 0.0 {
            let grid = self.board.origins.grid();
            return (
                None,
                snap_to_grid(
                    world,
                    [grid.x.get() as f32 / 1e6, grid.y.get() as f32 / 1e6],
                    self.layout.snap_step_mm,
                ),
            );
        }
        (None, world)
    }

    /// The world point a click commits: the committed figure when the click
    /// lands on it, otherwise the snapped point.
    ///
    /// Only the first click consumes the figure: the next one is an ordinary
    /// click and may snap to whatever it lands near.
    pub(crate) fn click_world(&mut self, raw: [f32; 2]) -> [f32; 2] {
        // Two screen points: the warp lands within one, and a hand resting
        // on the mouse may add a fraction.
        let tolerance = 2.0 * self.editors.ppp / self.camera.scale.max(0.000_1);
        if let Some(target) = self.cursor.exact.take()
            && within_point(raw, target, tolerance)
        {
            return target;
        }
        self.snap_point(raw).1
    }

    /// Selects the object under the click, or the next one in the stack.
    ///
    /// The picker ranks copper over mask, so the first click on a pad wins over
    /// the opening above it. Clicking the same spot again walks the stack in
    /// that order: pad, trace, inner layer, mask. Moving the pointer starts at
    /// the best hit again.
    pub(crate) fn pick_hits(&self, world: [f32; 2]) -> Vec<Hit> {
        let point = Point::new(
            Nm::new((world[0] * 1_000_000.0) as i64),
            Nm::new((world[1] * 1_000_000.0) as i64),
        );
        let tolerance = ((4.0 / self.camera.scale) * 1_000_000.0) as i64;
        let mut hits = self
            .index
            .pick_all(&self.board, point, tolerance, &self.visible_flags());
        hits.retain(|hit| {
            let Some(layer) = self.board.layers.get(hit.layer) else {
                return false;
            };
            let code = layer
                .objects
                .get(hit.object)
                .map_or(0, |object| object.aperture);
            !self.layer_locked(hit.layer)
                && self.filter.allows_layer(hit.layer, layer.kind())
                && self.filter.allows_aperture(code)
                && self
                    .filter
                    .allows_net(self.net_cache.net_of(hit.layer, hit.object))
                && !self.tool_hidden(&layer.name, code)
        });
        hits
    }

    /// The locked object under the click, when no unlocked one was hit.
    ///
    /// Used only to say why a click selected nothing: a locked layer stays on
    /// screen but never becomes a pick.
    pub(crate) fn locked_hit_at(&self, world: [f32; 2]) -> Option<Hit> {
        let point = Point::new(
            Nm::new((world[0] * 1_000_000.0) as i64),
            Nm::new((world[1] * 1_000_000.0) as i64),
        );
        let tolerance = ((4.0 / self.camera.scale.max(0.000_1)) * 1_000_000.0) as i64;
        self.index
            .pick_all(&self.board, point, tolerance, &self.visible_flags())
            .into_iter()
            .find(|hit| {
                let Some(layer) = self.board.layers.get(hit.layer) else {
                    return false;
                };
                let code = layer
                    .objects
                    .get(hit.object)
                    .map_or(0, |object| object.aperture);
                self.layer_locked(hit.layer)
                    && self.filter.allows_layer(hit.layer, layer.kind())
                    && self.filter.allows_aperture(code)
                    && self
                        .filter
                        .allows_net(self.net_cache.net_of(hit.layer, hit.object))
                    && !self.tool_hidden(&layer.name, code)
            })
    }

    /// Leaves the move tool and drops any preview offset.
    pub(crate) fn cancel_move(&mut self) {
        self.cursor.move_mode = false;
        self.cursor.move_from = None;
        self.cursor.move_delta = [0.0, 0.0];
        self.refresh_overlay();
    }

    /// Drops the selection and its overlay.
    ///
    /// A highlighted part is part of the selection: `Esc` after picking a row
    /// in the Parts table must leave the board as clean as after clicking it
    /// away.
    pub(crate) fn clear_selection(&mut self) {
        if self.selection.is_none()
            && self.multi_selection.is_empty()
            && self.editors.component_selection.is_none()
            && self.editors.library_selection.is_none()
        {
            return;
        }
        self.selection = None;
        self.multi_selection.clear();
        self.editors.component_selection = None;
        // A library row is a selection like any other: the next board click,
        // Esc or a command that collects objects leaves it.
        self.editors.library_selection = None;
        self.drag_select = None;
        self.pick_cycle = PickCycle::default();
        self.refresh_overlay();
    }

    /// Selects the next object under the cursor.
    ///
    /// Overlapping objects — a pad, the trace beneath it, the mask opening —
    /// are one click apart otherwise. The order is the picker's, so the first
    /// `Tab` after a click moves to the object below the primary.
    pub(crate) fn cycle_selection(&mut self, forward: bool) {
        let Some(cursor) = self.cursor.raw else {
            return;
        };
        let point = Point::new(
            Nm::new((cursor[0] * 1_000_000.0) as i64),
            Nm::new((cursor[1] * 1_000_000.0) as i64),
        );
        let tolerance = ((4.0 / self.camera.scale.max(0.000_1)) * 1_000_000.0) as i64;
        let mut hits = self
            .index
            .pick_all(&self.board, point, tolerance, &self.visible_flags());
        hits.retain(|hit| {
            !self.layer_locked(hit.layer)
                && self
                    .board
                    .layers
                    .get(hit.layer)
                    .zip(
                        self.board
                            .layers
                            .get(hit.layer)
                            .and_then(|layer| layer.objects.get(hit.object)),
                    )
                    .is_none_or(|(layer, object)| !self.tool_hidden(&layer.name, object.aperture))
        });
        if hits.is_empty() {
            return;
        }
        let position = self
            .selection
            .and_then(|current| hits.iter().position(|hit| *hit == current));
        let next = match (position, forward) {
            (Some(index), true) => (index + 1) % hits.len(),
            (Some(index), false) => (index + hits.len() - 1) % hits.len(),
            (None, _) => 0,
        };
        self.selection = Some(hits[next]);
        self.multi_selection.clear();
        self.pick_cycle.at = Some(cursor);
        self.pick_cycle.camera = Some(*self.camera);
        self.pick_cycle.index = next;
        self.pick_cycle.len = hits.len();
        self.refresh_overlay();
    }

    /// Applies a scale from the slider, anchored where the user chose.
    pub(crate) fn set_zoom(&mut self, new_scale: f32) {
        let space = crate::origins_ui::datum(self.mode, self.board.origins);
        let world = match self.layout.zoom_anchor {
            crate::layout::ZoomAnchor::Cursor => self.cursor.world.unwrap_or(self.camera.centre),
            crate::layout::ZoomAnchor::Centre => self.camera.centre,
            crate::layout::ZoomAnchor::Origin => {
                [space.x.get() as f32 / 1e6, space.y.get() as f32 / 1e6]
            }
        };
        self.camera
            .zoom_to_scale_about(world, self.frame.viewport, new_scale);
    }

    /// Screen position a zoom keeps fixed.
    pub(super) fn zoom_anchor(
        &self,
        pointer: egui::Pos2,
        rect: egui::Rect,
        pixels_per_point: f32,
        viewport: [f32; 2],
    ) -> [f32; 2] {
        match self.layout.zoom_anchor {
            crate::layout::ZoomAnchor::Cursor => [
                (pointer.x - rect.min.x) * pixels_per_point,
                (pointer.y - rect.min.y) * pixels_per_point,
            ],
            crate::layout::ZoomAnchor::Centre => [viewport[0] * 0.5, viewport[1] * 0.5],
            crate::layout::ZoomAnchor::Origin => {
                let space = crate::origins_ui::datum(self.mode, self.board.origins);
                let view = View::new(*self.camera, rect, pixels_per_point);
                view.pixels([space.x.get() as f32 / 1e6, space.y.get() as f32 / 1e6])
            }
        }
    }

    /// Draws and applies the rubber-band selection for the Select tool.
    pub(super) fn select_drag(
        &mut self,
        ui: &mut egui::Ui,
        response: &egui::Response,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        // A drag on a placed tab belongs to the tab, not to the rubber band.
        if self.ui.tab.dragging() {
            return;
        }
        if self.tool_mode == ToolMode::Select {
            if response.drag_started_by(egui::PointerButton::Primary) {
                self.drag_select = response.interact_pointer_pos();
            }
            // The band exists only while the button is held: a release that
            // lands outside the canvas is not reported to this widget, and the
            // rectangle used to stay pinned across the whole view.
            if response.dragged_by(egui::PointerButton::Primary)
                && let (Some(start), Some(now)) =
                    (self.drag_select, response.interact_pointer_pos())
            {
                ui.painter_at(rect).rect_stroke(
                    egui::Rect::from_two_pos(start, now),
                    egui::CornerRadius::ZERO,
                    egui::Stroke::new(1.0, self.theme.accent()),
                    egui::StrokeKind::Inside,
                );
            }
            if response.drag_stopped_by(egui::PointerButton::Primary)
                && let Some(start) = self.drag_select.take()
            {
                let end = response
                    .interact_pointer_pos()
                    .or_else(|| ui.ctx().pointer_latest_pos())
                    .unwrap_or(start);
                if self.text_armed() {
                    // The Add text tool owns the drag: the box is the text's
                    // area, not a selection.
                    self.begin_text_box(start, end, rect, pixels_per_point);
                } else {
                    let additive = crate::picking::additive(ui.ctx());
                    self.select_area(start, end, rect, pixels_per_point, additive);
                }
            }
        }
    }

    /// Drags the selection while the move tool is armed.
    ///
    /// Move is a tool, not a one-shot command: it stays armed until Escape or
    /// another tool, and the order is the one every command follows here —
    /// arm the tool first, then pick or box the objects, then drag them. A drag
    /// that starts off the selection is still a rubber band, so selection and
    /// movement share the left button.
    ///
    /// The preview is the selection frames shifted by the pointer; the board is
    /// edited once on release, so the whole move is one undo step.
    pub(super) fn move_tool(&mut self, response: &egui::Response, rect: egui::Rect, ppp: f32) {
        if !self.cursor.move_mode {
            return;
        }
        let world_at =
            |shell: &Self, point: egui::Pos2| View::new(*shell.camera, rect, ppp).world(point);
        // The drop lands on a grid node: the grabbed point keeps its offset
        // from the pointer and the pointer's snapped figure is where that point
        // goes. Object snap is not used here on purpose — the selection is
        // still in the pick index during the drag, so its own vertices would
        // grab the pointer and the objects would jump between themselves
        // instead of following the grid.
        let grid_at = |shell: &Self, point: egui::Pos2| {
            let raw = world_at(shell, point);
            if !shell.layout.snap_grid || shell.layout.snap_step_mm <= 0.0 {
                return raw;
            }
            let grid = shell.board.origins.grid();
            crate::camera::snap_to_grid(
                raw,
                [grid.x.to_mm() as f32, grid.y.to_mm() as f32],
                shell.layout.snap_step_mm,
            )
        };
        if response.drag_started_by(egui::PointerButton::Primary) {
            let Some(press) = response.interact_pointer_pos() else {
                return;
            };
            let raw = world_at(self, press);
            if !self.over_selection(raw) {
                // Off the selection: the drag belongs to the rubber band.
                return;
            }
            // The grab keeps the point the operator took hold of; the drop is
            // what snaps, so the grabbed point lands on a node.
            self.cursor.move_from = Some(raw);
            self.cursor.move_delta = [0.0, 0.0];
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some(now) = response.interact_pointer_pos().map(|p| grid_at(self, p))
            && let Some(from) = self.cursor.move_from
        {
            self.cursor.move_delta = [now[0] - from[0], now[1] - from[1]];
            self.refresh_overlay();
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            if self.panel_read_only() {
                self.cursor.move_from = None;
                self.cursor.move_delta = [0.0, 0.0];
                self.refresh_overlay();
                return;
            }
            let delta = self.cursor.move_delta;
            self.cursor.move_from = None;
            self.cursor.move_delta = [0.0, 0.0];
            let targets = self.selection_list();
            if delta != [0.0, 0.0]
                && !targets.is_empty()
                && etcharion_ops::translate_many(
                    &mut self.board,
                    &mut self.history,
                    &targets,
                    Nm::new((f64::from(delta[0]) * 1e6) as i64),
                    Nm::new((f64::from(delta[1]) * 1e6) as i64),
                )
                .is_ok()
            {
                // The tool stays armed, so the next drag moves again.
                self.rebuild();
            } else {
                self.refresh_overlay();
            }
        }
    }

    /// The pointer state the input rule reads, with the canvas owning the wheel.
    pub(super) fn pointer_input(
        &self,
        ui: &egui::Ui,
        modifiers: egui::Modifiers,
        over_canvas: bool,
        dragging_middle: bool,
        dragging_primary: bool,
    ) -> input::Pointer {
        ui.ctx().input(|input| {
            let scroll = if over_canvas {
                input.smooth_scroll_delta
            } else {
                egui::Vec2::ZERO
            };
            let zoom = if over_canvas { input.zoom_delta() } else { 1.0 };
            // A left drag belongs to the rubber band in Select; only the Pan
            // tool pans with it. Middle drag and Space always pan. `dragged_by`
            // names the widget the drag started on, so a drag the canvas owns
            // keeps panning when the pointer crosses a panel; Space needs the
            // pointer on the canvas, or holding it would pan while a panel is
            // dragged. A drag flag with no button under it is a ghost from a
            // device that went away, so the buttons have the last word.
            let panning = input::still_held(
                dragging_middle
                    || (over_canvas
                        && input.key_down(egui::Key::Space)
                        && input.pointer.any_down())
                    || (dragging_primary && self.tool_mode == ToolMode::Pan),
                input.pointer.any_down(),
            );
            input::Pointer {
                dragging: panning,
                delta: [input.pointer.delta().x, input.pointer.delta().y],
                scroll: [scroll.x, scroll.y],
                zoom,
                shift: modifiers.shift,
                ctrl: modifiers.command,
            }
        })
    }
}

/// Whether a click at `raw` lands on `target` within `tolerance`.
fn within_point(raw: [f32; 2], target: [f32; 2], tolerance: f32) -> bool {
    (raw[0] - target[0]).abs() <= tolerance && (raw[1] - target[1]).abs() <= tolerance
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_on_the_committed_figure_keeps_it() {
        let target = [20.0, 30.0];
        assert!(within_point([20.0, 30.0], target, 0.1));
        assert!(within_point([20.08, 29.94], target, 0.1));
        assert!(!within_point([20.2, 30.0], target, 0.1));
    }

    #[test]
    fn a_new_spot_starts_at_the_best_hit() {
        assert_eq!(next_pick_index(false, 2, 4), 0);
    }

    #[test]
    fn the_same_spot_advances_and_wraps() {
        assert_eq!(next_pick_index(true, 0, 3), 1);
        assert_eq!(next_pick_index(true, 2, 3), 0);
    }

    #[test]
    fn an_empty_stack_stays_at_zero() {
        assert_eq!(next_pick_index(true, 0, 0), 0);
    }

    #[test]
    fn a_cycle_is_only_the_same_spot_and_camera() {
        let camera = Camera {
            centre: [0.0, 0.0],
            scale: 10.0,
        };
        let mut cycle = PickCycle::default();
        assert!(!cycle.is_same([10.0, 10.0], camera));
        cycle.at = Some([10.0, 10.0]);
        cycle.camera = Some(camera);
        // One pixel away is the same spot; five is a new one.
        assert!(cycle.is_same([10.1, 10.0], camera));
        assert!(!cycle.is_same([10.5, 10.0], camera));
        // A pan or zoom changes what is under the point, so it starts over.
        assert!(!cycle.is_same(
            [10.1, 10.0],
            Camera {
                centre: [1.0, 0.0],
                ..camera
            }
        ));
    }
}
