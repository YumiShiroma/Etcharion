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
        painter.circle_stroke(position, 4.0, stroke);
        painter.line_segment(
            [
                position + egui::vec2(-8.0, 0.0),
                position + egui::vec2(-4.0, 0.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                position + egui::vec2(4.0, 0.0),
                position + egui::vec2(8.0, 0.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                position + egui::vec2(0.0, -8.0),
                position + egui::vec2(0.0, -4.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                position + egui::vec2(0.0, 4.0),
                position + egui::vec2(0.0, 8.0),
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
            return snap_to_grid(world, self.origin_mm, self.snap_step_mm);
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

    /// Fills the board interior so the grid does not show through it.
    ///
    /// One `Mesh`, not one shape per triangle: a complex outline can triangulate
    /// into thousands of pieces, and each `Shape` would be its own draw.
    pub(crate) fn paint_substrate(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        triangles: &[[[f32; 2]; 3]],
    ) {
        let scale = self.camera.scale / self.ppp.max(0.01);
        if scale <= 0.0 || triangles.is_empty() {
            return;
        }
        let [cx, cy] = self.camera.centre;
        let colour = self.theme.substrate();
        let mut mesh = egui::Mesh::default();
        for triangle in triangles {
            let base = mesh.vertices.len() as u32;
            for point in triangle {
                mesh.colored_vertex(
                    egui::pos2(
                        rect.center().x + (point[0] - cx) * scale,
                        rect.center().y - (point[1] - cy) * scale,
                    ),
                    colour,
                );
            }
            mesh.add_triangle(base, base + 1, base + 2);
        }
        painter.add(egui::Shape::mesh(mesh));
    }

    /// Paints the scene grid under the board, in world millimetres.
    ///
    /// The spacing follows the zoom in a 1–2–5 ladder so lines stay 40–100
    /// points apart. Every fifth line is brighter, which is what makes the grid
    /// readable without a ruler.
    pub(crate) fn paint_grid(&mut self, painter: &egui::Painter, rect: egui::Rect) {
        let scale = self.camera.scale / self.ppp.max(0.01);
        if scale <= 0.0 {
            return;
        }
        // The grid is world geometry, not a screen-space aid: one fixed 1 mm
        // step. Zooming reveals more or fewer lines instead of changing the
        // pitch, which is what makes a grid trustworthy.
        let spacing = 1.0_f32;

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

        let [origin_x, origin_y] = self.origin_mm;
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
            let colour = if index % 10 == 0 { strong } else { weak };
            painter.line_segment(
                [to_screen(x, min_y), to_screen(x, max_y)],
                egui::Stroke::new(0.5, colour),
            );
        }
        for index in first_y..=last_y {
            let y = origin_y + index as f32 * spacing;
            let colour = if index % 10 == 0 { strong } else { weak };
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

        // The grid is behind the board, not through it: the substrate covers
        // the lines inside the outline.
        let substrate = self.board.substrate();
        self.paint_substrate(painter, rect, &substrate);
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

        if let Some(hit) = self.selection
            && let Some(layer) = self.board.layers.get(hit.layer)
            && let Some(object) = layer.objects.get(hit.object)
            && let Some(bounds) = layer.object_bounds_geometry(object)
        {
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
                let pointer_input = ui.ctx().input(|input| {
                    let scroll = input.smooth_scroll_delta;
                    input::Pointer {
                        dragging: response.dragged()
                            || response.dragged_by(egui::PointerButton::Middle)
                            || (input.key_down(egui::Key::Space) && input.pointer.any_down()),
                        delta: [input.pointer.delta().x, input.pointer.delta().y],
                        scroll: [scroll.x, scroll.y],
                        zoom: input.zoom_delta(),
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
                        let anchor = [
                            (pointer.x - rect.min.x) * pixels_per_point,
                            (pointer.y - rect.min.y) * pixels_per_point,
                        ];
                        self.camera.zoom_at(anchor, viewport, reaction.zoom);
                    }
                }

                ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                    rect,
                    BoardPaint {
                        camera: *self.camera,
                        size_points: [rect.width(), rect.height()],
                        visible: self.visible_flags(),
                    },
                ));

                if self.snap_grid || self.snap_object {
                    self.paint_snap_marker(&ui.painter_at(rect), rect);
                }

                if self.show_labels {
                    self.draw_labels(ui, rect, pixels_per_point);
                }

                if response.clicked()
                    && let Some(pointer) = response.interact_pointer_pos()
                {
                    let anchor = [
                        (pointer.x - rect.min.x) * pixels_per_point,
                        (pointer.y - rect.min.y) * pixels_per_point,
                    ];
                    let world = self.snap_world(self.camera.screen_to_world(anchor, viewport));
                    match self.tool_mode {
                        ToolMode::Measure => {
                            if self.measure.len() >= 2 {
                                self.measure.clear();
                            }
                            self.measure.push(world);
                        }
                        ToolMode::Select => {
                            let point = Point::new(
                                Nm::new((world[0] * 1_000_000.0) as i64),
                                Nm::new((world[1] * 1_000_000.0) as i64),
                            );
                            let tolerance = ((4.0 / self.camera.scale) * 1_000_000.0) as i64;
                            self.selection = self.index.pick(
                                &self.board,
                                point,
                                tolerance,
                                &self.visible_flags(),
                            );
                        }
                        ToolMode::Pan => {}
                    }
                    self.refresh_overlay();
                }
            });
    }
}
