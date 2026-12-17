//! The bottom table: layers, apertures and findings.

use crate::*;

use super::sections::{TableSection, sections_for};
use super::table_rows::{band, cell, header_height, row, row_height, search_row, striped_row};

/// How wide a layer's file name may draw in the dock's layer table.
const LAYER_NAME_WIDTH: f32 = 150.0;

/// The nets report's three columns: net, pins, references.
const NET_COLUMNS: [f32; 3] = [160.0, 48.0, 300.0];

/// Height reserved under the scrolling rows for the dock's count line.
const TABLE_FOOTER_HEIGHT: f32 = 30.0;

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
        let filter_meta = if self.filter.is_active() {
            self.localizer.tr("filter-active")
        } else {
            String::new()
        };
        self.panel_header(ui, "panel-selection-filter", &filter_meta);
        // The row is a whole row tall and the field fills it: the strip of
        // dock above the glyphs used to answer no click, and the owner had to
        // hit the text itself to search.
        let hint = self.localizer.tr("panel-search");
        let field = search_row(ui, &mut self.filters.table, &hint);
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
            self.drop_filtered_selection();
        }
        let tabs = [
            ("tab-layers", 0),
            ("tab-apertures", 1),
            ("tab-drill", 2),
            ("tab-parts", 3),
            ("tab-nets", 4),
            ("tab-findings", 5),
        ]
        .map(|(key, index)| (self.localizer.tr(key), self.menus.table_tab == index));
        if let Some(index) = crate::ui_kit::tab_bar(ui, self.theme, &tabs) {
            self.menus.table_tab = index;
        }
        ui.separator();
        let mut aperture_actions = if self.menus.table_tab == 1 {
            Some(self.aperture_filter_actions(ui))
        } else {
            None
        };

        let needle = self.filters.table.trim().to_lowercase();
        // Only the rows scroll: the title, search, chips, tabs and footer stay
        // in place. The footer keeps its reserve below the viewport so a long
        // list cannot hide the count or the panel below it.
        let viewport = (ui.available_height() - TABLE_FOOTER_HEIGHT).max(80.0);
        // Both directions: a table's columns keep their widths, and whatever
        // does not fit scrolls here instead of widening the dock.
        let mut scroll = egui::ScrollArea::both()
            .id_salt("data-scroll")
            .max_height(viewport)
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
                        TableSection::Apertures => self.table_apertures(
                            ui,
                            &needle,
                            aperture_actions.take().unwrap_or_default(),
                        ),
                        TableSection::Drill => self.table_drill(ui, &needle),
                        TableSection::Parts => self.table_parts(ui, &needle),
                        TableSection::Nets => self.table_nets(ui, &needle),
                        TableSection::Findings => self.table_findings(ui),
                    }
                }
            });
        // A new search or another tab starts at the top of its list; toggling a
        // flag keeps the row in view under the hand that clicked it.
        let needle_changed = ui
            .data(|data| data.get_temp::<String>(needle_id()).as_deref() != Some(needle.as_str()));
        let tab_changed =
            ui.data(|data| data.get_temp::<usize>(tab_id()) != Some(self.menus.table_tab));
        if needle_changed || tab_changed {
            ui.data_mut(|data| {
                data.insert_temp(needle_id(), needle.clone());
                data.insert_temp(tab_id(), self.menus.table_tab);
            });
            if scroll.state.offset != egui::Vec2::ZERO {
                scroll.state.offset = egui::Vec2::ZERO;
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
    fn table_apertures(&mut self, ui: &mut egui::Ui, needle: &str, actions: ApertureFilterActions) {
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
        // Which rows the search left, in order. Only the band in view is built:
        // a table of four thousand codes used to lay out every row per frame.
        let shown: Vec<usize> = (0..rows.len())
            .filter(|index| {
                let row = &rows[*index];
                needle.is_empty()
                    || row.code_search.contains(needle)
                    || row.name_search.contains(needle)
            })
            .collect();
        let mut toggle = None;
        let height = row_height(ui);
        let (range, leading, trailing) = band(ui, shown.len());
        ui.add_space(leading);
        for &index in &shown[range.clone()] {
            let entry = &rows[index];
            let code = entry.code;
            let mut on = self.filter.allows_aperture(code);
            ui.push_id(("aperture", code), |ui| {
                row(ui, height, |ui| {
                    if ui.checkbox(&mut on, "").changed() {
                        toggle = Some((code, on));
                    }
                    // While Add flash is armed the code is a choice, not a
                    // label: clicking it is how the tool learns what to place.
                    if self.ui.flash.armed() {
                        let selected = self.ui.flash.code == Some(code);
                        let response = ui.selectable_label(
                            selected,
                            egui::RichText::new(entry.label.as_str()).monospace(),
                        );
                        if response.clicked() {
                            self.choose_flash_code(code);
                        }
                        response.on_hover_ui(|ui| {
                            widgets::aperture_thumb(ui, self.theme, &entry.shape);
                        });
                    } else {
                        ui.monospace(entry.label.as_str());
                    }
                    ui.label(
                        egui::RichText::new(entry.name.as_str())
                            .size(10.5)
                            .color(self.theme.text_secondary()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(egui::RichText::new(format!("{}", entry.uses)).size(10.5));
                        ui.weak(
                            egui::RichText::new(format!("{} L", entry.layers))
                                .size(10.5)
                                .color(self.theme.text_tertiary()),
                        );
                    });
                });
            });
        }
        ui.add_space(trailing);
        if shown.is_empty() && !needle.is_empty() {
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
        if self.selection.is_some_and(|hit| !self.hit_allowed(hit)) {
            self.selection = None;
        }
        let before = self.multi_selection.len();
        let kept: Vec<Hit> = self
            .multi_selection
            .iter()
            .copied()
            .filter(|hit| self.hit_allowed(*hit))
            .collect();
        self.multi_selection = kept;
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
    ///
    /// The rows are flattened into one list and only the band in view is built:
    /// a rule with thousands of findings used to build every member per frame.
    /// Flattening costs one index per row and formats nothing, so the order,
    /// the group headers and the clicks are the ones the nested loops produced.
    pub(crate) fn table_findings(&mut self, ui: &mut egui::Ui) {
        let included = self.filtered_findings();
        let Some(report) = self.dfm.as_ref() else {
            ui.weak(self.localizer.tr("panel-run-dfm"));
            return;
        };
        if report.findings.is_empty() {
            ui.weak(self.localizer.tr("status-clean"));
            return;
        }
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
            &self.ui.dfm.filter,
            &self.ui.dfm.search,
            report,
            included.as_slice(),
        );
        let open = self.ui.dfm.open_rule.clone();
        let rows = finding_rows(
            &self.ui.dfm.waivers,
            &groups,
            open.as_deref(),
            &report.profile,
        );
        let mut clicked = None;
        let mut unwaive = None;
        let mut bulk = None;
        let mut toggle = None;
        let (range, leading, trailing) = band(ui, rows.len());
        ui.add_space(leading);
        for entry in &rows[range.clone()] {
            match *entry {
                FindingRow::Group(index) => {
                    let group = &groups[index];
                    let unfolded = open.as_deref() == Some(group.rule.as_str());
                    match crate::finding_rows::finding_group_row(
                        ui,
                        group,
                        unfolded,
                        &self.localizer,
                        &self.theme,
                    ) {
                        Some(crate::finding_rows::GroupAction::Toggle) => toggle = Some(index),
                        Some(crate::finding_rows::GroupAction::WaiveLayer(layer)) => {
                            let count = rule_instances(report, &group.rule, Some(&layer));
                            bulk = Some((group.rule.clone(), Some(layer), count));
                        }
                        Some(crate::finding_rows::GroupAction::WaiveAll) => {
                            let count = rule_instances(report, &group.rule, None);
                            bulk = Some((group.rule.clone(), None, count));
                        }
                        None => {}
                    }
                }
                FindingRow::Waiver(index) => {
                    if let Some(waiver) = self.ui.dfm.waivers.get(index)
                        && waiver_row(ui, waiver, report, &self.localizer, &self.theme)
                    {
                        unwaive = Some((
                            waiver.rule.clone(),
                            waiver.layer.clone(),
                            waiver.profile.clone(),
                        ));
                    }
                }
                FindingRow::Member(index) => {
                    if member_row(
                        ui,
                        report,
                        index,
                        self.ui.dfm.locate == Some(index),
                        self.ui.dfm.selected == Some(index),
                        &self.theme,
                    ) {
                        clicked = Some(index);
                    }
                }
            }
        }
        ui.add_space(trailing);
        if let Some(index) = toggle {
            self.toggle_group(&groups, open.as_deref(), index);
        }
        if let Some((rule, layer, count)) = bulk {
            self.ui.dfm.bulk_target = Some((rule, layer));
            self.ui.dfm.bulk_count = count;
            self.ui.dfm.waiver_reason.clear();
        }
        if let Some(index) = clicked {
            self.locate_finding(index);
        }
        if let Some((rule, layer, profile)) = unwaive {
            self.unwaive_rule(&rule, layer.as_deref(), profile.as_deref());
        }
    }

    /// Applies a click on a rule header: folds or unfolds the rule, and a rule
    /// that just opened puts its first finding in the card.
    fn toggle_group(
        &mut self,
        groups: &[crate::widgets::FindingGroup],
        open: Option<&str>,
        index: usize,
    ) {
        let group = &groups[index];
        let unfolded = open == Some(group.rule.as_str());
        self.ui.dfm.open_rule = if unfolded {
            None
        } else {
            Some(group.rule.clone())
        };
        if !unfolded {
            // The card follows the list: a rule the reader unfolds puts its
            // worst finding in the card, without moving the camera.
            self.leave_locate();
            self.ui.dfm.select_group(&group.members);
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
        let mut filter_changed = false;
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
                    filter_changed = true;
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
                            .size(10.5)
                            .monospace()
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(row.ty.to_string())
                            .size(10.5)
                            .color(self.theme.text_tertiary()),
                    );
                });
            });
        }
        if filter_changed {
            self.drop_filtered_selection();
        }
        if shown == 0 && !needle.is_empty() {
            ui.weak(self.localizer.tr("panel-no-match"));
        }
    }
    /// Nets named by the component pins, with their pins and references.
    ///
    /// Both lists are banded: the dock opens on a board with thousands of nets,
    /// and a grid in a scroll area builds every row it is given.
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
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            self.picked_nets(ui, &sizes);
            ui.add_space(8.0);
            ui.separator();
        }
        let report = self.net_report.report();
        if report.rows.is_empty() {
            ui.weak(self.localizer.tr("panel-no-nets"));
            return;
        }
        let shown: Vec<usize> = (0..report.rows.len())
            .filter(|index| {
                needle.is_empty()
                    || report
                        .search
                        .get(*index)
                        .is_some_and(|haystack| haystack.contains(needle))
            })
            .collect();
        self.net_header(ui, &report);
        let height = row_height(ui);
        let (range, leading, trailing) = band(ui, shown.len());
        ui.add_space(leading);
        for &index in &shown[range.clone()] {
            let row = &report.rows[index];
            striped_row(ui, height, index % 2 == 1, |ui| {
                // The grid this replaced spaced its columns ten points apart.
                ui.spacing_mut().item_spacing.x = 10.0;
                for (text, width) in row.iter().zip(NET_COLUMNS) {
                    let mut cell = cell(ui, width, height);
                    cell.add(
                        egui::Label::new(egui::RichText::new(text).size(10.5).monospace())
                            .truncate(),
                    )
                    .on_hover_text(text);
                }
            });
        }
        ui.add_space(trailing);
        if shown.is_empty() && !needle.is_empty() {
            ui.weak(self.localizer.tr("panel-no-match"));
        }
    }

    /// The extracted nets as Show boxes, banded like the report below them.
    fn picked_nets(&mut self, ui: &mut egui::Ui, sizes: &[usize]) {
        let height = row_height(ui);
        let (range, leading, trailing) = band(ui, sizes.len());
        ui.add_space(leading);
        let mut filter_changed = false;
        for (id, count) in sizes.iter().enumerate().skip(range.start).take(range.len()) {
            striped_row(ui, height, id % 2 == 1, |ui| {
                let mut on = self.filter.allows_net(Some(id as u32));
                if ui.checkbox(&mut on, format!("N{id} · {count}")).changed() {
                    if on {
                        self.filter.nets_off.remove(&(id as u32));
                    } else {
                        self.filter.nets_off.insert(id as u32);
                    }
                    filter_changed = true;
                }
            });
        }
        if filter_changed {
            self.drop_filtered_selection();
        }
        ui.add_space(trailing);
    }

    /// The nets report's caption row, at the columns the rows use.
    fn net_header(&mut self, ui: &mut egui::Ui, report: &etcharion_ops::Report) {
        let height = header_height(ui);
        let tertiary = self.theme.text_tertiary();
        row(ui, height, |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (header_text, width) in report.headers.iter().zip(NET_COLUMNS) {
                let mut cell = cell(ui, width, height);
                cell.add(
                    egui::Label::new(
                        egui::RichText::new(header_text.to_uppercase())
                            .size(10.5)
                            .color(tertiary),
                    )
                    .truncate(),
                );
            }
        });
    }

    /// Counts under the table.
    fn table_footer(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        let note = match self.menus.table_tab {
            2 => {
                let rows =
                    self.drill_rows
                        .rows(&self.board, &self.localizer, &self.layout.language);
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
                Some(report) => {
                    let epoch = self.ui.dfm.report_epoch;
                    let [_, warnings, _] = self.finding_counts.counts(epoch, report);
                    format!(
                        "{} {} · {} {}",
                        report.findings.len(),
                        self.localizer
                            .tr_count("unit-finding", report.findings.len() as i64),
                        warnings,
                        self.localizer.tr("dfm-warn-short").to_lowercase()
                    )
                }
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
                .size(10.5)
                .color(self.theme.text_tertiary()),
        );
    }
}

