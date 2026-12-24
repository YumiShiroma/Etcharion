//! The Reports window: six tabs over a chosen layer scope.
//!
//! `Run` fills the table from the board, `Save` writes it as CSV, and `Print`
//! waits for the export dialog (#27). Test points have no extractor yet, so the
//! tab says so instead of showing an empty table that looks broken.

use etcharion_ops::Report;

use super::print::printer_available;
use super::reports_sort::{ReportSort, next_sort, ordered_indices};
use crate::windows::stable_window::{
    RectForce, WindowSize, bound_content, keep_window_rect, sized_window,
};
use crate::*;

/// The stable size of the Reports window: the tab strip, the scope row, the
/// table and the footer open at 760 by 520; a drag may reach 1100 by 780 and
/// never below 600 by 380, where the scope row still fits on one line.
///
/// The footer is reserved below the table rather than taken from a panel: the
/// table's column rules paint to its parent's full height, so a panel's fill
/// has to come after the table to cover them.
pub(crate) const REPORTS_WINDOW: WindowSize =
    WindowSize::new([760.0, 520.0], [600.0, 380.0], [1100.0, 780.0]);

/// Height the detail line and the Save/Print row need below the table.
const REPORTS_FOOTER_RESERVE: f32 = 84.0;

/// The print preview: a page of monospaced table, not the window's grid.
pub(crate) const REPORT_PRINT_WINDOW: WindowSize =
    WindowSize::new([760.0, 600.0], [520.0, 380.0], [1100.0, 850.0]);

/// The Reports window and the table it last built.
#[derive(Default)]
pub(crate) struct ReportsUi {
    /// Whether the window is open.
    pub(crate) open: bool,
    /// Active tab, in the order of the reference.
    pub(crate) tab: usize,
    /// `None` means every layer.
    pub(crate) scope: Option<usize>,
    /// Keep only entries without a definition.
    pub(crate) undefined_only: bool,
    /// The table `Run` produced.
    pub(crate) report: Report,
    /// Which document the table was built from.
    ///
    /// A report names one board; saving after a document switch must rebuild
    /// it rather than write rows of the board that used to be in front.
    pub(crate) document: Option<crate::documents::DocumentId>,
    /// Row the keyboard cursor sits on, if any.
    pub(crate) selected_row: Option<usize>,
    /// Column and direction the table is ordered by; `None` is report order.
    sort: ReportSort,
    /// Row the table should scroll to on this frame.
    scroll_row: Option<usize>,
    /// Text a row has to contain to be listed.
    pub(crate) filter: String,
    /// Forces the computed rect while the frame egui remembers differs.
    pub(crate) rect_force: RectForce,
    /// The print preview is open.
    pub(crate) print_preview: bool,
}

/// The tabs, in the reference's order.
const TABS: [&str; 6] = [
    "reports-dcodes",
    "reports-bom",
    "reports-netlist",
    "reports-centroids",
    "reports-nc",
    "reports-testpoints",
];

/// Test points: copper pads large enough for a probe, with the net each falls in.
///
/// The connectivity pass runs here rather than in `ops`, because the netlist is
/// a crate of its own and the reports crate may not reach it; a probe point
/// without its net would name a pad the technician cannot find on a schematic.
fn testpoint_report(board: &etcharion_model::Board, scope: Option<usize>) -> Report {
    let points = etcharion_netlist::testpoints::select(
        board,
        etcharion_netlist::testpoints::default_minimum_nm(),
    );
    let nets = etcharion_netlist::extract(board).net_map();
    let mm = |value: i64| format!("{:.3}", Nm::new(value).to_mm());
    let mut report = Report {
        headers: ["X (mm)", "Y (mm)", "Pad (mm)", "Layer", "Net"]
            .iter()
            .map(|header| (*header).to_owned())
            .collect(),
        rows: Vec::new(),
        search: Vec::new(),
        datum: None,
    };
    for point in points {
        if scope.is_some_and(|index| index != point.layer_index) {
            continue;
        }
        let net = nets
            .get(&(point.layer_index, point.object))
            .map_or_else(|| "—".to_owned(), |net| format!("N{net}"));
        report.rows.push(vec![
            mm(point.position[0]),
            mm(point.position[1]),
            mm(point.diameter_nm),
            point.layer.clone(),
            net,
        ]);
    }
    report
}

