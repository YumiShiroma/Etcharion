//! Tests for the DFM dock: the two states, Setup and the two widths.

use super::view::{before_summary_text, dfm_panel_view, stale_note};
use super::*;
use crate::panels::TopRules;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use etcharion_dfm::{Finding, Level, Report, Severity, Template};
use etcharion_model::{Layer, LayerKind, LayerSide};
use std::sync::Arc;

fn localizer() -> Localizer {
    Localizer::new("en").expect("the test locale loads")
}

fn template() -> Template {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/templates/rezonit-rigid.json");
    Template::read(&path).expect("the example template is valid")
}

fn template_profile() -> etcharion_dfm::Profile {
    template().create_profile("custom-1", "Custom 1", Level::Advanced, 35, 2)
}

fn chips() -> Vec<String> {
    profile_chips(&template_profile(), &[template()], &localizer())
}

fn finding(rule: &str, severity: Severity, count: usize) -> Finding {
    Finding {
        rule: rule.to_owned(),
        severity,
        layer: "F.Cu".to_owned(),
        layer_index: None,
        count,
        measured_nm: 50_000,
        limit_nm: 100_000,
        position_nm: [0, 0],
        message: "close pair".to_owned(),
        sites: Vec::new(),
    }
}

fn report(findings: Vec<Finding>) -> Report {
    Report {
        profile: "Custom 1".to_owned(),
        ipc_class: 2,
        template: None,
        level: None,
        foil_um: None,
        spacing: None,
        nets: 0,
        net_source: None,
        netlist: None,
        findings,
        waived: Vec::new(),
    }
}

fn netlist_report(nets: usize, propagated: usize) -> etcharion_dfm::NetlistReport {
    etcharion_dfm::NetlistReport {
        label: "board.ipc".to_owned(),
        nets,
        matched: 3286,
        propagated,
        ..etcharion_dfm::NetlistReport::default()
    }
}

#[test]
fn the_before_line_names_the_profile_or_says_there_is_none() {
    assert_eq!(
        before_summary_text(Some("Custom 1"), &localizer()),
        "DFM · Custom 1 · not run"
    );
    assert_eq!(
        before_summary_text(None, &localizer()),
        "DFM · no profile · not run"
    );
}

#[test]
fn the_limits_table_counts_match_the_profile_window() {
    let profile = template_profile();
    let rows = crate::windows::limit_rows(&profile, &localizer());
    let counts = crate::windows::limit_counts(&profile);
    assert_eq!(rows.len(), counts.total(), "every editor row is listed");
    assert_eq!(rows.len(), 29);
    let sources = |source: LimitSource| rows.iter().filter(|row| row.source == source).count();
    assert_eq!(sources(LimitSource::Template), counts.template);
    assert_eq!(sources(LimitSource::Ipc), counts.ipc);
    assert_eq!(sources(LimitSource::Manual), counts.manual);
    assert_eq!(sources(LimitSource::Unchecked), counts.unset);
    assert_eq!(
        limits_total(counts, &localizer()),
        "17 template · 1 IPC · 0 manual · 11 not checked"
    );
    let ipc = rows
        .iter()
        .find(|row| row.source == LimitSource::Ipc)
        .expect("the template leaves one IPC row");
    assert_eq!(source_text(ipc, &localizer()), "IPC-6012F");
}

#[test]
fn the_netlist_row_names_extracted_imported_and_attached() {
    let mut extracted = report(Vec::new());
    extracted.nets = 368;
    extracted.net_source = Some(etcharion_model::NetSource::Extracted);
    assert_eq!(
        netlist_line(Some(&extracted), None, None, &localizer()),
        "368 extracted"
    );

    let mut imported = report(Vec::new());
    imported.nets = 634;
    imported.net_source = Some(etcharion_model::NetSource::Imported);
    imported.netlist = Some(Box::new(netlist_report(634, 5010)));
    assert_eq!(
        netlist_line(Some(&imported), Some("board.ipc"), None, &localizer()),
        "634 imported (netlist, propagated)"
    );

    imported.netlist = Some(Box::new(netlist_report(634, 0)));
    assert_eq!(
        netlist_line(Some(&imported), Some("board.ipc"), None, &localizer()),
        "634 imported"
    );

    assert_eq!(
        netlist_line(None, Some("board.ipc"), None, &localizer()),
        "board.ipc attached"
    );
    assert_eq!(
        netlist_line(None, None, Some(368), &localizer()),
        "368 extracted"
    );
}

