//! The bottom table: layers, apertures and findings.

use crate::*;

impl Shell {
    /// The data dock under Info selected: layers, apertures, parts, nets and
    /// the DFM findings, each row checkable where a row decides what a click may
    /// reach.
    ///
    /// The tab set and the columns follow the reference program's bottom dock;
    /// the Show checkboxes are the selection filter, so the panel is both the
    /// data table and the gate.
    pub(crate) fn data_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(ui, "panel-selection-filter", "");
        let field = ui.add(
            egui::TextEdit::singleline(&mut self.filters.table)
                .hint_text(self.localizer.tr("panel-search"))
                .desired_width(f32::INFINITY),
        );
        if self.filters.focus_table {
            field.request_focus();
            self.filters.focus_table = false;
        }
        ui.horizontal_wrapped(|ui| {
            for (index, key) in [
                (0, "tab-layers"),
                (1, "tab-apertures"),
                (2, "tab-parts"),
                (3, "tab-nets"),
                (4, "tab-findings"),
            ] {
                ui.selectable_value(&mut self.table_tab, index, self.localizer.tr(key));
            }
        });
        ui.separator();

        let needle = self.filters.table.trim().to_lowercase();
        let mut jump = None;
        egui::ScrollArea::vertical()
            .id_salt("data-scroll")
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Leave room for the scrollbar, or the last column sits under
                // it and the numbers are unreadable at the edge.
                ui.set_max_width((ui.available_width() - 14.0).max(140.0));
                if needle.is_empty() {
                    match self.table_tab {
                        1 => self.table_apertures(ui, &needle),
                        2 => self.table_parts(ui, &needle),
                        3 => self.table_nets(ui),
                        4 => jump = self.table_findings(ui),
                        _ => self.table_layers(ui, &needle),
                    }
                } else {
                    // One search over everything: a code, a layer and a part
                    // answer in the same list instead of hiding behind a tab.
                    self.section_header(ui, "tab-layers");
                    self.table_layers(ui, &needle);
                    ui.add_space(6.0);
                    self.section_header(ui, "tab-apertures");
                    self.table_apertures(ui, &needle);
                    ui.add_space(6.0);
                    self.section_header(ui, "tab-parts");
                    self.table_parts(ui, &needle);
                }
            });

        if let Some((index, position)) = jump {
            self.selected_finding = Some(index);
            self.camera.centre = [position[0] as f32 / 1e6, position[1] as f32 / 1e6];
        }
        self.table_footer(ui);
    }

    /// One flat list of D-codes, as the reference has: apertures are numbered
    /// per file, but the dock lists a code once and the shape of the first layer
    /// that carries it.
    fn table_apertures(&mut self, ui: &mut egui::Ui, needle: &str) {
        let mut codes: std::collections::BTreeMap<
            u32,
            (String, etcharion_model::ApertureShape, usize, usize),
        > = std::collections::BTreeMap::new();
        for (index, layer) in self.board.layers.iter().enumerate() {
            for (code, aperture) in &layer.apertures {
                let uses = self
                    .layers
                    .get(index)
                    .and_then(|row| {
                        row.apertures
                            .iter()
                            .find(|(used, _)| used == code)
                            .map(|(_, count)| *count)
                    })
                    .unwrap_or(0);
                let text = crate::object_info::aperture_name(&self.localizer, &aperture.shape);
                let entry = codes
                    .entry(*code)
                    .or_insert_with(|| (text, aperture.shape.clone(), 0, 0));
                entry.2 += uses;
                entry.3 += 1;
            }
        }
        let mut toggle = None;
        for (code, (shape, aperture_shape, uses, layers)) in codes {
            if !needle.is_empty()
                && !format!("d{code}").contains(needle)
                && !shape.to_lowercase().contains(needle)
            {
                continue;
            }
            let mut on = self.filter.allows_aperture(code);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut on, "").changed() {
                    toggle = Some((code, on));
                }
                // While Add flash is armed the code is a choice, not a label:
                // clicking it is how the tool learns what to place.
                if self.flash.armed() {
                    let selected = self.flash.code == Some(code);
                    let response = ui.selectable_label(
                        selected,
                        egui::RichText::new(format!("D{code}")).monospace(),
                    );
                    if response.clicked() {
                        self.choose_flash_code(code);
                    }
                    response.on_hover_ui(|ui| {
                        widgets::aperture_thumb(ui, self.theme, &aperture_shape);
                    });
                } else {
                    ui.monospace(format!("D{code}"));
                }
                ui.label(
                    egui::RichText::new(shape)
                        .size(9.5)
                        .color(self.theme.text_secondary()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(egui::RichText::new(format!("{uses}")).size(9.5));
                    ui.weak(
                        egui::RichText::new(format!("{layers} L"))
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                });
            });
        }
        if let Some((code, on)) = toggle {
            if on {
                self.filter.apertures_off.remove(&code);
            } else {
                self.filter.apertures_off.insert(code);
            }
            self.drop_filtered_selection();
        }
    }

    /// Drops a selection the filter no longer allows.
    fn drop_filtered_selection(&mut self) {
        let allows = |hit: &Hit| {
            self.board.layers.get(hit.layer).is_some_and(|layer| {
                let code = layer
                    .objects
                    .get(hit.object)
                    .map_or(0, |object| object.aperture);
                self.filter.allows_layer(hit.layer, layer.kind())
                    && self.filter.allows_aperture(code)
            })
        };
        if self.selection.is_some_and(|hit| !allows(&hit)) {
            self.selection = None;
        }
        let before = self.multi_selection.len();
        self.multi_selection.retain(allows);
        if self.selection.is_none() && before != self.multi_selection.len() {
            self.selection = self.multi_selection.first().copied();
        }
        self.refresh_overlay();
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

    /// One row per layer: the Show checkbox decides whether a click may reach
    /// it, the rest is the reference program's columns in our vocabulary.
    fn table_layers(&mut self, ui: &mut egui::Ui, needle: &str) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("filter-show").to_uppercase())
                    .size(9.0)
                    .color(self.theme.text_tertiary()),
            );
            ui.add_space(22.0);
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
                ui.label(
                    egui::RichText::new(self.localizer.tr("filter-type").to_uppercase())
                        .size(9.0)
                        .color(self.theme.text_tertiary()),
                );
            });
        });
        ui.separator();
        for (index, row) in self.layers.iter().enumerate() {
            if !needle.is_empty()
                && !row.name.to_lowercase().contains(needle)
                && !row.ty.to_string().to_lowercase().contains(needle)
            {
                continue;
            }
            let mut on = self.filter.layers.get(index).copied().unwrap_or(true);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut on, "").changed() {
                    if self.filter.layers.len() <= index {
                        self.filter.layers.resize(index + 1, true);
                    }
                    self.filter.layers[index] = on;
                }
                let [r, g, b, _] = layer_colour(row.kind(), etcharion_model::LayerSide::None);
                let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    rect.center(),
                    2.5,
                    egui::Color32::from_rgb(
                        (r * 255.0) as u8,
                        (g * 255.0) as u8,
                        (b * 255.0) as u8,
                    )
                    .gamma_multiply(if on { 1.0 } else { 0.4 }),
                );
                ui.label(egui::RichText::new(&row.name).size(10.5).color(if on {
                    self.theme.text_secondary()
                } else {
                    self.theme.text_tertiary()
                }));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{}", row.objects))
                            .size(9.5)
                            .monospace()
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(row.ty.to_string())
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                    );
                });
            });
        }
    }

    /// Components: reference, position, angle and an editable name.
    ///
    /// The name starts empty — a quick part knows its pads and its designator,
    /// not the part number — and is written here or in the Report table. A row
    /// selects the part, lights its rectangle on the board and centres the view
    /// on it.
    fn table_parts(&mut self, ui: &mut egui::Ui, needle: &str) {
        if self.board.components.is_empty() {
            ui.weak(self.localizer.tr("panel-no-components"));
            return;
        }
        let scale = if self.units_mil { 1.0 / 25.4 } else { 1.0 };
        let tertiary = self.theme.text_tertiary();
        let hint = self.localizer.tr("panel-name");
        let mut select = None;
        let mut rename = None;
        // One grid for header and rows: fixed cell sizes keep every value under
        // its own column instead of floating with the text width.
        egui::Grid::new("parts-grid")
            .num_columns(5)
            .spacing([8.0, 3.0])
            .show(ui, |ui| {
                for (key, width) in [
                    ("panel-reference", 64.0),
                    ("panel-coord-x", 62.0),
                    ("panel-coord-y", 62.0),
                    ("panel-angle", 44.0),
                    ("panel-name", 100.0),
                ] {
                    ui.add_sized(
                        [width, 12.0],
                        egui::Label::new(
                            egui::RichText::new(self.localizer.tr(key).to_uppercase())
                                .size(9.0)
                                .color(tertiary),
                        ),
                    );
                }
                ui.end_row();

                for index in 0..self.board.components.len() {
                    let component = &self.board.components[index];
                    let reference = component.reference.clone();
                    let value = component.value.clone();
                    let footprint = component.footprint.clone();
                    if !needle.is_empty()
                        && !format!("{reference} {value} {footprint}")
                            .to_lowercase()
                            .contains(needle)
                    {
                        continue;
                    }
                    let x = component.position.x.get() as f64 / 1e6 * scale;
                    let y = component.position.y.get() as f64 / 1e6 * scale;
                    let angle = component.rotation.get();
                    let selected = self.component_selection == Some(index);
                    let mut name = value.clone();
                    let button =
                        egui::Button::new(egui::RichText::new(&reference).monospace().size(10.0))
                            .selected(selected);
                    if ui.add_sized([64.0, 18.0], button).clicked() {
                        select = Some(index);
                    }
                    for value in [x, y] {
                        ui.add_sized(
                            [62.0, 18.0],
                            egui::Label::new(
                                egui::RichText::new(format!("{value:.3}"))
                                    .size(10.0)
                                    .monospace(),
                            ),
                        );
                    }
                    ui.add_sized(
                        [44.0, 18.0],
                        egui::Label::new(
                            egui::RichText::new(format!("{angle:.1}"))
                                .size(10.0)
                                .monospace(),
                        ),
                    );
                    let edit = ui.add_sized(
                        [100.0, 18.0],
                        egui::TextEdit::singleline(&mut name).hint_text(&hint),
                    );
                    if edit.lost_focus() && name != value {
                        rename = Some((index, name.clone()));
                    }
                    ui.end_row();
                }
            });
        if let Some(index) = select {
            self.component_selection = Some(index);
            self.focus_part(index);
            self.refresh_overlay();
        }
        if let Some((index, name)) = rename {
            let before = self.board.components.clone();
            self.board.components[index].value = name;
            self.history.push(etcharion_ops::Commit::components(
                "part name",
                before,
                self.board.components.clone(),
            ));
        }
    }

    /// Nets arrive with the netlist; the tab is here so the dock matches the
    /// reference instead of growing a new tab later.
    fn table_nets(&mut self, ui: &mut egui::Ui) {
        ui.weak(self.localizer.tr("status-planned"));
    }

    /// A small heading over a search-results section.
    fn section_header(&mut self, ui: &mut egui::Ui, key: &str) {
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(self.localizer.tr(key).to_uppercase())
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
        ui.separator();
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
            4 => match &self.dfm {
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