/// The table of one tab over one board.
///
/// The dialog's Run, its Save and the tests all call this, so a row read from
/// the table is the row that leaves as CSV.
fn build_report(
    board: &etcharion_model::Board,
    tab: usize,
    scope: Option<usize>,
    undefined: bool,
) -> Report {
    match tab {
        0 => etcharion_ops::d_code_report(board, scope, undefined),
        1 => etcharion_ops::bom_report(board, undefined),
        2 => etcharion_ops::netlist_report(board),
        3 => etcharion_ops::centroid_report(board),
        4 => etcharion_ops::nc_tools_report(board),
        5 => testpoint_report(board, scope),
        _ => Report::default(),
    }
}

/// The document a report was read from, as a CSV note names it.
fn document_name(document: crate::documents::DocumentId) -> &'static str {
    match document {
        crate::documents::DocumentId::Source => "source",
        crate::documents::DocumentId::Panel => "panel",
        crate::documents::DocumentId::Stencil => "stencil",
    }
}

/// The whole table as CSV: the datum note, the header and every row.
fn report_csv(report: &Report, document: crate::documents::DocumentId, sort: ReportSort) -> String {
    let mut text = String::new();
    if let Some(datum) = &report.datum {
        text.push_str(&format!(
            "# datum: {datum}; document: {}\n",
            document_name(document)
        ));
    }
    text.push_str(
        &report
            .headers
            .iter()
            .map(|header| csv_cell(header))
            .collect::<Vec<_>>()
            .join(","),
    );
    text.push('\n');
    for index in ordered_indices(report, sort) {
        let Some(row) = report.rows.get(index) else {
            continue;
        };
        text.push_str(
            &row.iter()
                .map(|cell| csv_cell(cell))
                .collect::<Vec<_>>()
                .join(","),
        );
        text.push('\n');
    }
    text
}

