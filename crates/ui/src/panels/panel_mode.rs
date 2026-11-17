//! Panel mode's settings: three steps, a live map and a pinned build.
//!
//! The eleven fields used to be one flat list; they are grouped by the question
//! they answer — what the array is, what is added to it, and what comes out —
//! and each step keeps its own summary in the header when it is folded. The map
//! and the numbers come from the same grid the build uses, so the panel shows
//! what will be made before it is made.

use crate::*;
use etcharion_ops::{FrameAttachment, PanelMetrics, PanelSummary, RailSides};

/// What the last build produced, kept while the panel is the board.
///
/// The board is replaced by the panel, so the size, the seams and whether the
/// outline was boxed cannot be measured again: the numbers are frozen at the
/// build and dropped on Reset.
#[derive(Debug, Default)]
pub(crate) struct PanelBuild {
    /// The report shown in Info and the status line.
    pub(crate) summary: Option<PanelSummary>,
    /// The same build's size and feature counts, for the settings panel.
    pub(crate) metrics: Option<PanelMetrics>,
}

/// How tall the settings panel wants to be: the three steps and the footer.
pub(crate) const PANEL_HEIGHT: f32 = 480.0;

/// Panel mode's three steps, folded or open.
///
/// The array starts folded: its summary already says what the grid is, and the
/// map below is what the panel is opened for.
#[derive(Debug)]
pub(crate) struct PanelSteps(pub(crate) [bool; 3]);

impl Default for PanelSteps {
    fn default() -> Self {
        Self([true, false, false])
    }
}

