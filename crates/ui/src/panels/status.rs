//! The status panel and its rows.

use crate::*;

impl Shell {
    /// The thin status line: selection, the armed command and the DFM state.
    ///
    /// The coordinates and the view controls live in the Coords panel above;
    /// this line answers "what will the next click do".
    pub(crate) fn status_panel(&mut self, ui: &mut egui::Ui) {
        self.status_selection(ui);
        if let Some(pending) = self.pending {
            ui.separator();
            let key = match pending {
                Pending::Copy => "action-copy",
                Pending::Rotate(_) => "action-rotate",
                Pending::MirrorX => "action-mirror-x",
                Pending::MirrorY => "action-mirror-y",
                Pending::Delete => "action-delete",
            };
            ui.label(
                egui::RichText::new(format!(
                    "{}: {}",
                    self.localizer.tr(key),
                    self.localizer.tr("status-pending")
                ))
                .size(10.0)
                .color(self.theme.accent_strong()),
            );
        }
        if self.cursor.move_mode {
            ui.separator();
            // Armed, then live while the pointer drags: the offset is the one
            // the drop will commit.
            let text = if self.cursor.move_from.is_some() {
                format!(
                    "{}  Δ {:.3} × {:.3} mm",
                    self.localizer.tr("status-moving"),
                    self.cursor.move_delta[0],
                    self.cursor.move_delta[1]
                )
            } else if self.selection.is_some() || !self.multi_selection.is_empty() {
                self.localizer.tr("status-move")
            } else {
                self.localizer.tr("status-move-pick")
            };
            ui.label(
                egui::RichText::new(text)
                    .size(10.0)
                    .color(self.theme.accent()),
            );
        }
        ui.separator();
        self.status_dfm_line(ui);
    }

    /// How many objects the selection holds, or a hint that there are none.
    fn status_selection(&mut self, ui: &mut egui::Ui) {
        let count = self
            .multi_selection
            .len()
            .max(usize::from(self.selection.is_some()));
        let text = if count == 0 {
            self.localizer.tr("status-nothing-selected")
        } else {
            format!("{}: {count}", self.localizer.tr("panel-selected"))
        };
        ui.label(egui::RichText::new(text).size(10.0).color(if count == 0 {
            self.theme.text_tertiary()
        } else {
            self.theme.text_secondary()
        }));
    }

    /// One line of DFM state: running, the last report, or a hint.
    fn status_dfm_line(&mut self, ui: &mut egui::Ui) {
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
    }
}