/// Escapes one CSV cell.
fn csv_cell(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

impl Shell {
    /// Opens the window and runs the first tab.
    pub(crate) fn open_reports(&mut self) {
        self.ui.reports.open = true;
        self.ui.reports.sort = None;
        self.run_report();
    }

    /// Builds the table of the active tab from the document in front.
    pub(crate) fn run_report(&mut self) {
        let scope = self.ui.reports.scope;
        let undefined = self.ui.reports.undefined_only;
        self.ui.reports.report = build_report(&self.board, self.ui.reports.tab, scope, undefined);
        if self
            .ui
            .reports
            .sort
            .is_some_and(|(column, _)| column >= self.ui.reports.report.headers.len())
        {
            self.ui.reports.sort = None;
        }
        self.ui.reports.document = Some(self.ui.documents.active);
        self.ui.reports.selected_row = None;
        self.ui.reports.scroll_row = None;
        self.saved = Some(format!(
            "{} · {}",
            self.localizer.tr(TABS[self.ui.reports.tab]),
            self.ui.reports.report.rows.len()
        ));
    }

    /// Rebuilds an open report so it names the document now in front.
    ///
    /// A window left open across a project open or a Panel build would
    /// otherwise keep the previous board's rows, and its Save would write
    /// them beside a live Parts table that already shows the new one.
    pub(crate) fn refresh_open_report(&mut self) {
        if self.ui.reports.open {
            self.run_report();
        }
    }

    /// Sends the table to the default printer as plain text.
    ///
    /// CUPS renders text itself, so the sheet is the table and nothing else; the
    /// board plot has its own dialog. Without CUPS the button stays disabled
    /// with the reason on hover.
    pub(crate) fn print_report(&mut self) {
        let Some((text, rows)) = self.report_print_text() else {
            self.saved = Some(self.localizer.tr("reports-empty"));
            return;
        };
        let title = self.localizer.tr(TABS[self.ui.reports.tab]);
        let path =
            std::env::temp_dir().join(format!("etcharion-report-{}.txt", std::process::id()));
        let work_path = path.clone();
        match self.files.io.start(move || {
            let result = print_sheet(&work_path, &title, &text);
            std::fs::remove_file(&work_path).ok();
            IoResult::ReportPrinted { rows, result }
        }) {
            IoStart::Started => {}
            IoStart::Busy => self.saved = Some(self.localizer.tr("status-busy")),
            IoStart::Failed(error) => self.saved = Some(format!("print: {error}")),
        }
    }

    /// The table as the printer will read it: fixed-width columns, not tabs.
    ///
    /// The preview and the spooled file are the same string, so what the
    /// operator sees is what `lp` receives.
    fn report_print_text(&self) -> Option<(String, usize)> {
        let report = &self.ui.reports.report;
        if report.headers.is_empty() {
            return None;
        }
        let title = self.localizer.tr(TABS[self.ui.reports.tab]);
        let rows = ordered_indices(report, self.ui.reports.sort)
            .into_iter()
            .filter_map(|index| report.rows.get(index).cloned())
            .collect::<Vec<_>>();
        Some((
            report_table_text(&title, &report.headers, &rows),
            rows.len(),
        ))
    }

    /// What the printer will receive, before it receives it.
    pub(crate) fn report_print_preview_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.reports.print_preview;
        let screen = crate::window_area(&self.layout, ctx);
        let target =
            REPORT_PRINT_WINDOW.open_rect(self.layout.windows.get("report-print").copied(), screen);
        let forcing = self.ui.reports.rect_force.step(open, target);
        let mut print = false;
        let mut close = false;
        let quiet = self.theme.text_tertiary();
        let window = sized_window(
            self.localizer.tr("reports-print-preview"),
            "report-print",
            REPORT_PRINT_WINDOW,
            target,
            forcing,
        )
        .open(&mut open);
        let shown = window.show(ctx, |ui| {
            bound_content(ui, target);
            let Some((text, rows)) = self.report_print_text() else {
                close = true;
                return;
            };
            ui.label(
                egui::RichText::new(format!(
                    "{rows} {}",
                    self.localizer.tr_count("unit-row", rows as i64)
                ))
                .size(10.5)
                .color(quiet),
            );
            egui::Panel::bottom("report-print-actions")
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    ui.separator();
                    ui.horizontal(|ui| {
                        let available = printer_available();
                        if ui
                            .add_enabled(
                                available,
                                egui::Button::new(self.localizer.tr("reports-print")),
                            )
                            .on_disabled_hover_text(self.localizer.tr("reports-print-later"))
                            .clicked()
                        {
                            print = true;
                        }
                        if ui.button(self.localizer.tr("cancel")).clicked() {
                            close = true;
                        }
                    });
                });
            let mut preview = text;
            egui::ScrollArea::both()
                .id_salt("report-print-preview")
                .max_height(ui.available_height())
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut preview)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                });
        });
        let keep = keep_window_rect(
            &mut self.ui.reports.rect_force,
            REPORT_PRINT_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("report-print") != Some(&keep) {
            self.layout.windows.insert("report-print".to_owned(), keep);
        }
        if print {
            self.print_report();
            close = true;
        }
        if close {
            open = false;
        }
        self.ui.reports.print_preview = open;
    }

    /// Writes the current table as CSV to the chosen path.
    pub(crate) fn save_report_to(&mut self, path: std::path::PathBuf) {
        // A report is always a CSV file, whatever the dialog was handed.
        let path = if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("csv"))
        {
            path
        } else {
            path.with_extension("csv")
        };
        // A report belongs to the document in front: switching documents or
        // opening a project while this window is open must not leave the save
        // writing another board's coordinates beside a live table.
        if self.ui.reports.document != Some(self.ui.documents.active) {
            self.run_report();
        }
        let document = self.ui.documents.active;
        let text = report_csv(&self.ui.reports.report, document, self.ui.reports.sort);
        let work_path = path.clone();
        match self.files.io.start(move || {
            let result = write_sheet(&work_path, &text);
            IoResult::ReportSaved {
                path: work_path,
                result,
            }
        }) {
            IoStart::Started => {}
            IoStart::Busy => self.saved = Some(self.localizer.tr("status-busy")),
            IoStart::Failed(error) => self.saved = Some(format!("report: {error}")),
        }
    }

    /// The window: tabs, scope, the table and the footer.
    pub(crate) fn reports_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.reports.open;
        let screen = crate::window_area(&self.layout, ctx);
        let target = REPORTS_WINDOW.open_rect(self.layout.windows.get("reports").copied(), screen);
        let forcing = self.ui.reports.rect_force.step(open, target);
        let quiet = self.theme.text_tertiary();
        let mut rerun = false;
        let window = sized_window(
            self.localizer.tr("action-reports"),
            "reports",
            REPORTS_WINDOW,
            target,
            forcing,
        )
        .open(&mut open);
        let shown = window.show(ctx, |ui| {
            bound_content(ui, target);
            self.reports_tabs(ui);
            ui.separator();
            let scope_before = self.ui.reports.scope;
            let undefined_before = self.ui.reports.undefined_only;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("reports-scope"))
                        .size(11.0)
                        .color(quiet),
                );
                let selected = self
                    .ui
                    .reports
                    .scope
                    .and_then(|index| self.board.layers.get(index))
                    .map_or_else(
                        || self.localizer.tr("reports-all-layers"),
                        |layer| layer.name.clone(),
                    );
                egui::ComboBox::from_id_salt("reports-scope")
                    .selected_text(egui::RichText::new(selected).size(11.0))
                    .width(180.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.ui.reports.scope,
                            None,
                            self.localizer.tr("reports-all-layers"),
                        );
                        for (index, layer) in self.board.layers.iter().enumerate() {
                            ui.selectable_value(
                                &mut self.ui.reports.scope,
                                Some(index),
                                layer.name.clone(),
                            );
                        }
                    });
                ui.checkbox(
                    &mut self.ui.reports.undefined_only,
                    self.localizer.tr("reports-undefined"),
                );
                if ui.button(self.localizer.tr("reports-run")).clicked() {
                    rerun = true;
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.ui.reports.filter)
                        .hint_text(self.localizer.tr("reports-filter"))
                        .desired_width(150.0),
                );
            });
            if self.ui.reports.scope != scope_before
                || self.ui.reports.undefined_only != undefined_before
            {
                rerun = true;
            }
            let rows = self.ui.reports.report.rows.len();
            let count = format!(
                "{rows} {}",
                self.localizer.tr_count("unit-row", rows as i64)
            );
            ui.label(egui::RichText::new(count).size(10.5).color(quiet));
            ui.add_space(6.0);
            // The footer is drawn after the table and over a filled frame: the
            // table's column rules paint to its parent's full height, so a
            // panel drawn first would still have them running through it. The
            // table is given the height above the footer and the frame then
            // covers the rest of the window.
            let table = (ui.available_height() - REPORTS_FOOTER_RESERVE).max(120.0);
            self.reports_table(ui, table);
            egui::Frame::NONE.fill(self.theme.panel()).show(ui, |ui| {
                ui.set_min_height(ui.available_height());
                self.reports_footer(ui);
            });
        });
        let keep = keep_window_rect(
            &mut self.ui.reports.rect_force,
            REPORTS_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("reports") != Some(&keep) {
            self.layout.windows.insert("reports".to_owned(), keep);
        }
        self.ui.reports.open = open;
        if rerun {
            self.run_report();
        }
    }

    /// The tab strip, and the arrow keys while it has the focus.
    fn reports_tabs(&mut self, ui: &mut egui::Ui) {
        let items = TABS
            .iter()
            .enumerate()
            .map(|(index, key)| (self.localizer.tr(key), self.ui.reports.tab == index))
            .collect::<Vec<_>>();
        let (picked, tab_focused) = crate::ui_kit::tab_bar_with_focus(ui, self.theme, &items);
        let mut wanted_tab = picked;
        if tab_focused {
            if ui.input(|input| input.key_pressed(egui::Key::ArrowRight)) {
                wanted_tab = Some((self.ui.reports.tab + 1).min(TABS.len() - 1));
            }
            if ui.input(|input| input.key_pressed(egui::Key::ArrowLeft)) {
                wanted_tab = Some(self.ui.reports.tab.saturating_sub(1));
            }
        }
        if let Some(index) = wanted_tab
            && index != self.ui.reports.tab
        {
            // A tab shows its own table at once; leaving the previous one on
            // screen read as a duplicated layer list.
            self.ui.reports.tab = index;
            self.ui.reports.sort = None;
            self.run_report();
        }
    }

    /// What the selected row holds, one header per line.
    ///
    /// A wide table clips its later columns; the panel gives the whole row a
    /// place to be read without dragging column borders.
    fn reports_detail(&mut self, ui: &mut egui::Ui) {
        let report = &self.ui.reports.report;
        let Some(index) = self.ui.reports.selected_row else {
            return;
        };
        let Some(row) = report.rows.get(index) else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(format!("#{}", index + 1))
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            for (header, cell) in report.headers.iter().zip(row) {
                ui.label(
                    egui::RichText::new(format!("{}:", header.to_lowercase()))
                        .size(10.5)
                        .color(self.theme.text_tertiary()),
                );
                ui.label(egui::RichText::new(cell).size(10.5).monospace());
                ui.add_space(6.0);
            }
        });
    }

    /// The selected row's fields and the two file actions, below the table.
    fn reports_footer(&mut self, ui: &mut egui::Ui) {
        self.reports_detail(ui);
        ui.separator();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .button(self.localizer.tr("reports-print"))
                .on_hover_text(self.localizer.tr("reports-print-hint"))
                .clicked()
            {
                self.ui.reports.print_preview = true;
            }
            if ui.button(self.localizer.tr("reports-save")).clicked() {
                // Save asks where to put the file, like the project does.
                self.start_dialog(FileDialog::SaveReport);
            }
        });
    }

    /// The table, or the reason there is none.
    fn reports_table(&mut self, ui: &mut egui::Ui, height: f32) {
        let report = &self.ui.reports.report;
        if report.headers.is_empty() {
            let title = self.localizer.tr("reports-empty");
            let body = self.localizer.tr("reports-empty-body");
            crate::ui_kit::empty_state(ui, self.theme, &title, &body, height, None);
            return;
        }
        let theme = self.theme;
        let hint = self.localizer.tr("reports-sort-hint");
        let sort = self.ui.reports.sort;
        let columns = report.headers.len();
        // The table gets a fixed slice of the window and scrolls inside it: a
        // table that takes `available_height` grows the window until the footer
        // is off the screen, and a tab with more rows would grow it again.
        let height = height.max(120.0);
        let shown = matching_rows(report, self.ui.reports.filter.trim(), sort);
        let selected = self.ui.reports.selected_row;
        let scroll = self.ui.reports.scroll_row.take();
        let mut clicked = None;
        let width = ((ui.available_width() / columns as f32) - 8.0).max(56.0);
        let mut table = egui_extras::TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .sense(egui::Sense::click())
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .max_scroll_height(height)
            .auto_shrink([false, false]);
        if let Some(row) = scroll {
            table = table.scroll_to_row(row, Some(egui::Align::Center));
        }
        // Equal widths, not `auto`: egui measures the header and the body in
        // separate passes, so an auto column is as wide as its own text in each
        // pass and the two never line up. A fixed width is the same in both.
        for _ in 0..columns {
            table = table.column(
                egui_extras::Column::initial(width)
                    .at_least(56.0)
                    .clip(true),
            );
        }
        let mut opened = None;
        let mut sort_clicked = None;
        let output = table
            .header(22.0, |mut header| {
                for (column, name) in report.headers.iter().enumerate() {
                    header.col(|ui| {
                        let marker = match sort {
                            Some((chosen, false)) if chosen == column => " ↑",
                            Some((chosen, true)) if chosen == column => " ↓",
                            _ => "",
                        };
                        let active = matches!(sort, Some((chosen, _)) if chosen == column);
                        let response = ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(format!("{}{marker}", name.to_uppercase()))
                                        .size(10.5)
                                        .color(if active {
                                            theme.accent_strong()
                                        } else {
                                            theme.text_tertiary()
                                        }),
                                )
                                .frame(false)
                                .min_size(egui::vec2(0.0, 20.0)),
                            )
                            .on_hover_text(hint.as_str());
                        if response.clicked() {
                            sort_clicked = Some(column);
                        }
                    });
                }
            })
            .body(|mut body| {
                for (index, row) in &shown {
                    body.row(20.0, |mut table_row| {
                        for cell in row {
                            table_row.col(|ui| {
                                ui.label(egui::RichText::new(cell).size(10.5).monospace());
                            });
                        }
                        // `response` is only valid once a cell has been added; the
                        // row still reports clicks on any of them.
                        table_row.set_selected(selected == Some(*index));
                        let response = table_row.response();
                        if response.clicked() {
                            clicked = Some(*index);
                        }
                        // A row that carries a position can show where it is:
                        // the first two columns of the centroid, test-point and
                        // drill tables are x and y in millimetres.
                        if response.double_clicked() {
                            opened = point_of(row);
                        }
                    });
                }
            });
        // The table is one focus stop: Tab reaches it, arrows move the cursor,
        // and a row click puts the keyboard there as well.
        let keys = ui.interact(
            output.inner_rect,
            ui.id().with("reports-rows"),
            egui::Sense::focusable_noninteractive(),
        );
        if let Some(column) = sort_clicked {
            self.ui.reports.sort = next_sort(sort, column);
        }
        if let Some(index) = clicked {
            self.ui.reports.selected_row = Some(index);
            ui.memory_mut(|memory| memory.request_focus(keys.id));
        }
        if let Some(point) = opened {
            self.focus_point(point);
        }
        if keys.has_focus() {
            self.reports_keys(ui, &shown, selected);
        }
    }

    /// Walks the shown rows with the keys the focused table owns.
    ///
    /// The cursor walks what is on screen; the selection is the row's own index,
    /// which the filter can hide.
    fn reports_keys(
        &mut self,
        ui: &mut egui::Ui,
        shown: &[(usize, Vec<String>)],
        selected: Option<usize>,
    ) {
        let cursor = selected.and_then(|index| shown.iter().position(|(row, _)| *row == index));
        let selected = cursor;
        let rows = shown.len();
        let mut wanted = None;
        ui.input(|input| {
            if input.key_pressed(egui::Key::ArrowDown) {
                wanted = row_after(selected, 1, rows);
            } else if input.key_pressed(egui::Key::ArrowUp) {
                wanted = row_after(selected, -1, rows);
            } else if input.key_pressed(egui::Key::PageDown) {
                wanted = row_after(selected, 10, rows);
            } else if input.key_pressed(egui::Key::PageUp) {
                wanted = row_after(selected, -10, rows);
            } else if input.key_pressed(egui::Key::Home) {
                wanted = row_after(None, 0, rows);
            } else if input.key_pressed(egui::Key::End) && rows > 0 {
                wanted = Some(rows - 1);
            }
        });
        if let Some(row) = wanted
            && let Some((index, _)) = shown.get(row)
        {
            self.ui.reports.selected_row = Some(*index);
            self.ui.reports.scroll_row = Some(row);
        }
    }
}