impl Shell {
    /// The left panel in Panel mode.
    pub(crate) fn panelize_panel(&mut self, ui: &mut egui::Ui) {
        // After a build the board is the panel, so measuring it would array the
        // array; the numbers stay those of the build until Reset.
        let metrics = match self.editors.panel_build.summary {
            Some(_) => self.editors.panel_build.metrics,
            None => etcharion_ops::measure_panel(&self.board, &self.editors.panel_spec).ok(),
        };
        let quiet = self.theme.text_tertiary();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("mode-panelize"))
                    .size(11.5)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.help_link(ui, windows::HelpTopic::Panel);
                if let Some(metrics) = metrics {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} × {} · {:.2} × {:.2} mm",
                            self.editors.panel_spec.columns,
                            self.editors.panel_spec.rows,
                            Nm::new(metrics.panel_w_nm).to_mm(),
                            Nm::new(metrics.panel_h_nm).to_mm()
                        ))
                        .size(9.0)
                        .monospace()
                        .color(quiet),
                    );
                }
            });
        });
        ui.separator();

        // The footer never scrolls: Build is the one control that must stay
        // reachable whatever is unfolded above it.
        let body = (ui.available_height() - 42.0).max(160.0);
        egui::ScrollArea::vertical()
            .id_salt("panel-steps")
            .max_height(body)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.panel_array_step(ui, metrics);
                self.panel_feature_step(ui);
                self.panel_result_step(ui, metrics);
            });
        self.panel_build_footer(ui);
    }

    /// One step: a badge, a title, its summary and a body when it is open.
    fn panel_step(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        title: &str,
        summary: String,
        done: bool,
        body: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        let collapsed = self.ui.panel_steps.0[index];
        let frame = egui::Frame::NONE
            .fill(self.theme.field())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(8, 5));
        frame.show(ui, |ui| {
            let response = ui
                .horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                    let painter = ui.painter();
                    painter.circle_filled(rect.center(), 9.0, self.badge_fill(done));
                    painter.circle_stroke(rect.center(), 9.0, self.badge_line(done));
                    if done {
                        painter.text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "✓",
                            egui::FontId::proportional(10.0),
                            self.theme.ok(),
                        );
                    } else {
                        painter.text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("{}", index + 1),
                            egui::FontId::proportional(9.5),
                            self.theme.accent_strong(),
                        );
                    }
                    ui.label(
                        egui::RichText::new(title)
                            .size(11.0)
                            .color(self.theme.text()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        step_caret(ui, !collapsed, self.theme.text_tertiary());
                        ui.label(
                            egui::RichText::new(summary)
                                .size(9.0)
                                .monospace()
                                .color(self.theme.text_tertiary()),
                        );
                    });
                })
                .response;
            if response.interact(egui::Sense::click()).clicked() {
                self.ui.panel_steps.0[index] = !collapsed;
            }
            if !collapsed {
                ui.add_space(4.0);
                body(self, ui);
            }
        });
        ui.add_space(6.0);
    }

    fn badge_fill(&self, done: bool) -> egui::Color32 {
        if done {
            egui::Color32::from_rgba_unmultiplied(0x48, 0xd5, 0x97, 36)
        } else {
            self.theme.accent_soft()
        }
    }

    fn badge_line(&self, done: bool) -> egui::Stroke {
        if done {
            egui::Stroke::new(1.0, self.theme.ok())
        } else {
            egui::Stroke::new(1.0, self.theme.accent_line())
        }
    }

    /// Step one: the array and the angle it is placed at.
    fn panel_array_step(&mut self, ui: &mut egui::Ui, metrics: Option<PanelMetrics>) {
        let sides = match self.editors.panel_spec.rails {
            RailSides::All => String::new(),
            RailSides::LeftRight => format!(" · {}", self.localizer.tr("panel-rails-sides")),
            RailSides::TopBottom => format!(" · {}", self.localizer.tr("panel-rails-ends")),
            RailSides::None => format!(" · {}", self.localizer.tr("panel-rails-none")),
        };
        let summary = format!(
            "{}×{} · gap {} · rail {}{}",
            self.editors.panel_spec.columns,
            self.editors.panel_spec.rows,
            self.editors.panel_spec.gap_mm,
            self.editors.panel_spec.rail_mm,
            sides
        );
        self.panel_step(
            ui,
            0,
            &self.localizer.tr("panel-step-array"),
            summary,
            self.editors.panel_build.summary.is_some(),
            |shell, ui| {
                count_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-columns",
                    &mut shell.editors.panel_spec.columns,
                    1,
                    64,
                );
                count_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-rows",
                    &mut shell.editors.panel_spec.rows,
                    1,
                    64,
                );
                length_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-gap",
                    &mut shell.editors.panel_spec.gap_mm,
                    0.0,
                    20.0,
                );
                length_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-rail",
                    &mut shell.editors.panel_spec.rail_mm,
                    0.0,
                    30.0,
                );
                rails_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    &mut shell.editors.panel_spec.rails,
                );
                // The tolerance the result step warns with; kept here where the
                // shape it describes is chosen, and above the fold of the
                // panel's scroll area.
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [96.0, 20.0],
                        egui::Label::new(
                            egui::RichText::new(shell.localizer.tr("panel-ratio-tolerance"))
                                .size(10.5)
                                .color(shell.theme.text_secondary()),
                        ),
                    );
                    ui.add(
                        egui::DragValue::new(&mut shell.layout.panel_ratio_tolerance)
                            .range(0.0..=100.0)
                            .speed(1.0)
                            .suffix(" %"),
                    );
                });
                rotation_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    &mut shell.editors.panel_spec.rotation_deg,
                );
                if let Some(metrics) = metrics {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} {:.2} × {:.2} mm",
                            shell.localizer.tr("panel-cell-size"),
                            Nm::new(metrics.cell_w_nm).to_mm(),
                            Nm::new(metrics.cell_h_nm).to_mm()
                        ))
                        .size(9.0)
                        .color(shell.theme.text_tertiary()),
                    );
                }
            },
        );
    }

    /// Step two: how the array is held, and what is added around it.
    fn panel_feature_step(&mut self, ui: &mut egui::Ui) {
        let summary = self.localizer.tr(match self.editors.panel_spec.attachment {
            FrameAttachment::VCut => "panel-attach-vcut",
            FrameAttachment::Tabs => "panel-attach-tabs",
            FrameAttachment::Mixed => "panel-attach-mixed",
        });
        self.panel_step(
            ui,
            1,
            &self.localizer.tr("panel-step-features"),
            summary,
            false,
            |shell, ui| {
                shell.panel_attachment(ui);
                length_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-fiducial",
                    &mut shell.editors.panel_spec.fiducial_mm,
                    0.0,
                    5.0,
                );
                length_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-fiducial-mask",
                    &mut shell.editors.panel_spec.fiducial_mask_mm,
                    0.0,
                    10.0,
                );
                length_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-fiducial-margin",
                    &mut shell.editors.panel_spec.fiducial_margin_mm,
                    0.0,
                    50.0,
                );
                if shell.editors.panel_spec.attachment == FrameAttachment::Tabs {
                    pair_row(
                        ui,
                        &shell.localizer,
                        shell.theme,
                        "panel-tab",
                        &mut shell.editors.panel_spec.tab_mm,
                        &mut shell.editors.panel_spec.tabs_per_edge,
                    );
                    holes_row(
                        ui,
                        &shell.localizer,
                        shell.theme,
                        &mut shell.editors.panel_spec.tab_holes,
                    );
                    length_row(
                        ui,
                        &shell.localizer,
                        shell.theme,
                        "panel-mouse-bite",
                        &mut shell.editors.panel_spec.mouse_bite_mm,
                        0.0,
                        2.0,
                    );
                }
                pair_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-vent",
                    &mut shell.editors.panel_spec.vent_mm,
                    &mut shell.editors.panel_spec.vents_per_rail,
                );
            },
        );
    }

    /// The attachment choice: cut all round, or routed with tabs.
    fn panel_attachment(&mut self, ui: &mut egui::Ui) {
        let mut chosen = self.editors.panel_spec.attachment;
        ui.horizontal(|ui| {
            ui.add_sized(
                [96.0, 20.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("panel-attach"))
                        .size(10.5)
                        .color(self.theme.text_secondary()),
                ),
            );
            // A dropdown, not three chips: the column is 300 points wide and a
            // third fixed chip leaves no room for the labels.
            egui::ComboBox::from_id_salt("panel-attach")
                .selected_text(self.localizer.tr(attachment_key(chosen)))
                .width(150.0)
                .show_ui(ui, |ui| {
                    for choice in [
                        FrameAttachment::VCut,
                        FrameAttachment::Tabs,
                        FrameAttachment::Mixed,
                    ] {
                        ui.selectable_value(
                            &mut chosen,
                            choice,
                            self.localizer.tr(attachment_key(choice)),
                        );
                    }
                });
        });
        if chosen == self.editors.panel_spec.attachment {
            return;
        }
        self.editors.panel_spec.attachment = chosen;
        if matches!(chosen, FrameAttachment::Tabs | FrameAttachment::Mixed) {
            // A routed border with no bridges would drop the boards out; a
            // first choice comes with a usable tab and its break line, and a
            // gap for the bridges between the boards.
            if self.editors.panel_spec.gap_mm <= 0.0 {
                self.editors.panel_spec.gap_mm = 3.0;
            }
            if self.editors.panel_spec.tab_mm <= 0.0 {
                self.editors.panel_spec.tab_mm = 4.0;
            }
            if self.editors.panel_spec.tab_holes == 0 {
                self.editors.panel_spec.tab_holes = 5;
            }
            if self.editors.panel_spec.tabs_per_edge == 0 {
                self.editors.panel_spec.tabs_per_edge = 2;
            }
            if self.editors.panel_spec.mouse_bite_mm <= 0.0 {
                self.editors.panel_spec.mouse_bite_mm = 0.5;
            }
        }
    }

    /// Step three: the angle, the map and the numbers.
    fn panel_result_step(&mut self, ui: &mut egui::Ui, metrics: Option<PanelMetrics>) {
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
            for ((x0, y0), (x1, y1)) in etcharion_ops::vcut_lines(
                &self.editors.panel_spec,
                metrics.panel_w_nm,
                metrics.panel_h_nm,
                metrics.cell_w_nm,
                metrics.cell_h_nm,
            ) {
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

    /// Build and reset, pinned under the steps.
    fn panel_build_footer(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.horizontal(|ui| {
            let build = crate::widgets::bordered_button(
                ui,
                egui::Button::new(
                    egui::RichText::new(self.localizer.tr("action-build-panel"))
                        .size(11.5)
                        .color(self.theme.accent_strong()),
                )
                .fill(self.theme.accent_soft())
                .min_size(egui::vec2(ui.available_width() - 70.0, 30.0)),
                egui::Stroke::new(1.0, self.theme.accent_line()),
                4,
            );
            if build.clicked() {
                self.build_panel();
            }
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(self.localizer.tr("panel-reset")).size(11.0),
                    )
                    .min_size(egui::vec2(0.0, 30.0)),
                )
                .clicked()
            {
                self.reset_panel();
            }
        });
    }
}

