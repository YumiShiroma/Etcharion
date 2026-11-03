//! Mode panels: analysis, panelization, apertures, components and stencils.

use crate::*;

impl Shell {
    /// Left panel in DFM mode: profile, run and connectivity.
    pub(crate) fn analysis_panel(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("dfm-left")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.strong(self.localizer.tr("mode-analysis"));
                ui.separator();

                self.dfm_profile_controls(ui);
                ui.separator();
                ui.label(self.localizer.tr("panel-netlist"));
                match self.nets {
                    Some(count) => ui.label(format!("{count} nets")),
                    None => ui.weak("—".to_owned()),
                };
                if ui
                    .button(self.localizer.tr("action-extract-netlist"))
                    .clicked()
                {
                    self.extract_nets();
                }
                if self.job == Some(JobKind::Nets) {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(self.localizer.tr("job-running-nets"));
                    });
                }
            });
    }

    /// Profile chips and the run controls of DFM mode.
    fn dfm_profile_controls(&mut self, ui: &mut egui::Ui) {
        ui.label(self.localizer.tr("panel-profile"));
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
                if ui.selectable_label(self.profile == *id, *id).clicked() {
                    self.profile = (*id).to_owned();
                }
            }
            for (id, name) in &custom {
                if ui
                    .selectable_label(self.profile == *id, name.as_str())
                    .clicked()
                {
                    self.profile = id.clone();
                }
            }
        });
        let custom_selected = custom.iter().any(|(id, _)| *id == self.profile);
        ui.horizontal(|ui| {
            if ui.button(self.localizer.tr("dfm-profile-new")).clicked() {
                self.new_profile();
            }
            if ui
                .add_enabled(
                    custom_selected,
                    egui::Button::new(self.localizer.tr("dfm-profile-edit")),
                )
                .clicked()
            {
                self.edit_profile();
            }
            if ui
                .add_enabled(
                    custom_selected,
                    egui::Button::new(self.localizer.tr("action-delete")),
                )
                .clicked()
            {
                self.delete_profile();
            }
        });

        if ui.button(self.localizer.tr("action-run-dfm")).clicked() {
            self.run_dfm();
        }
        if self.job == Some(JobKind::Dfm) {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(self.localizer.tr("job-running-dfm"));
            });
        }
    }

    /// The Checklist panel on the right of DFM mode.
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
            "{errors} errors · {warnings} warnings · {info} info"
        ));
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
            for (severity, key) in [
                (None, "dfm-all"),
                (Some(etcharion_dfm::Severity::Error), "dfm-errors"),
                (Some(etcharion_dfm::Severity::Warning), "dfm-warnings"),
                (Some(etcharion_dfm::Severity::Info), "dfm-info"),
            ] {
                if ui
                    .selectable_label(self.dfm_filter == severity, self.localizer.tr(key))
                    .clicked()
                {
                    self.dfm_filter = severity;
                }
            }
        });
        if let Some((index, position)) = self.table_findings(ui) {
            self.selected_finding = Some(index);
            self.camera.centre = [position[0] as f32 / 1e6, position[1] as f32 / 1e6];
        }
    }

    /// Waive the selected finding, with a reason, and keep it out of the counts.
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
        if self
            .dfm
            .as_ref()
            .is_some_and(|report| report.is_waived(index))
        {
            ui.label(
                egui::RichText::new(self.localizer.tr("dfm-waived"))
                    .size(9.5)
                    .color(self.theme.ok()),
            );
            return;
        }
        if !self.ui.dfm.waiver_open {
            if ui.button(self.localizer.tr("dfm-waive")).clicked() {
                self.ui.dfm.waiver_open = true;
                self.ui.dfm.waiver_reason.clear();
            }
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
                    finding.position_nm[0] as f64 / 1e6,
                    finding.position_nm[1] as f64 / 1e6,
                ]),
                reason: Some(self.ui.dfm.waiver_reason.trim().to_owned()),
            };
            self.ui.dfm.waivers.push(waiver.clone());
            if let Some(report) = &mut self.dfm {
                report.apply_waivers(&[waiver]);
            }
            self.ui.dfm.waiver_open = false;
            self.ui.dfm.waiver_reason.clear();
            self.saved = Some(self.localizer.tr("dfm-waived"));
        }
    }

    /// Left panel in Panelize mode: the specification and the build button.
    pub(crate) fn panelize_panel(&mut self, ui: &mut egui::Ui) {
        ui.strong(self.localizer.tr("mode-panelize"));
        ui.separator();

        egui::Grid::new("panel-spec")
            .num_columns(2)
            .spacing([8.0, 3.0])
            .show(ui, |ui| {
                ui.label(self.localizer.tr("panel-columns"));
                ui.add(egui::DragValue::new(&mut self.panel_spec.columns).range(1..=64));
                ui.end_row();

                ui.label(self.localizer.tr("panel-rows"));
                ui.add(egui::DragValue::new(&mut self.panel_spec.rows).range(1..=64));
                ui.end_row();

                ui.label(self.localizer.tr("panel-gap"));
                ui.add(
                    egui::DragValue::new(&mut self.panel_spec.gap_mm)
                        .speed(0.1)
                        .range(0.0..=20.0),
                );
                ui.end_row();

                ui.label(self.localizer.tr("panel-rail"));
                ui.add(
                    egui::DragValue::new(&mut self.panel_spec.rail_mm)
                        .speed(0.1)
                        .range(0.0..=30.0),
                );
                ui.end_row();

                ui.label(self.localizer.tr("panel-fiducial"));
                ui.add(
                    egui::DragValue::new(&mut self.panel_spec.fiducial_mm)
                        .speed(0.05)
                        .range(0.0..=5.0),
                );
                ui.end_row();
            });

        ui.checkbox(
            &mut self.panel_spec.v_score,
            self.localizer.tr("panel-vscore"),
        );
        ui.separator();

        if ui.button(self.localizer.tr("action-build-panel")).clicked() {
            self.build_panel();
        }

        if let Some(summary) = self.panel_summary {
            ui.separator();
            ui.label(format!(
                "{} × {} = {} · {:.2} × {:.2} mm",
                self.panel_spec.columns,
                self.panel_spec.rows,
                summary.instances,
                summary.width_nm as f64 / 1e6,
                summary.height_nm as f64 / 1e6
            ));
            ui.label(format!(
                "{} fiducials · {} seams",
                summary.fiducials, summary.seams
            ));
        }
    }

    /// Left panel in Aperture mode: the project library, filtered to apertures.
    pub(crate) fn aperture_panel(&mut self, ui: &mut egui::Ui) {
        ui.strong(self.localizer.tr("mode-aperture"));
        ui.separator();
        if ui.button(self.localizer.tr("action-collect")).clicked() {
            self.collect_library();
        }
        if ui
            .button(self.localizer.tr("action-new-aperture"))
            .clicked()
        {
            self.show_aperture_editor = true;
        }
        ui.separator();

        let needle = widgets::library_search(ui, &self.localizer);
        ui.separator();
        let items = self
            .board
            .library
            .by_kind(etcharion_model::LibraryKind::Aperture)
            .into_iter()
            .filter(|item| widgets::item_matches(item, &needle))
            .map(|item| (item.id.clone(), item.name.clone()))
            .collect::<Vec<_>>();

        if items.is_empty() {
            ui.weak(self.localizer.tr("panel-empty-library"));
            return;
        }
        if let Some(id) = widgets::library_list(ui, &items, self.library_selection.as_deref()) {
            self.library_selection = Some(id);
        }
    }

    /// Left panel in Component mode: placed components and library footprints.
    pub(crate) fn component_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(
            ui,
            "mode-component",
            &format!("{}", self.board.components.len()),
        );

        ui.label(
            egui::RichText::new(self.localizer.tr("panel-placed").to_uppercase())
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
        if self.board.components.is_empty() {
            ui.weak(self.localizer.tr("panel-no-components"));
        } else {
            egui::ScrollArea::vertical()
                .id_salt("placed-components")
                .max_height(210.0)
                .show(ui, |ui| {
                    for (index, component) in self.board.components.iter().enumerate() {
                        let selected = self.component_selection == Some(index);
                        let label = format!("{}  {}", component.reference, component.value);
                        if ui.selectable_label(selected, label).clicked() {
                            self.component_selection = Some(index);
                            self.selected_pin = None;
                            self.library_selection = None;
                        }
                    }
                });
        }

        ui.separator();
        ui.label(
            egui::RichText::new(self.localizer.tr("panel-library").to_uppercase())
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
        if ui
            .button(self.localizer.tr("action-new-footprint"))
            .clicked()
        {
            self.show_footprint_editor = true;
        }
        if ui.button(self.localizer.tr("action-add-sample")).clicked() {
            let pads = [
                etcharion_ops::FootprintPad {
                    x_nm: -500_000,
                    y_nm: 0,
                    diameter_nm: 600_000,
                },
                etcharion_ops::FootprintPad {
                    x_nm: 500_000,
                    y_nm: 0,
                    diameter_nm: 600_000,
                },
            ];
            let id = self.add_footprint_item("0603", &pads);
            self.library_selection = Some(id);
            self.component_selection = None;
        }
        ui.separator();

        let needle = widgets::library_search(ui, &self.localizer);
        ui.separator();
        let items = self
            .board
            .library
            .by_kind(etcharion_model::LibraryKind::Part)
            .into_iter()
            .filter(|item| widgets::item_matches(item, &needle))
            .map(|item| (item.id.clone(), item.name.clone()))
            .collect::<Vec<_>>();

        if items.is_empty() {
            ui.weak(self.localizer.tr("panel-empty-library"));
            return;
        }
        if let Some(id) = widgets::library_list(ui, &items, self.library_selection.as_deref()) {
            self.library_selection = Some(id);
            self.component_selection = None;
        }
    }

    /// Left panel in Stencil mode: expansion, thickness and the build button.
    pub(crate) fn stencil_panel(&mut self, ui: &mut egui::Ui) {
        ui.strong(self.localizer.tr("mode-stencil"));
        ui.separator();

        egui::Grid::new("stencil-spec")
            .num_columns(2)
            .spacing([8.0, 3.0])
            .show(ui, |ui| {
                ui.label(self.localizer.tr("panel-expansion"));
                ui.add(
                    egui::DragValue::new(&mut self.stencil_expansion_mm)
                        .speed(0.01)
                        .range(-0.1..=0.3),
                );
                ui.end_row();

                ui.label(self.localizer.tr("panel-thickness"));
                ui.add(
                    egui::DragValue::new(&mut self.stencil_thickness_mm)
                        .speed(0.01)
                        .range(0.02..=0.5),
                );
                ui.end_row();
            });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.recipe_name)
                    .hint_text(self.localizer.tr("panel-recipe-name"))
                    .desired_width(120.0),
            );
            if ui.button(self.localizer.tr("action-save-recipe")).clicked() {
                let name = if self.recipe_name.trim().is_empty() {
                    format!("Recipe {}", self.recipes.recipes.len() + 1)
                } else {
                    self.recipe_name.trim().to_owned()
                };
                self.recipes.put(StencilRecipe {
                    name: name.clone(),
                    expansion_mm: self.stencil_expansion_mm,
                    thickness_mm: self.stencil_thickness_mm,
                });
                self.recipe_name = name;
            }
        });

        let mut remove = None;
        for recipe in &self.recipes.recipes {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(
                        (recipe.expansion_mm - self.stencil_expansion_mm).abs() < 1e-4
                            && (recipe.thickness_mm - self.stencil_thickness_mm).abs() < 1e-4,
                        format!(
                            "{}  {:+.3} / {:.2}",
                            recipe.name, recipe.expansion_mm, recipe.thickness_mm
                        ),
                    )
                    .clicked()
                {
                    self.stencil_expansion_mm = recipe.expansion_mm;
                    self.stencil_thickness_mm = recipe.thickness_mm;
                }
                if ui.small_button("×").clicked() {
                    remove = Some(recipe.name.clone());
                }
            });
        }
        if let Some(name) = remove {
            self.recipes.remove(&name);
        }

        ui.separator();
        if ui
            .button(self.localizer.tr("action-generate-paste"))
            .clicked()
        {
            self.build_paste();
        }

        if let Some(summary) = &self.stencil {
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
    }
}
