//! The DFM dock: profile, run, connectivity and findings.
//!
//! The panel is a report first and a form second: the run and its counts sit
//! above the sections, and the netlist names what the last run actually had.

use crate::*;

impl Shell {
    /// Left panel in DFM mode: profile, run and connectivity.
    ///
    /// The command comes first: one primary button, the profile above it and
    /// the netlist below, because the netlist is a prerequisite rather than a
    /// peer of the profile.
    pub(crate) fn dfm_panel(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("dfm-left")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let profile = self.current_profile();
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("mode-dfm").to_uppercase())
                            .size(11.0)
                            .strong()
                            .color(self.theme.accent_strong()),
                    );
                    if let Some(profile) = &profile {
                        let name = profile.name.clone();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            self.help_link(ui, windows::HelpTopic::Dfm);
                            ui.label(
                                egui::RichText::new(name)
                                    .size(10.0)
                                    .color(self.theme.text_tertiary()),
                            );
                        });
                    } else {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            self.help_link(ui, windows::HelpTopic::Dfm);
                        });
                    }
                });
                ui.separator();

                ui.label(
                    egui::RichText::new(self.localizer.tr("panel-profile").to_uppercase())
                        .size(9.0)
                        .color(self.theme.text_tertiary()),
                );
                self.dfm_profile_controls(ui);
                self.dfm_run_button(ui);
                if let Some(profile) = &profile {
                    self.dfm_limits(ui, profile);
                    if !profile.checks_anything() {
                        ui.label(
                            egui::RichText::new(self.localizer.tr("dfm-profile-unset-all"))
                                .size(10.0)
                                .color(self.theme.warn()),
                        );
                    }
                } else {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("dfm-profile-none"))
                            .size(10.0)
                            .color(self.theme.warn()),
                    );
                }

                ui.add_space(12.0);
                ui.separator();
                self.dfm_netlist_row(ui);

                if self.frame.job == Some(JobKind::Dfm) {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(self.localizer.tr("job-running-dfm"));
                    });
                }

                ui.add_space(12.0);
                ui.separator();
                self.dfm_findings_summary(ui);

                // The panel reaches Coords, so it carries the board line at its
                // foot the way the layer table does.
                ui.add_space((ui.available_height() - 18.0).max(0.0));
                ui.label(
                    egui::RichText::new(format!(
                        "{} {} · {} {}",
                        self.frame.objects,
                        self.localizer.tr("dfm-objects-short"),
                        self.board.layers.len(),
                        self.localizer.tr("dfm-layers-short")
                    ))
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
                );
            });
    }

    /// Profile chips and the actions that edit them.
    fn dfm_profile_controls(&mut self, ui: &mut egui::Ui) {
        let custom = self
            .ui
            .profiles
            .book
            .profiles
            .iter()
            .map(|profile| (profile.id.clone(), profile.name.clone()))
            .collect::<Vec<_>>();
        if custom.is_empty() {
            ui.label(
                egui::RichText::new(self.localizer.tr("dfm-profile-none"))
                    .size(10.0)
                    .color(self.theme.warn()),
            );
        }
        ui.horizontal_wrapped(|ui| {
            for (id, name) in &custom {
                if ui
                    .selectable_label(self.editors.profile == *id, name.as_str())
                    .clicked()
                {
                    self.editors.profile = id.clone();
                }
            }
        });
        let custom_selected = custom.iter().any(|(id, _)| *id == self.editors.profile);
        ui.horizontal(|ui| {
            let link = |ui: &mut egui::Ui, text: String, enabled: bool| {
                ui.add_enabled(
                    enabled,
                    egui::Button::new(egui::RichText::new(text).size(11.0)).frame(false),
                )
                .clicked()
            };
            if link(ui, self.localizer.tr("dfm-profile-new"), true) {
                self.new_profile();
            }
            if link(ui, self.localizer.tr("dfm-profile-edit"), custom_selected) {
                self.edit_profile();
            }
            if link(ui, self.localizer.tr("action-delete"), custom_selected) {
                self.delete_profile();
            }
        });
    }

    /// The one primary action, with the last run's counts beside it.
    fn dfm_run_button(&mut self, ui: &mut egui::Ui) {
        let epoch = self.ui.dfm.report_epoch;
        let counts = self.dfm.as_ref().map(|report| {
            let [errors, warnings, _] = self.finding_counts.counts(epoch, report);
            (errors, warnings)
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            // A field-styled button, not a wide amber bar: the rest of the
            // console has no filled call-to-action, and a primary action reads
            // as primary by its accent text and its one-per-panel position.
            if crate::widgets::bordered_button(
                ui,
                egui::Button::new(
                    egui::RichText::new(self.localizer.tr("action-run-dfm"))
                        .size(11.5)
                        .color(self.theme.accent_strong()),
                )
                .fill(self.theme.field())
                .min_size(egui::vec2(104.0, 24.0)),
                egui::Stroke::new(1.0, self.theme.panel_stroke()),
                4,
            )
            .clicked()
            {
                self.run_dfm();
            }
            if let Some((errors, warnings)) = counts {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{warnings} {}",
                            self.localizer.tr("dfm-warn-short")
                        ))
                        .size(10.0)
                        .color(self.theme.warn()),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "{errors} {}",
                            self.localizer.tr("dfm-err-short")
                        ))
                        .size(10.0)
                        .color(self.theme.danger()),
                    );
                });
            }
        });
    }

    /// The resolved limits, in the density of the layer table next door.
    fn dfm_limits(&self, ui: &mut egui::Ui, profile: &etcharion_dfm::Profile) {
        let limits = profile.resolve(&self.board);
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(self.localizer.tr("dfm-profile-limits").to_uppercase())
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
        let mm = |value: i64| format!("{:.3} mm", Nm::new(value).to_mm());
        for (key, value) in [
            ("dfm-trace-width", mm(limits.trace_width_nm)),
            ("dfm-spacing", mm(limits.spacing_nm)),
            ("dfm-annular", mm(limits.annular_nm)),
            ("dfm-drill-min", mm(limits.drill_min_nm)),
            ("dfm-silk-width", mm(limits.silkscreen_width_nm)),
        ] {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr(key).to_uppercase())
                        .size(9.0)
                        .color(self.theme.text_tertiary()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(value)
                            .size(10.0)
                            .monospace()
                            .color(self.theme.text_secondary()),
                    );
                });
            });
        }
    }

    /// Errors, warnings and info, as the left column's own summary.
    fn dfm_findings_summary(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.localizer.tr("dfm-findings").to_uppercase())
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
        let Some(report) = self.dfm.as_ref() else {
            ui.weak(self.localizer.tr("panel-run-dfm"));
            return;
        };
        for (severity, key) in [
            (etcharion_dfm::Severity::Error, "dfm-errors"),
            (etcharion_dfm::Severity::Warning, "dfm-warnings"),
            (etcharion_dfm::Severity::Info, "dfm-info"),
        ] {
            let count = report.count(severity);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    rect.center(),
                    3.0,
                    widgets::severity_colour(&self.theme, severity),
                );
                ui.label(
                    egui::RichText::new(self.localizer.tr(key))
                        .size(11.0)
                        .color(self.theme.text_secondary()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{count}"))
                            .size(11.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                });
            });
        }
        let waived = report.waived_instances();
        if waived > 0 {
            ui.label(
                egui::RichText::new(format!("{waived} {}", self.localizer.tr("dfm-waived")))
                    .size(10.0)
                    .color(self.theme.ok()),
            );
        }
    }

    /// The netlist as the prerequisite it is, not as another toolbar row.
    fn dfm_netlist_row(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.localizer.tr("panel-netlist").to_uppercase())
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
        let attached = self.ui.netlist.attachment().is_some();
        let name = self.ui.netlist.display_name(&self.localizer);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(name).size(11.0).color(if attached {
                self.theme.text()
            } else {
                self.theme.text_tertiary()
            }));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if attached
                    && ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(self.localizer.tr("dfm-netlist-remove"))
                                    .size(11.0),
                            )
                            .frame(false),
                        )
                        .clicked()
                {
                    self.remove_netlist();
                }
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr("dfm-netlist-choose")).size(11.0),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    self.start_dialog(FileDialog::Netlist);
                }
            });
        });
        let source =
            crate::netlist_ui::source_line(self.dfm.as_ref(), attached, self.nets, &self.localizer);
        ui.label(
            egui::RichText::new(source)
                .size(10.5)
                .color(self.theme.text_secondary()),
        );
        if attached
            && let Some(note) = self
                .dfm
                .as_ref()
                .and_then(|report| report.netlist.as_deref())
            && let Some(counts) = crate::netlist_ui::counts_line(note, &self.localizer)
        {
            ui.label(
                egui::RichText::new(counts)
                    .size(9.5)
                    .color(self.theme.text_tertiary()),
            );
        }
        if let Some(error) = &self.ui.netlist.error {
            ui.label(
                egui::RichText::new(error)
                    .size(9.5)
                    .color(self.theme.danger()),
            );
        }
        let hint = if attached {
            "dfm-netlist-run-hint"
        } else if self.nets.is_some() {
            "dfm-nets-hint"
        } else {
            "dfm-nets-needed"
        };
        ui.label(
            egui::RichText::new(self.localizer.tr(hint))
                .size(10.0)
                .color(self.theme.text_tertiary()),
        );
        if !attached {
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr("action-extract-netlist"))
                                .size(10.0),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    self.extract_nets();
                }
            });
        }
        if self.frame.job == Some(JobKind::Nets) {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(self.localizer.tr("job-running-nets"));
            });
        }
    }
}
