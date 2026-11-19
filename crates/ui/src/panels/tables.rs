//! The bottom table: layers, apertures and findings.

use crate::*;

use super::drill::drill_rows;
use super::sections::{TableSection, sections_for};
use super::table_rows::{band, cell, header_height, row, row_height, tighten};

/// The Parts table's columns: caption key and the width the column keeps.
const PART_COLUMNS: [(&str, f32); 6] = [
    ("panel-reference", 64.0),
    ("panel-coord-x", 62.0),
    ("panel-coord-y", 62.0),
    ("panel-angle", 44.0),
    ("panel-side", 44.0),
    ("panel-name", 100.0),
];

/// How wide a layer's file name may draw in the dock's layer table.
const LAYER_NAME_WIDTH: f32 = 150.0;

/// The nets report's three columns: net, pins, references.
const NET_COLUMNS: [f32; 3] = [160.0, 48.0, 300.0];

/// What the aperture toolbar asked for this frame.
#[derive(Default)]
struct ApertureFilterActions {
    select: bool,
    select_all: bool,
    clear: bool,
    invert: bool,
}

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
        // The type chips gate picking, so they sit above the tabs rather than
        // inside the Layers tab: a technician who wants only the copper reaches
        // it without hunting.
        let counts = crate::SelectionFilter::KINDS
            .iter()
            .map(|kind| {
                self.board
                    .layers
                    .iter()
                    .filter(|layer| layer.kind() == *kind)
                    .count()
            })
            .collect::<Vec<_>>();
        if let Some(index) = kind_chips(
            ui,
            self.theme,
            &self.localizer,
            &crate::SelectionFilter::KINDS,
            &self.filter.kinds,
            &counts,
        ) {
            // A click flips the gate and nothing else: the flags are the state.
            self.filter.kinds[index] = !self.filter.kinds[index];
        }
        ui.horizontal_wrapped(|ui| {
            // The same chip the mode row and the units use: a filled chip means
            // "this is the one being shown" everywhere in the interface.
            for (index, key) in [
                (0, "tab-layers"),
                (1, "tab-apertures"),
                (2, "tab-drill"),
                (3, "tab-parts"),
                (4, "tab-nets"),
                (5, "tab-findings"),
            ] {
                let on = self.menus.table_tab == index;
                if crate::widgets::toggle_chip(ui, self.theme, on, self.localizer.tr(key)).clicked()
                {
                    self.menus.table_tab = index;
                }
            }
        });
        ui.separator();

        let needle = self.filters.table.trim().to_lowercase();
        // Both directions: a table's columns keep their widths, and whatever
        // does not fit scrolls here instead of widening the dock. The scroll is
        // the table region's, so the header and the rows move together and the
        // bar sits under the list rather than at the end of three hundred rows.
        let mut scroll = egui::ScrollArea::both()
            .id_salt("data-scroll")
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Leave room for the scrollbar, or the last column sits under
                // it and the numbers are unreadable at the edge.
                ui.set_max_width((ui.available_width() - 14.0).max(140.0));
                // One tab, one table: a search narrows the dock to the list in
                // front instead of stacking every table under its own heading.
                // An empty table says so itself rather than borrowing a
                // neighbour's rows.
                for section in sections_for(self.menus.table_tab, !needle.is_empty()) {
                    match section {
                        TableSection::Layers => self.table_layers(ui, &needle),
                        TableSection::Apertures => self.table_apertures(ui, &needle),
                        TableSection::Drill => self.table_drill(ui, &needle),
                        TableSection::Parts => self.table_parts(ui, &needle),
                        TableSection::Nets => self.table_nets(ui, &needle),
                        TableSection::Findings => self.table_findings(ui),
                    }
                }
            });
        // A search that leaves fewer rows than the offset would otherwise open
        // on an empty stretch; a new search starts at the top of its answers.
        if ui.data(|data| data.get_temp::<String>(needle_id()).as_deref() != Some(needle.as_str()))
        {
            ui.data_mut(|data| data.insert_temp(needle_id(), needle.clone()));
            if scroll.state.offset.y > 0.0 {
                scroll.state.offset.y = 0.0;
                scroll.state.store(ui.ctx(), scroll.id);
            }
        }

        self.table_footer(ui);
    }

    /// The buttons above the aperture list.
    fn aperture_filter_actions(&mut self, ui: &mut egui::Ui) -> ApertureFilterActions {
        let mut actions = ApertureFilterActions::default();
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button(self.localizer.tr("tab-select-apertures"))
                .on_hover_text(self.localizer.tr("tab-select-apertures-hint"))
                .clicked()
            {
                actions.select = true;
            }
            if ui
                .small_button(self.localizer.tr("tab-select-apertures-all"))
                .on_hover_text(self.localizer.tr("tab-select-apertures-all-hint"))
                .clicked()
            {
                actions.select_all = true;
            }
            if ui
                .small_button(self.localizer.tr("tab-clear-apertures"))
                .on_hover_text(self.localizer.tr("tab-clear-apertures-hint"))
                .clicked()
            {
                actions.clear = true;
            }
            if ui
                .small_button(self.localizer.tr("tab-invert-apertures"))
                .on_hover_text(self.localizer.tr("tab-invert-apertures-hint"))
                .clicked()
            {
                actions.invert = true;
            }
        });
        actions
    }

    /// One flat list of D-codes, as the reference has: apertures are numbered
    /// per file, but the dock lists a code once and the shape of the first layer
    /// that carries it.
    fn table_apertures(&mut self, ui: &mut egui::Ui, needle: &str) {
        let actions = self.aperture_filter_actions(ui);
        ui.add_space(4.0);
        // The rows outlive the loop, so the shell is free to change under them:
        // the codes are formatted once per board instead of once per frame.
        let rows = self.aperture_rows.rows(
            &self.board,
            &self.layers,
            &self.layout.language,
            &self.localizer,
        );
        let all_codes = rows.iter().map(|row| row.code).collect::<Vec<_>>();
        let mut toggle = None;
        let mut shown = 0usize;
        for row in rows.iter() {
            if !needle.is_empty()
                && !row.code_search.contains(needle)
                && !row.name_search.contains(needle)
            {
                continue;
            }
            shown += 1;
            let code = row.code;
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
                        egui::RichText::new(row.label.as_str()).monospace(),
                    );
                    if response.clicked() {
                        self.choose_flash_code(code);
                    }
                    response.on_hover_ui(|ui| {
                        widgets::aperture_thumb(ui, self.theme, &row.shape);
                    });
                } else {
                    ui.monospace(row.label.as_str());
                }
                ui.label(
                    egui::RichText::new(row.name.as_str())
                        .size(9.5)
                        .color(self.theme.text_secondary()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(egui::RichText::new(format!("{}", row.uses)).size(9.5));
                    ui.weak(
                        egui::RichText::new(format!("{} L", row.layers))
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                });
            });
        }
        if shown == 0 && !needle.is_empty() {
            ui.weak(self.localizer.tr("panel-no-match"));
        }
        if let Some((code, on)) = toggle {
            if on {
                self.filter.apertures_off.remove(&code);
            } else {
                self.filter.apertures_off.insert(code);
            }
            self.drop_filtered_selection();
        }
        if actions.select_all {
            self.filter.apertures_off.clear();
        }
        if actions.clear {
            self.filter.apertures_off.extend(all_codes.iter().copied());
            self.drop_filtered_selection();
        }
        if actions.invert {
            for code in &all_codes {
                if !self.filter.apertures_off.remove(code) {
                    self.filter.apertures_off.insert(*code);
                }
            }
            self.drop_filtered_selection();
        }
        if actions.select {
            self.select_checked_apertures();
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

    /// Findings list, grouped by rule.
    ///
    /// The severity filter and the search narrow the set first, then the set is
    /// folded into one row per rule. Opening a rule shows its findings, and
    /// clicking one focuses the board on it: its layer alone, the camera on the
    /// spot and the rule's other findings marked with arrows.
    pub(crate) fn table_findings(&mut self, ui: &mut egui::Ui) {
        let Some(report) = self.dfm.as_ref() else {
            ui.weak(self.localizer.tr("panel-run-dfm"));
            return;
        };
        if report.findings.is_empty() {
            ui.weak(self.localizer.tr("status-clean"));
            return;
        }
        let included = self.filtered_findings();
        if included.is_empty() {
            ui.weak(self.localizer.tr("dfm-filter-empty"));
            return;
        }
        crate::widgets::column_header(
            ui,
            &self.theme,
            &self.localizer,
            &[crate::widgets::HeaderCaption::new("panel-rule")],
            &[
                crate::widgets::HeaderCaption::new("panel-limit"),
                crate::widgets::HeaderCaption::new("panel-measured"),
            ],
        );
        let groups = self.finding_groups.groups(
            self.ui.dfm.report_epoch,
            self.dfm_filter,
            &self.ui.dfm.search,
            report,
            &included,
        );
        let mut clicked = None;
        for group in groups.iter() {
            let open = self.ui.dfm.open_rule.as_deref() == Some(group.rule.as_str());
            if widgets::finding_group_row(ui, group, open, &self.theme) {
                self.ui.dfm.open_rule = if open { None } else { Some(group.rule.clone()) };
            }
            if !open {
                continue;
            }
            for &index in &group.members {
                let Some(finding) = report.findings.get(index) else {
                    continue;
                };
                if widgets::finding_instance_row(
                    ui,
                    finding,
                    self.ui.dfm.locate == Some(index) || self.selected_finding == Some(index),
                    report.is_waived(index),
                    &self.theme,
                ) {
                    clicked = Some(index);
                }
            }
        }
        if let Some(index) = clicked {
            self.locate_finding(index);
        }
    }

    /// One row per layer: the Show checkbox decides whether a click may reach
    /// it, the rest is the reference program's columns in our vocabulary.
    fn table_layers(&mut self, ui: &mut egui::Ui, needle: &str) {
        crate::widgets::column_header(
            ui,
            &self.theme,
            &self.localizer,
            &[
                crate::widgets::HeaderCaption::new("filter-show"),
                crate::widgets::HeaderCaption::new("panel-layer").with_gap(22.0),
            ],
            &[
                crate::widgets::HeaderCaption::new("panel-objects"),
                crate::widgets::HeaderCaption::new("filter-type"),
            ],
        );
        let stencil = self.mode == Mode::Stencil;
        let height = row_height(ui);
        let mut shown = 0usize;
        for (index, row) in self.layers.iter().enumerate() {
            if stencil && !row.on_stencil() {
                continue;
            }
            if !needle.is_empty()
                && !row.name_lower.contains(needle)
                && !row.ty_lower.contains(needle)
            {
                continue;
            }
            shown += 1;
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
                // A file name is as long as the job says; the column keeps the
                // list's width and the hover shows the whole name.
                let mut name = cell(ui, LAYER_NAME_WIDTH, height);
                let text = egui::RichText::new(&row.name).size(10.5).color(if on {
                    self.theme.text_secondary()
                } else {
                    self.theme.text_tertiary()
                });
                name.add(egui::Label::new(text).truncate())
                    .on_hover_text(&row.name);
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
        if shown == 0 && !needle.is_empty() {
            ui.weak(self.localizer.tr("panel-no-match"));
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
        let rows = (0..self.board.components.len())
            .filter(|index| self.part_matches(*index, needle))
            .collect::<Vec<_>>();
        if rows.is_empty() {
            ui.weak(self.localizer.tr("panel-no-match"));
            return;
        }
        tighten(ui);
        self.parts_header(ui);
        let (range, leading, trailing) = band(ui, rows.len());
        ui.add_space(leading);
        for &index in &rows[range] {
            // One id per record: the rows above may be skipped, and a cell that
            // is being typed in must keep its editor when the band moves.
            ui.push_id(("part", index), |ui| self.part_row(ui, index));
        }
        ui.add_space(trailing);
        // A context-menu delete waits until every row is drawn: removing an
        // entry mid-loop would shift the indices the remaining rows read.
        if self.editors.part_delete.take().is_some() {
            self.delete_selected_part();
        }
    }

    /// The Parts table's caption row.
    fn parts_header(&mut self, ui: &mut egui::Ui) {
        let tertiary = self.theme.text_tertiary();
        let header = header_height(ui);
        row(ui, header, |ui| {
            for (key, width) in PART_COLUMNS {
                let mut cell = cell(ui, width, header);
                cell.add(
                    egui::Label::new(
                        egui::RichText::new(self.localizer.tr(key).to_uppercase())
                            .size(9.0)
                            .color(tertiary),
                    )
                    .truncate(),
                );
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

    /// One row: the designator, the position, the angle, the side and the name.
    fn part_row(&mut self, ui: &mut egui::Ui, index: usize) {
        let component = &self.board.components[index];
        let reference = component.reference.clone();
        let value = component.value.clone();
        let scale = crate::unit_scale(self.units_mil);
        let origin = self.board.origins.space();
        let origin = [origin.x.to_mm() as f32, origin.y.to_mm() as f32];
        let [x, y] = crate::oriented::relative(
            [
                component.position.x.to_mm() as f32,
                component.position.y.to_mm() as f32,
            ],
            origin,
        );
        let x = f64::from(x) * scale;
        let y = f64::from(y) * scale;
        let angle = component.rotation.get();
        // The side is what tells a bottom part from a top one in a table sorted
        // by designator, and the ODB++ reader used to lose it.
        let side = crate::object_info::side_name(&self.localizer, component.side);
        let hint = self.localizer.tr("panel-name");
        let height = row_height(ui);

        // The row is a click target before its cells are built, so a right-click
        // anywhere on it opens the menu while the cells added after it keep
        // their own clicks.
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), height),
            egui::Sense::click(),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                self.part_cell_reference(ui, index, &reference);
                for value in [x, y] {
                    let mut cell = cell(ui, 62.0, height);
                    cell.add(
                        egui::Label::new(
                            egui::RichText::new(format!("{value:.3}"))
                                .size(10.0)
                                .monospace(),
                        )
                        .truncate(),
                    );
                }
                self.part_cell_angle(ui, index, angle);
                let mut cell = cell(ui, 44.0, height);
                cell.add(egui::Label::new(egui::RichText::new(side).size(10.0)).truncate());
                self.part_cell_name(ui, index, &value, &hint);
            },
        );
        response.context_menu(|ui| {
            if ui.button(self.localizer.tr("part-delete")).clicked() {
                self.editors.component_selection = Some(index);
                self.editors.part_delete = Some(index);
                ui.close();
            }
        });
    }

    /// The editable designator; focusing it selects the part.
    fn part_cell_reference(&mut self, ui: &mut egui::Ui, index: usize, current: &str) {
        let mut cell = cell(ui, 64.0, row_height(ui));
        let mut edit = Self::part_edit(&cell);
        let active = edit
            .as_ref()
            .is_some_and(|edit| edit.index == index && edit.field == PartField::Reference);
        let mut text = if active {
            edit.as_ref()
                .map_or_else(String::new, |edit| edit.text.clone())
        } else {
            current.to_owned()
        };
        let response = cell.add(
            egui::TextEdit::singleline(&mut text)
                .desired_width(64.0)
                .font(egui::TextStyle::Monospace),
        );
        if response.gained_focus() && !active {
            edit = Some(PartEdit::new(
                index,
                PartField::Reference,
                current,
                0.0,
                &self.board.components,
            ));
            self.editors.component_selection = Some(index);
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
        Self::store_part_edit(&mut cell, &edit);
    }

    /// The editable angle in degrees.
    fn part_cell_angle(&mut self, ui: &mut egui::Ui, index: usize, current: f64) {
        let mut cell = cell(ui, 44.0, row_height(ui));
        let mut edit = Self::part_edit(&cell);
        let active = edit
            .as_ref()
            .is_some_and(|edit| edit.index == index && edit.field == PartField::Angle);
        let mut degrees = if active {
            edit.as_ref().map_or(current, |edit| edit.angle)
        } else {
            current
        };
        let response = cell.add(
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
        Self::store_part_edit(&mut cell, &edit);
    }

    /// The editable name; empty after a quick part.
    fn part_cell_name(&mut self, ui: &mut egui::Ui, index: usize, current: &str, hint: &str) {
        let mut cell = cell(ui, 100.0, row_height(ui));
        let mut edit = Self::part_edit(&cell);
        let active = edit
            .as_ref()
            .is_some_and(|edit| edit.index == index && edit.field == PartField::Name);
        let mut text = if active {
            edit.as_ref()
                .map_or_else(String::new, |edit| edit.text.clone())
        } else {
            current.to_owned()
        };
        let response = cell.add(
            egui::TextEdit::singleline(&mut text)
                .desired_width(100.0)
                .hint_text(hint),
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
        Self::store_part_edit(&mut cell, &edit);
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
        self.commit_part_edit("part designator", &edit);
    }

    /// Writes the name when it differs from the component's.
    fn commit_part_name(&mut self, edit: PartEdit) {
        if edit.text == self.board.components[edit.index].value {
            return;
        }
        self.board.components[edit.index].value = edit.text.clone();
        self.commit_part_edit("part name", &edit);
    }

    /// Writes the angle when it moved.
    fn commit_part_angle(&mut self, edit: PartEdit) {
        let current = self.board.components[edit.index].rotation.get();
        if (edit.angle - current).abs() < 1e-6 {
            return;
        }
        self.board.components[edit.index].rotation = etcharion_model::Deg::new(edit.angle);
        self.commit_part_edit("part angle", &edit);
        self.refresh_overlay();
    }

    /// Records the one component an editor rewrote, not the whole list.
    fn commit_part_edit(&mut self, label: &str, edit: &PartEdit) {
        let Some(after) = self.board.components.get(edit.index).cloned() else {
            return;
        };
        self.history.push(etcharion_ops::Commit::component_changed(
            label,
            edit.index,
            edit.before.clone(),
            after,
        ));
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
        // The extracted connectivity first: those are the nets a click can be
        // gated by, so they carry the Show boxes. The pin report below keeps the
        // names the source gave.
        let sizes = self.net_cache.sizes().to_vec();
        if sizes.is_empty() {
            ui.weak(self.localizer.tr("panel-no-nets"));
        } else {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-nets-picked"))
                    .size(9.0)
                    .color(self.theme.text_tertiary()),
            );
            egui::Grid::new("nets-picked-grid")
                .num_columns(2)
                .spacing([10.0, 2.0])
                .striped(true)
                .show(ui, |ui| {
                    for (id, count) in sizes.iter().enumerate() {
                        let mut on = self.filter.allows_net(Some(id as u32));
                        if ui.checkbox(&mut on, format!("N{id} · {count}")).changed() {
                            if on {
                                self.filter.nets_off.remove(&(id as u32));
                            } else {
                                self.filter.nets_off.insert(id as u32);
                            }
                        }
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
            ui.separator();
        }
        let report = self.net_report.report();
        if report.rows.is_empty() {
            ui.weak(self.localizer.tr("panel-no-nets"));
            return;
        }
        let header = header_height(ui);
        let body = row_height(ui);
        let mut shown = 0usize;
        egui::Grid::new("nets-grid")
            .num_columns(3)
            .spacing([10.0, 2.0])
            .striped(true)
            .show(ui, |ui| {
                for (header_text, width) in report.headers.iter().zip(NET_COLUMNS) {
                    let mut cell = cell(ui, width, header);
                    cell.add(
                        egui::Label::new(
                            egui::RichText::new(header_text.to_uppercase())
                                .size(9.0)
                                .color(self.theme.text_tertiary()),
                        )
                        .truncate(),
                    );
                }
                ui.end_row();
                for row in &report.rows {
                    if !needle.is_empty()
                        && !row.iter().any(|text| text.to_lowercase().contains(needle))
                    {
                        continue;
                    }
                    shown += 1;
                    // The reference list of a power net runs long; the column
                    // keeps its width and the hover names the whole thing.
                    for (text, width) in row.iter().zip(NET_COLUMNS) {
                        let mut cell = cell(ui, width, body);
                        cell.add(
                            egui::Label::new(egui::RichText::new(text).size(10.0).monospace())
                                .truncate(),
                        )
                        .on_hover_text(text);
                    }
                    ui.end_row();
                }
            });
        if shown == 0 && !needle.is_empty() {
            ui.weak(self.localizer.tr("panel-no-match"));
        }
    }

    /// Counts under the table.
    fn table_footer(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        let note = match self.menus.table_tab {
            2 => {
                let rows = drill_rows(&self.board);
                let hits: usize = rows.iter().map(|row| row.hits).sum();
                let slots: usize = rows.iter().map(|row| row.slots).sum();
                format!(
                    "{} {} · {hits} {} · {slots} {}",
                    rows.len(),
                    self.localizer.tr_count("unit-tool", rows.len() as i64),
                    self.localizer.tr_count("unit-hit", hits as i64),
                    self.localizer.tr_count("unit-slot", slots as i64)
                )
            }
            1 => {
                let total: usize = self.layers.iter().map(|layer| layer.apertures.len()).sum();
                format!(
                    "{total} {}",
                    self.localizer.tr_count("unit-aperture", total as i64)
                )
            }
            3 => {
                // The dock draws one table now, so the footer names that
                // table's count rather than falling through to the layers.
                let total = self.board.components.len();
                format!(
                    "{total} {}",
                    self.localizer.tr_count("unit-part", total as i64)
                )
            }
            4 => {
                // The nets tab counts the rows of the report the table shows:
                // one row per net, so the footer and the table cannot disagree.
                let total = self.net_report.report().rows.len();
                format!(
                    "{total} {}",
                    self.localizer.tr_count("unit-net", total as i64)
                )
            }
            5 => match &self.dfm {
                Some(report) => format!(
                    "{} {} · {} {}",
                    report.findings.len(),
                    self.localizer
                        .tr_count("unit-finding", report.findings.len() as i64),
                    report.count(etcharion_dfm::Severity::Warning),
                    self.localizer.tr("dfm-warn-short").to_lowercase()
                ),
                None => "—".to_owned(),
            },
            _ => format!(
                "{} {}",
                self.layers.len(),
                self.localizer
                    .tr_count("unit-layer", self.layers.len() as i64)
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

/// The id the dock keeps its last search under.
fn needle_id() -> egui::Id {
    egui::Id::new("table-needle")
}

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
    /// The component when the edit began, for one undo step.
    before: etcharion_model::Component,
}

impl Default for PartEdit {
    fn default() -> Self {
        Self {
            index: 0,
            field: PartField::Reference,
            text: String::new(),
            angle: 0.0,
            before: etcharion_model::Component::default(),
        }
    }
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
            before: components.get(index).cloned().unwrap_or_default(),
        }
    }
}