#[test]
fn the_top_rules_are_ordered_by_count_and_capped_at_three() {
    let report = report(vec![
        finding("copper.spacing", Severity::Warning, 96),
        finding("mask.expansion", Severity::Warning, 61),
        finding("silkscreen.pad_clearance", Severity::Warning, 43),
        finding("drill.annular_ring", Severity::Warning, 10),
    ]);
    let mut cache = TopRules::default();
    let top = cache.top(4, &report);
    assert_eq!(cache.folded, 4, "the first call folds every rule");
    assert_eq!(
        top.as_slice(),
        &[
            ("copper.spacing".to_owned(), 96),
            ("mask.expansion".to_owned(), 61),
            ("silkscreen.pad_clearance".to_owned(), 43),
        ]
    );
    let again = cache.top(4, &report);
    assert_eq!(cache.folded, 0, "a redraw reuses the ranking");
    assert!(Arc::ptr_eq(&top, &again));
}

#[test]
fn clicking_a_rule_filters_the_checklist() {
    let mut filter = Some(Severity::Info);
    let mut dfm = DfmUi {
        search: "mask".to_owned(),
        ..DfmUi::default()
    };
    filter_by_rule(&mut filter, &mut dfm, "copper.spacing");
    assert_eq!(filter, None, "a rule search is not a severity filter");
    assert_eq!(dfm.search, "copper.spacing");
    assert_eq!(dfm.open_rule.as_deref(), Some("copper.spacing"));

    filter_by_severity(&mut filter, &mut dfm, Severity::Warning);
    assert_eq!(filter, Some(Severity::Warning));
    assert!(
        dfm.search.is_empty(),
        "the old rule no longer hides the rows"
    );
}

#[test]
fn the_footer_names_the_board_and_notes_a_stale_report() {
    assert_eq!(
        footer_line(38_063, 11, &localizer()),
        "38063 objects · 11 layers"
    );
    assert_eq!(stale_note(false, &localizer()), None);
    assert_eq!(
        stale_note(true, &localizer()).as_deref(),
        Some("The board changed after this run")
    );
}

#[test]
fn an_edit_after_the_run_reaches_the_stale_note() {
    let mut board = crate::shared::SharedBoard::new(Board::new());
    let dfm = DfmUi {
        report_key: Some(board.key()),
        ..DfmUi::default()
    };
    assert_eq!(stale_note(dfm.is_stale(&board), &localizer()), None);
    board.push(Layer::new("B.Cu", LayerKind::Copper, LayerSide::Bottom));
    assert_eq!(
        stale_note(dfm.is_stale(&board), &localizer()).as_deref(),
        Some("The board changed after this run")
    );
}

#[test]
fn the_profile_chips_name_the_origin_and_the_class() {
    assert_eq!(chips()[1..], ["Advanced", "35 µm", "IPC class 2"]);
    assert!(
        chips()[0].starts_with("Резонит"),
        "the template chip names the short template: {:?}",
        chips()
    );
}

/// A dock drawn by the real widget, with everything the view borrows.
struct Probe {
    profile: Option<etcharion_dfm::Profile>,
    chips: Vec<String>,
    report: Option<Report>,
    counts: Option<[usize; 3]>,
    age: Option<std::time::Duration>,
    last_run_age: Option<std::time::Duration>,
    top: Vec<(String, usize)>,
    attachment: Option<&'static str>,
    stale: bool,
    actions: Vec<PanelAction>,
    used: f32,
}

fn probe(profile: bool, report: Option<Report>, top: Vec<(String, usize)>) -> Probe {
    let counts = report.as_ref().map(|_| [0, 236, 9]);
    Probe {
        profile: profile.then(template_profile),
        chips: if profile { chips() } else { Vec::new() },
        report,
        counts,
        age: None,
        last_run_age: None,
        top,
        attachment: None,
        stale: false,
        actions: Vec::new(),
        used: 0.0,
    }
}

impl Probe {
    fn view(&self) -> PanelView<'_> {
        PanelView {
            profile: self.profile.as_ref(),
            profile_name: self
                .profile
                .as_ref()
                .map(|_| "Custom 1")
                .or_else(|| self.report.as_ref().map(|report| report.profile.as_str())),
            report: self.report.as_ref(),
            counts: self.counts,
            top_rules: &self.top,
            profile_chips: &self.chips,
            report_age: self.age,
            last_run_age: self.last_run_age,
            attachment: self.attachment,
            nets: None,
            netlist_error: None,
            objects: 38_063,
            layers: 11,
            stale: self.stale,
            dfm_running: false,
            nets_running: false,
        }
    }
}

fn draw(ui: &mut egui::Ui, probe: &mut Probe) {
    let localizer = localizer();
    let actions = {
        let view = probe.view();
        dfm_panel_view(ui, Theme::Dark, &localizer, &view)
    };
    probe.actions.extend(actions);
    probe.used = ui.min_rect().right() - ui.min_rect().left();
}