/// One line of the findings tab: a rule's header, or one finding under it.
#[derive(Clone, Copy)]
enum FindingRow {
    /// The header of the group at this index.
    Group(usize),
    /// The rule waiver at this index of the session's waiver list.
    Waiver(usize),
    /// The finding at this index of the report.
    Member(usize),
}

/// The rows of the checklist: a group, its rule waivers, then its members.
fn finding_rows(
    waivers: &[etcharion_dfm::Waiver],
    groups: &[crate::widgets::FindingGroup],
    open: Option<&str>,
    profile: &str,
) -> Vec<FindingRow> {
    let mut rows = Vec::new();
    for (index, group) in groups.iter().enumerate() {
        rows.push(FindingRow::Group(index));
        for (waiver_index, waiver) in waivers.iter().enumerate() {
            let same_profile = waiver.profile.as_deref().is_none_or(|made| made == profile);
            if waiver.position_mm.is_none() && waiver.rule == group.rule && same_profile {
                rows.push(FindingRow::Waiver(waiver_index));
            }
        }
        if open == Some(group.rule.as_str()) {
            rows.extend(
                group
                    .members
                    .iter()
                    .map(|member| FindingRow::Member(*member)),
            );
        }
    }
    rows
}

/// One `waived: N` line with its un-waive; returns whether it was clicked.
fn waiver_row(
    ui: &mut egui::Ui,
    waiver: &etcharion_dfm::Waiver,
    report: &etcharion_dfm::Report,
    localizer: &Localizer,
    theme: &Theme,
) -> bool {
    let instances = waiver_instances(report, waiver);
    let shown = if instances > 0 {
        instances
    } else {
        waiver.count_at_time.unwrap_or(0)
    };
    let mut unwaive = false;
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        let label = ui.label(
            egui::RichText::new(
                localizer.tr_args("dfm-waived-count", &[("count", shown.to_string())]),
            )
            .size(10.5)
            .color(theme.ok()),
        );
        if let Some(reason) = &waiver.reason {
            label.on_hover_text(reason);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(localizer.tr("dfm-unwaive")).size(10.5))
                        .frame(false),
                )
                .clicked()
            {
                unwaive = true;
            }
        });
    });
    unwaive
}

