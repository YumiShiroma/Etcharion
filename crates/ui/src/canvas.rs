//! Canvas drawing, snapping and camera fit.

use super::*;
use crate::view::View;

mod origin_marks;
mod paint;
mod pick;

pub(crate) use pick::{Cursor, PickCycle, next_pick_index};

/// A press on the board takes the keyboard back from a field.
///
/// egui reports "a widget wants the keyboard" for as long as any text field
/// holds focus, and that suppresses every shortcut: after one click into the
/// recipe field in Stencil no key worked anywhere until another widget was
/// clicked. The board is where the operator works, so a press there wins.
fn surrender_typing_focus(ui: &egui::Ui, over_canvas: bool) {
    if !over_canvas || !ui.input(|input| input.pointer.primary_pressed()) {
        return;
    }
    if let Some(focused) = ui.ctx().memory(|memory| memory.focused()) {
        ui.ctx()
            .memory_mut(|memory| memory.surrender_focus(focused));
    }
}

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
        if !self
            .frame
            .request_fit(FitRequest::Stage, self.frame.scene_worker.busy())
        {
            return;
        }
        self.fit_stage_now();
    }

    /// Fits the board into the whole window, under the chrome.
    pub(crate) fn fit_window(&mut self) {
        if !self
            .frame
            .request_fit(FitRequest::Window, self.frame.scene_worker.busy())
        {
            return;
        }
        self.fit_window_now();
    }

    /// Bounds of the layers the stack shows, so hidden artwork cannot frame.
    fn fit_bounds(&self) -> [f32; 4] {
        let visible = self.visible_flags();
        self.scene
            .visible_bounds(&visible)
            .unwrap_or(self.frame.bounds)
    }

    /// Applies the queued fit once the scene worker has installed fresh bounds.
    pub(crate) fn apply_pending_fit(&mut self, target: egui::Rect) {
        let bounds = self.fit_bounds();
        let Some(request) =
            self.frame
                .take_ready_fit(self.frame.scene_worker.busy(), bounds, target)
        else {
            return;
        };
        match request {
            FitRequest::Stage => self.fit_stage_now(),
            FitRequest::Window => self.fit_window_now(),
        }
    }

    /// Fits the free stage on the bounds currently installed.
    fn fit_stage_now(&mut self) {
        let target = self.frame.fit_target;
        let bounds = self.fit_bounds();
        if !fit_ready(bounds, target) {
            // The board is not loaded or the window is not laid out yet. A fit
            // on those numbers is a scale for nothing, and it used to stick:
            // the stage was eighty pixels wide on the first frame and the board
            // stayed a thumbnail until the window was resized.
            return;
        }
        // The canvas is the content rectangle: the panels, the ribbon and the
        // strip are painted over it, not laid out beside it.
        let Some(canvas) = self.frame.last_screen else {
            return;
        };
        // A stage that is a placeholder rather than a rectangle fits the whole
        // window, as it always did.
        let target = if target.width() <= 1.0 || target.height() <= 1.0 {
            canvas
        } else {
            target
        };
        let (centre, scale) = camera_after_fit(bounds, canvas, target, self.editors.ppp);
        self.camera.set(Camera { centre, scale });
        self.frame.fit_scale = self.camera.scale;
    }

    /// Fits the whole window on the bounds currently installed.
    fn fit_window_now(&mut self) {
        let bounds = self.fit_bounds();
        if !fit_ready(bounds, self.frame.fit_target) {
            return;
        }
        let Some(canvas) = self.frame.last_screen else {
            return;
        };
        let (centre, scale) = camera_after_fit(bounds, canvas, canvas, self.editors.ppp);
        self.camera.set(Camera { centre, scale });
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
                surrender_typing_focus(ui, over_canvas);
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
                    // A measurement with its first point placed follows the
                    // pointer: the dashed preview ends where the next click
                    // would land, so it is rebuilt with the snapped point.
                    if self.armed() == Some(Armed::Measure) && self.measure.len() == 1 {
                        self.refresh_overlay();
                    }
                    // A Move/Copy placement preview follows the snapped point.
                    if self.ui.move_copy.place_ready() && self.ui.move_copy.preview != Some(world) {
                        self.ui.move_copy.preview = Some(world);
                        self.refresh_overlay();
                    }
                    if let Some(factor) = zoom {
                        let anchor = self.zoom_anchor(pointer, rect, pixels_per_point, viewport);
                        self.camera.zoom_at(anchor, viewport, factor);
                    }
                }

                // The armed tool names the pointer: one table for a pick, a cut,
                // a measure, a placement, a move and a panel's tab tool.
                let dragging_move = self.ui.move_copy.place_ready();
                if (over_canvas || dragging_move)
                    && let Some(icon) = crate::armed::cursor(self.armed(), dragging_move)
                {
                    ui.ctx().set_cursor_icon(icon);
                }

                self.paint_board(ui, rect);

                self.panel_gestures(ui, &response, rect, pixels_per_point);

                if crate::allowed_in_build(crate::dev_build(), self.layout.show_hud) {
                    self.paint_hud(&ui.painter_at(rect), self.frame.fit_target);
                }
                if self.origins_ui.show {
                    self.datum_window(ui.ctx());
                }

                self.scene_click(&response, rect, pixels_per_point, confirm, released);
            });
    }

    /// The panel tools' own gestures: a tab drag and the band.
    ///
    /// A tab drag is not a board edit: it moves an entry in the specification
    /// and draws its own overlay. While it owns the pointer the rubber band
    /// stays out of the way, and with no tool armed it is the usual selection
    /// box.
    fn panel_gestures(
        &mut self,
        ui: &mut egui::Ui,
        response: &egui::Response,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        self.drag_tab(response, rect, pixels_per_point);
        if !self.transform_owns_click() && !self.ui.tab.dragging() {
            self.select_drag(ui, response, rect, pixels_per_point);
        }
    }

    /// Drops a canvas drag whose button is gone.
    ///
    /// egui reports the widget a drag started on as dragged until it sees the
    /// release, and a device unplugged mid-gesture never sends one. The move
    /// preview and the rubber band would stay on screen for ever, and the
    /// canvas would go on answering the wheel wherever the pointer went.
    fn drop_orphan_drag(&mut self, ctx: &egui::Context) {
        if self.drag_select.is_none() {
            return;
        }
        // The release frame is the gesture's own end: `drag_stopped` is read
        // later in this same frame, by the rubber band. Only a button that
        // vanished without a release is an orphan.
        if ctx.input(|input| input.pointer.primary_down() || input.pointer.primary_released()) {
            return;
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

/// The camera a fit produces, in world millimetres and pixels per millimetre.
///
/// The scale comes from the target, but the transform is drawn around the
/// canvas centre, and the stage between the panels is not centred on it. A fit
/// that only sets the scale leaves the board where the canvas centre puts it,
/// which is why part of it slid under the ribbon and the side panels. The
/// centre therefore carries that canvas-to-target offset, in world
/// millimetres, with the y axis flipped the way `Camera::screen_to_world`
/// reads it.
#[must_use]
pub(crate) fn camera_after_fit(
    bounds: [f32; 4],
    canvas: egui::Rect,
    target: egui::Rect,
    ppp: f32,
) -> ([f32; 2], f32) {
    let viewport = [target.width() * ppp, target.height() * ppp];
    let fitted = Camera::fit(bounds, viewport);
    // `Camera::scale` is pixels per millimetre and the rectangles are in
    // points, so the offset lands in world millimetres through points per mm.
    let points_per_mm = fitted.scale / ppp.max(0.01);
    let delta = canvas.center() - target.center();
    (
        [
            fitted.centre[0] + delta.x / points_per_mm,
            fitted.centre[1] - delta.y / points_per_mm,
        ],
        fitted.scale,
    )
}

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

impl Shell {
    /// Moves the cursor to the middle of the board.
    ///
    /// The point is already in view when the board is fitted: then only the
    /// pointer moves, and the view the owner arranged stays as it is. A centre
    /// off screen - a zoomed view, or a pan - recentres the camera first and
    /// the pointer joins it in the middle. The request may use the pointer
    /// helper even with the Input setting off: the key press is the operator
    /// asking for the move itself, while a typed coordinate follows the
    /// setting.
    pub(crate) fn centre_cursor(&mut self, ctx: &egui::Context) {
        let Some(target) = self.geometry_centre() else {
            self.saved = Some(self.localizer.tr("centre-no-geometry").to_owned());
            return;
        };
        let Some(rect) = self.cursor.canvas else {
            return;
        };
        let (camera, at) = centre_aim(*self.camera, rect, self.editors.ppp, target);
        self.camera.set(camera);
        self.cursor.warp.arm();
        self.cursor.warp.begin_edit();
        if self.cursor.warp.request_with_helper([at.x, at.y]) {
            ctx.request_repaint();
        }
        self.refresh_overlay();
        ctx.request_repaint();
    }

    /// The middle of the outline, or of the layers the stack shows.
    ///
    /// The outline is the board, or the panel when one is built: it is the
    /// edge the diagonals of the job cross at. Without an outline the visible
    /// layers answer instead, hidden ones left out so a reference drawing far
    /// from the board cannot move the centre.
    fn geometry_centre(&self) -> Option<[f32; 2]> {
        geometry_centre(&self.board, &self.layers)
    }
}

/// The middle of the outline, falling back to the visible layers.
fn geometry_centre(board: &etcharion_model::Board, rows: &[LayerRow]) -> Option<[f32; 2]> {
    let outline = board
        .layers
        .iter()
        .filter(|layer| layer.kind() == etcharion_model::LayerKind::Outline)
        .filter_map(etcharion_model::Layer::bounds)
        .reduce(|acc, bounds| acc.union(&bounds));
    let visible = || {
        board
            .layers
            .iter()
            .enumerate()
            .filter(|(index, _)| rows.get(*index).is_none_or(|row| row.visible))
            .filter_map(|(_, layer)| layer.bounds())
            .reduce(|acc, bounds| acc.union(&bounds))
    };
    let bounds = outline.or_else(visible)?;
    let centre = bounds.centre();
    Some([centre.x.to_mm() as f32, centre.y.to_mm() as f32])
}

/// Where the cursor goes for the centre command, and where the camera stands.
///
/// A centre already on the canvas leaves the camera alone, so a fitted board
/// does not slide; only the aim point moves. A centre off the canvas recentres
/// the view and puts the aim point in its middle.
fn centre_aim(
    camera: etcharion_render::Camera,
    rect: egui::Rect,
    ppp: f32,
    target: [f32; 2],
) -> (etcharion_render::Camera, egui::Pos2) {
    let aim = View::new(camera, rect, ppp).screen(target);
    if rect.contains(aim) {
        return (camera, aim);
    }
    let recentred = etcharion_render::Camera {
        centre: target,
        ..camera
    };
    (recentred, rect.center())
}

#[cfg(test)]
mod tests {
    use super::{camera_after_fit, centre_aim, fit_ready, geometry_centre};
    use crate::view::View;
    use eframe::egui;
    use etcharion_render::Camera;

    fn stage(width: f32, height: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, height))
    }

    /// Where a world point lands, in points, for a camera and a canvas.
    ///
    /// Mirrors the transform the grid, the markers and the board share: the
    /// canvas centre, the camera centre in millimetres, and the y flip.
    fn screen(centre: [f32; 2], scale: f32, canvas: egui::Rect, world: [f32; 2]) -> egui::Pos2 {
        egui::pos2(
            canvas.center().x + (world[0] - centre[0]) * scale,
            canvas.center().y - (world[1] - centre[1]) * scale,
        )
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

    #[test]
    fn a_fit_lands_in_the_stage_and_not_on_the_canvas() {
        let bounds = [0.0, 0.0, 100.0, 50.0];
        let canvas = stage(640.0, 400.0);
        // The stage the ribbon and the left panel leave: inset 60 points on
        // the left and 100 on the top, so its centre is right and below the
        // canvas centre.
        let target = egui::Rect::from_min_max(canvas.min + egui::vec2(60.0, 100.0), canvas.max);
        let (centre, scale) = camera_after_fit(bounds, canvas, target, 1.0);

        // The fitted scale keeps the board's rotation-free box in the stage.
        let corners = [
            screen(centre, scale, canvas, [bounds[0], bounds[1]]),
            screen(centre, scale, canvas, [bounds[2], bounds[1]]),
            screen(centre, scale, canvas, [bounds[0], bounds[3]]),
            screen(centre, scale, canvas, [bounds[2], bounds[3]]),
        ];
        for corner in corners {
            assert!(
                target.contains(corner),
                "{corner:?} is not inside the stage {target:?}"
            );
        }
        // The fit leaves an eight per cent margin, so the board fills the
        // stage up to it rather than sliding under the chrome: the gaps on
        // two opposite edges are equal and as small as the margin allows.
        let left = corners[0].x - target.min.x;
        let right = target.max.x - corners[1].x;
        assert!(
            (left - right).abs() < 0.01,
            "centred: {left} against {right}"
        );
        assert!(
            left <= 0.05 * target.width(),
            "the left gap {left} is the fit margin, not the panel"
        );

        // The same fit around the canvas centre puts the board under the top
        // bar, which is the defect this shift removes.
        let unfitted = Camera::fit(bounds, [target.width(), target.height()]);
        let top_left = screen(
            unfitted.centre,
            unfitted.scale,
            canvas,
            [bounds[0], bounds[3]],
        );
        assert!(
            !target.contains(top_left),
            "{top_left:?} already fits; the test proves nothing"
        );
    }

    #[test]
    fn a_fit_on_the_whole_canvas_is_the_plain_fit() {
        let bounds = [3.0, 7.0, 120.0, 60.0];
        let canvas = stage(900.0, 600.0);
        let plain = Camera::fit(bounds, [900.0 * 2.0, 600.0 * 2.0]);
        let (centre, scale) = camera_after_fit(bounds, canvas, canvas, 2.0);
        assert_eq!(centre, plain.centre);
        assert_eq!(scale, plain.scale);
    }

    #[test]
    fn without_an_outline_the_centre_leaves_out_a_hidden_layer() {
        use etcharion_model::{Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};
        let mut board = etcharion_model::Board::default();
        let mut near = Layer::new("near", LayerKind::Copper, LayerSide::Top);
        near.add_object(
            ObjectKind::Trace,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(10_000_000), Nm::new(0)),
            ],
            &[],
        );
        let mut far = Layer::new("far", LayerKind::Mechanical, LayerSide::None);
        far.add_object(
            ObjectKind::Trace,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(100_000_000), Nm::new(0)),
            ],
            &[],
        );
        board.push(near);
        board.push(far);
        let rows = crate::widgets::layer_rows(&board, &[true, false]);
        let centre = geometry_centre(&board, &rows).expect("the visible trace has a centre");
        assert!((centre[0] - 5.0).abs() < 0.001, "the hidden layer moved it");
        assert!((centre[1] - 0.0).abs() < 0.001);
    }

    #[test]
    fn the_outline_is_the_board_centre_even_with_a_wider_trace() {
        use etcharion_model::{Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};
        let mut board = etcharion_model::Board::default();
        let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
        let ring = [
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(0), Nm::new(100_000_000)),
            Point::new(Nm::new(200_000_000), Nm::new(100_000_000)),
            Point::new(Nm::new(200_000_000), Nm::new(0)),
        ];
        outline.add_object(ObjectKind::Trace, 0, Nm::ZERO, &ring, &[]);
        let mut copper = Layer::new("Top", LayerKind::Copper, LayerSide::Top);
        copper.add_object(
            ObjectKind::Trace,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(300_000_000), Nm::new(0)),
            ],
            &[],
        );
        board.push(outline);
        board.push(copper);
        let rows = crate::widgets::layer_rows(&board, &[true, true]);
        let centre = geometry_centre(&board, &rows).expect("the outline has a centre");
        assert!(
            (centre[0] - 100.0).abs() < 0.001,
            "a trace moved the centre"
        );
        assert!((centre[1] - 50.0).abs() < 0.001);
    }

    #[test]
    fn a_visible_centre_moves_only_the_cursor() {
        let rect = stage(800.0, 600.0);
        let camera = Camera {
            centre: [50.0, 50.0],
            scale: 4.0,
        };
        let target = [60.0, 40.0];
        let (after, aim) = centre_aim(camera, rect, 1.0, target);
        assert_eq!(after.centre, camera.centre, "the view stood still");
        assert_eq!(aim, View::new(camera, rect, 1.0).screen(target));
        assert!(rect.contains(aim));
    }

    #[test]
    fn an_off_screen_centre_recentres_and_aims_at_the_middle() {
        let rect = stage(800.0, 600.0);
        let camera = Camera {
            centre: [0.0, 0.0],
            scale: 4.0,
        };
        let (after, aim) = centre_aim(camera, rect, 1.0, [500.0, 400.0]);
        assert_eq!(after.centre, [500.0, 400.0]);
        assert_eq!(aim, rect.center());
    }

    #[test]
    fn an_empty_board_has_no_centre() {
        let board = etcharion_model::Board::default();
        assert_eq!(geometry_centre(&board, &[]), None);
    }

    fn wait_worker<T: Send + 'static>(worker: &mut crate::refresh::Worker<T>) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while worker.busy() && std::time::Instant::now() < deadline {
            let _ = worker.poll();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(!worker.busy(), "the stub worker did not answer");
    }

    #[test]
    fn a_fit_requested_while_the_scene_worker_is_busy_waits_for_the_new_bounds() {
        use crate::refresh::Worker;
        use crate::shared::SharedBoard;
        use crate::shell_state::{FitRequest, FrameState};

        for request in [FitRequest::Stage, FitRequest::Window] {
            let mut frame = FrameState {
                pending_fit: None,
                bounds: [0.0, 0.0, 100.0, 50.0],
                ..FrameState::default()
            };
            let canvas = stage(900.0, 600.0);
            let mut worker: Worker<u8> = Worker::default();
            worker
                .start(
                    "fit-race",
                    SharedBoard::new(etcharion_model::Board::new()).key(),
                    |_| {
                        std::thread::sleep(std::time::Duration::from_millis(30));
                        Ok(1)
                    },
                )
                .expect("the stub worker starts");
            assert!(worker.busy());
            assert!(
                !frame.request_fit(request, worker.busy()),
                "a busy worker must queue {request:?}"
            );
            assert_eq!(frame.pending_fit, Some(request));
            assert_eq!(
                frame.take_ready_fit(worker.busy(), frame.bounds, canvas),
                None,
                "the old bounds must not be fitted while the worker runs"
            );

            wait_worker(&mut worker);
            // The rotated board's bounds arrive with the new geometry.
            frame.bounds = [-50.0, 0.0, 0.0, 100.0];
            let ready = frame
                .take_ready_fit(worker.busy(), frame.bounds, canvas)
                .expect("the queued fit runs once the worker is done");
            assert_eq!(ready, request);
            assert_eq!(frame.pending_fit, None);
            let (centre, _) = camera_after_fit(frame.bounds, canvas, canvas, 1.0);
            assert!((centre[0] + 25.0).abs() < 0.001, "centre {centre:?}");
            assert!((centre[1] - 50.0).abs() < 0.001, "centre {centre:?}");
            let (old, _) = camera_after_fit([0.0, 0.0, 100.0, 50.0], canvas, canvas, 1.0);
            assert!(
                (centre[0] - old[0]).abs() > 5.0,
                "the fit used the old bounds"
            );
        }
    }

    #[test]
    fn a_fit_after_the_worker_is_done_is_immediate() {
        use crate::refresh::Worker;
        use crate::shell_state::{FitRequest, FrameState};

        let mut frame = FrameState {
            pending_fit: None,
            bounds: [-50.0, 0.0, 0.0, 100.0],
            ..FrameState::default()
        };
        let canvas = stage(900.0, 600.0);
        let worker: Worker<u8> = Worker::default();
        assert!(!worker.busy());
        for request in [FitRequest::Stage, FitRequest::Window] {
            assert!(
                frame.request_fit(request, worker.busy()),
                "{request:?} runs now when the worker is idle"
            );
            assert_eq!(frame.pending_fit, None, "{request:?} left a queued fit");
            let (centre, _) = camera_after_fit(frame.bounds, canvas, canvas, 1.0);
            assert!((centre[0] + 25.0).abs() < 0.001, "centre {centre:?}");
            assert!((centre[1] - 50.0).abs() < 0.001, "centre {centre:?}");
            assert_eq!(
                frame.take_ready_fit(worker.busy(), frame.bounds, canvas),
                None
            );
        }
    }
}
