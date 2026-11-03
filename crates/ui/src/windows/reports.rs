//! The Reports window: six tabs over a chosen layer scope.
//!
//! `Run` fills the table from the board, `Save` writes it as CSV, and `Print`
//! waits for the export dialog (#27). Test points have no extractor yet, so the
//! tab says so instead of showing an empty table that looks broken.

use etcharion_ops::Report;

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
            _ => Report::default(),
        };
        self.saved = Some(format!(
            "{} · {}",
            self.localizer.tr(TABS[self.ui.reports.tab]),
            self.ui.reports.report.rows.len()
        ));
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
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&path, text) {
            Ok(()) => {
                self.saved = Some(format!(
                    "{} · {}",
                    self.localizer.tr("status-report-saved"),
                    path.display()
                ));
            }
            Err(error) => self.saved = Some(format!("{}: {error}", path.display())),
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
                ui.horizontal_wrapped(|ui| {
                    for (index, key) in TABS.iter().enumerate() {
                        if ui
                            .selectable_label(self.ui.reports.tab == index, self.localizer.tr(key))
                            .clicked()
                            && self.ui.reports.tab != index
                        {
                            // A tab shows its own table at once; leaving the
                            // previous one on screen read as a duplicated layer
                            // list.
                            self.ui.reports.tab = index;
                            self.run_report();
                        }
                    }
                });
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
                ui.add_space(6.0);
                egui::ScrollArea::both()
                    .id_salt("reports-table")
                    .max_height(ui.available_height() - 44.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.reports_table(ui);
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(self.localizer.tr("reports-save")).clicked() {
                        // Save asks where to put the file, like the project does.
                        self.start_dialog(FileDialog::SaveReport);
                    }
                    ui.add_enabled(false, egui::Button::new(self.localizer.tr("reports-print")))
                        .on_disabled_hover_text(self.localizer.tr("reports-print-later"));
                });
            });
        self.ui.reports.open = open;
    }

    /// The table, or the reason there is none.
    fn reports_table(&mut self, ui: &mut egui::Ui) {
        if self.ui.reports.tab == 5 {
            ui.weak(self.localizer.tr("reports-testpoints-empty"));
            return;
        }
        let report = &self.ui.reports.report;
        if report.headers.is_empty() {
            ui.weak(self.localizer.tr("reports-empty"));
            return;
        }
        egui::Grid::new("reports-grid")
            .striped(true)
            .spacing([12.0, 3.0])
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
                    for cell in row {
                        ui.label(egui::RichText::new(cell).size(10.0).monospace());
                    }
                    ui.end_row();
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_csv_cell_is_quoted_only_when_it_has_to_be() {
        assert_eq!(csv_cell("R1"), "R1");
        assert_eq!(csv_cell("a,b"), "\"a,b\"");
        assert_eq!(csv_cell("say \"hi\""), "\"say \"\"hi\"\"\"");
    }
}
