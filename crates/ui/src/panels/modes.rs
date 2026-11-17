//! Mode panels: DFM, panelization, apertures, components and stencils.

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
        ui.horizontal_wrapped(|ui| {
            for id in etcharion_dfm::Profile::available() {
                if ui
                    .selectable_label(self.editors.profile == *id, *id)
                    .clicked()
                {
                    self.editors.profile = (*id).to_owned();
                }
            }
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
        let counts = self.dfm.as_ref().map(|report| {
            (
                report.count(etcharion_dfm::Severity::Error),
                report.count(etcharion_dfm::Severity::Warning),
            )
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
        let waived = report.waived_count();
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
        ui.horizontal(|ui| {
            match self.nets {
                Some(count) => {
                    ui.label(
                        egui::RichText::new(format!("{count}"))
                            .size(16.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                    ui.label(
                        egui::RichText::new(self.localizer.tr("dfm-nets"))
                            .size(10.0)
                            .color(self.theme.text_secondary()),
                    );
                }
                None => {
                    ui.label(
                        egui::RichText::new("—")
                            .size(14.0)
                            .color(self.theme.text_tertiary()),
                    );
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr("action-extract-netlist"))
                                .size(11.0),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    self.extract_nets();
                }
            });
        });
        let hint = if self.nets.is_some() {
            "dfm-nets-hint"
        } else {
            "dfm-nets-needed"
        };
        ui.label(
            egui::RichText::new(self.localizer.tr(hint))
                .size(10.0)
                .color(self.theme.text_tertiary()),
        );
        if self.frame.job == Some(JobKind::Nets) {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(self.localizer.tr("job-running-nets"));
            });
        }
    }

    /// The Checklist panel on the right of DFM mode.
    ///
    /// Findings are grouped by rule: a run on a real board produces thousands
    /// of rows and most of them are the same rule repeated, so one row per rule
    /// with its count and its worst measurement is the only list that can be
    /// read. The selected finding's card is pinned to the bottom, so choosing a
    /// row does not move the list under the pointer.
    pub(crate) fn dfm_checklist(&mut self, ui: &mut egui::Ui) {
        let counts = self.dfm.as_ref().map(|report| {
            (
                report.count(etcharion_dfm::Severity::Error),
                report.count(etcharion_dfm::Severity::Warning),
                report.count(etcharion_dfm::Severity::Info),
            )
        });
        let Some((errors, warnings, info)) = counts else {
            ui.weak(self.localizer.tr("panel-run-dfm"));
            return;
        };
        ui.label(format!(
            "{errors} {} · {warnings} {} · {info} {}",
            self.localizer.tr("dfm-errors"),
            self.localizer.tr("dfm-warnings"),
            self.localizer.tr("dfm-info"),
        ));
        if self.ui.dfm.stale {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("dfm-stale"))
                        .size(10.5)
                        .color(self.theme.warn()),
                );
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr("action-run-dfm")).size(10.0),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    self.run_dfm();
                }
            });
        }
        let waived = self
            .dfm
            .as_ref()
            .map_or(0, etcharion_dfm::Report::waived_count);
        let mut clear = false;
        if waived > 0 {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{waived} {}", self.localizer.tr("dfm-waived")))
                        .size(10.0)
                        .color(self.theme.ok()),
                );
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr("dfm-clear-waivers")).size(10.0),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    clear = true;
                }
            });
        }
        if clear {
            self.clear_waivers();
        }
        ui.separator();
        ui.label(self.localizer.tr("dfm-issues"));
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.ui.dfm.search)
                .hint_text(self.localizer.tr("dfm-search"))
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut self.ui.dfm.search_focus) {
            search.request_focus();
        }
        ui.horizontal_wrapped(|ui| {
            for (severity, key, count) in [
                (None, "dfm-all", errors + warnings + info),
                (Some(etcharion_dfm::Severity::Error), "dfm-errors", errors),
                (
                    Some(etcharion_dfm::Severity::Warning),
                    "dfm-warnings",
                    warnings,
                ),
                (Some(etcharion_dfm::Severity::Info), "dfm-info", info),
            ] {
                let text = format!("{} {count}", self.localizer.tr(key));
                if ui
                    .selectable_label(self.dfm_filter == severity, text)
                    .clicked()
                {
                    self.dfm_filter = severity;
                }
            }
        });
        if self.selected_finding.is_some() {
            egui::Panel::bottom("dfm-finding-card")
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    ui.separator();
                    self.finding_inspector(ui);
                    self.dfm_waiver_controls(ui);
                });
        }
        egui::ScrollArea::vertical()
            .id_salt("dfm-findings")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.table_findings(ui);
            });
    }

    /// Waive the selected finding, with a reason, and keep it out of the counts.
    /// The card footer: walk the rule's spots, then waive or show all layers.
    fn finding_walk_row(&mut self, ui: &mut egui::Ui, index: usize, waived: bool) -> bool {
        let mut open_reason = false;

        let located = self.ui.dfm.locate.is_some();
        let spots = self
            .dfm
            .as_ref()
            .and_then(|report| report.findings.get(index))
            .map_or(0, |finding| finding.sites.len());
        ui.horizontal(|ui| {
            if located {
                for (icon, delta, key) in [
                    (crate::fonts::ICON_CHEVRON_LEFT, -1, "dfm-prev"),
                    (crate::fonts::ICON_CHEVRON_RIGHT, 1, "dfm-next"),
                ] {
                    if ui
                        .add(egui::Button::new(egui::RichText::new(icon).size(10.0)).frame(false))
                        .on_hover_text(self.localizer.tr(key))
                        .clicked()
                        && !self.step_site(delta)
                    {
                        self.step_finding(delta);
                    }
                }
                // Inside a rule the counter is its spots; with one spot it is
                // the rule's place in the filtered list.
                let (at, total) = if spots > 1 {
                    (self.ui.dfm.site + 1, spots)
                } else {
                    let list = self.filtered_findings();
                    let at = list
                        .iter()
                        .position(|other| Some(*other) == self.ui.dfm.locate)
                        .map_or(0, |at| at + 1);
                    (at, list.len())
                };
                ui.label(
                    egui::RichText::new(format!("{at}/{total}"))
                        .size(10.0)
                        .monospace()
                        .color(self.theme.text_tertiary()),
                );
            } else if ui
                .add(egui::Button::new(
                    egui::RichText::new(self.localizer.tr("dfm-go-to")).size(11.0),
                ))
                .clicked()
            {
                self.locate_finding(index);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if located && ui.button(self.localizer.tr("dfm-show-all")).clicked() {
                    self.leave_locate();
                }
                if waived {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("dfm-waived"))
                            .size(10.0)
                            .color(self.theme.ok()),
                    );
                } else if !self.ui.dfm.waiver_open
                    && ui.button(self.localizer.tr("dfm-waive")).clicked()
                {
                    open_reason = true;
                }
            });
        });
        open_reason
    }

    pub(crate) fn dfm_waiver_controls(&mut self, ui: &mut egui::Ui) {
        let Some(index) = self.selected_finding else {
            return;
        };
        let Some(finding) = self
            .dfm
            .as_ref()
            .and_then(|report| report.findings.get(index))
            .cloned()
        else {
            return;
        };
        let waived = self
            .dfm
            .as_ref()
            .is_some_and(|report| report.is_waived(index));
        let open_reason = self.finding_walk_row(ui, index, waived);
        if self.ui.dfm.locate.is_some() {
            ui.label(
                egui::RichText::new(self.localizer.tr("dfm-only-layer"))
                    .size(9.5)
                    .color(self.theme.text_tertiary()),
            );
        }
        if open_reason {
            self.ui.dfm.waiver_open = true;
            self.ui.dfm.waiver_reason.clear();
        }
        if waived || !self.ui.dfm.waiver_open {
            return;
        }
        ui.label(self.localizer.tr("dfm-waiver-reason"));
        ui.add(
            egui::TextEdit::singleline(&mut self.ui.dfm.waiver_reason).desired_width(f32::INFINITY),
        );
        let mut apply = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            apply = ui.button(self.localizer.tr("dfm-waive-apply")).clicked();
            cancel = ui.button(self.localizer.tr("cancel")).clicked();
        });
        if cancel {
            self.ui.dfm.waiver_open = false;
            return;
        }
        if apply {
            let waiver = etcharion_dfm::Waiver {
                rule: finding.rule.clone(),
                layer: (!finding.layer.is_empty()).then(|| finding.layer.clone()),
                position_mm: Some([
                    Nm::new(finding.position_nm[0]).to_mm(),
                    Nm::new(finding.position_nm[1]).to_mm(),
                ]),
                reason: Some(self.ui.dfm.waiver_reason.trim().to_owned()),
            };
            self.ui.dfm.waivers.push(waiver.clone());
            let signature = self.ui.dfm.signature.clone();
            self.ui.waiver_book.record(&signature, waiver.clone());
            if let Some(report) = &mut self.dfm {
                report.apply_waivers(&[waiver]);
            }
            self.ui.dfm.waiver_open = false;
            self.ui.dfm.waiver_reason.clear();
            self.saved = Some(self.localizer.tr("dfm-waived"));
        }
    }
    /// Chooses the board or the panel as the paste target.
    fn stencil_target_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_sized(
                [96.0, 20.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("panel-stencil-target"))
                        .size(10.5)
                        .color(self.theme.text_secondary()),
                ),
            );
            for (target, key) in [
                (
                    crate::documents::StencilTarget::Source,
                    "panel-stencil-source",
                ),
                (
                    crate::documents::StencilTarget::Panel,
                    "panel-stencil-panel",
                ),
            ] {
                let enabled = target == crate::documents::StencilTarget::Source || self.has_panel();
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::selectable(
                            self.ui.stencil_target == target,
                            self.localizer.tr(key),
                        ),
                    )
                    .clicked()
                {
                    self.set_stencil_target(target);
                }
            }
        });
        if self.ui.documents.active == crate::documents::DocumentId::Panel && self.panel_is_stale()
        {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-stale"))
                    .size(9.0)
                    .color(self.theme.warn()),
            );
        }
    }

    /// One overridable aperture row.
    fn stencil_aperture_row(
        &mut self,
        ui: &mut egui::Ui,
        key: (usize, u32),
        layer: &str,
        code: u32,
    ) {
        let mut custom = self.ui.stencil_overrides.contains_key(&key);
        ui.horizontal(|ui| {
            if ui.checkbox(&mut custom, "").changed() {
                if custom {
                    self.ui
                        .stencil_overrides
                        .insert(key, self.editors.stencil_expansion_mm);
                } else {
                    self.ui.stencil_overrides.remove(&key);
                }
            }
            ui.label(egui::RichText::new(format!("{layer} · D{code}")).size(9.5));
            if custom {
                let mut value = self
                    .ui
                    .stencil_overrides
                    .get(&key)
                    .copied()
                    .unwrap_or(self.editors.stencil_expansion_mm);
                if ui
                    .add(
                        egui::DragValue::new(&mut value)
                            .speed(0.01)
                            .range(-0.1..=0.3)
                            .max_decimals(3)
                            .suffix(" mm"),
                    )
                    .changed()
                {
                    self.ui.stencil_overrides.insert(key, value);
                }
            } else {
                ui.label(
                    egui::RichText::new(format!(
                        "{:.3} {}",
                        self.editors.stencil_expansion_mm,
                        self.localizer.tr("panel-stencil-default")
                    ))
                    .size(9.0)
                    .color(self.theme.text_tertiary()),
                );
            }
        });
    }

    /// Per-aperture expansion: the global value unless the row is checked.
    fn stencil_aperture_overrides(&mut self, ui: &mut egui::Ui) {
        let apertures = self
            .board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| {
                layer.kind() == LayerKind::Copper
                    && matches!(
                        layer.side,
                        etcharion_model::LayerSide::Top | etcharion_model::LayerSide::Bottom
                    )
            })
            .flat_map(|(index, layer)| {
                layer
                    .apertures
                    .keys()
                    .map(move |code| (index, *code, layer.name.clone()))
            })
            .collect::<Vec<_>>();
        if !apertures.is_empty() {
            egui::CollapsingHeader::new(self.localizer.tr("panel-stencil-apertures"))
                .default_open(false)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("stencil-apertures")
                        .max_height(150.0)
                        .show(ui, |ui| {
                            for (index, code, layer) in &apertures {
                                self.stencil_aperture_row(ui, (*index, *code), layer, *code);
                            }
                        });
                });
        }
    }

    /// Left panel in Stencil mode: expansion, thickness and the build button.
    pub(crate) fn stencil_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong(self.localizer.tr("mode-stencil"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.help_link(ui, windows::HelpTopic::Stencil);
            });
        });
        ui.separator();

        self.stencil_target_row(ui);

        egui::Grid::new("stencil-spec")
            .num_columns(2)
            .spacing([8.0, 3.0])
            .show(ui, |ui| {
                ui.label(self.localizer.tr("panel-expansion"));
                ui.add(
                    egui::DragValue::new(&mut self.editors.stencil_expansion_mm)
                        .speed(0.01)
                        .range(-0.1..=0.3),
                );
                ui.end_row();

                ui.label(self.localizer.tr("panel-thickness"));
                ui.add(
                    egui::DragValue::new(&mut self.editors.stencil_thickness_mm)
                        .speed(0.01)
                        .range(0.02..=0.5),
                );
                ui.end_row();
            });

        self.stencil_aperture_overrides(ui);

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.recipe_name)
                    .hint_text(self.localizer.tr("panel-recipe-name"))
                    .desired_width(120.0),
            );
        });

        let mut remove = None;
        for recipe in &self.recipes.recipes {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(
                        (recipe.expansion_mm - self.editors.stencil_expansion_mm).abs() < 1e-4
                            && (recipe.thickness_mm - self.editors.stencil_thickness_mm).abs()
                                < 1e-4,
                        format!(
                            "{}  {:+.3} / {:.2}",
                            recipe.name, recipe.expansion_mm, recipe.thickness_mm
                        ),
                    )
                    .clicked()
                {
                    self.editors.stencil_expansion_mm = recipe.expansion_mm;
                    self.editors.stencil_thickness_mm = recipe.thickness_mm;
                    self.ui.stencil_overrides.clear();
                    for entry in &recipe.overrides {
                        if let Some(index) = self
                            .board
                            .layers
                            .iter()
                            .position(|layer| layer.name == entry.layer)
                        {
                            self.ui
                                .stencil_overrides
                                .insert((index, entry.code), entry.expansion_mm);
                        }
                    }
                }
                if ui.small_button("×").clicked() {
                    remove = Some(recipe.name.clone());
                }
            });
        }
        if let Some(name) = remove {
            self.recipes.remove(&name);
        }

        if let Some(summary) = &self.editors.stencil {
            ui.separator();
            ui.label(format!(
                "{} pads · min area {:.2}",
                summary.pads, summary.min_area_ratio
            ));
            if summary.below_area > 0 || summary.below_aspect > 0 {
                ui.label(format!(
                    "{} below area · {} below aspect",
                    summary.below_area, summary.below_aspect
                ));
            }
        }
        self.stencil_layers(ui);
    }
}
