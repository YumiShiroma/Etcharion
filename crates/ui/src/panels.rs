//! Panel bodies.
//!
//! `Shell` is still the shared state, but a panel is a self-contained block of
//! UI code. Keeping them out of `lib.rs` is what makes the event loop readable.

use super::*;

impl Shell {
    /// Left panel in Analysis mode: profile, checks and connectivity.
    pub(crate) fn analysis_panel(&mut self, ui: &mut egui::Ui) {
        ui.strong(self.localizer.tr("mode-analysis"));
        ui.separator();

        ui.label(self.localizer.tr("panel-profile"));
        ui.horizontal(|ui| {
            for id in etcharion_dfm::Profile::available() {
                if ui.selectable_label(self.profile == *id, *id).clicked() {
                    self.profile = (*id).to_owned();
                }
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

        if let Some(report) = &self.dfm {
            ui.separator();
            ui.label(format!(
                "{} errors · {} warnings · {} info",
                report.count(etcharion_dfm::Severity::Error),
                report.count(etcharion_dfm::Severity::Warning),
                report.count(etcharion_dfm::Severity::Info)
            ));
        } else {
            ui.weak(self.localizer.tr("panel-run-dfm"));
        }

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
            match etcharion_ops::panelize(&self.board, &self.panel_spec) {
                Ok((board, summary)) => {
                    self.board = crate::shared::SharedBoard::new(board);
                    self.panel_summary = Some(summary);
                    self.selection = None;
                    self.rebuild();
                    self.run_dfm();
                }
                Err(error) => self.saved = Some(format!("panel: {error}")),
            }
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
            let added = etcharion_ops::collect_apertures(&mut self.board);
            self.saved = Some(format!("+{added}"));
        }
        if ui
            .button(self.localizer.tr("action-new-aperture"))
            .clicked()
        {
            self.show_aperture_editor = true;
        }
        ui.separator();

        let items = self
            .board
            .library
            .by_kind(etcharion_model::LibraryKind::Aperture)
            .iter()
            .map(|item| (item.id.clone(), item.name.clone()))
            .collect::<Vec<_>>();

        if items.is_empty() {
            ui.weak(self.localizer.tr("panel-empty-library"));
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (id, name) in items {
                let selected = self.library_selection.as_deref() == Some(id.as_str());
                if ui.selectable_label(selected, name).clicked() {
                    self.library_selection = Some(id);
                }
            }
        });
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
            let id = etcharion_ops::add_footprint(&mut self.board.library, "0603", &pads);
            self.library_selection = Some(id);
            self.component_selection = None;
        }
        ui.separator();

        let items = self
            .board
            .library
            .by_kind(etcharion_model::LibraryKind::Part)
            .iter()
            .map(|item| (item.id.clone(), item.name.clone()))
            .collect::<Vec<_>>();

        if items.is_empty() {
            ui.weak(self.localizer.tr("panel-empty-library"));
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (id, name) in items {
                let selected = self.library_selection.as_deref() == Some(id.as_str());
                if ui.selectable_label(selected, name).clicked() {
                    self.library_selection = Some(id);
                    self.component_selection = None;
                }
            }
        });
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
            let expansion = (f64::from(self.stencil_expansion_mm) * 1e6) as i64;
            let thickness = (f64::from(self.stencil_thickness_mm) * 1e6) as i64;
            match etcharion_ops::generate_paste(&mut self.board, expansion, thickness) {
                Ok(summary) => {
                    self.stencil = Some(summary);
                    self.rebuild();
                }
                Err(error) => self.saved = Some(format!("stencil: {error}")),
            }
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