/// The rows a filter keeps, with their own indices.
///
/// A filter that matches a cell anywhere keeps the row; the index travels with
/// it because the selection is a row's own index, not its place on screen.
fn matching_rows(report: &Report, needle: &str, sort: ReportSort) -> Vec<(usize, Vec<String>)> {
    let needle = needle.to_lowercase();
    ordered_indices(report, sort)
        .into_iter()
        .filter_map(|index| {
            let row = report.rows.get(index)?;
            (needle.is_empty() || row.iter().any(|cell| cell.to_lowercase().contains(&needle)))
                .then(|| (index, row.clone()))
        })
        .collect()
}

/// The position a row names, when its first two cells are millimetres.
///
/// Centroids, test points and drill hits all lead with x and y; a D-code row
/// leads with a name, and a double click on it does nothing rather than jumping
/// to a coordinate the row never had.
fn point_of(row: &[String]) -> Option<etcharion_model::Point> {
    let [x, y, ..] = row else {
        return None;
    };
    let x = x.trim().parse::<f64>().ok()?;
    let y = y.trim().parse::<f64>().ok()?;
    (x.is_finite() && y.is_finite()).then(|| {
        etcharion_model::Point::new(
            etcharion_model::Nm::new((x * 1e6) as i64),
            etcharion_model::Nm::new((y * 1e6) as i64),
        )
    })
}

