//! The bottom table: layers, apertures and findings.

use crate::*;

impl Shell {
    /// Right-hand bottom: layer and finding counts for the current mode.
    pub(crate) fn table_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(
            ui,
            if matches!(self.mode, Mode::Analysis) {
                "panel-dfm-checks"
            } else {
                "panel-objects"
            },
            &match (&self.dfm, self.mode) {
                (Some(report), Mode::Analysis) => {
                    format!(
                        "{} {}",
                        report.findings.len(),
                        self.localizer.tr("tab-findings").to_lowercase()
                    )
                }
                _ => format!("{}", self.layers.len()),
            },
        );
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.table_tab, 0, self.localizer.tr("tab-layers"));
            ui.selectable_value(&mut self.table_tab, 1, self.localizer.tr("tab-apertures"));
            ui.selectable_value(&mut self.table_tab, 2, self.localizer.tr("tab-findings"));
        });
        ui.separator();

        let mut jump = None;
        egui::ScrollArea::vertical().show(ui, |ui| match self.table_tab {
            1 => self.table_apertures(ui),
            2 => jump = self.table_findings(ui),
            _ => self.table_layers(ui),
        });

        if let Some((index, position)) = jump {
            self.selected_finding = Some(index);
            self.camera.centre = [position[0] as f32 / 1e6, position[1] as f32 / 1e6];
        }
        self.table_footer(ui);
    }

    /// Aperture usage per layer.
    fn table_apertures(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("D-CODE")
                    .size(9.0)
                    .color(self.theme.text_tertiary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("panel-uses"))
                        .size(9.0)
                        .color(self.theme.text_tertiary()),
                );
            });
        });
        ui.separator();
        for layer in &self.layers {
            if layer.apertures.is_empty() {
                continue;
            }
            ui.label(egui::RichText::new(&layer.name).size(10.0).weak());
            for (code, uses) in &layer.apertures {
                ui.horizontal(|ui| {
                    ui.monospace(format!("D{code}"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(format!("{uses}"))
                    });
                });
            }
        }
    }

    /// Findings list; returns the row to jump to.
    fn table_findings(&mut self, ui: &mut egui::Ui) -> Option<(usize, [i64; 2])> {
        let mut jump = None;
        match self.dfm.as_ref() {
            Some(report) if !report.findings.is_empty() => {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("STATE")
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(self.localizer.tr("panel-rule").to_uppercase())
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(self.localizer.tr("panel-limit").to_uppercase())
                                .size(9.0)
                                .color(self.theme.text_tertiary()),
                        );
                        ui.label(
                            egui::RichText::new(self.localizer.tr("panel-measured").to_uppercase())
                                .size(9.0)
                                .color(self.theme.text_tertiary()),
                        );
                    });
                });
                ui.separator();
                for (index, finding) in report.findings.iter().enumerate() {
                    if widgets::finding_row(
                        ui,
                        finding,
                        self.selected_finding == Some(index),
                        &self.theme,
                    ) {
                        jump = Some((index, finding.position_nm));
                    }
                }
            }
            Some(_) => {
                ui.weak(self.localizer.tr("status-clean"));
            }
            None => {
                ui.weak(self.localizer.tr("panel-run-dfm"));
            }
        }
        jump
    }

    /// Layer list.
    fn table_layers(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-layer").to_uppercase())
                    .size(9.0)
                    .color(self.theme.text_tertiary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("panel-objects").to_uppercase())
                        .size(9.0)
                        .color(self.theme.text_tertiary()),
                );
            });
        });
        ui.separator();
        for layer in &self.layers {
            ui.horizontal(|ui| {
                let [r, g, b, _] = layer_colour(layer.kind(), etcharion_model::LayerSide::None);
                let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    rect.center(),
                    2.5,
                    egui::Color32::from_rgb(
                        (r * 255.0) as u8,
                        (g * 255.0) as u8,
                        (b * 255.0) as u8,
                    )
                    .gamma_multiply(if layer.visible { 1.0 } else { 0.4 }),
                );
                ui.label(
                    egui::RichText::new(&layer.name)
                        .size(10.0)
                        .color(if layer.visible {
                            self.theme.text_secondary()
                        } else {
                            self.theme.text_tertiary()
                        }),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{}", layer.objects))
                            .size(9.5)
                            .monospace()
                            .color(self.theme.text_tertiary()),
                    )
                });
            });
        }
    }

    /// Counts under the table.
    fn table_footer(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        let note = match self.table_tab {
            1 => {
                let total: usize = self.layers.iter().map(|layer| layer.apertures.len()).sum();
                format!(
                    "{total} {}",
                    self.localizer.tr("tab-apertures").to_lowercase()
                )
            }
            2 => match &self.dfm {
                Some(report) => format!(
                    "{} {} · {} {}",
                    report.findings.len(),
                    self.localizer.tr("tab-findings").to_lowercase(),
                    report.count(etcharion_dfm::Severity::Warning),
                    "warn"
                ),
                None => "—".to_owned(),
            },
            _ => format!(
                "{} {}",
                self.layers.len(),
                self.localizer.tr("panel-layers").to_lowercase()
            ),
        };
        ui.label(
            egui::RichText::new(note)
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
    }
}
