//! Canvas drawing, snapping and camera fit.

use super::*;
use crate::view::View;

mod paint;
mod pick;

pub(crate) use pick::{Cursor, PickCycle, next_pick_index};

impl Shell {
    /// Whether the dock hid this tool.
    pub(crate) fn tool_hidden(&self, layer: &str, code: u32) -> bool {
        self.ui
            .drill
            .hidden
            .get(layer)
            .is_some_and(|codes| codes.contains(&code))
    }

    pub(crate) fn fit(&mut self) {
        let target = self.frame.fit_target;
        if !fit_ready(self.frame.bounds, target) {
            // The board is not loaded or the window is not laid out yet. A fit
            // on those numbers is a scale for nothing, and it used to stick:
            // the stage was eighty pixels wide on the first frame and the board
            // stayed a thumbnail until the window was resized.
            return;
        }
        if target.width() <= 1.0 || target.height() <= 1.0 {
            self.camera
                .set(Camera::fit(self.frame.bounds, self.frame.viewport));
        } else {
            // Scale to the stage between the panels, but centre on the canvas:
            // a shifted camera centre was the one place where the grid, the
            // markers and the board could disagree.
            let viewport = [
                target.width() * self.editors.ppp,
                target.height() * self.editors.ppp,
            ];
            self.camera.set(Camera::fit(self.frame.bounds, viewport));
        }
        self.frame.fit_scale = self.camera.scale;
    }

    /// Fits the board into the whole window, under the chrome.
    pub(crate) fn fit_window(&mut self) {
        if !fit_ready(self.frame.bounds, self.frame.fit_target) {
            return;
        }
        self.camera
            .set(Camera::fit(self.frame.bounds, self.frame.viewport));
    }

    pub(crate) fn visible_flags(&self) -> Vec<bool> {
        layer_row::visible_flags(&self.layers, self.mode)
    }

    /// Draws the board canvas and handles scene input.
    pub(crate) fn canvas(&mut self, ui: &mut egui::Ui, pixels_per_point: f32) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::TRANSPARENT))
            .show(ui, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
                self.cursor.canvas = Some(rect);
                let viewport = [
                    rect.width() * pixels_per_point,
                    rect.height() * pixels_per_point,
                ];
                self.frame.viewport = viewport;
                // A gesture only exists while its button does. A device
                // unplugged mid-drag never sends the release, so the canvas
                // drops its own half instead of holding the pointer for ever.
                self.drop_orphan_drag(ui.ctx());
                if self.view3d {
                    self.paint_3d(ui, rect, &response);
                    return;
                }
                // A pinch on a touchpad reports a drag and a scroll beside it;
                // panning with both makes the board fly away from the cursor.
                // `input::resolve` owns that rule, and the mouse/touchpad split.
                // A panel or a window over the canvas owns the wheel there: a
                // scroll in the layer list must not pan the board behind it.
                // `hovered` would not answer that: egui keeps the widget a drag
                // started on as the hovered one wherever the pointer goes, so
                // the canvas would claim the wheel over every panel. The layer
                // stack itself is the answer to "what is under the pointer".
                let over_canvas = ui.rect_contains_pointer(rect);
                let (confirm, released) = confirm_gesture(ui, over_canvas);
                // `dragged_by` reads the context; asking it inside `input`
                // would take the context lock again and deadlock on the first
                // drag.
                let dragging_middle = response.dragged_by(egui::PointerButton::Middle);
                let dragging_primary = response.dragged_by(egui::PointerButton::Primary);
                let modifiers = ui.ctx().input(|input| input.modifiers);
                let pointer_input = self.pointer_input(
                    ui,
                    modifiers,
                    over_canvas,
                    dragging_middle,
                    dragging_primary,
                );
                let reaction = input::resolve(self.layout.input, pointer_input);
                // One gesture, one effect. `Reaction` carries either a pan or a
                // zoom, never both, so the frame cannot apply a scroll beside a
                // pinch as well as the pinch.
                let zoom = match reaction {
                    input::Reaction::Zoom(factor) => Some(factor),
                    input::Reaction::Pan(delta) => {
                        self.camera.pan_points(delta, pixels_per_point);
                        None
                    }
                    input::Reaction::None => None,
                };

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
                    if let Some(factor) = zoom {
                        let anchor = self.zoom_anchor(pointer, rect, pixels_per_point, viewport);
                        self.camera.zoom_at(anchor, viewport, factor);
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
                    self.paint_hud(&ui.painter_at(rect), self.frame.fit_target);
                }
                if self.origins_ui.show {
                    self.datum_window(ui.ctx());
                }

                self.scene_click(&response, rect, pixels_per_point, confirm, released);
            });
    }

    /// Drops a canvas drag whose button is gone.
    ///
    /// egui reports the widget a drag started on as dragged until it sees the
    /// release, and a device unplugged mid-gesture never sends one. The move
    /// preview and the rubber band would stay on screen for ever, and the
    /// canvas would go on answering the wheel wherever the pointer went.
    fn drop_orphan_drag(&mut self, ctx: &egui::Context) {
        if self.cursor.move_from.is_none() && self.drag_select.is_none() {
            return;
        }
        // The release frame is the gesture's own end: `drag_stopped` is read
        // later in this same frame, by the move tool and the rubber band. Only
        // a button that vanished without a release is an orphan.
        if ctx.input(|input| input.pointer.primary_down() || input.pointer.primary_released()) {
            return;
        }
        if self.cursor.move_from.take().is_some() {
            self.cursor.move_delta = [0.0, 0.0];
        }
        self.drag_select = None;
        self.refresh_overlay();
    }
}

