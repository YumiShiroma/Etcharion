//! Canvas drawing, snapping and camera fit.

use super::*;
use crate::camera::snap_to_grid;

impl Shell {
    /// Fits the board into the area the chrome leaves free.
    /// Draws a small cross where the snapped cursor will land.
    pub(crate) fn paint_snap_marker(&self, painter: &egui::Painter, rect: egui::Rect) {
        let Some(world) = self.cursor_mm else {
            return;
        };
        let scale = self.camera.scale / self.ppp.max(0.01);
        if scale <= 0.0 {
            return;
        }
        let position = egui::pos2(
            rect.center().x + (world[0] - self.camera.centre[0]) * scale,
            rect.center().y - (world[1] - self.camera.centre[1]) * scale,
        );
        if !rect.contains(position) {
            return;
        }
        let stroke = egui::Stroke::new(1.0, self.theme.accent_line());
        let guide = egui::Stroke::new(0.5, self.theme.accent_line().gamma_multiply(0.45));
        painter.line_segment(
            [
                egui::pos2(rect.left(), position.y),
                egui::pos2(rect.right(), position.y),
            ],
            guide,
        );
        painter.line_segment(
            [
                egui::pos2(position.x, rect.top()),
                egui::pos2(position.x, rect.bottom()),
            ],
            guide,
        );
        painter.circle_stroke(position, 7.0, stroke);
        painter.circle_filled(position, 1.5, stroke.color);
        painter.line_segment(
            [
                position + egui::vec2(-14.0, 0.0),
                position + egui::vec2(-8.0, 0.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                position + egui::vec2(8.0, 0.0),
                position + egui::vec2(14.0, 0.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                position + egui::vec2(0.0, -14.0),
                position + egui::vec2(0.0, -8.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                position + egui::vec2(0.0, 8.0),
                position + egui::vec2(0.0, 14.0),
            ],
            stroke,
        );
    }

    /// Applies object and grid snapping to a world position.
    ///
    /// Object snapping wins: a vertex within ten points is a stronger signal
    /// than a grid line. Grid snapping then rounds to the configured step.
    pub(crate) fn snap_world(&self, world: [f32; 2]) -> [f32; 2] {
        if self.snap_object {
            let tolerance_mm = 10.0 / self.camera.scale.max(0.000_1);
            let point = Point::new(
                Nm::new((world[0] * 1e6) as i64),
                Nm::new((world[1] * 1e6) as i64),
            );
            let tolerance_nm = (tolerance_mm * 1e6) as i64;
            if let Some(hit) =
                self.index
                    .pick(&self.board, point, tolerance_nm, &self.visible_flags())
                && let Some(layer) = self.board.layers.get(hit.layer)
                && let Some(object) = layer.objects.get(hit.object)
            {
                let mut nearest: Option<(i128, Point)> = None;
                for vertex in layer.object_points(object) {
                    let dx = i128::from(vertex.x.get()) - i128::from(point.x.get());
                    let dy = i128::from(vertex.y.get()) - i128::from(point.y.get());
                    let distance = dx * dx + dy * dy;
                    if distance <= i128::from(tolerance_nm) * i128::from(tolerance_nm)
                        && nearest.as_ref().is_none_or(|(old, _)| distance < *old)
                    {
                        nearest = Some((distance, *vertex));
                    }
                }
                if let Some((_, vertex)) = nearest {
                    return [vertex.x.get() as f32 / 1e6, vertex.y.get() as f32 / 1e6];
                }
            }
        }
        if self.snap_grid && self.snap_step_mm > 0.0 {
            let grid = self.board.origins.grid();
            return snap_to_grid(
                world,
                [grid.x.get() as f32 / 1e6, grid.y.get() as f32 / 1e6],
                self.snap_step_mm,
            );
        }
        world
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

    /// Grid step in millimetres: the smallest 1-2-5 value that draws at least
    /// about 24 points.
    fn grid_step(scale: f32) -> f32 {
        if scale <= 0.0 {
            return 1.0;
        }
        let raw = 24.0 / scale;
        let base = 10f32.powf(raw.log10().floor());
        [1.0, 2.0, 5.0]
            .into_iter()
            .map(|multiple| base * multiple)
            .find(|step| step * scale >= 24.0)
            .unwrap_or(base * 10.0)
    }

    /// Paints the scene grid under the board, in world millimetres.
    ///
    /// The spacing follows the zoom in a 1–2–5 ladder so lines stay 40–100
    /// points apart. Every fifth line is brighter, which is what makes the grid
    /// readable without a ruler.
    pub(crate) fn paint_grid(&self, painter: &egui::Painter, rect: egui::Rect) {
        let scale = self.camera.scale / self.ppp.max(0.01);
        if scale <= 0.0 {
            return;
        }
        // A fixed 1 mm step turns into sub-pixel moiré when zoomed out: the
        // lines crawl during a pan and read as the grid sliding against the
        // board. The step follows a 1-2-5 ladder so a cell stays readable; the
        // lines are still anchored at the grid origin, not at the screen.
        let spacing = Self::grid_step(scale);

        let half_w = rect.width() * 0.5 / scale;
        let half_h = rect.height() * 0.5 / scale;
        let [cx, cy] = self.camera.centre;
        let min_x = cx - half_w;
        let max_x = cx + half_w;
        let min_y = cy - half_h;
        let max_y = cy + half_h;

        let to_screen = |x: f32, y: f32| -> egui::Pos2 {
            egui::pos2(
                rect.center().x + (x - cx) * scale,
                rect.center().y - (y - cy) * scale,
            )
        };

        let grid = self.board.origins.grid();
        let [origin_x, origin_y] = [grid.x.get() as f32 / 1e6, grid.y.get() as f32 / 1e6];
        let first_x = ((min_x - origin_x) / spacing).floor() as i64;
        let last_x = ((max_x - origin_x) / spacing).ceil() as i64;
        let first_y = ((min_y - origin_y) / spacing).floor() as i64;
        let last_y = ((max_y - origin_y) / spacing).ceil() as i64;
        if (last_x - first_x) > 4000 || (last_y - first_y) > 4000 {
            return;
        }

        let weak = egui::Color32::from_rgba_unmultiplied(126, 186, 188, 26);
        let strong = egui::Color32::from_rgba_unmultiplied(126, 186, 188, 64);
        for index in first_x..=last_x {
            let x = origin_x + index as f32 * spacing;
            let colour = if index % 5 == 0 { strong } else { weak };
            painter.line_segment(
                [to_screen(x, min_y), to_screen(x, max_y)],
                egui::Stroke::new(0.5, colour),
            );
        }
        for index in first_y..=last_y {
            let y = origin_y + index as f32 * spacing;
            let colour = if index % 5 == 0 { strong } else { weak };
            painter.line_segment(
                [to_screen(min_x, y), to_screen(max_x, y)],
                egui::Stroke::new(0.5, colour),
            );
        }

        let axis = egui::Color32::from_rgba_unmultiplied(251, 191, 36, 42);
        if min_x <= origin_x && max_x >= origin_x {
            painter.line_segment(
                [to_screen(origin_x, min_y), to_screen(origin_x, max_y)],
                egui::Stroke::new(0.8, axis),
            );
        }
        if min_y <= origin_y && max_y >= origin_y {
            painter.line_segment(
                [to_screen(min_x, origin_y), to_screen(max_x, origin_y)],
                egui::Stroke::new(0.8, axis),
            );
        }
    }

    pub(crate) fn fit(&mut self) {
        let target = self.fit_target;
        if target.width() <= 1.0 || target.height() <= 1.0 {
            self.camera.set(Camera::fit(self.bounds, self.viewport));
            self.fit_scale = self.camera.scale;
            return;
        }
        self.camera
            .set(fit_camera(self.bounds, target, self.fit_screen, self.ppp));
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
    pub(crate) fn draw_labels(&mut self, ui: &egui::Ui, rect: egui::Rect, pixels_per_point: f32) {
        let points_per_mm = self.camera.scale / pixels_per_point;
        if points_per_mm < 25.0 {
            return;
        }

        let half = [
            rect.width() * pixels_per_point * 0.5 / self.camera.scale,
            rect.height() * pixels_per_point * 0.5 / self.camera.scale,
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
        let hits = self.index.query(
            &self.board,
            min,
            max,
            &visible,
            Some(ObjectKind::Flash),
            2000,
        );

        self.labels_drawn += hits.len() as u64;
        let painter = ui.painter();
        let painter = painter.clone();
        for hit in hits {
            let Some(layer) = self.board.layers.get(hit.layer) else {
                continue;
            };
            let Some(object) = layer.objects.get(hit.object) else {
                continue;
            };
            let Some(centre) = layer.object_points(object).first() else {
                continue;
            };
            let world = [
                centre.x.get() as f32 / 1_000_000.0,
                centre.y.get() as f32 / 1_000_000.0,
            ];
            let screen = egui::pos2(
                rect.min.x + (world[0] - self.camera.centre[0]) * points_per_mm,
                rect.min.y + (self.camera.centre[1] - world[1]) * points_per_mm,
            );
            if !rect.contains(screen) {
                continue;
            }
            let [r, g, b, _] = layer_colour(layer.kind, layer.side);
            painter.text(
                screen + egui::vec2(4.0, -2.0),
                egui::Align2::LEFT_BOTTOM,
                format!("D{}", object.aperture),
                egui::FontId::monospace(9.0),
                egui::Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8),
            );
        }
    }

    pub(crate) fn refresh_overlay(&mut self) {
        let mut lines: Vec<([f32; 2], [f32; 2])> = Vec::new();

        let mut hits = self.multi_selection.clone();
        if let Some(hit) = self.selection
            && !hits.contains(&hit)
        {
            hits.push(hit);
        }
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
            let max = [
                bounds.max().x.get() as f32 / 1_000_000.0,
                bounds.max().y.get() as f32 / 1_000_000.0,
            ];
            lines.push(([min[0], min[1]], [max[0], min[1]]));
            lines.push(([max[0], min[1]], [max[0], max[1]]));
            lines.push(([max[0], max[1]], [min[0], max[1]]));
            lines.push(([min[0], max[1]], [min[0], min[1]]));
        }

        if self.measure.len() == 2 {
            lines.push((self.measure[0], self.measure[1]));
        }

        let mut renderer = self.render_state.renderer.write();
        if let Some(gpu) = renderer.callback_resources.get_mut::<BoardGpu>() {
            gpu.set_overlay(&self.render_state.device, &self.render_state.queue, &lines);
        }
    }

    /// Selects the object under a snapped world point and drops a rubber-band
    /// selection. The picker ranks copper over mask, so a pad wins over its
    /// opening.
    fn pick_at(&mut self, world: [f32; 2]) {
        let point = Point::new(
            Nm::new((world[0] * 1_000_000.0) as i64),
            Nm::new((world[1] * 1_000_000.0) as i64),
        );
        let tolerance = ((4.0 / self.camera.scale) * 1_000_000.0) as i64;
        self.selection = self
            .index
            .pick(&self.board, point, tolerance, &self.visible_flags());
        self.multi_selection.clear();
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
            if !visible.get(index).copied().unwrap_or(true) {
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
                {
                    hits.push(Hit {
                        layer: index,
                        object: object_index,
                    });
                }
            }
        }
        self.selection = hits.first().copied();
        self.multi_selection = hits;
        self.refresh_overlay();
    }

    /// Applies a scale from the slider, anchored where the user chose.
    pub(crate) fn set_zoom(&mut self, new_scale: f32) {
        let space = self.board.origins.space();
        let world = match self.layout.zoom_anchor {
            crate::layout::ZoomAnchor::Cursor => self.cursor_mm.unwrap_or(self.camera.centre),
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
                [
                    viewport[0] * 0.5
                        + (space.x.get() as f32 / 1e6 - self.camera.centre[0]) * self.camera.scale,
                    viewport[1] * 0.5
                        - (space.y.get() as f32 / 1e6 - self.camera.centre[1]) * self.camera.scale,
                ]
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
                self.select_area(start, end, rect, pixels_per_point);
            }
        }
    }

    /// Draws the four origin markers over the board.
    fn paint_origins(&self, painter: &egui::Painter, rect: egui::Rect) {
        let scale = self.camera.scale / self.ppp.max(0.01);
        if scale <= 0.0 {
            return;
        }
        let origins = &self.board.origins;
        let markers = [
            (
                OriginKind::Space,
                origins.space(),
                self.theme.accent(),
                "origin-space",
            ),
            (
                OriginKind::Grid,
                origins.grid(),
                self.theme.text_secondary(),
                "origin-grid",
            ),
            (
                OriginKind::FilmBox,
                origins.film_box(),
                self.theme.warn(),
                "origin-film-box",
            ),
            (
                OriginKind::PanelArray,
                origins.panel_array(),
                self.theme.ok(),
                "origin-panel-array",
            ),
        ];
        for (kind, point, colour, key) in markers {
            if kind != OriginKind::Space && !origins.is_set(kind) {
                continue;
            }
            let position = egui::pos2(
                rect.center().x + (point.x.get() as f32 / 1e6 - self.camera.centre[0]) * scale,
                rect.center().y - (point.y.get() as f32 / 1e6 - self.camera.centre[1]) * scale,
            );
            if !rect.contains(position) {
                continue;
            }
            match kind {
                OriginKind::Space => {
                    painter.circle_stroke(position, 6.0, egui::Stroke::new(1.2, colour));
                    painter.line_segment(
                        [
                            position + egui::vec2(-10.0, 0.0),
                            position + egui::vec2(10.0, 0.0),
                        ],
                        egui::Stroke::new(1.2, colour),
                    );
                    painter.line_segment(
                        [
                            position + egui::vec2(0.0, -10.0),
                            position + egui::vec2(0.0, 10.0),
                        ],
                        egui::Stroke::new(1.2, colour),
                    );
                }
                OriginKind::Grid => {
                    let diamond = vec![
                        position + egui::vec2(0.0, -6.0),
                        position + egui::vec2(6.0, 0.0),
                        position + egui::vec2(0.0, 6.0),
                        position + egui::vec2(-6.0, 0.0),
                    ];
                    painter.add(egui::Shape::closed_line(
                        diamond,
                        egui::Stroke::new(1.2, colour),
                    ));
                }
                OriginKind::FilmBox | OriginKind::PanelArray => {
                    let size = if kind == OriginKind::FilmBox {
                        6.0
                    } else {
                        4.0
                    };
                    painter.rect_stroke(
                        egui::Rect::from_center_size(position, egui::vec2(size * 2.0, size * 2.0)),
                        egui::CornerRadius::ZERO,
                        egui::Stroke::new(1.2, colour),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            painter.text(
                position + egui::vec2(9.0, -9.0),
                egui::Align2::LEFT_BOTTOM,
                self.localizer.tr(key),
                egui::FontId::proportional(9.0),
                colour,
            );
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

    pub(crate) fn visible_flags(&self) -> Vec<bool> {
        self.layers.iter().map(|layer| layer.visible).collect()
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
                let modifiers = ui.ctx().input(|input| input.modifiers);
                let pointer_input = ui.ctx().input(|input| {
                    let scroll = input.smooth_scroll_delta;
                    // A left drag belongs to the rubber band in Select; only the
                    // Pan tool pans with it. Middle drag and Space always pan.
                    let panning = response.dragged_by(egui::PointerButton::Middle)
                        || (input.key_down(egui::Key::Space) && input.pointer.any_down())
                        || (response.dragged_by(egui::PointerButton::Primary)
                            && self.tool_mode == ToolMode::Pan);
                    input::Pointer {
                        dragging: panning,
                        delta: [input.pointer.delta().x, input.pointer.delta().y],
                        scroll: [scroll.x, scroll.y],
                        zoom: input.zoom_delta(),
                        shift: modifiers.shift,
                        ctrl: modifiers.command,
                    }
                });
                let reaction = input::resolve(self.layout.input, pointer_input);
                if reaction.pan != [0.0, 0.0] {
                    self.camera.pan_points(reaction.pan, pixels_per_point);
                }

                if let Some(pointer) = response.hover_pos() {
                    self.cursor_mm = Some(self.snap_world(self.camera.screen_to_world(
                        [
                            (pointer.x - rect.min.x) * pixels_per_point,
                            (pointer.y - rect.min.y) * pixels_per_point,
                        ],
                        viewport,
                    )));
                    if (reaction.zoom - 1.0).abs() > 0.0001 {
                        let anchor = self.zoom_anchor(pointer, rect, pixels_per_point, viewport);
                        self.camera.zoom_at(anchor, viewport, reaction.zoom);
                    }
                }

                // The grid shares the canvas rect with the board callback. Drawing
                // it against the full window made zoom anchor at a different
                // centre, so the grid and the origin drifted against the board.
                self.paint_grid(&ui.painter_at(rect), rect);

                ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                    rect,
                    BoardPaint {
                        camera: *self.camera,
                        size_points: [rect.width(), rect.height()],
                        visible: self.visible_flags(),
                    },
                ));

                self.paint_snap_marker(&ui.painter_at(rect), rect);

                self.select_drag(ui, &response, rect, pixels_per_point);

                if self.show_labels {
                    self.draw_labels(ui, rect, pixels_per_point);
                }
                self.paint_origins(&ui.painter_at(rect), rect);
                if self.layout.show_hud {
                    self.paint_hud(&ui.painter_at(rect), rect);
                }
                if self.origins_ui.show {
                    self.datum_window(ui.ctx());
                }

                // Right button is the single pick; a left click does the same
                // when no rubber band was drawn.
                let clicked = response.secondary_clicked() || response.clicked();
                if clicked && let Some(pointer) = response.interact_pointer_pos() {
                    let anchor = [
                        (pointer.x - rect.min.x) * pixels_per_point,
                        (pointer.y - rect.min.y) * pixels_per_point,
                    ];
                    let world = self.snap_world(self.camera.screen_to_world(anchor, viewport));
                    if let Some(kind) = self.origins_ui.pending.take() {
                        self.board.origins.set(
                            kind,
                            Some(Point::new(
                                Nm::new((world[0] * 1_000_000.0) as i64),
                                Nm::new((world[1] * 1_000_000.0) as i64),
                            )),
                        );
                        self.refresh_overlay();
                        return;
                    }
                    match self.tool_mode {
                        ToolMode::Measure => {
                            if self.measure.len() >= 2 {
                                self.measure.clear();
                            }
                            self.measure.push(world);
                        }
                        ToolMode::Select => {
                            self.pick_at(world);
                        }
                        ToolMode::Pan => {}
                    }
                }
            });
    }
}