/// Which sides get a rail: all round, a pair, or none.
/// The locale key naming an attachment.
fn attachment_key(choice: FrameAttachment) -> &'static str {
    match choice {
        FrameAttachment::VCut => "panel-attach-vcut",
        FrameAttachment::Tabs => "panel-attach-tabs",
        FrameAttachment::Mixed => "panel-attach-mixed",
    }
}

fn rails_row(ui: &mut egui::Ui, localizer: &Localizer, theme: Theme, rails: &mut RailSides) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr("panel-rails"))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        for (choice, key) in [
            (RailSides::All, "panel-rails-all"),
            (RailSides::LeftRight, "panel-rails-sides"),
            (RailSides::TopBottom, "panel-rails-ends"),
            (RailSides::None, "panel-rails-none"),
        ] {
            if ui
                .selectable_label(*rails == choice, localizer.tr(key))
                .clicked()
            {
                *rails = choice;
            }
        }
    });
}

/// How many holes perforate a tab's break line.
fn holes_row(ui: &mut egui::Ui, localizer: &Localizer, theme: Theme, holes: &mut u32) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr("panel-tab-holes"))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        for (choice, key) in [
            (0, "panel-tab-holes-none"),
            (3, "panel-tab-holes-three"),
            (5, "panel-tab-holes-five"),
        ] {
            if ui
                .selectable_label(*holes == choice, localizer.tr(key))
                .clicked()
            {
                *holes = choice;
            }
        }
    });
}

