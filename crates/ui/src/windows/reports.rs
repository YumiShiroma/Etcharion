//! The Reports window: six tabs over a chosen layer scope.
//!
//! `Run` fills the table from the board, `Save` writes it as CSV, and `Print`
//! waits for the export dialog (#27). Test points have no extractor yet, so the
//! tab says so instead of showing an empty table that looks broken.

use etcharion_ops::Report;

use super::print::printer_available;
use crate::*;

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
    /// Row the keyboard cursor sits on, if any.
    pub(crate) selected_row: Option<usize>,
    /// Row the table should scroll to on this frame.
    scroll_row: Option<usize>,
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
    let mm = |value: i64| format!("{:.3}", value as f64 / 1e6);
    let mut report = Report {
        headers: ["X (mm)", "Y (mm)", "Pad (mm)", "Layer", "Net"]
            .iter()
            .map(|header| (*header).to_owned())
            .collect(),
        rows: Vec::new(),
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
        self.run_report();
    }

    /// Builds the table of the active tab.
    pub(crate) fn run_report(&mut self) {
        let board = &self.board;
        let scope = self.ui.reports.scope;
        let undefined = self.ui.reports.undefined_only;
        self.ui.reports.report = match self.ui.reports.tab {
            0 => etcharion_ops::d_code_report(board, scope, undefined),
            1 => etcharion_ops::bom_report(board, undefined),
            2 => etcharion_ops::netlist_report(board),
            3 => etcharion_ops::centroid_report(board),
            4 => etcharion_ops::nc_tools_report(board),
            5 => testpoint_report(board, scope),
            _ => Report::default(),
        };
        self.ui.reports.selected_row = None;
        self.ui.reports.scroll_row = None;
        self.saved = Some(format!(
            "{} · {}",
            self.localizer.tr(TABS[self.ui.reports.tab]),
            self.ui.reports.report.rows.len()
        ));
    }

    /// Sends the table to the default printer as plain text.
    ///
    /// CUPS renders text itself, so the sheet is the table and nothing else; the
    /// board plot has its own dialog. Without CUPS the button stays disabled
    /// with the reason on hover.
    pub(crate) fn print_report(&mut self) {
        let report = &self.ui.reports.report;
        if report.headers.is_empty() {
            self.saved = Some(self.localizer.tr("reports-empty"));
            return;
        }
        let mut text = String::new();
        text.push_str(&report.headers.join("\t"));
        text.push('\n');
        for row in &report.rows {
            text.push_str(&row.join("\t"));
            text.push('\n');
        }
        let rows = report.rows.len();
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
            IoStart::Busy => self.saved = Some(self.localizer.tr("status-busy").to_owned()),
            IoStart::Failed(error) => self.saved = Some(format!("print: {error}")),
        }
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
        let report = &self.ui.reports.report;
        let mut text = String::new();
        text.push_str(
            &report
                .headers
                .iter()
                .map(|header| csv_cell(header))
                .collect::<Vec<_>>()
                .join(","),
        );
        text.push('\n');
        for row in &report.rows {
            text.push_str(
                &row.iter()
                    .map(|cell| csv_cell(cell))
                    .collect::<Vec<_>>()
                    .join(","),
            );
            text.push('\n');
        }
        let work_path = path.clone();
        match self.files.io.start(move || {
            let result = write_sheet(&work_path, &text);
            IoResult::ReportSaved {
                path: work_path,
                result,
            }
        }) {
            IoStart::Started => {}
            IoStart::Busy => self.saved = Some(self.localizer.tr("status-busy").to_owned()),
            IoStart::Failed(error) => self.saved = Some(format!("report: {error}")),
        }
    }

    /// The window: tabs, scope, the table and the footer.
    pub(crate) fn reports_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.reports.open;
        let quiet = self.theme.text_tertiary();
        egui::Window::new(self.localizer.tr("action-reports"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(720.0)
            .default_height(520.0)
            .resizable(true)
            .show(ctx, |ui| {
                let mut tab_focused = false;
                let mut wanted_tab = None;
                ui.horizontal_wrapped(|ui| {
                    for (index, key) in TABS.iter().enumerate() {
                        let response = ui
                            .selectable_label(self.ui.reports.tab == index, self.localizer.tr(key));
                        tab_focused |= response.has_focus();
                        if response.clicked() && self.ui.reports.tab != index {
                            wanted_tab = Some(index);
                        }
                    }
                });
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
                    // A tab shows its own table at once; leaving the previous
                    // one on screen read as a duplicated layer list.
                    self.ui.reports.tab = index;
                    self.run_report();
                }
                ui.separator();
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
                        self.run_report();
                    }
                });
                let rows = self.ui.reports.report.rows.len();
                ui.label(
                    egui::RichText::new(format!(
                        "{rows} {}",
                        self.localizer.tr_count("unit-row", rows as i64)
                    ))
                    .size(10.0)
                    .color(quiet),
                );
                ui.add_space(6.0);
                self.reports_table(ui);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(self.localizer.tr("reports-save")).clicked() {
                        // Save asks where to put the file, like the project does.
                        self.start_dialog(FileDialog::SaveReport);
                    }
                    let available = printer_available();
                    if ui
                        .add_enabled(
                            available,
                            egui::Button::new(self.localizer.tr("reports-print")),
                        )
                        .on_disabled_hover_text(self.localizer.tr(if available {
                            "reports-print-hint"
                        } else {
                            "reports-print-later"
                        }))
                        .clicked()
                    {
                        self.print_report();
                    }
                });
            });
        self.ui.reports.open = open;
    }

    /// The table, or the reason there is none.
    fn reports_table(&mut self, ui: &mut egui::Ui) {
        let report = &self.ui.reports.report;
        if report.headers.is_empty() {
            ui.weak(self.localizer.tr("reports-empty"));
            return;
        }
        let theme = self.theme;
        let columns = report.headers.len();
        let height = (ui.available_height() - 44.0).max(80.0);
        let selected = self.ui.reports.selected_row;
        let scroll = self.ui.reports.scroll_row.take();
        let mut clicked = None;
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
        for _ in 0..columns {
            table = table.column(egui_extras::Column::auto().at_least(60.0).clip(true));
        }
        let output = table
            .header(20.0, |mut header| {
                for name in &report.headers {
                    header.col(|ui| {
                        ui.label(
                            egui::RichText::new(name.to_uppercase())
                                .size(9.0)
                                .color(theme.text_tertiary()),
                        );
                    });
                }
            })
            .body(|mut body| {
                for (index, row) in report.rows.iter().enumerate() {
                    body.row(18.0, |mut table_row| {
                        table_row.set_selected(selected == Some(index));
                        if table_row.response().clicked() {
                            clicked = Some(index);
                        }
                        for cell in row {
                            table_row.col(|ui| {
                                ui.label(egui::RichText::new(cell).size(10.0).monospace());
                            });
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
        if let Some(index) = clicked {
            self.ui.reports.selected_row = Some(index);
            ui.memory_mut(|memory| memory.request_focus(keys.id));
        }
        if keys.has_focus() {
            let rows = report.rows.len();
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
            if let Some(row) = wanted {
                self.ui.reports.selected_row = Some(row);
                self.ui.reports.scroll_row = Some(row);
            }
        }
    }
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
