//! The status panel and its rows.

use crate::*;

impl Shell {
    /// The status bar: pointer, selection, armed command, snapping and figures.
    ///
    /// One row, always visible at the bottom of the window. A tool that is
    /// armed says so here, because the canvas itself only shows a cursor.
    pub(crate) fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            self.cursor_status(ui);
            ui.separator();
            self.status_selection(ui);
            self.status_command(ui);
            ui.separator();
            self.status_dfm(ui);
            self.status_snap(ui);
            ui.separator();
            self.status_zoom(ui);
            self.status_units(ui);
            self.status_origin(ui);
            self.status_footer(ui);
        });
    }

    /// How many objects the selection holds.
    fn status_selection(&mut self, ui: &mut egui::Ui) {
        let count = self
            .multi_selection
            .len()
            .max(usize::from(self.selection.is_some()));
        let text = if count == 0 {
            self.localizer.tr("status-nothing-selected")
        } else {
            format!("{} {count}", self.localizer.tr("panel-selected"))
        };
        ui.label(egui::RichText::new(text).size(10.0).color(if count == 0 {
            self.theme.text_tertiary()
        } else {
            self.theme.text_secondary()
        }));
    }

    /// The armed command: a pending edit, or the move tool with its offset.
    fn status_command(&mut self, ui: &mut egui::Ui) {
        if let Some(pending) = self.pending {
            let key = match pending {
                Pending::Copy => "action-copy",
                Pending::Rotate(_) => "action-rotate",
                Pending::MirrorX => "action-mirror-x",
                Pending::MirrorY => "action-mirror-y",
                Pending::Delete => "action-delete",
            };
            ui.add_space(6.0);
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
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(text)
                    .size(10.0)
                    .color(self.theme.accent()),
            );
        }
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
