//! The inspector and its per-mode bodies.

use crate::*;

impl Shell {
    /// Right-hand top: what is selected, or what the mode is about.
    pub(crate) fn inspector_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(
            ui,
            match self.mode {
                Mode::Cam => "panel-info-selected",
                Mode::Analysis => "action-dfm",
                _ => "panel-inspector",
            },
            &format!("{:?}", self.mode).to_uppercase(),
        );

        if self.mode == Mode::Component && self.component_selection.is_some() {
            self.component_inspector(ui);
            return;
        }
        if matches!(self.mode, Mode::Aperture | Mode::Component) && self.library_selection.is_some()
        {
            self.library_inspector(ui);
            return;
        }
        if self.mode == Mode::Stencil {
            self.stencil_inspector(ui);
            return;
        }
        if matches!(self.mode, Mode::Panelize) && self.panel_summary.is_some() {
            self.panel_inspector(ui);
            return;
        }
        if matches!(self.mode, Mode::Analysis)
            && self
                .dfm
                .as_ref()
                .and_then(|report| report.findings.get(self.selected_finding.unwrap_or(0)))
                .is_some()
        {
            self.finding_inspector(ui);
            return;
        }
        self.cam_inspector(ui);
    }

    /// Component details and pins.
    fn component_inspector(&mut self, ui: &mut egui::Ui) {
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
                crate::properties::pin_net_editor(ui, self.theme, &self.localizer, pin);
            }
        }
    }

    /// A library item carried by the project.
    fn library_inspector(&mut self, ui: &mut egui::Ui) {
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
                self.apply_library_item();
            }
        }
    }

    /// Stencil generation summary.
    fn stencil_inspector(&mut self, ui: &mut egui::Ui) {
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
        }
    }

    /// Panelization summary.
    fn panel_inspector(&mut self, ui: &mut egui::Ui) {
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
        }
    }

    /// One DFM finding.
    fn finding_inspector(&mut self, ui: &mut egui::Ui) {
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
        }
    }

    /// What the inspector says when nothing is selected, in the same table the
    /// selected object uses.
    fn empty_inspector(&mut self, ui: &mut egui::Ui) {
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
        ui.add_space(8.0);

        // The same field table the selected object uses, so the panel reads
        // the same whether something is selected or not.
        let rows = vec![
            (
                self.localizer.tr("panel-layers"),
                format!("{}", self.layers.len()),
            ),
            (
                self.localizer.tr("panel-objects"),
                format!("{}", self.objects),
            ),
            (
                self.localizer.tr("tab-findings"),
                match &self.dfm {
                    Some(report) => format!("{}", report.findings.len()),
                    None => "—".to_owned(),
                },
            ),
            (
                self.localizer.tr("panel-netlist"),
                match self.nets {
                    Some(nets) => format!("{nets}"),
                    None => "—".to_owned(),
                },
            ),
            (
                self.localizer.tr("mode-component"),
                format!("{}", self.board.components.len()),
            ),
        ];
        self.field_grid(ui, &rows);

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let button = |text: String| {
                egui::Button::new(egui::RichText::new(text).size(11.5))
                    .min_size(egui::vec2(0.0, 26.0))
                    .corner_radius(5)
            };
            if ui
                .add(button(self.localizer.tr("action-run-dfm")))
                .clicked()
            {
                self.run_dfm();
            }
            if ui.add(button(self.localizer.tr("action-fit"))).clicked() {
                self.fit();
            }
        });
    }

    /// CAM selection, the empty summary and film compensation.
    fn cam_inspector(&mut self, ui: &mut egui::Ui) {
        let selected = self.selection.is_some_and(|hit| {
            self.board
                .layers
                .get(hit.layer)
                .is_some_and(|layer| layer.objects.get(hit.object).is_some())
        });
        if selected {
            self.selected_object_panel(ui);
        } else {
            self.empty_inspector(ui);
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
                        self.film_compensate(offset, scale);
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
                            self.inspector_badges(ui, badges);
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }

    /// State badges under the hero title.
    fn inspector_badges(&self, ui: &mut egui::Ui, badges: &[(String, egui::Color32)]) {
        ui.horizontal(|ui| {
            for (text, colour) in badges {
                egui::Frame::NONE
                    .fill(colour.gamma_multiply(0.16))
                    .corner_radius(egui::CornerRadius::same(3))
                    .inner_margin(egui::Margin::symmetric(5, 1))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(text).size(8.5).color(*colour));
                    });
            }
        });
    }
}
