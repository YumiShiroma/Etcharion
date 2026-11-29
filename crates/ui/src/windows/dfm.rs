//! The DFM window.

use crate::panels::TopRules;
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
    /// A rule waiver being prepared: the rule and the layer, when it is one
    /// layer. `None` means no rule waiver prompt is open.
    pub(crate) bulk_target: Option<(String, Option<String>)>,
    /// Instances the rule carried when its waiver was chosen.
    pub(crate) bulk_count: usize,
    /// Whether the clear-waivers confirmation is open.
    pub(crate) clear_confirm: bool,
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
    /// The rules that fire most often, folded once per report.
    pub(crate) top_rules: TopRules,
    /// When the report on screen was installed, for the kicker's age.
    pub(crate) report_at: Option<std::time::Instant>,
    /// When this board was last checked, kept after the report is cleared so
    /// the next visit can say `Last run · 2 min ago` before a new run.
    pub(crate) last_run_at: Option<std::time::Instant>,
    /// The board that last run belongs to; a different board hides its age.
    pub(crate) last_run_key: Option<crate::shared::BoardKey>,
}

impl DfmUi {
    /// Drops the located finding and returns the walk to its first spot.
    ///
    /// Escape and the card's own "Show all layers" both end the focus here, so
    /// the next visit starts at the worst site rather than at a stale index.
    pub(crate) fn unfocus(&mut self) {
        self.locate = None;
        self.site = 0;
    }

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
            ui.label(self.localizer.tr_args(
                "dfm-report-summary",
                &[
                    ("profile", report.profile.clone()),
                    ("count", report.findings.len().to_string()),
                ],
            ));
            if let Some(template) = &report.template {
                let level = report.level.as_deref().map_or_else(String::new, |level| {
                    crate::windows::profile::level_label(&self.localizer, level)
                });
                ui.label(self.localizer.tr_args(
                    "dfm-report-origin",
                    &[
                        ("template", template.clone()),
                        ("level", level),
                        ("class", report.ipc_class.to_string()),
                    ],
                ));
            }
            ui.label(report.net_summary());
            if let Some(note) = report.netlist.as_deref()
                && let Some(counts) = crate::netlist_ui::counts_line(note, &self.localizer)
            {
                ui.label(counts);
            }
            if let Some(spacing) = &report.spacing
                && spacing.ipc_nm > spacing.profile_nm
            {
                let profile = if spacing.profile_nm > 0 {
                    format!("{:.3}", Nm::new(spacing.profile_nm).to_mm())
                } else {
                    "—".to_owned()
                };
                ui.label(self.localizer.tr_args(
                    "dfm-report-spacing",
                    &[
                        ("profile", profile),
                        ("ipc", format!("{:.2}", Nm::new(spacing.ipc_nm).to_mm())),
                        ("condition", format!("{:?}", spacing.condition)),
                        ("voltage", format!("{}", spacing.voltage_v)),
                    ],
                ));
            }
            ui.separator();
            let mut jump: Option<[i64; 2]> = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                // Only the rows in view are built: the whole list in a grid was
                // every finding, every frame, with three formatted strings each.
                let height = crate::panels::row_height(ui);
                let (range, leading, trailing) = crate::panels::band(ui, report.findings.len());
                ui.add_space(leading);
                for (index, finding) in report
                    .findings
                    .iter()
                    .enumerate()
                    .skip(range.start)
                    .take(range.len())
                {
                    crate::panels::striped_row(ui, height, index % 2 == 1, |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let mut severity = crate::panels::cell(ui, SEVERITY_WIDTH, height);
                        if severity
                            .add(egui::Button::new(format!("{:?}", finding.severity)).small())
                            .clicked()
                        {
                            jump = Some(finding.position_nm);
                        }
                        column(ui, RULE_WIDTH, height, &finding.rule, &finding.rule);
                        column(ui, LAYER_WIDTH, height, &finding.layer, &finding.layer);
                        let measured = format!(
                            "{:.4} / {:.4} mm",
                            Nm::new(finding.measured_nm).to_mm(),
                            Nm::new(finding.limit_nm).to_mm()
                        );
                        column(ui, MEASURED_WIDTH, height, &measured, &measured);
                        let rest = (ui.available_width() - 4.0).max(60.0);
                        column(ui, rest, height, &finding.message, &finding.message);
                    });
                }
                ui.add_space(trailing);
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

/// How wide the severity button is in the findings window.
const SEVERITY_WIDTH: f32 = 78.0;
/// The rule column of the findings window.
const RULE_WIDTH: f32 = 120.0;
/// The layer column of the findings window.
const LAYER_WIDTH: f32 = 84.0;
/// The measured and limit column of the findings window.
const MEASURED_WIDTH: f32 = 116.0;

/// One clipped label cell of the findings window, with the full text on hover.
fn column(ui: &mut egui::Ui, width: f32, height: f32, text: &str, full: &str) {
    let mut cell = crate::panels::cell(ui, width, height);
    cell.add(egui::Label::new(egui::RichText::new(text).size(10.0)).truncate())
        .on_hover_text(full);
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
    fn escape_drops_the_finding_focus_and_its_site_walk() {
        let mut ui = DfmUi {
            locate: Some(7),
            site: 3,
            ..DfmUi::default()
        };
        ui.unfocus();
        assert!(ui.locate.is_none(), "Escape ends the highlight");
        assert_eq!(ui.site, 0, "the next visit starts at the worst spot");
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

    #[test]
    fn a_net_voltage_marks_the_previous_findings_stale() {
        let mut shared = SharedBoard::new(board());
        let ui = DfmUi {
            report_key: Some(shared.key()),
            ..DfmUi::default()
        };
        let mut history = etcharion_ops::History::new(4);

        etcharion_ops::set_net_voltage(&mut shared, &mut history, "VCC", Some(240.0))
            .expect("set a voltage");

        assert_eq!(history.depth(), 1, "one voltage is one history step");
        assert!(
            ui.is_stale(&shared),
            "the spacing rule reads the per-net voltage"
        );
    }
}