fn harness(size: [f32; 2], probe: Probe) -> Harness<'static, Probe> {
    Harness::builder()
        .with_size(size)
        .build_ui_state(draw, probe)
}

fn three_rules() -> Vec<(String, usize)> {
    vec![
        ("copper.spacing".to_owned(), 96),
        ("mask.expansion".to_owned(), 61),
        ("silkscreen.pad_clearance".to_owned(), 43),
    ]
}

#[test]
fn before_a_run_the_only_primary_action_is_run_and_setup_is_closed() {
    let mut harness = harness([430.0, 900.0], probe(true, None, Vec::new()));
    for _ in 0..3 {
        harness.run();
    }
    assert_eq!(
        harness.query_all_by_label("Run DFM").count(),
        1,
        "the before state has exactly one run action"
    );
    assert!(
        harness.query_by_label("Open checklist").is_none(),
        "the checklist belongs to a finished run"
    );
    assert!(
        harness.query_by_label("Setup").is_some(),
        "the setup row is always one click away"
    );
    assert!(
        harness.query_by_label("Limits").is_none(),
        "Setup starts collapsed"
    );
    assert!(
        harness.query_by_label("Netlist").is_none(),
        "the netlist detail is behind Setup"
    );
    assert!(
        harness.query_by_label("IPC-6012F").is_none(),
        "the limit sources are behind Setup"
    );
    assert!(
        harness
            .query_by_label_contains("17 template · 1 IPC · 0 manual · 11 not checked")
            .is_some(),
        "the closed row still names the limit sources"
    );
    harness.get_by_label("Run DFM").click();
    for _ in 0..3 {
        harness.run();
    }
    assert!(
        harness.state().actions.contains(&PanelAction::Run),
        "the run action stays reachable before a report"
    );
}

#[test]
fn opening_setup_shows_the_limits_the_profile_and_the_netlist_action() {
    let mut harness = harness([430.0, 1600.0], probe(true, None, Vec::new()));
    for _ in 0..3 {
        harness.run();
    }
    harness.get_by_label("Setup").click();
    for _ in 0..3 {
        harness.run();
    }
    for label in [
        "Profile",
        "Limits",
        "Netlist",
        "IPC-6012F",
        "Attach IPC-D-356…",
    ] {
        assert!(
            harness.query_by_label(label).is_some(),
            "the open Setup is missing {label}"
        );
    }
    assert!(
        harness.query_all_by_label("template").count() > 1,
        "the template rows keep their source label"
    );
    harness.get_by_label("Attach IPC-D-356…").click();
    for _ in 0..3 {
        harness.run();
    }
    assert!(
        harness
            .state()
            .actions
            .contains(&PanelAction::AttachNetlist),
        "the netlist action must reach the shell"
    );
}

#[test]
fn setup_remembers_its_open_state_across_repaints() {
    let mut harness = harness([430.0, 900.0], probe(true, None, Vec::new()));
    harness.run();
    harness.get_by_label("Setup").click();
    for _ in 0..5 {
        harness.run();
    }
    assert!(
        harness.query_by_label("Limits").is_some(),
        "the open state survives a repaint"
    );
    harness.get_by_label("Setup").click();
    for _ in 0..3 {
        harness.run();
    }
    assert!(
        harness.query_by_label("Limits").is_none(),
        "Setup closes again on the next click"
    );
}

#[test]
fn the_result_state_shows_the_counts_the_top_rules_and_three_actions() {
    let mut harness = harness(
        [430.0, 900.0],
        probe(
            true,
            Some(report(vec![finding(
                "copper.spacing",
                Severity::Warning,
                96,
            )])),
            three_rules(),
        ),
    );
    for _ in 0..3 {
        harness.run();
    }
    for label in [
        "Errors",
        "Warnings",
        "Info",
        "Open checklist",
        "Run DFM",
        "Waive…",
        "copper.spacing",
        "mask.expansion",
        "silkscreen.pad_clearance",
        "Setup",
    ] {
        assert!(
            harness.query_by_label(label).is_some(),
            "the result dock is missing {label}"
        );
    }
    assert!(
        harness.query_by_label("Limits").is_none(),
        "Setup stays collapsed after a run"
    );
    let first = harness.get_by_label("copper.spacing").rect().center().y;
    let second = harness.get_by_label("mask.expansion").rect().center().y;
    let third = harness
        .get_by_label("silkscreen.pad_clearance")
        .rect()
        .center()
        .y;
    assert!(
        first < second && second < third,
        "the rules are ordered by count: {first}, {second}, {third}"
    );
}