/// The row a keyboard step lands on, clamped to the table.
fn row_after(current: Option<usize>, delta: i64, rows: usize) -> Option<usize> {
    if rows == 0 {
        return None;
    }
    let Some(current) = current else {
        return Some(if delta < 0 { rows - 1 } else { 0 });
    };
    Some((current as i64 + delta).clamp(0, rows as i64 - 1) as usize)
}

/// Writes one sheet, creating its folder, and reports the error as text.
fn write_sheet(path: &std::path::Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, text).map_err(|error| error.to_string())
}

/// The report as fixed-width columns, which is what the preview and `lp` see.
fn report_table_text(title: &str, headers: &[String], rows: &[Vec<String>]) -> String {
    let columns = headers.len();
    let mut widths = headers
        .iter()
        .map(|cell| cell.chars().count())
        .collect::<Vec<_>>();
    for row in rows {
        for (index, cell) in row.iter().enumerate().take(columns) {
            widths[index] = widths[index].max(cell.chars().count());
        }
    }
    let line = |cells: &[String]| {
        let mut out = String::new();
        for (index, cell) in cells.iter().enumerate().take(columns) {
            if index > 0 {
                out.push(' ');
                out.push(' ');
            }
            out.push_str(cell);
            for _ in cell.chars().count()..widths[index] {
                out.push(' ');
            }
        }
        out.trim_end().to_owned()
    };
    let mut text = String::new();
    text.push_str(title);
    text.push('\n');
    text.push('\n');
    text.push_str(&line(headers));
    text.push('\n');
    for row in rows {
        text.push_str(&line(row));
        text.push('\n');
    }
    text
}