/// Whether this frame confirms or releases an armed command.
///
/// The confirmation of an armed command is a gesture, not a click: a touchpad
/// tap is delivered as a right-button press that may drift a few points, and
/// egui drops a press-and-move as a drag. The press confirms; a middle tap,
/// which some tap maps send instead, confirms too.
fn confirm_gesture(ui: &egui::Ui, over_canvas: bool) -> (bool, bool) {
    ui.ctx().input(|input| {
        (
            over_canvas
                && (input.pointer.button_pressed(egui::PointerButton::Secondary)
                    || input.pointer.button_clicked(egui::PointerButton::Middle)),
            input
                .pointer
                .button_released(egui::PointerButton::Secondary),
        )
    })
}

/// The smallest stage a fit is allowed to work from, in points.
const MIN_STAGE: (f32, f32) = (240.0, 160.0);

/// Whether the board and the stage are both measurable.
///
/// A window's first frames can arrive before the compositor has sized it, and a
/// board's bounds arrive with its load. Fitting on either of those produced a
/// scale for an eighty-pixel stage that nothing corrected until a resize, which
/// is why a board could open as a thumbnail.
#[must_use]
pub(crate) fn fit_ready(bounds: [f32; 4], target: egui::Rect) -> bool {
    let board = bounds[2] > bounds[0] && bounds[3] > bounds[1];
    board && target.width() >= MIN_STAGE.0 && target.height() >= MIN_STAGE.1
}

#[cfg(test)]
mod tests {
    use super::fit_ready;
    use eframe::egui;

    fn stage(width: f32, height: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, height))
    }

    #[test]
    fn a_placeholder_board_is_not_fitted() {
        assert!(!fit_ready([0.0, 0.0, 0.0, 0.0], stage(900.0, 600.0)));
        assert!(!fit_ready([10.0, 10.0, 10.0, 10.0], stage(900.0, 600.0)));
    }

    #[test]
    fn an_unlaid_window_is_not_fitted() {
        let board = [0.0, 0.0, 175.0, 98.0];
        assert!(!fit_ready(board, stage(85.0, 859.0)), "the first frame");
        assert!(!fit_ready(board, stage(900.0, 100.0)), "a collapsed stage");
        assert!(fit_ready(board, stage(900.0, 600.0)));
    }

    #[test]
    fn an_inverted_box_is_not_fitted() {
        assert!(!fit_ready([10.0, 10.0, 0.0, 0.0], stage(900.0, 600.0)));
    }
}
