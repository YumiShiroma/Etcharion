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
                (2, "tab-drill"),
                (3, "tab-parts"),
                (4, "tab-nets"),
                (5, "tab-findings"),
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
                        2 => self.table_drill(ui, &needle),
                        3 => self.table_parts(ui, &needle),
                        4 => self.table_nets(ui, &needle),
                        5 => jump = self.table_findings(ui),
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
                    self.section_header(ui, "tab-drill");
                    self.table_drill(ui, &needle);
                    ui.add_space(6.0);
                    self.section_header(ui, "tab-parts");
                    self.table_parts(ui, &needle);
                    ui.add_space(6.0);
                    self.section_header(ui, "tab-nets");
                    self.table_nets(ui, &needle);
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
                if self.ui.flash.armed() {
                    let selected = self.ui.flash.code == Some(code);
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

    /// One row per drill or mill tool: plating, hole class, size and counts.
    ///
    /// The Excellon header may mix plated and non-plated tools, so the table is
    /// built from `Layer::drill_tools` rather than from the layer kind.
    fn table_drill(&mut self, ui: &mut egui::Ui, needle: &str) {
        let quiet = self.theme.text_tertiary();
        let secondary = self.theme.text_secondary();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-tool").to_uppercase())
                    .size(9.0)
                    .color(quiet),
            );
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-plating").to_uppercase())
                    .size(9.0)
                    .color(quiet),
            );
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-hole-type").to_uppercase())
                    .size(9.0)
                    .color(quiet),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("panel-slots").to_uppercase())
                        .size(9.0)
                        .color(quiet),
                );
                ui.label(
                    egui::RichText::new(self.localizer.tr("panel-hits").to_uppercase())
                        .size(9.0)
                        .color(quiet),
                );
                ui.label(
                    egui::RichText::new(self.localizer.tr("panel-diameter").to_uppercase())
                        .size(9.0)
                        .color(quiet),
                );
            });
        });
        ui.separator();
        let rows = drill_rows(&self.board);
        let mut shown = 0usize;
        let mut current_layer = None;
        for row in &rows {
            let plating = crate::object_info::plating_name(&self.localizer, row.plating);
            let hole = crate::object_info::hole_kind_name(&self.localizer, row.hole);
            let kind = crate::object_info::drill_kind_name(&self.localizer, row.kind);
            let size = format!("{:.3}", row.diameter_nm as f64 / 1e6);
            let haystack = format!(
                "t{} {} {} {} {size} {}",
                row.code, row.layer_name, plating, hole, kind
            )
            .to_lowercase();
            if !needle.is_empty() && !haystack.contains(needle) {
                continue;
            }
            if current_layer != Some(row.layer) {
                current_layer = Some(row.layer);
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&row.layer_name).size(9.0).color(quiet));
            }
            shown += 1;
            ui.horizontal(|ui| {
                ui.monospace(format!("T{}", row.code));
                if row.kind == etcharion_model::DrillKind::Mill {
                    ui.label(egui::RichText::new(kind).size(9.0).color(secondary));
                }
                ui.label(egui::RichText::new(plating).size(9.5).color(secondary));
                ui.label(egui::RichText::new(hole).size(9.0).color(quiet));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.monospace(
                        egui::RichText::new(format!("{}", row.slots))
                            .size(9.5)
                            .color(secondary),
                    );
                    ui.monospace(
                        egui::RichText::new(format!("{}", row.hits))
                            .size(9.5)
                            .color(secondary),
                    );
                    ui.monospace(egui::RichText::new(size).size(9.5).color(secondary));
                });
            });
        }
        if shown == 0 {
            ui.weak(self.localizer.tr("panel-no-drill"));
        }
    }

    /// Findings list; returns the row to jump to.    /// Findings list; returns the row to jump to.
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
    /// A cell being edited keeps its buffer in egui's temporary data: egui's
    /// TextEdit stores only the cursor, so a per-frame copy would swallow every
    /// keystroke. The buffer is seeded when the cell gains focus and committed
    /// when it loses it.
    fn table_parts(&mut self, ui: &mut egui::Ui, needle: &str) {
        if self.board.components.is_empty() {
            ui.weak(self.localizer.tr("panel-no-components"));
            return;
        }
        let tertiary = self.theme.text_tertiary();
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
                    if !self.part_matches(index, needle) {
                        continue;
                    }
                    self.part_row(ui, index);
                    ui.end_row();
                }
            });
    }

    /// Whether a component is under the table's search.
    fn part_matches(&self, index: usize, needle: &str) -> bool {
        if needle.is_empty() {
            return true;
        }
        let component = &self.board.components[index];
        format!(
            "{} {} {}",
            component.reference, component.value, component.footprint
        )
        .to_lowercase()
        .contains(needle)
    }

    /// One row: the designator, the position, the angle and the name.
    fn part_row(&mut self, ui: &mut egui::Ui, index: usize) {
        let component = &self.board.components[index];
        let reference = component.reference.clone();
        let value = component.value.clone();
        let scale = if self.units_mil { 1.0 / 25.4 } else { 1.0 };
        let x = component.position.x.get() as f64 / 1e6 * scale;
        let y = component.position.y.get() as f64 / 1e6 * scale;
        let angle = component.rotation.get();
        let hint = self.localizer.tr("panel-name");

        self.part_cell_reference(ui, index, &reference);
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
        self.part_cell_angle(ui, index, angle);
        self.part_cell_name(ui, index, &value, &hint);
    }

    /// The editable designator; focusing it selects the part.
    fn part_cell_reference(&mut self, ui: &mut egui::Ui, index: usize, current: &str) {
        let mut edit = Self::part_edit(ui);
        let active = edit
            .as_ref()
            .is_some_and(|edit| edit.index == index && edit.field == PartField::Reference);
        let mut text = if active {
            edit.as_ref()
                .map_or_else(String::new, |edit| edit.text.clone())
        } else {
            current.to_owned()
        };
        let response = ui.add_sized(
            [64.0, 18.0],
            egui::TextEdit::singleline(&mut text).font(egui::TextStyle::Monospace),
        );
        if response.gained_focus() && !active {
            edit = Some(PartEdit::new(
                index,
                PartField::Reference,
                current,
                0.0,
                &self.board.components,
            ));
            self.component_selection = Some(index);
            self.focus_part(index);
            self.refresh_overlay();
        }
        if active {
            if let Some(edit) = edit.as_mut() {
                edit.text = text;
            }
            if response.lost_focus()
                && let Some(edit) = edit.take()
            {
                self.commit_part_reference(edit);
            }
        }
        Self::store_part_edit(ui, &edit);
    }

    /// The editable angle in degrees.
    fn part_cell_angle(&mut self, ui: &mut egui::Ui, index: usize, current: f64) {
        let mut edit = Self::part_edit(ui);
        let active = edit
            .as_ref()
            .is_some_and(|edit| edit.index == index && edit.field == PartField::Angle);
        let mut degrees = if active {
            edit.as_ref().map_or(current, |edit| edit.angle)
        } else {
            current
        };
        let response = ui.add_sized(
            [44.0, 18.0],
            egui::DragValue::new(&mut degrees)
                .speed(1.0)
                .range(-360.0..=360.0)
                .max_decimals(1)
                .suffix("°"),
        );
        if response.gained_focus() && !active {
            edit = Some(PartEdit::new(
                index,
                PartField::Angle,
                "",
                current,
                &self.board.components,
            ));
        }
        if active {
            if let Some(edit) = edit.as_mut() {
                edit.angle = degrees;
            }
            if (response.drag_stopped() || response.lost_focus())
                && let Some(edit) = edit.take()
            {
                self.commit_part_angle(edit);
            }
        }
        Self::store_part_edit(ui, &edit);
    }

    /// The editable name; empty after a quick part.
    fn part_cell_name(&mut self, ui: &mut egui::Ui, index: usize, current: &str, hint: &str) {
        let mut edit = Self::part_edit(ui);
        let active = edit
            .as_ref()
            .is_some_and(|edit| edit.index == index && edit.field == PartField::Name);
        let mut text = if active {
            edit.as_ref()
                .map_or_else(String::new, |edit| edit.text.clone())
        } else {
            current.to_owned()
        };
        let response = ui.add_sized(
            [100.0, 18.0],
            egui::TextEdit::singleline(&mut text).hint_text(hint),
        );
        if response.gained_focus() && !active {
            edit = Some(PartEdit::new(
                index,
                PartField::Name,
                current,
                0.0,
                &self.board.components,
            ));
        }
        if active {
            if let Some(edit) = edit.as_mut() {
                edit.text = text;
            }
            if response.lost_focus()
                && let Some(edit) = edit.take()
            {
                self.commit_part_name(edit);
            }
        }
        Self::store_part_edit(ui, &edit);
    }

    /// Writes a designator, refusing an empty or taken one.
    fn commit_part_reference(&mut self, edit: PartEdit) {
        let text = edit.text.trim().to_owned();
        if !windows::reference_available(&self.board.components, edit.index, &text) {
            self.saved = Some(self.localizer.tr(if text.is_empty() {
                "part-reference-empty"
            } else {
                "part-reference-taken"
            }));
            return;
        }
        self.board.components[edit.index].reference = text;
        self.history.push(etcharion_ops::Commit::components(
            "part designator",
            edit.before,
            self.board.components.clone(),
        ));
    }

    /// Writes the name when it differs from the component's.
    fn commit_part_name(&mut self, edit: PartEdit) {
        if edit.text == self.board.components[edit.index].value {
            return;
        }
        self.board.components[edit.index].value = edit.text;
        self.history.push(etcharion_ops::Commit::components(
            "part name",
            edit.before,
            self.board.components.clone(),
        ));
    }

    /// Writes the angle when it moved.
    fn commit_part_angle(&mut self, edit: PartEdit) {
        let current = self.board.components[edit.index].rotation.get();
        if (edit.angle - current).abs() < 1e-6 {
            return;
        }
        self.board.components[edit.index].rotation = etcharion_model::Deg::new(edit.angle);
        self.history.push(etcharion_ops::Commit::components(
            "part angle",
            edit.before,
            self.board.components.clone(),
        ));
        self.refresh_overlay();
    }

    /// The cell being edited, if any.
    fn part_edit(ui: &egui::Ui) -> Option<PartEdit> {
        ui.data(|data| data.get_temp(egui::Id::new(PART_EDIT)))
    }

    /// Keeps the cell buffer between frames.
    fn store_part_edit(ui: &mut egui::Ui, edit: &Option<PartEdit>) {
        let id = egui::Id::new(PART_EDIT);
        ui.data_mut(|data| {
            if let Some(edit) = edit {
                data.insert_temp(id, edit.clone());
            } else {
                data.remove_temp::<PartEdit>(id);
            }
        });
    }

    /// Nets named by the component pins, with their pins and references.
    fn table_nets(&mut self, ui: &mut egui::Ui, needle: &str) {
        let report = etcharion_ops::netlist_report(&self.board);
        if report.rows.is_empty() {
            ui.weak(self.localizer.tr("panel-no-nets"));
            return;
        }
        egui::Grid::new("nets-grid")
            .num_columns(3)
            .spacing([10.0, 2.0])
            .striped(true)
            .show(ui, |ui| {
                for header in &report.headers {
                    ui.label(
                        egui::RichText::new(header.to_uppercase())
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                }
                ui.end_row();
                for row in &report.rows {
                    if !needle.is_empty()
                        && !row.iter().any(|cell| cell.to_lowercase().contains(needle))
                    {
                        continue;
                    }
                    for cell in row {
                        ui.label(egui::RichText::new(cell).size(10.0).monospace());
                    }
                    ui.end_row();
                }
            });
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
            2 => {
                let rows = drill_rows(&self.board);
                let hits: usize = rows.iter().map(|row| row.hits).sum();
                let slots: usize = rows.iter().map(|row| row.slots).sum();
                format!(
                    "{} {} · {hits} {} · {slots} {}",
                    rows.len(),
                    self.localizer.tr("panel-tool").to_lowercase(),
                    self.localizer.tr("panel-hits").to_lowercase(),
                    self.localizer.tr("panel-slots").to_lowercase()
                )
            }
            1 => {
                let total: usize = self.layers.iter().map(|layer| layer.apertures.len()).sum();
                format!(
                    "{total} {}",
                    self.localizer.tr("tab-apertures").to_lowercase()
                )
            }
            4 => format!(
                "{} {}",
                etcharion_ops::netlist_report(&self.board).rows.len(),
                self.localizer.tr("tab-nets").to_lowercase()
            ),
            5 => match &self.dfm {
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

/// The id the parts table keeps its edit buffer under.
const PART_EDIT: &str = "part-edit";

/// Which cell of the parts table is being edited.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PartField {
    Reference,
    Name,
    Angle,
}

/// One cell's edit buffer, kept outside the frame so typing survives.
#[derive(Clone)]
struct PartEdit {
    index: usize,
    field: PartField,
    text: String,
    angle: f64,
    /// The component list when the edit began, for one undo step.
    before: Vec<etcharion_model::Component>,
}

impl Default for PartEdit {
    fn default() -> Self {
        Self {
            index: 0,
            field: PartField::Reference,
            text: String::new(),
            angle: 0.0,
            before: Vec::new(),
        }
    }
}

/// One tool of a drill or mill layer, with the counts the dock shows.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DrillRow {
    /// Layer position in the board.
    layer: usize,
    /// Layer name.
    layer_name: String,
    /// Tool code.
    code: u32,
    /// Tool diameter in nanometres.
    diameter_nm: i64,
    /// Plating.
    plating: etcharion_model::Plating,
    /// Drill or mill.
    kind: etcharion_model::DrillKind,
    /// Hole class.
    hole: etcharion_model::HoleKind,
    /// Flash hits.
    hits: usize,
    /// Slots and routed paths.
    slots: usize,
}

/// Collects every drill tool with its hits and slots.
///
/// The Excellon header can mix plated and non-plated tools, so the rows come
/// from `Layer::drill_tools` and count the layer's objects per code.
fn drill_rows(board: &Board) -> Vec<DrillRow> {
    let mut rows = Vec::new();
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Drill {
            continue;
        }
        for (code, aperture) in &layer.apertures {
            let tool = layer.drill_tools.get(code).copied().unwrap_or_default();
            let mut hits = 0;
            let mut slots = 0;
            for object in &layer.objects {
                if object.aperture != *code {
                    continue;
                }
                match object.kind {
                    ObjectKind::Flash => hits += 1,
                    ObjectKind::Trace | ObjectKind::Arc => slots += 1,
                    _ => {}
                }
            }
            let diameter_nm = match &aperture.shape {
                etcharion_model::ApertureShape::Circle { diameter } => diameter.get(),
                _ => 0,
            };
            rows.push(DrillRow {
                layer: layer_index,
                layer_name: layer.name.clone(),
                code: *code,
                diameter_nm,
                plating: tool.plating,
                kind: tool.kind,
                hole: tool.hole,
                hits,
                slots,
            });
        }
    }
    rows
}

