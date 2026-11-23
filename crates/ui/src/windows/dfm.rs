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
    /// The board the waivers were resolved for, by identity and revision. The
    /// name and the signature below are only read by the book, so they are
    /// computed when this moves rather than on every frame: a load or a document
    /// switch changes the identity, and a rename bumps the revision through the
    /// mutable board access it takes.
    pub(crate) waiver_key: Option<(usize, u64)>,
    /// The board's content signature, which survives a rename.
    pub(crate) signature: String,
    /// Whether the waiver file has been read this session.
    pub(crate) book_loaded: bool,
    /// Whether the board changed after the report was produced, keyed on the
    /// revision the job ran against rather than on a flag a later frame could
    /// clear. A report never says it is current for a board it did not see.
    pub(crate) report_key: Option<crate::shared::BoardKey>,
    /// A job requested while another was running.
    pub(crate) queued_job: Option<JobKind>,
    /// The finding the board is focused on, if any.
    pub(crate) locate: Option<usize>,
    /// Which spot inside that finding is being looked at.
    pub(crate) site: usize,
    /// Layer visibility before focusing hid everything else.
    pub(crate) hidden_before: Option<Vec<bool>>,
    /// The rule, layer and message of each finding, lowercased, built with the
    /// report so the search box does not rebuild it every frame.
    pub(crate) search_text: Vec<String>,
    /// Order of the report installed last, bumped with every report so a cache
    /// that folds findings knows when it is describing the past. A new report
    /// gets a new number even when its findings are identical.
    pub(crate) report_epoch: u64,
}

impl DfmUi {
    /// Whether the installed findings describe an earlier board than `board`.
    ///
    /// The key is the board the job started from, so an edit made while the
    /// worker ran keeps the answer stale when it lands, and a part or stackup
    /// write — which deliberately leaves the revision alone — still moves it.
    pub(crate) fn is_stale(&self, board: &crate::shared::SharedBoard) -> bool {
        self.report_key != Some(board.key())
    }
}

impl Shell {
    /// Whether the loaded findings describe an earlier board than the one in
    /// front.
    ///
    /// A report keeps the key of the board the job started from, so this is a
    /// comparison rather than a flag: an edit made while the worker ran cannot
    /// be cleared by the report that lands afterwards.
    pub(crate) fn dfm_is_stale(&self) -> bool {
        self.dfm.is_some() && self.ui.dfm.is_stale(&self.board)
    }

    pub(crate) fn dfm_window(&mut self, ctx: &egui::Context) {
        let mut open = self.menus.show_dfm;
        let window = floating_window(
            self.layout.windows.get("dfm").copied(),
            "dfm",
            self.localizer.tr("action-dfm"),
            [620.0, 420.0],
        );
        let shown = window.open(&mut open).show(ctx, |ui| {
            if self.frame.job == Some(JobKind::Dfm) {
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
                            Nm::new(finding.measured_nm).to_mm(),
                            Nm::new(finding.limit_nm).to_mm()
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
        if let Some(rect) = window_rect(&shown)
            && self.layout.windows.get("dfm") != Some(&rect)
        {
            self.layout.windows.insert("dfm".to_owned(), rect);
        }
        self.menus.show_dfm = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::SharedBoard;
    use etcharion_model::{Board, Component, Deg, Layer, LayerKind, LayerSide, Point};

    fn board() -> Board {
        let mut board = Board::new();
        board.push(Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top));
        board.components.push(Component::new(
            "R1",
            "10k",
            "0603",
            LayerSide::Top,
            Point::ORIGIN,
            Deg::ZERO,
        ));
        board
    }

    #[test]
    fn a_check_that_saw_an_earlier_revision_stays_stale_when_it_finishes() {
        let mut shared = SharedBoard::new(board());
        // The key is captured when the job starts.
        let job = shared.key();
        shared.push(Layer::new("B.Cu", LayerKind::Copper, LayerSide::Bottom));
        // The job finishes and installs the findings under its own key, which
        // is what `poll_jobs` does with the report.
        let ui = DfmUi {
            report_key: Some(job),
            ..DfmUi::default()
        };

        assert!(
            ui.is_stale(&shared),
            "a finished run must not call its findings current over a board it never saw"
        );
    }

    #[test]
    fn a_report_on_the_board_in_front_is_current() {
        let shared = SharedBoard::new(board());
        let ui = DfmUi {
            report_key: Some(shared.key()),
            ..DfmUi::default()
        };
        assert!(!ui.is_stale(&shared));
    }

    #[test]
    fn a_part_move_marks_the_previous_findings_stale() {
        let mut shared = SharedBoard::new(board());
        let ui = DfmUi {
            report_key: Some(shared.key()),
            ..DfmUi::default()
        };
        assert!(!ui.is_stale(&shared));

        shared.edit_component(0, |part| {
            part.position = Point::new(Nm::new(1_000_000), Nm::new(2_000_000));
        });

        assert_eq!(
            shared.revision(),
            0,
            "the artwork did not move, so the scene cache survives"
        );
        assert!(
            ui.is_stale(&shared),
            "assembly rules read the parts, so the report describes the past"
        );
    }

    #[test]
    fn a_stackup_edit_marks_the_previous_findings_stale() {
        let mut shared = SharedBoard::new(board());
        let ui = DfmUi {
            report_key: Some(shared.key()),
            ..DfmUi::default()
        };

        shared.edit_stackup(|stackup| {
            if let Some(layer) = stackup.layers.first_mut() {
                layer.thickness_nm *= 2;
            }
        });

        assert!(ui.is_stale(&shared), "the drill rule reads the thickness");
    }
}