/// Sends one sheet to the default printer, returning `lp`'s complaint.
fn print_sheet(path: &std::path::Path, title: &str, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|error| error.to_string())?;
    let output = std::process::Command::new("lp")
        .arg("-t")
        .arg(title)
        .arg(path)
        .output()
        .map_err(|error| format!("lp: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let complaint = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    Err(format!("lp: {complaint}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_printed_table_has_fixed_width_columns() {
        let headers = vec!["LAYER".to_owned(), "D-CODE".to_owned()];
        let rows = vec![
            vec!["Top".to_owned(), "10".to_owned()],
            vec!["Bottom".to_owned(), "9".to_owned()],
        ];
        let text = report_table_text("D-codes", &headers, &rows);
        let lines = text.lines().collect::<Vec<_>>();
        assert_eq!(lines[0], "D-codes");
        assert_eq!(lines[1], "");
        assert_eq!(lines[2], "LAYER   D-CODE");
        assert_eq!(lines[3], "Top     10");
        assert_eq!(lines[4], "Bottom  9");
    }

    #[test]
    fn keyboard_rows_clamp_to_the_table() {
        assert_eq!(row_after(None, 1, 5), Some(0));
        assert_eq!(row_after(None, -1, 5), Some(4));
        assert_eq!(row_after(Some(3), 1, 5), Some(4));
        assert_eq!(row_after(Some(4), 1, 5), Some(4));
        assert_eq!(row_after(Some(0), -1, 5), Some(0));
        assert_eq!(row_after(None, 0, 0), None);
    }

    #[test]
    fn a_csv_cell_is_quoted_only_when_it_has_to_be() {
        assert_eq!(csv_cell("R1"), "R1");
        assert_eq!(csv_cell("a,b"), "\"a,b\"");
        assert_eq!(csv_cell("say \"hi\""), "\"say \"\"hi\"\"\"");
    }

    /// One part with pads at (0, 0) and (3, 4) mm: its centroid is (1.5, 2).
    fn part_board(offset_nm: i64) -> etcharion_model::Board {
        use etcharion_model::{Board, Component, ComponentPin, Deg, LayerSide, Nm, Point};
        let mut board = Board::new();
        let mut part = Component::new(
            "C1",
            "100n",
            "R0402",
            LayerSide::Top,
            Point::new(Nm::new(offset_nm), Nm::ZERO),
            Deg::ZERO,
        );
        for (number, x, y) in [("1", 0, 0), ("2", 3_000_000, 4_000_000)] {
            part.pins.push(ComponentPin::new(
                number,
                Point::new(Nm::new(offset_nm + x), Nm::new(y)),
            ));
        }
        board.components.push(part);
        board
    }

    #[test]
    fn a_table_row_and_its_csv_row_name_the_same_point() {
        let report = build_report(&part_board(0), 3, None, false);
        assert_eq!(report.rows[0][1], "1.500");
        assert_eq!(report.rows[0][2], "2.000");
        let csv = report_csv(&report, crate::documents::DocumentId::Source, None);
        assert!(
            csv.lines().next().unwrap().contains("document: source"),
            "the CSV names the document: {csv}"
        );
        assert_eq!(csv.lines().nth(2).unwrap(), "C1,1.500,2.000,0.0,Top,100n");
    }

    #[test]
    fn a_sorted_csv_follows_the_chosen_column() {
        let report = Report {
            headers: vec!["Code".to_owned()],
            rows: vec![vec!["D10".to_owned()], vec!["D2".to_owned()]],
            ..Report::default()
        };
        let csv = report_csv(
            &report,
            crate::documents::DocumentId::Source,
            Some((0, false)),
        );
        let d2 = csv.find("D2\n").expect("D2 row");
        let d10 = csv.find("D10").expect("D10 row");
        assert!(d2 < d10, "natural order puts D2 before D10: {csv}");
    }

    #[test]
    fn each_document_exports_its_own_instance() {
        // The same designator in a panel instance is that instance's point; a
        // report never mixes the source row into the array or the reverse.
        let source = build_report(&part_board(0), 3, None, false);
        let panel = build_report(&part_board(100_000_000), 3, None, false);
        assert_eq!(source.rows[0][1], "1.500");
        assert_eq!(panel.rows[0][1], "101.500");
        let csv = report_csv(&panel, crate::documents::DocumentId::Panel, None);
        assert!(csv.lines().next().unwrap().contains("document: panel"));
        assert!(csv.lines().nth(2).unwrap().starts_with("C1,101.500,2.000,"));
    }
}

#[cfg(test)]
mod probe_tests {
    use super::*;
    use etcharion_model::{
        Aperture, ApertureShape, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
    };

    fn board() -> Board {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_500_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::new(1_500_000),
            &[Point::new(Nm::ZERO, Nm::ZERO)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn a_probe_point_is_listed_with_its_layer_and_size() {
        let report = testpoint_report(&board(), None);
        assert_eq!(report.rows.len(), 1);
        assert_eq!(report.rows[0][2], "1.500");
        assert_eq!(report.rows[0][3], "F.Cu");
    }

    #[test]
    fn a_scope_that_does_not_hold_the_pad_hides_it() {
        let report = testpoint_report(&board(), Some(3));
        assert!(report.rows.is_empty());
    }
}