impl PartEdit {
    fn new(
        index: usize,
        field: PartField,
        text: &str,
        angle: f64,
        components: &[etcharion_model::Component],
    ) -> Self {
        Self {
            index,
            field,
            text: text.to_owned(),
            angle,
            before: components.to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{
        Aperture, ApertureShape, DrillKind, DrillTool, HoleKind, Layer, LayerSide, Nm, Plating,
        Point,
    };

    fn flash(layer: &mut Layer, code: u32, x: i64, y: i64) {
        layer.add_object(
            ObjectKind::Flash,
            code,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
    }

    #[test]
    fn tool_rows_count_hits_and_slots_per_tool() {
        let mut drill = Layer::new("board.drl", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(400_000),
                },
            },
        );
        drill.apertures.insert(
            2,
            Aperture {
                code: 2,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(3_200_000),
                },
            },
        );
        drill.drill_tools.insert(
            1,
            DrillTool {
                plating: Plating::Plated,
                kind: DrillKind::Drill,
                hole: HoleKind::Via,
            },
        );
        drill.drill_tools.insert(
            2,
            DrillTool {
                plating: Plating::NonPlated,
                kind: DrillKind::Drill,
                hole: HoleKind::Component,
            },
        );
        flash(&mut drill, 1, 0, 0);
        flash(&mut drill, 1, 1_000_000, 0);
        drill.add_object(
            ObjectKind::Trace,
            1,
            Nm::new(400_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(1_000_000), Nm::ZERO),
            ],
            &[],
        );
        flash(&mut drill, 2, 5_000_000, 0);
        let mut board = Board::new();
        board.push(drill);

        let rows = drill_rows(&board);
        assert_eq!(rows.len(), 2);
        let via = rows.iter().find(|row| row.code == 1).expect("T1");
        assert_eq!(via.hits, 2);
        assert_eq!(via.slots, 1);
        assert_eq!(via.plating, Plating::Plated);
        assert_eq!(via.hole, HoleKind::Via);
        assert_eq!(via.diameter_nm, 400_000);
        let mounting = rows.iter().find(|row| row.code == 2).expect("T2");
        assert_eq!(mounting.hits, 1);
        assert_eq!(mounting.slots, 0);
        assert_eq!(mounting.plating, Plating::NonPlated);
        assert_eq!(mounting.hole, HoleKind::Component);
    }

    #[test]
    fn artwork_layers_contribute_no_tool_rows() {
        let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        flash(&mut copper, 10, 0, 0);
        let mut board = Board::new();
        board.push(copper);
        assert!(drill_rows(&board).is_empty());
    }
}