/// One finding inside an open group; returns whether it was clicked.
fn member_row(
    ui: &mut egui::Ui,
    report: &etcharion_dfm::Report,
    index: usize,
    located: bool,
    selected: bool,
    theme: &Theme,
) -> bool {
    let Some(finding) = report.findings.get(index) else {
        return false;
    };
    crate::finding_rows::finding_instance_row(
        ui,
        finding,
        located || selected,
        report.is_waived(index),
        theme,
    )
}

/// The instances one rule carries on `layer`, or on every layer when absent.
fn rule_instances(report: &etcharion_dfm::Report, rule: &str, layer: Option<&str>) -> usize {
    report
        .findings
        .iter()
        .filter(|finding| finding.rule == rule && layer.is_none_or(|layer| finding.layer == layer))
        .map(|finding| finding.count)
        .sum()
}

/// The instances one rule waiver accepts in this report.
///
/// Counts are instances, not findings: `mask.expansion` reports one finding per
/// opening, and a clearance rule folds many sites into one finding with a
/// count, so both read as the number of places the decision covers.
fn waiver_instances(report: &etcharion_dfm::Report, waiver: &etcharion_dfm::Waiver) -> usize {
    report
        .findings
        .iter()
        .filter(|finding| waiver.accepts(finding, &report.profile))
        .map(|finding| finding.count)
        .sum()
}

/// The id the dock keeps its last search under.
fn needle_id() -> egui::Id {
    egui::Id::new("table-needle")
}

/// The id the dock keeps the tab its scroll offset belongs to.
fn tab_id() -> egui::Id {
    egui::Id::new("table-tab")
}
