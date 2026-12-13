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
                    paint_panel_map(
                        &ui.painter_at(rect),
                        rect,
                        shell.theme,
                        &shell.editors.panel_spec,
                        metrics,
                        &shell.generated_tabs_at(metrics),
                    );
                    ui.vertical(|ui| {
                        let mut rows = vec![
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
                            ("panel-fiducial-pads", format!("{}", metrics.fiducial_pads)),
                            (
                                "panel-boxed",
                                if metrics.boxed { "4" } else { "—" }.to_owned(),
                            ),
                        ];
                        // The rings and the slots the probe refused are known
                        // only to a build; the live numbers do not walk the
                        // outline, so an unbuilt panel shows neither.
                        if let Some(summary) = shell.editors.panel_build.summary {
                            rows.push(("panel-rings", format!("{}", summary.rings)));
                            rows.push(("panel-tabs-skipped", format!("{}", summary.tabs_skipped)));
                        }
                        egui::Grid::new("panel-result-stats")
                            .num_columns(2)
                            .spacing([8.0, 1.0])
                            .show(ui, |ui| {
                                for (key, value) in rows {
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
                if crate::documents::panel_in_front(shell.ui.documents.active)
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
}

/// The panel as it will be built: rails, cells, seams and fiducials.
///
/// The map is a schematic, not the panel: it draws the cells, the strips of
/// rail the inner rails keep between them, and the seams. The ring around a
/// board is a routed contour that follows the outline, and inventing one here
/// would show a shape the build never cuts; the real ring is on `Panel_Ring` in
/// the built panel, and only the channel's inner edge is hinted, dashed, so the
/// strip reads as a strip. The tab list comes in from the caller because the
/// ring mode can only derive it from the source board.
fn paint_panel_map(
    painter: &egui::Painter,
    rect: egui::Rect,
    theme: Theme,
    spec: &etcharion_ops::PanelSpec,
    metrics: PanelMetrics,
    tabs: &[etcharion_ops::GeneratedTab],
) {
    let grid = MapGrid::new(spec, metrics);
    let scale = (rect.width() * 0.95 / grid.panel_w).min(rect.height() * 0.95 / grid.panel_h);
    let size = egui::vec2(grid.panel_w * scale, grid.panel_h * scale);
    let origin = rect.center() - size * 0.5;
    let map = |x: f32, y: f32| origin + egui::vec2(x * scale, y * scale);
    let outline = egui::Rect::from_min_size(origin, size);

    painter.rect_filled(outline, 2.0, theme.field());
    painter.rect_stroke(
        outline,
        egui::CornerRadius::same(2),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    paint_panel_map_bands(painter, &grid, &map, theme);
    let fill = theme.accent_soft();
    let line = egui::Stroke::new(1.0, theme.accent_line());
    for column in 0..grid.columns {
        for row in 0..grid.rows {
            let (x, y) = grid.cell_origin(column, row);
            let cell = egui::Rect::from_min_max(map(x, y), map(x + grid.cell_w, y + grid.cell_h));
            painter.rect_filled(cell, 1.0, fill);
            painter.rect_stroke(cell, 1.0, line, egui::StrokeKind::Inside);
        }
    }
    let scored = matches!(
        spec.attachment,
        FrameAttachment::VCut | FrameAttachment::Mixed
    );
    if scored {
        let seam = egui::Stroke::new(1.0, theme.warn());
        let lines = match spec.attachment {
            FrameAttachment::VCut => etcharion_ops::scribe_lines(
                spec,
                metrics.panel_w_nm,
                metrics.panel_h_nm,
                metrics.cell_w_nm,
                metrics.cell_h_nm,
            ),
            _ => etcharion_ops::vcut_lines(
                spec,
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
    if spec.tabs_per_edge > 0
        && matches!(
            spec.attachment,
            FrameAttachment::Tabs | FrameAttachment::Mixed
        )
    {
        let route = egui::Stroke::new(1.0, theme.accent_strong());
        paint_panel_map_route(
            painter,
            &map,
            route,
            grid.field_x,
            grid.field_y,
            grid.panel_w,
            grid.panel_h,
        );
        let mark = egui::Stroke::new(3.0, theme.accent_strong());
        for generated in tabs {
            let contour = etcharion_ops::tab_contour(&generated.tab);
            for (index, point) in contour.iter().enumerate() {
                let next = contour[(index + 1) % contour.len()];
                painter.line_segment(
                    [
                        map(point[0] as f32, point[1] as f32),
                        map(next[0] as f32, next[1] as f32),
                    ],
                    mark,
                );
            }
        }
    }
    paint_panel_map_fiducials(painter, &map, metrics, theme, spec);
}

/// The inner-rail strips, filled, with the channel edge hinted on each side.
fn paint_panel_map_bands(
    painter: &egui::Painter,
    grid: &MapGrid,
    map: &impl Fn(f32, f32) -> egui::Pos2,
    theme: Theme,
) {
    let rail = crate::theme::with_alpha(theme.text_tertiary(), 90);
    let edge = egui::Stroke::new(1.0, theme.text_tertiary());
    for band in grid.inner_bands() {
        let corner = |x: f32, y: f32| map(x, y);
        painter.rect_filled(
            egui::Rect::from_min_max(
                corner(band.min.x, band.min.y),
                corner(band.max.x, band.max.y),
            ),
            0.0,
            rail,
        );
        // A strip between two columns has its long edges up the panel; one
        // between two rows has them across. Only those are the channel's inner
        // edge, so only those are dashed.
        if band.width() <= band.height() {
            for x in [band.min.x, band.max.x] {
                dashed(painter, corner(x, band.min.y), corner(x, band.max.y), edge);
            }
        } else {
            for y in [band.min.y, band.max.y] {
                dashed(painter, corner(band.min.x, y), corner(band.max.x, y), edge);
            }
        }
    }
}

/// The fiducial crosses at the corners the specification asks for.
fn paint_panel_map_fiducials(
    painter: &egui::Painter,
    map: &impl Fn(f32, f32) -> egui::Pos2,
    metrics: PanelMetrics,
    theme: Theme,
    spec: &etcharion_ops::PanelSpec,
) {
    let mark = egui::Stroke::new(1.0, theme.text());
    for point in etcharion_ops::fiducial_points(spec, metrics.panel_w_nm, metrics.panel_h_nm) {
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
fn paint_panel_map_route(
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

/// A dashed line, made of short segments: the painter has no dash style.
fn dashed(painter: &egui::Painter, from: egui::Pos2, to: egui::Pos2, stroke: egui::Stroke) {
    const DASH: f32 = 3.0;
    const GAP: f32 = 2.5;
    let delta = to - from;
    let length = delta.length();
    if length <= f32::EPSILON {
        return;
    }
    let step = delta / length;
    let mut start = 0.0;
    while start < length {
        let end = (start + DASH).min(length);
        painter.line_segment([from + step * start, from + step * end], stroke);
        start += DASH + GAP;
    }
}

/// The panel map's grid, in panel nanometres.
///
/// The same numbers the build's grid uses — a scored frame has no channel, a
/// routed one reserves `gap / 2` for the ring, and the inner rails widen the
/// pitch — so the schematic cannot draw a cell where the panel has none.
struct MapGrid {
    columns: i64,
    rows: i64,
    cell_w: f32,
    cell_h: f32,
    gap: f32,
    inner_x: f32,
    inner_y: f32,
    /// The ring's channel; zero when the inner rails are off.
    channel: f32,
    field_x: f32,
    field_y: f32,
    panel_w: f32,
    panel_h: f32,
}

impl MapGrid {
    fn new(spec: &etcharion_ops::PanelSpec, metrics: PanelMetrics) -> Self {
        let gap = nanometres(spec.gap_mm);
        let rail_w = nanometres(spec.rail_mm);
        let rail_x = if spec.rails.left_right() { rail_w } else { 0.0 };
        let rail_y = if spec.rails.top_bottom() { rail_w } else { 0.0 };
        let rings = spec.inner_rails.enabled();
        let routed = matches!(
            spec.attachment,
            FrameAttachment::Tabs | FrameAttachment::Mixed
        );
        let channel = if rings { gap / 2.0 } else { 0.0 };
        // The ring topology routes its channel on every side, rail or no rail;
        // a tab frame without it leaves a moat only where a rail sits.
        let moat = |rail: f32| {
            if rings {
                channel
            } else if routed && rail > 0.0 {
                nanometres(spec.rail_gap_mm)
            } else {
                0.0
            }
        };
        let (moat_x, moat_y) = (moat(rail_x), moat(rail_y));
        let inner = nanometres(
            spec.inner_rail_mm
                .clamp(0.0, etcharion_ops::MAX_INNER_RAIL_MM),
        );
        Self {
            columns: i64::from(spec.columns),
            rows: i64::from(spec.rows),
            cell_w: metrics.cell_w_nm as f32,
            cell_h: metrics.cell_h_nm as f32,
            gap,
            inner_x: if spec.inner_rails.between_columns() {
                inner
            } else {
                0.0
            },
            inner_y: if spec.inner_rails.between_rows() {
                inner
            } else {
                0.0
            },
            channel,
            field_x: rail_x + moat_x,
            field_y: rail_y + moat_y,
            panel_w: metrics.panel_w_nm as f32,
            panel_h: metrics.panel_h_nm as f32,
        }
    }

    /// Where one cell's lower-left corner sits, in panel nanometres.
    fn cell_origin(&self, column: i64, row: i64) -> (f32, f32) {
        (
            self.field_x + column as f32 * (self.cell_w + self.gap + self.inner_x),
            self.field_y + row as f32 * (self.cell_h + self.gap + self.inner_y),
        )
    }

    /// The rail strips between the cells, in panel nanometres.
    ///
    /// Only the material between two rings is a strip: the channel on either
    /// side is scrap, so the band is `inner_rail_mm` wide, not the whole gap.
    /// A cross puts a strip in both directions and their overlap is one band of
    /// the same colour.
    fn inner_bands(&self) -> Vec<egui::Rect> {
        let mut bands = Vec::new();
        let field_w = self.field_span(self.columns, self.cell_w, self.inner_x);
        let field_h = self.field_span(self.rows, self.cell_h, self.inner_y);
        if self.inner_x > 0.0 {
            for column in 0..self.columns - 1 {
                let (x, _) = self.cell_origin(column, 0);
                let start = x + self.cell_w + self.channel;
                bands.push(egui::Rect::from_min_max(
                    egui::pos2(start, self.field_y),
                    egui::pos2(start + self.inner_x, self.field_y + field_h),
                ));
            }
        }
        if self.inner_y > 0.0 {
            for row in 0..self.rows - 1 {
                let (_, y) = self.cell_origin(0, row);
                let start = y + self.cell_h + self.channel;
                bands.push(egui::Rect::from_min_max(
                    egui::pos2(self.field_x, start),
                    egui::pos2(self.field_x + field_w, start + self.inner_y),
                ));
            }
        }
        bands
    }

    /// The field's size along one axis, with its gaps and inner strips.
    fn field_span(&self, count: i64, cell: f32, inner: f32) -> f32 {
        count as f32 * cell + (count - 1) as f32 * (self.gap + inner)
    }
}

/// A millimetre value as panel nanometres, for the map's own scale.
fn nanometres(value: f64) -> f32 {
    Nm::from_mm(value).get() as f32
}

#[cfg(test)]
#[path = "result_tests.rs"]
mod tests;