#[test]
fn last_run_is_named_before_a_new_run_and_after_one() {
    let mut before = probe(true, None, Vec::new());
    before.last_run_age = Some(std::time::Duration::from_secs(2 * 60));
    let mut before_dock = harness([430.0, 900.0], before);
    for _ in 0..3 {
        before_dock.run();
    }
    assert!(
        before_dock.query_by_label("Last run · 2 min ago").is_some(),
        "an earlier run of this board is named"
    );

    let mut finished = probe(true, Some(report(Vec::new())), Vec::new());
    finished.age = Some(std::time::Duration::from_secs(2 * 60));
    let mut after_dock = harness([430.0, 900.0], finished);
    for _ in 0..3 {
        after_dock.run();
    }
    assert!(
        after_dock.query_by_label("Last run · 2 min ago").is_some(),
        "the result state names its age"
    );
}

#[test]
fn a_profile_without_a_report_shows_no_profile_and_the_setup_action() {
    let mut harness = harness([430.0, 900.0], probe(false, None, Vec::new()));
    for _ in 0..3 {
        harness.run();
    }
    assert!(
        harness
            .query_by_label("DFM · no profile · not run")
            .is_some(),
        "the summary line says there is no profile"
    );
    assert!(
        harness.query_by_label("New profile").is_some(),
        "Setup offers the way to create one while it is closed"
    );
    harness.get_by_label("New profile").click();
    for _ in 0..3 {
        harness.run();
    }
    assert!(
        harness.state().actions.contains(&PanelAction::NewProfile),
        "the setup action opens the creation wizard"
    );
}

#[test]
fn the_dock_fits_at_430_and_stacks_its_actions_at_300() {
    for width in [430.0, 300.0] {
        let mut harness = harness(
            [width, 900.0],
            probe(
                true,
                Some(report(vec![finding(
                    "copper.spacing",
                    Severity::Warning,
                    96,
                )])),
                three_rules(),
            ),
        );
        for _ in 0..3 {
            harness.run();
        }
        assert!(
            harness.state().used <= width + 0.5,
            "a row at {width} is {} points wide",
            harness.state().used
        );
        assert_eq!(
            harness.ctx.content_rect().width(),
            width,
            "the dock content resized the window"
        );
        assert!(
            harness.query_by_label("Setup").is_some(),
            "Setup is drawn at {width}"
        );
    }

    let mut narrow = harness(
        [300.0, 900.0],
        probe(
            true,
            Some(report(vec![finding(
                "copper.spacing",
                Severity::Warning,
                96,
            )])),
            three_rules(),
        ),
    );
    for _ in 0..3 {
        narrow.run();
    }
    let checklist = narrow.get_by_label("Open checklist").rect().center().y;
    let run = narrow.get_by_label("Run DFM").rect().center().y;
    let waive = narrow.get_by_label("Waive…").rect().center().y;
    assert!(
        checklist < run && run < waive,
        "the three result actions stack at 300: {checklist}, {run}, {waive}"
    );
}

#[test]
fn the_footer_keeps_the_stale_note_inside_the_dock() {
    let mut probe = probe(
        true,
        Some(report(vec![finding(
            "copper.spacing",
            Severity::Warning,
            96,
        )])),
        three_rules(),
    );
    probe.stale = true;
    let mut harness = harness([300.0, 900.0], probe);
    for _ in 0..3 {
        harness.run();
    }
    assert!(
        harness
            .query_by_label("The board changed after this run")
            .is_some(),
        "the stale note stays in the fixed footer"
    );
    assert!(
        harness
            .query_by_label("38063 objects · 11 layers")
            .is_some(),
        "the footer keeps the board line"
    );
}

#[test]
fn clicking_a_top_rule_asks_to_filter_the_checklist() {
    let report = report(vec![
        finding("copper.spacing", Severity::Warning, 96),
        finding("mask.expansion", Severity::Warning, 61),
    ]);
    let top = vec![
        ("copper.spacing".to_owned(), 96),
        ("mask.expansion".to_owned(), 61),
    ];
    let mut harness = harness([430.0, 900.0], probe(false, Some(report), top));
    harness.run();
    harness.get_by_label("copper.spacing").click();
    for _ in 0..3 {
        harness.run();
    }
    assert!(
        harness
            .state()
            .actions
            .contains(&PanelAction::Rule("copper.spacing".to_owned())),
        "the rule row must ask for its own filter: {:?}",
        harness.state().actions
    );
}

#[test]
fn clicking_a_severity_asks_to_filter_the_checklist() {
    let mut harness = harness(
        [430.0, 900.0],
        probe(false, Some(report(Vec::new())), Vec::new()),
    );
    harness.run();
    harness.get_by_label("Warnings").click();
    for _ in 0..3 {
        harness.run();
    }
    assert!(
        harness
            .state()
            .actions
            .contains(&PanelAction::Severity(Severity::Warning)),
        "the warnings count must filter to warnings: {:?}",
        harness.state().actions
    );
}