    pub(crate) fn layer_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(ui, "panel-data-layers", &format!("{}", self.layers.len()));
        ui.add(
            egui::TextEdit::singleline(&mut self.layer_filter)
                .hint_text(self.localizer.tr("panel-filter"))
                .desired_width(f32::INFINITY),
        );
        ui.add_space(2.0);
        let filter = self.layer_filter.trim().to_lowercase();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for kind in [
                LayerKind::Copper,
                LayerKind::SolderMask,
                LayerKind::Silkscreen,
                LayerKind::Paste,
                LayerKind::Drill,
                LayerKind::Outline,
                LayerKind::Mechanical,
                LayerKind::Other,
            ] {
                let indices = self
                    .layers
                    .iter()
                    .enumerate()
                    .filter(|(_, layer)| layer.kind == kind)
                    .filter(|(_, layer)| {
                        filter.is_empty() || layer.name.to_lowercase().contains(&filter)
                    })
                    .map(|(index, _)| index)
                    .collect::<Vec<_>>();
                if indices.is_empty() {
                    continue;
                }

                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(format!("{:?}", kind).to_uppercase())
                        .size(10.5)
                        .color(egui::Color32::from_gray(140)),
                );
                for index in indices {
                    let layer = &mut self.layers[index];
                    ui.horizontal(|ui| {
                        let [r, g, b, _] =
                            layer_colour(layer.kind, etcharion_model::LayerSide::None);
                        let colour = egui::Color32::from_rgb(
                            (r * 255.0) as u8,
                            (g * 255.0) as u8,
                            (b * 255.0) as u8,
                        );
                        let (rect, response) =
                            ui.allocate_exact_size(egui::vec2(9.0, 9.0), egui::Sense::click());
                        if layer.visible {
                            ui.painter().circle_filled(rect.center(), 3.5, colour);
                        } else {
                            ui.painter().circle_stroke(
                                rect.center(),
                                3.0,
                                egui::Stroke::new(1.0, colour.gamma_multiply(0.5)),
                            );
                        }
                        if response.clicked() {
                            layer.visible = !layer.visible;
                        }
                        let text = if layer.visible {
                            egui::RichText::new(&layer.name).size(12.0)
                        } else {
                            egui::RichText::new(&layer.name)
                                .size(12.0)
                                .color(egui::Color32::from_gray(120))
                        };
                        ui.label(text);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.weak(egui::RichText::new(format!("{}", layer.objects)).size(10.5))
                        });
                    });
                }
            }
        });
    }

    /// Right-hand top: what is selected, or what the mode is about.
    pub(crate) fn inspector_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(
            ui,
            match self.mode {
                Mode::Cam => "panel-object",
                Mode::Analysis => "action-dfm",
                _ => "panel-inspector",
            },
            &format!("{:?}", self.mode).to_uppercase(),
        );

        if self.mode == Mode::Component
            && let Some(index) = self.component_selection
            && let Some(component) = self.board.components.get(index)
        {
            self.inspector_hero(
                ui,
                &component.reference,
                &format!("{} · {}", component.value, component.footprint),
                &[(format!("{:?}", component.side), self.theme.text_secondary())],
            );
            egui::Grid::new("component-props")
                .num_columns(2)
                .spacing([8.0, 3.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-value"));
                    ui.add(egui::Label::new(&component.value).truncate());
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-footprint"));
                    ui.add(egui::Label::new(&component.footprint).truncate());
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-side"));
                    ui.label(format!("{:?}", component.side));
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-position"));
                    ui.label(
                        egui::RichText::new(format!(
                            "{:.3} · {:.3} mm",
                            component.position.x.get() as f64 / 1e6,
                            component.position.y.get() as f64 / 1e6
                        ))
                        .monospace(),
                    );
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-rotation"));
                    ui.label(format!("{:.1}°", component.rotation.get()));
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-pins"));
                    ui.label(format!(
                        "{} / {}",
                        component.connected_pins(),
                        component.pins.len()
                    ));
                    ui.end_row();
                });

            ui.separator();
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-pins").to_uppercase())
                    .size(9.0)
                    .color(self.theme.text_tertiary()),
            );
            let mut clicked_pin = None;
            egui::ScrollArea::vertical()
                .id_salt("component-pins")
                .max_height(240.0)
                .show(ui, |ui| {
                    for (pin_index, pin) in component.pins.iter().enumerate() {
                        let selected = self.selected_pin == Some(pin_index);
                        let text =
                            format!("{}    {}", pin.number, pin.net.as_deref().unwrap_or("—"));
                        if ui.selectable_label(selected, text).clicked() {
                            clicked_pin = Some(pin_index);
                        }
                    }
                });
            if let Some(pin_index) = clicked_pin {
                self.selected_pin = Some(pin_index);
            }

            if let Some(pin_index) = self.selected_pin
                && let Some(component) = self.board.components.get_mut(index)
                && let Some(pin) = component.pins.get_mut(pin_index)
            {
                ui.separator();
                ui.label(
                    egui::RichText::new(self.localizer.tr("panel-pin-net").to_uppercase())
                        .size(9.0)
                        .color(self.theme.text_tertiary()),
                );
                let mut net = pin.net.clone().unwrap_or_default();
                if ui
                    .add(egui::TextEdit::singleline(&mut net).desired_width(ui.available_width()))
                    .changed()
                {
                    let trimmed = net.trim();
                    pin.net = if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_owned())
                    };
                }
                if ui.button(self.localizer.tr("action-clear")).clicked() {
                    pin.net = None;
                }
            }
            return;
        }

        if matches!(self.mode, Mode::Aperture | Mode::Component)
            && let Some(id) = self.library_selection.clone()
            && let Some(item) = self.board.library.get(&id)
        {
            self.inspector_hero(
                ui,
                &item.name,
                &format!("{:?} · {}", item.kind, item.id),
                &[],
            );
            let pads = item
                .payload
                .get("pads")
                .and_then(serde_json::Value::as_array)
                .map_or(0, Vec::len);
            let shape = item
                .payload
                .get("shape")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("—")
                .to_owned();
            egui::Grid::new("library-props")
                .num_columns(2)
                .spacing([8.0, 3.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-kind"));
                    ui.label(format!("{:?}", item.kind));
                    ui.end_row();
                    if pads > 0 {
                        ui.label(self.localizer.tr("panel-pads"));
                        ui.label(format!("{pads}"));
                        ui.end_row();
                    } else {
                        ui.label(self.localizer.tr("aperture-shape"));
                        ui.label(shape);
                        ui.end_row();
                    }
                });
            ui.add_space(4.0);
            if ui.button(self.localizer.tr("action-apply")).clicked() {
                match self.target_layer() {
                    Some(layer) if self.mode == Mode::Aperture => {
                        if etcharion_ops::apply_aperture(&mut self.board, layer, &id).is_ok() {
                            self.rebuild();
                        }
                    }
                    Some(layer) => {
                        let centre = self
                            .board
                            .bounds()
                            .map_or(Point::ORIGIN, |bounds| bounds.centre());
                        if etcharion_ops::place_footprint(&mut self.board, layer, &id, centre)
                            .is_ok()
                        {
                            self.rebuild();
                        }
                    }
                    None => {}
                }
            }
            return;
        }

        if self.mode == Mode::Stencil {
            if let Some(summary) = &self.stencil {
                let ratio = summary.min_area_ratio;
                let colour = if ratio < etcharion_ops::MIN_AREA_RATIO {
                    self.theme.warn()
                } else {
                    self.theme.ok()
                };
                self.inspector_hero(
                    ui,
                    &format!("{} {}", summary.pads, self.localizer.tr("panel-pads")),
                    &format!(
                        "{} {} · {:.2}",
                        summary.layers,
                        self.localizer.tr("panel-layers").to_lowercase(),
                        ratio
                    ),
                    &[(
                        if summary.below_area > 0 || summary.below_aspect > 0 {
                            format!("{} below", summary.below_area + summary.below_aspect)
                        } else {
                            "OK".to_owned()
                        },
                        colour,
                    )],
                );
                egui::Grid::new("stencil-summary")
                    .num_columns(2)
                    .spacing([8.0, 3.0])
                    .show(ui, |ui| {
                        ui.label(self.localizer.tr("panel-min-area"));
                        ui.label(format!("{:.2}", summary.min_area_ratio));
                        ui.end_row();
                        ui.label(self.localizer.tr("panel-below-area"));
                        ui.label(format!("{}", summary.below_area));
                        ui.end_row();
                        ui.label(self.localizer.tr("panel-below-aspect"));
                        ui.label(format!("{}", summary.below_aspect));
                        ui.end_row();
                    });
            } else {
                self.inspector_hero(
                    ui,
                    &self.localizer.tr("panel-nothing"),
                    &self.localizer.tr("panel-empty-stencil"),
                    &[],
                );
            }
            return;
        }

        if matches!(self.mode, Mode::Panelize)
            && let Some(summary) = self.panel_summary
        {
            self.inspector_hero(
                ui,
                &self.localizer.tr("stage-panel"),
                &format!(
                    "{} × {} · {:.1} × {:.1} mm",
                    self.panel_spec.columns,
                    self.panel_spec.rows,
                    summary.width_nm as f64 / 1e6,
                    summary.height_nm as f64 / 1e6
                ),
                &[(
                    format!(
                        "{} {}",
                        summary.instances,
                        self.localizer.tr("panel-instances")
                    ),
                    self.theme.ok(),
                )],
            );
            egui::Grid::new("panel-summary")
                .num_columns(2)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-instances"));
                    ui.label(format!("{}", summary.instances));
                    ui.label(self.localizer.tr("panel-fiducial"));
                    ui.label(format!("{}", summary.fiducials));
                    ui.label(self.localizer.tr("panel-vscore"));
                    ui.label(format!("{}", summary.seams));
                    ui.label(self.localizer.tr("panel-size"));
                    ui.label(format!(
                        "{:.2} × {:.2} mm",
                        summary.width_nm as f64 / 1e6,
                        summary.height_nm as f64 / 1e6
                    ));
                });
            if let Some(report) = &self.dfm {
                ui.separator();
                ui.label(format!(
                    "DFM: {} ({} errors)",
                    report.findings.len(),
                    report.count(etcharion_dfm::Severity::Error)
                ));
            }
            return;
        }

        if matches!(self.mode, Mode::Analysis)
            && let Some(finding) = self
                .dfm
                .as_ref()
                .and_then(|report| report.findings.get(self.selected_finding.unwrap_or(0)))
        {
            let colour = match finding.severity {
                etcharion_dfm::Severity::Error => self.theme.danger(),
                etcharion_dfm::Severity::Warning => self.theme.warn(),
                etcharion_dfm::Severity::Info => self.theme.text_secondary(),
            };
            self.inspector_hero(
                ui,
                &finding.rule,
                &format!(
                    "{} · {:.4} / {:.4} mm",
                    if finding.layer.is_empty() {
                        "—"
                    } else {
                        &finding.layer
                    },
                    finding.measured_nm as f64 / 1e6,
                    finding.limit_nm as f64 / 1e6
                ),
                &[(format!("{:?}", finding.severity), colour)],
            );
            egui::Grid::new("finding-grid")
                .num_columns(2)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-rule"));
                    ui.label(&finding.rule);
                    ui.label(self.localizer.tr("panel-layer"));
                    ui.label(if finding.layer.is_empty() {
                        "—"
                    } else {
                        &finding.layer
                    });
                    ui.label(self.localizer.tr("panel-measured"));
                    ui.label(format!("{:.4} mm", finding.measured_nm as f64 / 1e6));
                    ui.label(self.localizer.tr("panel-limit"));
                    ui.label(format!("{:.4} mm", finding.limit_nm as f64 / 1e6));
                });
            ui.separator();
            ui.label(&finding.message);
            ui.add_space(4.0);
            let limit = finding.limit_nm.max(1) as f32;
            let measured = finding.measured_nm as f32;
            ui.add(
                egui::ProgressBar::new((measured / limit).clamp(0.0, 2.0))
                    .text(format!(
                        "{:.3} / {:.3} mm",
                        finding.measured_nm as f64 / 1e6,
                        finding.limit_nm as f64 / 1e6
                    ))
                    .fill(colour)
                    .desired_width(ui.available_width()),
            );
            return;
        }

        if let Some(hit) = self.selection
            && let Some(layer) = self.board.layers.get(hit.layer)
            && let Some(object) = layer.objects.get(hit.object)
        {
            self.inspector_hero(
                ui,
                &layer.name,
                &format!("{:?} · D{}", object.kind, object.aperture),
                &[(format!("{:?}", layer.kind), self.theme.text_secondary())],
            );
            egui::Grid::new("inspector-grid")
                .num_columns(2)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-layer"));
                    ui.label(&layer.name);
                    ui.label(self.localizer.tr("panel-dcode"));
                    ui.label(format!("{}", object.aperture));
                    ui.label(self.localizer.tr("panel-kind"));
                    ui.label(format!("{:?}", object.kind));
                    if let Some(bounds) = layer.object_bounds_geometry(object) {
                        ui.label(self.localizer.tr("panel-size"));
                        ui.label(format!(
                            "{:.3} × {:.3} mm",
                            bounds.width().get() as f64 / 1e6,
                            bounds.height().get() as f64 / 1e6
                        ));
                        ui.end_row();
                        let centre = bounds.centre();
                        ui.label(self.localizer.tr("panel-position"));
                        ui.label(
                            egui::RichText::new(format!(
                                "{:.3} · {:.3} mm",
                                centre.x.get() as f64 / 1e6,
                                centre.y.get() as f64 / 1e6
                            ))
                            .monospace(),
                        );
                    }
                });
        } else {
            let (title, hint) = match self.mode {
                Mode::Analysis => (
                    self.localizer.tr("panel-nothing"),
                    self.localizer.tr("panel-empty-analysis"),
                ),
                Mode::Stencil => (
                    self.localizer.tr("panel-nothing"),
                    self.localizer.tr("panel-empty-stencil"),
                ),
                Mode::Component => (
                    self.localizer.tr("panel-nothing"),
                    self.localizer.tr("panel-empty-component"),
                ),
                _ => (
                    self.localizer.tr("panel-nothing"),
                    self.localizer.tr("panel-empty-cam"),
                ),
            };
            self.inspector_hero(ui, &title, &hint, &[]);

            egui::Grid::new("empty-summary")
                .num_columns(2)
                .spacing([8.0, 3.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-layers"));
                    ui.label(format!("{}", self.layers.len()));
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-objects"));
                    ui.label(format!("{}", self.objects));
                    ui.end_row();
                    ui.label(self.localizer.tr("tab-findings"));
                    ui.label(match &self.dfm {
                        Some(report) => format!("{}", report.findings.len()),
                        None => "—".to_owned(),
                    });
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-netlist"));
                    ui.label(match self.nets {
                        Some(nets) => format!("{nets}"),
                        None => "—".to_owned(),
                    });
                    ui.end_row();
                    ui.label(self.localizer.tr("mode-component"));
                    ui.label(format!("{}", self.board.components.len()));
                    ui.end_row();
                });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(self.localizer.tr("action-run-dfm")).clicked() {
                    self.run_dfm();
                }
                if ui.button(self.localizer.tr("action-fit")).clicked() {
                    self.fit();
                }
            });
        }

        if self.mode == Mode::Cam {
            ui.separator();
            egui::CollapsingHeader::new(self.localizer.tr("panel-film"))
                .default_open(false)
                .show(ui, |ui| {
                    egui::Grid::new("film-grid")
                        .num_columns(2)
                        .spacing([8.0, 2.0])
                        .show(ui, |ui| {
                            ui.label(self.localizer.tr("panel-offset"));
                            ui.add(
                                egui::DragValue::new(&mut self.film_offset_mm)
                                    .speed(0.005)
                                    .range(-0.5..=0.5),
                            );
                            ui.end_row();

                            ui.label(self.localizer.tr("panel-scale"));
                            ui.add(
                                egui::DragValue::new(&mut self.film_scale)
                                    .speed(0.0001)
                                    .range(0.9..=1.1),
                            );
                            ui.end_row();
                        });

                    if ui.button(self.localizer.tr("action-apply-film")).clicked() {
                        let offset = (f64::from(self.film_offset_mm) * 1e6) as i64;
                        let scale = f64::from(self.film_scale);
                        match etcharion_ops::compensate(&mut self.board, offset, scale) {
                            Ok(summary) => {
                                self.film = Some(summary);
                                self.rebuild();
                            }
                            Err(error) => self.saved = Some(format!("film: {error}")),
                        }
                    }

                    if let Some(summary) = &self.film {
                        ui.label(format!(
                            "{} objects · {} apertures",
                            summary.objects, summary.apertures
                        ));
                        if summary.regions_not_grown > 0 {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} regions scaled only",
                                    summary.regions_not_grown
                                ))
                                .size(10.0)
                                .color(egui::Color32::from_rgb(220, 180, 80)),
                            );
                        }
                    }
                });
        }
    }

    /// The top card of the inspector: identity, context and state badges.
    pub(crate) fn inspector_hero(
        &self,
        ui: &mut egui::Ui,
        title: &str,
        subtitle: &str,
        badges: &[(String, egui::Color32)],
    ) {
        egui::Frame::NONE
            .fill(self.theme.field())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        rect,
                        egui::CornerRadius::same(6),
                        self.theme.accent_soft(),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        egui::CornerRadius::same(6),
                        egui::Stroke::new(1.0, self.theme.accent_line()),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().circle_stroke(
                        rect.center(),
                        9.0,
                        egui::Stroke::new(1.2, self.theme.accent()),
                    );
                    ui.painter()
                        .circle_filled(rect.center(), 2.5, self.theme.accent());
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(title)
                                    .size(16.0)
                                    .strong()
                                    .color(self.theme.text()),
                            )
                            .truncate(),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(subtitle)
                                    .size(11.0)
                                    .color(self.theme.text_tertiary()),
                            )
                            .truncate(),
                        );
                        if !badges.is_empty() {
                            ui.horizontal(|ui| {
                                for (text, colour) in badges {
                                    egui::Frame::NONE
                                        .fill(colour.gamma_multiply(0.16))
                                        .corner_radius(egui::CornerRadius::same(3))
                                        .inner_margin(egui::Margin::symmetric(5, 1))
                                        .show(ui, |ui| {
                                            ui.label(
                                                egui::RichText::new(text).size(8.5).color(*colour),
                                            );
                                        });
                                }
                            });
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }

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
            1 => {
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
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| ui.weak(format!("{uses}")),
                            );
                        });
                    }
                }
            }
            2 => match self.dfm.as_ref() {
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
                                egui::RichText::new(
                                    self.localizer.tr("panel-limit").to_uppercase(),
                                )
                                .size(9.0)
                                .color(self.theme.text_tertiary()),
                            );
                            ui.label(
                                egui::RichText::new(
                                    self.localizer.tr("panel-measured").to_uppercase(),
                                )
                                .size(9.0)
                                .color(self.theme.text_tertiary()),
                            );
                        });
                    });
                    ui.separator();
                    for (index, finding) in report.findings.iter().enumerate() {
                        let colour = match finding.severity {
                            etcharion_dfm::Severity::Error => self.theme.danger(),
                            etcharion_dfm::Severity::Warning => self.theme.warn(),
                            etcharion_dfm::Severity::Info => self.theme.text_secondary(),
                        };
                        ui.horizontal(|ui| {
                            let selected = self.selected_finding == Some(index);
                            let label = if selected {
                                egui::RichText::new(format!("{:?}", finding.severity))
                                    .size(8.5)
                                    .color(self.theme.accent_strong())
                            } else {
                                egui::RichText::new(format!("{:?}", finding.severity))
                                    .size(8.5)
                                    .color(colour)
                            };
                            if ui
                                .add(
                                    egui::Button::new(label)
                                        .fill(colour.gamma_multiply(0.14))
                                        .stroke(egui::Stroke::NONE)
                                        .corner_radius(egui::CornerRadius::same(3))
                                        .min_size(egui::vec2(0.0, 16.0)),
                                )
                                .clicked()
                            {
                                jump = Some((index, finding.position_nm));
                            }
                            ui.label(egui::RichText::new(&finding.rule).size(10.0));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{:.3}",
                                            finding.limit_nm as f64 / 1e6
                                        ))
                                        .size(9.5)
                                        .monospace()
                                        .color(self.theme.text_secondary()),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{:.3}",
                                            finding.measured_nm as f64 / 1e6
                                        ))
                                        .size(9.5)
                                        .monospace()
                                        .color(colour),
                                    );
                                },
                            );
                        });
                    }
                }
                Some(_) => {
                    ui.weak(self.localizer.tr("status-clean"));
                }
                None => {
                    ui.weak(self.localizer.tr("panel-run-dfm"));
                }
            },
            _ => {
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
                        let [r, g, b, _] =
                            layer_colour(layer.kind, etcharion_model::LayerSide::None);
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            rect.center(),
                            2.5,
                            egui::Color32::from_rgb(
                                (r * 255.0) as u8,
                                (g * 255.0) as u8,
                                (b * 255.0) as u8,
                            )
                            .gamma_multiply(if layer.visible {
                                1.0
                            } else {
                                0.4
                            }),
                        );
                        ui.label(egui::RichText::new(&layer.name).size(10.0).color(
                            if layer.visible {
                                self.theme.text_secondary()
                            } else {
                                self.theme.text_tertiary()
                            },
                        ));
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
        });

        if let Some((index, position)) = jump {
            self.selected_finding = Some(index);
            self.camera.centre = [position[0] as f32 / 1e6, position[1] as f32 / 1e6];
        }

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

    /// Bottom-left: pointer, DFM state, zoom and engine figures.
    pub(crate) fn status_panel(&mut self, ui: &mut egui::Ui) {
        let scale = if self.units_mil { 1.0 / 25.4 } else { 1.0 };
        let unit = if self.units_mil { "mil" } else { "mm" };
        let cursor_relative = self
            .cursor_mm
            .map(|[x, y]| [x - self.origin_mm[0], y - self.origin_mm[1]]);

        match cursor_relative {
            Some([x, y]) => {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("X")
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(format!("{:.3}", x * scale))
                            .size(13.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Y")
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(format!("{:.3}", y * scale))
                            .size(13.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                    ui.label(
                        egui::RichText::new(unit)
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                });
            }
            None => {
                ui.label(
                    egui::RichText::new("X —   Y —")
                        .size(12.0)
                        .monospace()
                        .color(self.theme.text_tertiary()),
                );
            }
        }

        ui.separator();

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
                    .speed(0.01)
                    .range(0.01..=10.0)
                    .suffix(" mm"),
            );
        });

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
                let new_scale = 10.0_f32.powf(log);
                if let Some(world) = self.cursor_mm {
                    self.camera
                        .zoom_to_scale_about(world, self.viewport, new_scale);
                } else {
                    self.camera.scale = new_scale;
                }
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

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-units"))
                    .size(9.5)
                    .color(self.theme.text_tertiary()),
            );
            ui.selectable_value(&mut self.units_mil, false, "mm");
            ui.selectable_value(&mut self.units_mil, true, "mil");
        });

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-origin"))
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{:.3}, {:.3}",
                    self.origin_mm[0], self.origin_mm[1]
                ))
                .size(9.5)
                .monospace()
                .color(self.theme.text_secondary()),
            );
            if ui
                .small_button(self.localizer.tr("action-set-origin"))
                .clicked()
                && let Some(cursor) = self.cursor_mm
            {
                self.origin_mm = cursor;
            }
            if ui
                .small_button(self.localizer.tr("action-reset-origin"))
                .clicked()
            {
                self.origin_mm = [0.0, 0.0];
            }
        });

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
