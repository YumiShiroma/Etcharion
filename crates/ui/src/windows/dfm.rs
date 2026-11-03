//! The DFM window.

use crate::*;

/// Error Explorer state: the search field and the waivers of this session.
#[derive(Default)]
pub(crate) struct DfmUi {
    /// Checklist search.
    pub(crate) search: String,
    /// Whether the next frame should focus the search field.
    pub(crate) search_focus: bool,
    /// Accepted findings.
    pub(crate) waivers: Vec<etcharion_dfm::Waiver>,
    /// Whether the waiver reason field is open.
    pub(crate) waiver_open: bool,
    /// Reason typed for the next waiver.
    pub(crate) waiver_reason: String,
    /// Rule whose findings are unfolded in the checklist.
    pub(crate) open_rule: Option<String>,
    /// Board the loaded waivers belong to; empty until a board is open.
    pub(crate) board: String,
    /// The board's content signature, which survives a rename.
    pub(crate) signature: String,
    /// Whether the waiver file has been read this session.
    pub(crate) book_loaded: bool,
    /// Whether the board changed after the report was produced.
    pub(crate) stale: bool,
    /// A job requested while another was running.
    pub(crate) queued_job: Option<JobKind>,
    /// The finding the board is focused on, if any.
    pub(crate) locate: Option<usize>,
    /// Which spot inside that finding is being looked at.
    pub(crate) site: usize,
    /// Layer visibility before focusing hid everything else.
    pub(crate) hidden_before: Option<Vec<bool>>,
}

impl Shell {
    pub(crate) fn dfm_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_dfm;
        egui::Window::new(self.localizer.tr("action-dfm"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([620.0, 420.0])
            .show(ctx, |ui| {
                if self.job == Some(JobKind::Dfm) {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(self.localizer.tr("job-running-dfm"));
                    });
                    ui.separator();
                }
                let Some(report) = self.dfm.as_ref() else {
                    return;
                };
                ui.label(format!(
                    "{}: {} findings",
                    report.profile,
                    report.findings.len()
                ));
                ui.separator();
                let mut jump: Option<[i64; 2]> = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Grid::new("dfm").striped(true).show(ui, |ui| {
                        for finding in &report.findings {
                            if ui.button(format!("{:?}", finding.severity)).clicked() {
                                jump = Some(finding.position_nm);
                            }
                            ui.label(&finding.rule);
                            ui.label(&finding.layer);
                            ui.label(format!(
                                "{:.4} / {:.4} mm",
                                finding.measured_nm as f64 / 1e6,
                                finding.limit_nm as f64 / 1e6
                            ));
                            ui.label(&finding.message);
                            ui.end_row();
                        }
                    });
                });
                if let Some(position) = jump {
                    self.camera.centre = [position[0] as f32 / 1e6, position[1] as f32 / 1e6];
                    self.camera.scale = self.camera.scale.max(40.0);
                }
            });
        self.show_dfm = open;
    }
}
