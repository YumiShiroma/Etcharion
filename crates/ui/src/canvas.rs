//! Canvas drawing, snapping and camera fit.

use super::*;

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
            let step = self.snap_step_mm;
            return [
                self.origin_mm[0] + ((world[0] - self.origin_mm[0]) / step).round() * step,
                self.origin_mm[1] + ((world[1] - self.origin_mm[1]) / step).round() * step,
            ];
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

        let mut mesh = etcharion_project::export3d::envelope_mesh(&self.board);
        // A 1.6 mm board on a 100 mm panel is a line at preview scale; exaggerate
        // the thickness so the solid reads as a solid. The export keeps real z.
        for vertex in &mut mesh.vertices {
            vertex[2] *= 6.0;
        }
        if mesh.vertices.is_empty() {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                self.localizer.tr("panel-nothing"),
                egui::FontId::proportional(13.0),
                self.theme.text_tertiary(),
            );
            return;
        }

        let centre = mesh.vertices.iter().fold([0.0_f32; 3], |mut acc, vertex| {
            acc[0] += vertex[0] as f32;
            acc[1] += vertex[1] as f32;
            acc[2] += vertex[2] as f32;
            acc
        });
        let count = mesh.vertices.len() as f32;
        let centre = [centre[0] / count, centre[1] / count, centre[2] / count];

        let (sin_yaw, cos_yaw) = self.orbit_yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.orbit_pitch.sin_cos();
        let project = |vertex: [f64; 3]| -> ([f32; 2], f32) {
            let x = vertex[0] as f32 - centre[0];
            let y = vertex[1] as f32 - centre[1];
            let z = vertex[2] as f32 - centre[2];
            let x1 = x * cos_yaw - y * sin_yaw;
            let y1 = x * sin_yaw + y * cos_yaw;
            let y2 = y1 * cos_pitch - z * sin_pitch;
            let depth = y1 * sin_pitch + z * cos_pitch;
            ([x1, y2], depth)
        };

        let projected = mesh
            .vertices
            .iter()
            .map(|vertex| project(*vertex))
            .collect::<Vec<_>>();
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for (point, _) in &projected {
            min[0] = min[0].min(point[0]);
            min[1] = min[1].min(point[1]);
            max[0] = max[0].max(point[0]);
            max[1] = max[1].max(point[1]);
        }
        let width = (max[0] - min[0]).max(0.001);
        let height = (max[1] - min[1]).max(0.001);
        let scale =
            (rect.width() * 0.82 / width).min(rect.height() * 0.82 / height) * self.orbit_zoom;
        let centre_screen = rect.center();

        let to_screen = |point: [f32; 2]| -> egui::Pos2 {
            egui::pos2(
                centre_screen.x + (point[0] - (min[0] + max[0]) * 0.5) * scale,
                centre_screen.y - (point[1] - (min[1] + max[1]) * 0.5) * scale,
            )
        };

        let mut faces = mesh
            .triangles
            .iter()
            .map(|triangle| {
                let depth = (projected[triangle[0]].1
                    + projected[triangle[1]].1
                    + projected[triangle[2]].1)
                    / 3.0;
                (depth, triangle)
            })
            .collect::<Vec<_>>();
        faces.sort_by(|left, right| left.0.total_cmp(&right.0));

        let top = egui::Color32::from_rgb(58, 132, 104);
        let side = egui::Color32::from_rgb(38, 86, 70);
        let bottom = egui::Color32::from_rgb(27, 58, 50);
        for (index, (_, triangle)) in faces.iter().enumerate() {
            let points = [
                to_screen(projected[triangle[0]].0),
                to_screen(projected[triangle[1]].0),
                to_screen(projected[triangle[2]].0),
            ];
            let colour = if index < 2 {
                top
            } else if index >= faces.len().saturating_sub(2) {
                bottom
            } else {
                side
            };
            painter.add(egui::Shape::convex_polygon(
                points.to_vec(),
                colour,
                egui::Stroke::new(0.5, egui::Color32::from_black_alpha(90)),
            ));
        }

        painter.text(
            rect.left_top() + egui::vec2(12.0, 10.0),
            egui::Align2::LEFT_TOP,
            self.localizer.tr("panel-3d-hint"),
            egui::FontId::proportional(10.5),
            self.theme.text_tertiary(),
        );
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

                // A pinch on a touchpad reports both a drag and a scroll. Panning
                // with the cumulative drag delta while zooming makes the board
                // fly away from the cursor, so use the per-frame delta and only
                // when there is no zoom this frame.
                let (scroll, zoom_delta) = ui
                    .ctx()
                    .input(|input| (input.smooth_scroll_delta.y, input.zoom_delta()));
                let zooming = scroll != 0.0 || (zoom_delta - 1.0).abs() > 0.0001;
                if response.dragged() && !zooming {
                    let delta = ui.ctx().input(|input| input.pointer.delta());
                    self.camera.pan_points([delta.x, delta.y], pixels_per_point);
                }

                if let Some(pointer) = response.hover_pos() {
                    self.cursor_mm = Some(self.snap_world(self.camera.screen_to_world(
                        [
                            (pointer.x - rect.min.x) * pixels_per_point,
                            (pointer.y - rect.min.y) * pixels_per_point,
                        ],
                        viewport,
                    )));
                    if zooming {
                        let anchor = [
                            (pointer.x - rect.min.x) * pixels_per_point,
                            (pointer.y - rect.min.y) * pixels_per_point,
                        ];
                        // A touchpad pinch arrives as zoom_delta; a wheel as
                        // smooth scroll. Both anchor at the same pointer.
                        let factor = if (zoom_delta - 1.0).abs() > 0.0001 {
                            zoom_delta
                        } else {
                            1.001_5_f32.powf(scroll)
                        };
                        self.camera.zoom_at(anchor, viewport, factor);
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