/// A small triangle, because the font cannot be trusted to carry the caret
/// glyphs.
fn step_caret(ui: &mut egui::Ui, open: bool, colour: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 12.0), egui::Sense::hover());
    let centre = rect.center();
    let points = if open {
        vec![
            egui::pos2(centre.x - 3.5, centre.y - 1.5),
            egui::pos2(centre.x + 3.5, centre.y - 1.5),
            egui::pos2(centre.x, centre.y + 2.5),
        ]
    } else {
        vec![
            egui::pos2(centre.x - 1.5, centre.y - 3.5),
            egui::pos2(centre.x + 2.5, centre.y),
            egui::pos2(centre.x - 1.5, centre.y + 3.5),
        ]
    };
    ui.painter().add(egui::Shape::convex_polygon(
        points,
        colour,
        egui::Stroke::NONE,
    ));
}

/// A count row: label and a whole number.
fn count_row(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    key: &str,
    value: &mut u32,
    min: u32,
    max: u32,
) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr(key))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        ui.add(egui::DragValue::new(value).speed(0.2).range(min..=max));
    });
}

/// A millimetre row: label and a length.
fn length_row(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    key: &str,
    value: &mut f64,
    min: f64,
    max: f64,
) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr(key))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        ui.add(
            egui::DragValue::new(value)
                .speed(0.1)
                .range(min..=max)
                .max_decimals(2)
                .suffix(" mm"),
        );
    });
}

/// A length with its count: tabs per edge, vents per rail.
fn pair_row(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    key: &str,
    value: &mut f64,
    count: &mut u32,
) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr(key))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        ui.add(
            egui::DragValue::new(value)
                .speed(0.1)
                .range(0.0..=10.0)
                .max_decimals(2)
                .suffix(" mm"),
        );
        ui.label(
            egui::RichText::new("×")
                .size(10.0)
                .color(theme.text_tertiary()),
        );
        ui.add(egui::DragValue::new(count).speed(0.2).range(0..=20));
    });
}

/// The array's angle, in quarter turns: anything else would rotate the pads off
/// the axis.
fn rotation_row(ui: &mut egui::Ui, localizer: &Localizer, theme: Theme, degrees: &mut f64) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr("panel-rotation"))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        for choice in [0.0, 90.0, 180.0, 270.0] {
            let selected = (*degrees - choice).abs() < 0.5;
            if ui
                .selectable_label(selected, format!("{}°", choice as i64))
                .clicked()
            {
                *degrees = choice;
            }
        }
    });
}
