//! Canvas drawing, snapping and camera fit.

use super::*;
use crate::camera::snap_to_grid;
use crate::paint::BoardPaint;
use crate::picking::toggle_hit;
use crate::view::View;
use eframe::egui_wgpu;
use etcharion_render::{CursorKind, CursorMark, GridSpec, LabelAnchor, Snap, SnapKind};

/// Pointer state: where it points and what it is attached to.
#[derive(Clone, Copy, Debug, Default)]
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
    /// Layer row being dragged in the layer table.
    pub(crate) drag_layer: Option<usize>,
    /// Layer row the dragged row would land on.
    pub(crate) drop_layer: Option<usize>,
}

/// The stack of objects under the last click.
///
/// A click on a new spot picks the best object; a click on the same spot, with
/// the same camera, goes one deeper. That is how a pad, the trace under it and
/// the mask opening are reachable without moving the pointer.
#[derive(Debug, Default)]
pub(crate) struct PickCycle {
    /// World point of the last click.
    at: Option<[f32; 2]>,
    /// Camera the click was made with.
    camera: Option<Camera>,
    /// Index of the current object in the pick order.
    index: usize,
    /// Number of candidates at that point.
    len: usize,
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
fn next_pick_index(same_spot: bool, previous: usize, len: usize) -> usize {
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
        if self.snap_object {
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
                let world = [
                    snap.point.x.get() as f32 / 1e6,
                    snap.point.y.get() as f32 / 1e6,
                ];
                return (Some(snap), world);
            }
        }
        if self.snap_grid && self.snap_step_mm > 0.0 {
            let grid = self.board.origins.grid();
            return (
                None,
                snap_to_grid(
                    world,
                    [grid.x.get() as f32 / 1e6, grid.y.get() as f32 / 1e6],
                    self.snap_step_mm,
                ),
            );
        }
        (None, world)
    }

    /// Paints the extruded board solid with a simple orbit camera.
    pub(crate) fn paint_3d(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
    ) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, self.theme.background());

        if response.dragged() {
            let delta = ui.ctx().input(|input| input.pointer.delta());
            self.orbit_yaw += delta.x * 0.01;
            self.orbit_pitch = (self.orbit_pitch - delta.y * 0.01).clamp(-1.45, 1.45);
        }
        if response.hovered() {
            let scroll = ui.ctx().input(|input| input.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.orbit_zoom = (self.orbit_zoom * 1.001_5_f32.powf(scroll)).clamp(0.2, 8.0);
            }
        }

        let artwork = self.board.artwork();
        let orbit = scene3d::Orbit {
            yaw: self.orbit_yaw,
            pitch: self.orbit_pitch,
            zoom: self.orbit_zoom,
        };
        let painted = scene3d::paint(
            &painter,
            rect,
            &self.board,
            &artwork,
            orbit,
            &self.theme,
            &self.localizer,
        );
        if !painted {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                self.localizer.tr("panel-nothing"),
                egui::FontId::proportional(13.0),
                self.theme.text_tertiary(),
            );
        }
    }

    pub(crate) fn fit(&mut self) {
        let target = self.fit_target;
        if target.width() <= 1.0 || target.height() <= 1.0 {
            self.camera.set(Camera::fit(self.bounds, self.viewport));
        } else {
            // Scale to the stage between the panels, but centre on the canvas:
            // a shifted camera centre was the one place where the grid, the
            // markers and the board could disagree.
            let viewport = [target.width() * self.ppp, target.height() * self.ppp];
            self.camera.set(Camera::fit(self.bounds, viewport));
        }
        self.fit_scale = self.camera.scale;
    }

    /// Fits the board into the whole window, under the chrome.
    pub(crate) fn fit_window(&mut self) {
        self.camera.set(Camera::fit(self.bounds, self.viewport));
    }

    /// Draws D-code labels for flashes in the viewport.
    ///
    /// Labels appear only when a millimetre is at least 25 points wide, which
    /// is the zoom where a pad actually has room for its D-code on screen. The
    /// index does the culling, so the cost scales with what is visible, not
    /// with the board.
    /// Collects the D-code labels in view for the paint callback.
    ///
    /// The text is drawn as stroke segments in the board pass; the anchors are
    /// rebuilt on every frame because the viewport query is cheap, and the
    /// callback skips the upload when the set did not change.
    fn label_anchors(&mut self) -> Vec<LabelAnchor> {
        // While a layer row is being dragged the labels cost a viewport query
        // per frame and mean nothing; the drop matters, the numbers do not.
        if self.cursor.drag_layer.is_some() {
            return Vec::new();
        }
        let scale = self.camera.scale;
        if scale / self.ppp.max(0.01) < 25.0 {
            return Vec::new();
        }

        let half = [
            self.viewport[0] * 0.5 / scale,
            self.viewport[1] * 0.5 / scale,
        ];
        let min = Point::new(
            Nm::new(((self.camera.centre[0] - half[0]) * 1_000_000.0) as i64),
            Nm::new(((self.camera.centre[1] - half[1]) * 1_000_000.0) as i64),
        );
        let max = Point::new(
            Nm::new(((self.camera.centre[0] + half[0]) * 1_000_000.0) as i64),
            Nm::new(((self.camera.centre[1] + half[1]) * 1_000_000.0) as i64),
        );

        let visible = self.visible_flags();
        let mut hits = self.index.query(
            &self.board,
            min,
            max,
            &visible,
            Some(ObjectKind::Flash),
            2000,
        );
        // A mask opening, a paste pad and the copper pad under them sit on the
        // same centre with three different D-codes. Copper is the pad the
        // technician reads, so it wins the position; the rest of the tie-break
        // keeps the result stable from frame to frame.
        hits.sort_by_key(|hit| {
            let layer = &self.board.layers[hit.layer];
            (
                layer.kind() != LayerKind::Copper,
                layer.ty.render_rank(),
                layer.objects[hit.object].aperture,
            )
        });
        self.labels_drawn += hits.len() as u64;

        // Two labels closer than a glyph box read as one smear, so a spot takes
        // one label and the neighbours give way. The threshold is in world
        // millimetres, which is a screen distance scaled by the zoom.
        let near = (18.0 / scale, 10.0 / scale);
        let mut placed: Vec<[f32; 2]> = Vec::new();
        // One code belongs to one layer, but which layer that is depends on what
        // is visible: a code shared by the copper pad and a mask opening must
        // label the pad when the mask is hidden. The owner is decided from the
        // hits of this frame, never from a map built for another view.
        let mut owner: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
        let mut anchors = Vec::with_capacity(hits.len());
        for hit in hits {
            let Some(layer) = self.board.layers.get(hit.layer) else {
                continue;
            };
            let Some(object) = layer.objects.get(hit.object) else {
                continue;
            };
            if owner
                .get(&object.aperture)
                .is_some_and(|layer| *layer != hit.layer)
            {
                continue;
            }
            let Some(centre) = layer.object_points(object).first() else {
                continue;
            };
            let world = [
                centre.x.get() as f32 / 1_000_000.0,
                centre.y.get() as f32 / 1_000_000.0,
            ];
            if placed.iter().any(|other| {
                (other[0] - world[0]).abs() < near.0 && (other[1] - world[1]).abs() < near.1
            }) {
                continue;
            }
            placed.push(world);
            owner.insert(object.aperture, hit.layer);
            let [r, g, b, _] = layer_colour(layer.kind(), layer.side);
            anchors.push(LabelAnchor {
                position: world,
                code: object.aperture,
                colour: [r, g, b, 1.0],
            });
        }
        anchors
    }

    pub(crate) fn refresh_overlay(&mut self) {
        let mut lines: Vec<([f32; 2], [f32; 2])> = Vec::new();
        // While the move tool drags, the frames follow the pointer before the
        // board is edited; the edit itself is one commit on release.
        let shift = if self.cursor.move_from.is_some() {
            self.cursor.move_delta
        } else {
            [0.0, 0.0]
        };

        let mut hits = self.multi_selection.clone();
        if let Some(hit) = self.selection
            && !hits.contains(&hit)
        {
            hits.push(hit);
        }
        // Thousands of individual frames are noise and a large upload; past a
        // limit one frame around the whole set tells the same story for less.
        const MAX_OUTLINES: usize = 2_000;
        if hits.len() > MAX_OUTLINES {
            let mut min = [f32::MAX; 2];
            let mut max = [f32::MIN; 2];
            for hit in &hits {
                let Some(layer) = self.board.layers.get(hit.layer) else {
                    continue;
                };
                let Some(object) = layer.objects.get(hit.object) else {
                    continue;
                };
                let Some(bounds) = layer.object_bounds_geometry(object) else {
                    continue;
                };
                let low = [
                    bounds.min().x.get() as f32 / 1_000_000.0,
                    bounds.min().y.get() as f32 / 1_000_000.0,
                ];
                let high = [
                    bounds.max().x.get() as f32 / 1_000_000.0,
                    bounds.max().y.get() as f32 / 1_000_000.0,
                ];
                min[0] = min[0].min(low[0]);
                min[1] = min[1].min(low[1]);
                max[0] = max[0].max(high[0]);
                max[1] = max[1].max(high[1]);
            }
            if min[0] <= max[0] {
                min[0] += shift[0];
                min[1] += shift[1];
                max[0] += shift[0];
                max[1] += shift[1];
                lines.push(([min[0], min[1]], [max[0], min[1]]));
                lines.push(([max[0], min[1]], [max[0], max[1]]));
                lines.push(([max[0], max[1]], [min[0], max[1]]));
                lines.push(([min[0], max[1]], [min[0], min[1]]));
            }
        } else {
            for hit in hits {
                let Some(layer) = self.board.layers.get(hit.layer) else {
                    continue;
                };
                let Some(object) = layer.objects.get(hit.object) else {
                    continue;
                };
                let Some(bounds) = layer.object_bounds_geometry(object) else {
                    continue;
                };
                let min = [
                    bounds.min().x.get() as f32 / 1_000_000.0,
                    bounds.min().y.get() as f32 / 1_000_000.0,
                ];
                let offset = if self.cursor.move_from.is_some() {
                    shift
                } else {
                    [0.0, 0.0]
                };
                let max = [
                    bounds.max().x.get() as f32 / 1_000_000.0 + offset[0],
                    bounds.max().y.get() as f32 / 1_000_000.0 + offset[1],
                ];
                let min = [min[0] + offset[0], min[1] + offset[1]];
                lines.push(([min[0], min[1]], [max[0], min[1]]));
                lines.push(([max[0], min[1]], [max[0], max[1]]));
                lines.push(([max[0], max[1]], [min[0], max[1]]));
                lines.push(([min[0], max[1]], [min[0], min[1]]));
            }
        }

        if self.measure.len() == 2 {
            lines.push((self.measure[0], self.measure[1]));
        }

        // An armed Add flash follows the cursor as a hatched copy of the pad.
        self.flash_preview(&mut lines);
        self.polygon_preview(&mut lines);
        self.cut_preview(&mut lines);
        // Parts sit on their sides as rectangles with a centre crosshair; the
        // View menu's "Part centroids" turns the whole set off.
        if self.layout.show_part_centroids {
            self.parts_preview(&mut lines);
            self.selected_part_preview(&mut lines);
        }

        self.overlay.lines = std::sync::Arc::new(lines);
        self.overlay.generation = self.overlay.generation.wrapping_add(1);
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
            self.filter.allows_layer(hit.layer, layer.kind()) && self.filter.allows_aperture(code)
        });
        hits
    }

    pub(crate) fn pick_at(&mut self, world: [f32; 2]) {
        let hits = self.pick_hits(world);
        let same = self.pick_cycle.is_same(world, *self.camera);
        let index = next_pick_index(same, self.pick_cycle.index, hits.len());
        self.pick_cycle.at = Some(world);
        self.pick_cycle.camera = Some(*self.camera);
        self.pick_cycle.index = index;
        self.pick_cycle.len = hits.len();
        let picked = hits.get(index).copied();
        if self.pending.is_some() {
            // A waiting command collects objects instead of replacing them:
            // the picks may sit in different corners of the board, and a second
            // click on one takes it back out. Alignment is the exception: its
            // two picks are ordered, one per layer.
            if let Some(hit) = picked {
                // A quick part is built from pads: anything else is refused
                // with the reason instead of joining the pin set.
                if self.pending == Some(Pending::QuickPart)
                    && !self
                        .board
                        .layers
                        .get(hit.layer)
                        .and_then(|row| row.objects.get(hit.object))
                        .is_some_and(|object| object.kind == ObjectKind::Flash)
                {
                    self.saved = Some(self.localizer.tr("quick-needs-flash"));
                    return;
                }
                if self.pending == Some(Pending::Align) {
                    self.align_pick(hit);
                } else {
                    toggle_hit(&mut self.selection, &mut self.multi_selection, hit);
                }
            }
        } else {
            self.selection = picked;
            self.multi_selection.clear();
            // A click on bare board clears the part highlight with the rest.
            if picked.is_none() {
                self.component_selection = None;
            }
        }
        self.refresh_overlay();
    }

    /// Selects every visible object whose bounds intersect the rubber band.
    fn select_area(&mut self, from: egui::Pos2, to: egui::Pos2, rect: egui::Rect, ppp: f32) {
        let viewport = [rect.width() * ppp, rect.height() * ppp];
        let corner = |point: egui::Pos2| {
            self.camera.screen_to_world(
                [(point.x - rect.min.x) * ppp, (point.y - rect.min.y) * ppp],
                viewport,
            )
        };
        let a = corner(from);
        let b = corner(to);
        let min_x = (a[0].min(b[0]) * 1_000_000.0) as i64;
        let max_x = (a[0].max(b[0]) * 1_000_000.0) as i64;
        let min_y = (a[1].min(b[1]) * 1_000_000.0) as i64;
        let max_y = (a[1].max(b[1]) * 1_000_000.0) as i64;

        let visible = self.visible_flags();
        let mut hits = Vec::new();
        for (index, layer) in self.board.layers.iter().enumerate() {
            if !visible.get(index).copied().unwrap_or(true)
                || !self.filter.allows_layer(index, layer.kind())
            {
                continue;
            }
            for (object_index, object) in layer.objects.iter().enumerate() {
                let Some(bounds) = layer.object_bounds_geometry(object) else {
                    continue;
                };
                if bounds.max().x.get() >= min_x
                    && bounds.min().x.get() <= max_x
                    && bounds.max().y.get() >= min_y
                    && bounds.min().y.get() <= max_y
                    && self.filter.allows_aperture(object.aperture)
                {
                    hits.push(Hit {
                        layer: index,
                        object: object_index,
                    });
                }
            }
        }
        // Best first: a copper pad owns the inspector, not an alphabetical
        // mask layer that happens to come first in the board.
        hits.sort_by_key(|hit| self.index.rank(&self.board, *hit));
        self.pick_cycle = PickCycle::default();
        if self.pending.is_some() {
            // A rubber band adds its area to what the command already holds.
            for hit in hits {
                if self.selection != Some(hit)
                    && !self.multi_selection.contains(&hit)
                    && let Some(previous) = self.selection.replace(hit)
                {
                    self.multi_selection.push(previous);
                }
            }
        } else {
            self.selection = hits.first().copied();
            self.multi_selection = hits;
        }
        self.refresh_overlay();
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
            && self.component_selection.is_none()
        {
            return;
        }
        self.selection = None;
        self.multi_selection.clear();
        self.component_selection = None;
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
        let hits = self
            .index
            .pick_all(&self.board, point, tolerance, &self.visible_flags());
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
        let space = self.board.origins.space();
        let world = match self.layout.zoom_anchor {
            crate::layout::ZoomAnchor::Cursor => self.cursor.world.unwrap_or(self.camera.centre),
            crate::layout::ZoomAnchor::Centre => self.camera.centre,
            crate::layout::ZoomAnchor::Origin => {
                [space.x.get() as f32 / 1e6, space.y.get() as f32 / 1e6]
            }
        };
        self.camera
            .zoom_to_scale_about(world, self.viewport, new_scale);
    }

    /// Screen position a zoom keeps fixed.
    fn zoom_anchor(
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
                let space = self.board.origins.space();
                let view = View::new(*self.camera, rect, pixels_per_point);
                view.pixels([space.x.get() as f32 / 1e6, space.y.get() as f32 / 1e6])
            }
        }
    }

    /// Draws and applies the rubber-band selection for the Select tool.
    fn select_drag(
        &mut self,
        ui: &mut egui::Ui,
        response: &egui::Response,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        if self.tool_mode == ToolMode::Select {
            if response.drag_started_by(egui::PointerButton::Primary) {
                self.drag_select = response.interact_pointer_pos();
            }
            if let (Some(start), Some(now)) = (self.drag_select, response.interact_pointer_pos()) {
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
                    self.select_area(start, end, rect, pixels_per_point);
                }
            }
        }
    }

    /// Camera numbers, for diagnosing a view that does not line up.
    fn paint_hud(&self, painter: &egui::Painter, rect: egui::Rect) {
        let space = self.board.origins.space();
        let grid = self.board.origins.grid();
        let hud = egui::Rect::from_min_size(
            egui::pos2(rect.center().x - 165.0, rect.top() + 118.0),
            egui::vec2(330.0, 76.0),
        );
        painter.rect_filled(hud, 4.0, egui::Color32::from_black_alpha(200));
        painter.rect_stroke(
            hud,
            4.0,
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
        let text = format!(
            "camera {:.3}, {:.3}  scale {:.4}  ppp {:.2}
origin {:.3}, {:.3}  grid {:.3}, {:.3}
viewport {:.0} x {:.0}",
            self.camera.centre[0],
            self.camera.centre[1],
            self.camera.scale,
            self.ppp,
            space.x.get() as f32 / 1e6,
            space.y.get() as f32 / 1e6,
            grid.x.get() as f32 / 1e6,
            grid.y.get() as f32 / 1e6,
            self.viewport[0],
            self.viewport[1],
        );
        painter.text(
            hud.left_top() + egui::vec2(8.0, 6.0),
            egui::Align2::LEFT_TOP,
            text,
            egui::FontId::monospace(10.0),
            self.theme.text_secondary(),
        );
    }

    /// Records the board callback for this canvas rectangle.
    ///
    /// The callback carries the grid and space origin too: they are drawn in
    /// the same wgpu pass as the board, so they cannot lag a frame behind it.
    fn paint_board(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let grid = self.board.origins.grid();
        let space = self.board.origins.space();
        let [r, g, b, a] = self.theme.accent_line().to_array();
        let labels = if self.show_labels {
            self.label_anchors()
        } else {
            Vec::new()
        };
        let cursor = self.cursor.world.map(|point| CursorMark {
            point,
            kind: match self.cursor.snap.map(|snap| snap.kind) {
                Some(SnapKind::Vertex) => CursorKind::Vertex,
                Some(SnapKind::Edge) => CursorKind::Edge,
                None if self.snap_grid && self.snap_step_mm > 0.0 => CursorKind::Grid,
                None => CursorKind::Free,
            },
            colour: [
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                f32::from(a) / 255.0,
            ],
            pixels_per_point: self.ppp,
        });
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(
            rect,
            BoardPaint {
                camera: *self.camera,
                size_points: [rect.width(), rect.height()],
                visible: self.visible_flags(),
                grid: GridSpec {
                    origin: [grid.x.get() as f32 / 1e6, grid.y.get() as f32 / 1e6],
                    space: [space.x.get() as f32 / 1e6, space.y.get() as f32 / 1e6],
                    step: self.snap_step_mm,
                    show: true,
                },
                cursor,
                overlay: self.overlay.clone(),
                overlay_px: self.layout.selection_px,
                labels,
                under: self.layout.compositing == crate::layout::Compositing::Under,
                pending_gpu: std::sync::Arc::clone(&self.pending_gpu),
            },
        ));
        // The selected part's fill is painted over the board with the UI
        // painter: the board pass carries lines, not translucent areas.
        self.paint_part_fill(&ui.painter_at(rect), rect, self.ppp);
        self.paint_finding_marks(&ui.painter_at(rect), rect, self.ppp);
        self.paint_trace_preview(&ui.painter_at(rect), rect, self.ppp);
        self.paint_view_labels(&ui.painter_at(rect), rect, self.ppp);
    }

    pub(crate) fn visible_flags(&self) -> Vec<bool> {
        self.layers.iter().map(|layer| layer.visible).collect()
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
    fn move_tool(&mut self, response: &egui::Response, rect: egui::Rect, ppp: f32) {
        if !self.cursor.move_mode {
            return;
        }
        let world_at =
            |shell: &Self, point: egui::Pos2| View::new(*shell.camera, rect, ppp).world(point);
        if response.drag_started_by(egui::PointerButton::Primary) {
            let Some(press) = response.interact_pointer_pos() else {
                return;
            };
            let from = world_at(self, press);
            if !self.over_selection(from) {
                // Off the selection: the drag belongs to the rubber band.
                return;
            }
            self.cursor.move_from = Some(from);
            self.cursor.move_delta = [0.0, 0.0];
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some(now) = response.interact_pointer_pos().map(|p| world_at(self, p))
            && let Some(from) = self.cursor.move_from
        {
            self.cursor.move_delta = [now[0] - from[0], now[1] - from[1]];
            self.refresh_overlay();
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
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

    /// Draws the board canvas and handles scene input.
    pub(crate) fn canvas(&mut self, ui: &mut egui::Ui, pixels_per_point: f32) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::TRANSPARENT))
            .show(ui, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
                let viewport = [
                    rect.width() * pixels_per_point,
                    rect.height() * pixels_per_point,
                ];
                self.viewport = viewport;
                if self.view3d {
                    self.paint_3d(ui, rect, &response);
                    return;
                }
                // A pinch on a touchpad reports a drag and a scroll beside it;
                // panning with both makes the board fly away from the cursor.
                // `input::resolve` owns that rule, and the mouse/touchpad split.
                // A panel or a window over the canvas owns the wheel there: a
                // scroll in the layer list must not pan the board behind it.
                let over_canvas = response.hovered();
                // The confirmation of an armed command is a gesture, not a
                // click: a touchpad tap is delivered as a right-button press
                // that may drift a few points, and egui drops a press-and-move
                // as a drag. The press confirms; a middle tap, which some tap
                // maps send instead, confirms too.
                let (confirm, released) = ui.ctx().input(|input| {
                    (
                        over_canvas
                            && (input.pointer.button_pressed(egui::PointerButton::Secondary)
                                || input.pointer.button_clicked(egui::PointerButton::Middle)),
                        input
                            .pointer
                            .button_released(egui::PointerButton::Secondary),
                    )
                });
                // `dragged_by` reads the context; asking it inside `input`
                // would take the context lock again and deadlock on the first
                // drag.
                let dragging_middle = response.dragged_by(egui::PointerButton::Middle);
                let dragging_primary = response.dragged_by(egui::PointerButton::Primary);
                let modifiers = ui.ctx().input(|input| input.modifiers);
                let pointer_input = ui.ctx().input(|input| {
                    let scroll = if over_canvas {
                        input.smooth_scroll_delta
                    } else {
                        egui::Vec2::ZERO
                    };
                    let zoom = if over_canvas { input.zoom_delta() } else { 1.0 };
                    // A left drag belongs to the rubber band in Select; only the
                    // Pan tool pans with it. Middle drag and Space always pan.
                    let panning = over_canvas
                        && (dragging_middle
                            || (input.key_down(egui::Key::Space) && input.pointer.any_down())
                            || (dragging_primary && self.tool_mode == ToolMode::Pan));
                    input::Pointer {
                        dragging: panning,
                        delta: [input.pointer.delta().x, input.pointer.delta().y],
                        scroll: [scroll.x, scroll.y],
                        zoom,
                        shift: modifiers.shift,
                        ctrl: modifiers.command,
                    }
                });
                let reaction = input::resolve(self.layout.input, pointer_input);
                if reaction.pan != [0.0, 0.0] {
                    self.camera.pan_points(reaction.pan, pixels_per_point);
                }

                if over_canvas && let Some(pointer) = response.hover_pos() {
                    let view = View::new(*self.camera, rect, pixels_per_point);
                    let raw = view.world(pointer);
                    let (snap, world) = self.snap_point(raw);
                    self.cursor.raw = Some(raw);
                    self.cursor.world = Some(world);
                    self.cursor.snap = snap;
                    // The placement preview follows the snapped point; rebuild
                    // it only when that point changes.
                    if (self.ui.flash.armed() || self.polygon_armed())
                        && self.ui.flash.preview != Some(world)
                    {
                        self.ui.flash.preview = Some(world);
                        self.refresh_overlay();
                    }
                    if (reaction.zoom - 1.0).abs() > 0.0001 {
                        let anchor = self.zoom_anchor(pointer, rect, pixels_per_point, viewport);
                        self.camera.zoom_at(anchor, viewport, reaction.zoom);
                    }
                }

                self.move_tool(&response, rect, pixels_per_point);

                if self.cursor.move_mode && over_canvas {
                    // Grabbing while dragging, Move over the selection, and the
                    // plain pointer elsewhere: there a drag selects instead.
                    if self.cursor.move_from.is_some() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    } else if self.cursor.raw.is_some_and(|raw| self.over_selection(raw)) {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
                    }
                }

                self.paint_board(ui, rect);

                // A drag that is not moving the selection draws the rubber band,
                // so the move tool and box selection share the left button.
                if self.cursor.move_from.is_none() {
                    self.select_drag(ui, &response, rect, pixels_per_point);
                }

                if self.layout.show_hud {
                    self.paint_hud(&ui.painter_at(rect), rect);
                }
                if self.origins_ui.show {
                    self.datum_window(ui.ctx());
                }

                self.scene_click(&response, rect, pixels_per_point, confirm, released);
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
