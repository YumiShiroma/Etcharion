//! The result step: its summary rows, warnings and the panel map.

use super::*;

impl Shell {
    /// Step three: the angle, the map and the numbers.
    pub(super) fn panel_result_step(&mut self, ui: &mut egui::Ui, metrics: Option<PanelMetrics>) {
        let summary = format!("{}°", self.editors.panel_spec.rotation_deg as i64);
        let title = self.localizer.tr("panel-step-result");
        self.panel_step(ui, 2, &title, summary, false, |shell, ui| {
            if let Some(metrics) = metrics {
                let attachment_row = match shell.editors.panel_spec.attachment {
                    FrameAttachment::VCut => ("panel-vcut", format!("{}", metrics.seams)),
                    FrameAttachment::Tabs => ("panel-tabs", format!("{}", metrics.tabs)),
                    FrameAttachment::Mixed => (
                        "panel-vcut-tabs",
                        format!("{} · {}", metrics.seams, metrics.tabs),
                    ),
                };
                ui.horizontal_top(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(70.0, 92.0), egui::Sense::hover());
                    shell.panel_map(&ui.painter_at(rect), rect, metrics);
                    ui.vertical(|ui| {
                        egui::Grid::new("panel-result-stats")
                            .num_columns(2)
                            .spacing([8.0, 1.0])
                            .show(ui, |ui| {
                                for (key, value) in [
                                    ("panel-cells", format!("{}", metrics.instances)),
                                    (
                                        "panel-size",
                                        format!(
                                            "{:.2} × {:.2}",
                                            Nm::new(metrics.panel_w_nm).to_mm(),
                                            Nm::new(metrics.panel_h_nm).to_mm()
                                        ),
                                    ),
                                    attachment_row,
                                    ("panel-fiducials", format!("{}", metrics.fiducials)),
                                    (
                                        "panel-boxed",
                                        if metrics.boxed { "4" } else { "—" }.to_owned(),
                                    ),
                                ] {
                                    ui.label(
                                        egui::RichText::new(shell.localizer.tr(key))
                                            .size(10.0)
                                            .color(shell.theme.text_secondary()),
                                    );
                                    ui.label(
                                        egui::RichText::new(value)
                                            .size(10.0)
                                            .monospace()
                                            .color(shell.theme.text()),
                                    );
                                    ui.end_row();
                                }
                            });
                    });
                });
                if metrics.boxed {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · {}",
                            shell.localizer.tr("panel-boxed-hint"),
                            shell.localizer.tr("panel-attach-vcut")
                        ))
                        .size(9.0)
                        .color(shell.theme.warn()),
                    );
                }
                let (w, h) = (
                    Nm::new(metrics.panel_w_nm).to_mm(),
                    Nm::new(metrics.panel_h_nm).to_mm(),
                );
                if !(70.0..=460.0).contains(&w) || !(70.0..=390.0).contains(&h) {
                    ui.label(
                        egui::RichText::new(shell.localizer.tr("panel-size-warn"))
                            .size(9.0)
                            .color(shell.theme.warn()),
                    );
                }
                shell.panel_warning_rows(ui, metrics);
                if shell.panel_is_stale() {
                    ui.label(
                        egui::RichText::new(shell.localizer.tr("panel-stale"))
                            .size(9.0)
                            .color(shell.theme.warn()),
                    );
                }
                if shell.ui.documents.active == crate::documents::DocumentId::Panel
                    && shell
                        .board
                        .layers
                        .iter()
                        .any(|layer| layer.kind() == LayerKind::Paste)
                {
                    ui.label(
                        egui::RichText::new(shell.localizer.tr("panel-paste-warning"))
                            .size(9.0)
                            .color(shell.theme.warn()),
                    );
                }
            } else {
                ui.weak(shell.localizer.tr("panel-nothing"));
            }
        });
    }

    /// The process-note warnings, with the ratio tolerance they use.
    fn panel_warning_rows(&mut self, ui: &mut egui::Ui, metrics: PanelMetrics) {
        for warning in etcharion_ops::panel_warnings(
            &self.editors.panel_spec,
            &metrics,
            self.layout.panel_ratio_tolerance,
        ) {
            let text = match warning {
                etcharion_ops::PanelWarning::FiducialClearance {
                    clearance_mm,
                    needed_mm,
                } => format!(
                    "{}: {clearance_mm:.2} / {needed_mm:.2} mm",
                    self.localizer.tr("panel-warn-fiducial")
                ),
                etcharion_ops::PanelWarning::AspectRatio {
                    ratio,
                    off_pct,
                    tolerance_pct,
                } => format!(
                    "{}: {ratio:.2} · {off_pct:.0}% / {tolerance_pct:.0}%",
                    self.localizer.tr("panel-warn-ratio")
                ),
            };
            ui.label(egui::RichText::new(text).size(9.0).color(self.theme.warn()));
        }
    }

    /// The panel as it will be built: rails, cells, seams and fiducials.
    fn panel_map(&self, painter: &egui::Painter, rect: egui::Rect, metrics: PanelMetrics) {
        let panel_w = metrics.panel_w_nm as f32;
        let panel_h = metrics.panel_h_nm as f32;
        let scale = (rect.width() * 0.95 / panel_w).min(rect.height() * 0.95 / panel_h);
        let size = egui::vec2(panel_w * scale, panel_h * scale);
        let origin = rect.center() - size * 0.5;
        let map = |x: f32, y: f32| origin + egui::vec2(x * scale, y * scale);
        let outline = egui::Rect::from_min_size(origin, size);

        painter.rect_filled(outline, 2.0, self.theme.field());
        painter.rect_stroke(
            outline,
            egui::CornerRadius::same(2),
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
        let width = (self.editors.panel_spec.rail_mm * 1e6) as f32;
        let rail_x = if self.editors.panel_spec.rails.left_right() {
            width
        } else {
            0.0
        };
        let rail_y = if self.editors.panel_spec.rails.top_bottom() {
            width
        } else {
            0.0
        };
        let gap = (self.editors.panel_spec.gap_mm * 1e6) as f32;
        let cell_w = metrics.cell_w_nm as f32;
        let cell_h = metrics.cell_h_nm as f32;
        let fill = egui::Color32::from_rgba_unmultiplied(0xfb, 0xbf, 0x24, 34);
        let line = egui::Stroke::new(1.0, self.theme.accent_line());
        for column in 0..self.editors.panel_spec.columns {
            for row in 0..self.editors.panel_spec.rows {
                let x = rail_x + column as f32 * (cell_w + gap);
                let y = rail_y + row as f32 * (cell_h + gap);
                let cell = egui::Rect::from_min_max(map(x, y), map(x + cell_w, y + cell_h));
                painter.rect_filled(cell, 1.0, fill);
                painter.rect_stroke(cell, 1.0, line, egui::StrokeKind::Inside);
            }
        }
        let scored = matches!(
            self.editors.panel_spec.attachment,
            FrameAttachment::VCut | FrameAttachment::Mixed
        );
        if scored {
            let seam = egui::Stroke::new(1.0, self.theme.warn());
            let lines = match self.editors.panel_spec.attachment {
                FrameAttachment::VCut => etcharion_ops::scribe_lines(
                    &self.editors.panel_spec,
                    metrics.panel_w_nm,
                    metrics.panel_h_nm,
                    metrics.cell_w_nm,
                    metrics.cell_h_nm,
                ),
                _ => etcharion_ops::vcut_lines(
                    &self.editors.panel_spec,
                    metrics.panel_w_nm,
                    metrics.panel_h_nm,
                    metrics.cell_w_nm,
                    metrics.cell_h_nm,
                ),
            };
            for ((x0, y0), (x1, y1)) in lines {
                painter.line_segment([map(x0 as f32, y0 as f32), map(x1 as f32, y1 as f32)], seam);
            }
        }
        match self.editors.panel_spec.attachment {
            FrameAttachment::Tabs | FrameAttachment::Mixed
                if self.editors.panel_spec.tab_mm > 0.0
                    && self.editors.panel_spec.tabs_per_edge > 0 =>
            {
                let route = egui::Stroke::new(1.0, self.theme.accent_strong());
                self.panel_map_route(painter, &map, route, rail_x, rail_y, panel_w, panel_h);
                let mark = egui::Stroke::new(3.0, self.theme.accent_strong());
                let half = (self.editors.panel_spec.tab_mm * 1e6) as f32 * 0.5;
                for column in 0..self.editors.panel_spec.columns {
                    for row in 0..self.editors.panel_spec.rows {
                        let x = rail_x + column as f32 * (cell_w + gap);
                        let y = rail_y + row as f32 * (cell_h + gap);
                        for index in 1..=self.editors.panel_spec.tabs_per_edge {
                            let along = x + cell_w * index as f32
                                / (self.editors.panel_spec.tabs_per_edge as f32 + 1.0);
                            for edge in [y, y + cell_h] {
                                painter.line_segment(
                                    [map(along - half, edge), map(along + half, edge)],
                                    mark,
                                );
                            }
                        }
                    }
                }
                for column in 0..self.editors.panel_spec.columns {
                    for row in 0..self.editors.panel_spec.rows {
                        let x = rail_x + column as f32 * (cell_w + gap);
                        let y = rail_y + row as f32 * (cell_h + gap);
                        for index in 1..=self.editors.panel_spec.tabs_per_edge {
                            let along = y + cell_h * index as f32
                                / (self.editors.panel_spec.tabs_per_edge as f32 + 1.0);
                            for edge in [x, x + cell_w] {
                                painter.line_segment(
                                    [map(edge, along - half), map(edge, along + half)],
                                    mark,
                                );
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        self.panel_map_fiducials(painter, &map, metrics);
    }

    /// The fiducial crosses at the corners the specification asks for.
    fn panel_map_fiducials(
        &self,
        painter: &egui::Painter,
        map: &impl Fn(f32, f32) -> egui::Pos2,
        metrics: PanelMetrics,
    ) {
        let mark = egui::Stroke::new(1.0, self.theme.text());
        for point in etcharion_ops::fiducial_points(
            &self.editors.panel_spec,
            metrics.panel_w_nm,
            metrics.panel_h_nm,
        ) {
            let at = map(point.x.get() as f32, point.y.get() as f32);
            painter.line_segment(
                [at + egui::vec2(-3.0, 0.0), at + egui::vec2(3.0, 0.0)],
                mark,
            );
            painter.line_segment(
                [at + egui::vec2(0.0, -3.0), at + egui::vec2(0.0, 3.0)],
                mark,
            );
        }
    }

    /// The routed border, only on the sides that carry a rail.
    #[allow(clippy::too_many_arguments)]
    fn panel_map_route(
        &self,
        painter: &egui::Painter,
        map: &impl Fn(f32, f32) -> egui::Pos2,
        route: egui::Stroke,
        rail_x: f32,
        rail_y: f32,
        panel_w: f32,
        panel_h: f32,
    ) {
        let left = rail_x;
        let right = panel_w - rail_x;
        let bottom = rail_y;
        let top = panel_h - rail_y;
        if rail_y > 0.0 {
            for y in [bottom, top] {
                painter.line_segment([map(left, y), map(right, y)], route);
            }
        }
        if rail_x > 0.0 {
            for x in [left, right] {
                painter.line_segment([map(x, bottom), map(x, top)], route);
            }
        }
    }
}
