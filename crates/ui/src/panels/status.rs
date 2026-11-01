//! The status panel and its rows.

use crate::*;

impl Shell {
    /// Bottom-left: pointer, DFM state, zoom and engine figures.
    pub(crate) fn status_panel(&mut self, ui: &mut egui::Ui) {
        self.cursor_status(ui);
        if let Some(pending) = self.pending {
            ui.separator();
            let key = match pending {
                Pending::Copy => "action-copy",
                Pending::Rotate(_) => "action-rotate",
                Pending::MirrorX => "action-mirror-x",
                Pending::MirrorY => "action-mirror-y",
                Pending::Delete => "action-delete",
            };
            ui.label(
                egui::RichText::new(format!(
                    "{}: {}",
                    self.localizer.tr(key),
                    self.localizer.tr("status-pending")
                ))
                .size(10.0)
                .color(self.theme.accent_strong()),
            );
        }
        if self.cursor.move_mode {
            ui.separator();
            // Armed, then live while the pointer drags: the offset is the one
            // the drop will commit.
            let text = if self.cursor.move_from.is_some() {
                format!(
                    "{}  Δ {:.3} × {:.3} mm",
                    self.localizer.tr("status-moving"),
                    self.cursor.move_delta[0],
                    self.cursor.move_delta[1]
                )
            } else if self.selection.is_some() || !self.multi_selection.is_empty() {
                self.localizer.tr("status-move")
            } else {
                self.localizer.tr("status-move-pick")
            };
            ui.label(
                egui::RichText::new(text)
                    .size(10.0)
                    .color(self.theme.accent()),
            );
        }
        ui.separator();
        self.status_dfm(ui);
        ui.separator();
        self.status_snap(ui);
        self.status_zoom(ui);
        self.status_units(ui);
        self.status_origin(ui);
        ui.separator();
        self.status_footer(ui);
    }

    /// DFM state: running, report or a hint.
    fn status_dfm(&mut self, ui: &mut egui::Ui) {
        match &self.dfm {
            _ if self.job == Some(JobKind::Dfm) => {
                ui.label(
                    egui::RichText::new(self.localizer.tr("job-running-dfm"))
                        .size(10.0)
                        .color(self.theme.warn()),
                );
            }
            Some(report) => {
                let warnings = report.count(etcharion_dfm::Severity::Warning);
                let errors = report.count(etcharion_dfm::Severity::Error);
                ui.label(
                    egui::RichText::new(format!(
                        "DFM · {warnings} warn · {errors} err · {} rules",
                        report.findings.len()
                    ))
                    .size(10.0)
                    .color(if errors > 0 {
                        self.theme.danger()
                    } else if warnings > 0 {
                        self.theme.warn()
                    } else {
                        self.theme.ok()
                    }),
                );
            }
            None => {
                ui.label(
                    egui::RichText::new(self.localizer.tr("panel-run-dfm"))
                        .size(10.0)
                        .color(self.theme.text_tertiary()),
                );
            }
        }

        ui.separator();
    }

    /// Grid and object snapping.
    fn status_snap(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-snap"))
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
            if ui
                .selectable_label(self.snap_grid, self.localizer.tr("panel-grid"))
                .on_hover_text(self.localizer.tr("panel-snap-grid"))
                .clicked()
            {
                self.snap_grid = !self.snap_grid;
            }
            if ui
                .selectable_label(
                    self.snap_object,
                    self.localizer.tr("panel-snap-object-short"),
                )
                .on_hover_text(self.localizer.tr("panel-snap-object"))
                .clicked()
            {
                self.snap_object = !self.snap_object;
            }
            ui.add(
                egui::DragValue::new(&mut self.snap_step_mm)
                    .speed(0.001)
                    .range(0.000_1..=99_999.999_9)
                    .max_decimals(4)
                    .suffix(" mm"),
            );
        });
    }

    /// Zoom slider and percentage.
    fn status_zoom(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-zoom"))
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
            let mut log = self.camera.scale.max(1e-5).log10();
            if ui
                .add(
                    egui::Slider::new(&mut log, -3.0..=4.0)
                        .show_value(false)
                        .trailing_fill(true),
                )
                .changed()
            {
                self.set_zoom(10.0_f32.powf(log));
            }
            let percent = if self.fit_scale > 0.0 {
                self.camera.scale / self.fit_scale * 100.0
            } else {
                100.0
            };
            ui.label(
                egui::RichText::new(format!("{percent:.0}%"))
                    .size(9.5)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
        });
    }

    /// Millimetres or mils.
    fn status_units(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-units"))
                    .size(9.5)
                    .color(self.theme.text_tertiary()),
            );
            ui.selectable_value(&mut self.units_mil, false, "mm");
            ui.selectable_value(&mut self.units_mil, true, "mil");
        });
    }

    /// Space origin and its actions.
    fn status_origin(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let space = self.board.origins.space();
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-origin"))
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{:.4}, {:.4}",
                    space.x.get() as f32 / 1e6,
                    space.y.get() as f32 / 1e6
                ))
                .size(9.5)
                .monospace()
                .color(self.theme.text_secondary()),
            );
            if ui
                .small_button(self.localizer.tr("action-set-origin"))
                .clicked()
            {
                self.origins_ui.pending = Some(OriginKind::Space);
            }
            if ui
                .small_button(self.localizer.tr("action-reset-origin"))
                .clicked()
            {
                self.board.origins.reset();
                self.rebuild();
            }
        });
    }

    /// FPS, history, adapter and the last status line.
    fn status_footer(&mut self, ui: &mut egui::Ui) {
        ui.separator();

        ui.label(
            egui::RichText::new(format!(
                "{:.0} fps · {} {} · {} {} · {:.0} ms",
                self.fps,
                self.localizer.tr("panel-objects").to_lowercase(),
                self.objects,
                self.localizer.tr("panel-history").to_lowercase(),
                self.history.depth(),
                self.rebuild_ms
            ))
            .size(9.0)
            .color(self.theme.text_tertiary()),
        );
        let adapter = if self.adapter.chars().count() > 34 {
            self.adapter.chars().take(34).collect::<String>()
        } else {
            self.adapter.clone()
        };
        ui.label(
            egui::RichText::new(adapter)
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
        if let Some(saved) = &self.saved {
            ui.label(
                egui::RichText::new(saved)
                    .size(9.0)
                    .color(self.theme.accent()),
            );
        }
    }
}
