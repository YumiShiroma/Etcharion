//! Tests for the DFM dock: the header line, the sections and the two widths.

use super::view::{dfm_panel_view, header, stale_note};
use super::{
    DfmUi, FindingCounts, LimitSource, NARROW, PanelAction, PanelView, age_text, filter_by_rule,
    filter_by_severity, footer_line, header_rows, header_text, kicker_text, limits_total,
    netlist_line, profile_chips, shows_source_column, source_text,
};
use crate::panels::TopRules;
use crate::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use etcharion_dfm::{Finding, Level, Report, Severity, Template};
use etcharion_model::{Layer, LayerKind, LayerSide};
use std::sync::Arc;

fn localizer() -> Localizer {
    Localizer::new("en").expect("the test locale loads")
}

fn template() -> Template {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/templates/rezonit.json");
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
fn the_header_says_not_run_before_a_report() {
    let rows = header_rows("Custom 1", None, false, &localizer());
    assert_eq!(header_text(&rows), "DFM · Custom 1 · not run");
    let narrow = header_rows("Custom 1", None, true, &localizer());
    assert_eq!(narrow.len(), 2, "300 points splits the header");
    assert_eq!(header_text(&narrow), "DFM · Custom 1\nnot run");
}

#[test]
fn the_header_counts_a_finished_report() {
    let rows = header_rows("Custom 1", Some([0, 236, 9]), false, &localizer());
    assert_eq!(
        header_text(&rows),
        "DFM · Custom 1 · 0 errors · 236 warnings · 9 info"
    );
    let narrow = header_rows("Custom 1", Some([0, 236, 9]), true, &localizer());
    assert_eq!(narrow.len(), 2, "the counts move under the profile");
    assert_eq!(
        header_text(&narrow),
        "DFM · Custom 1\n0 errors · 236 warnings · 9 info"
    );
}

#[test]
fn the_header_counts_are_the_report_counts() {
    let report = report(vec![
        finding("copper.spacing", Severity::Error, 1),
        finding("copper.spacing", Severity::Error, 1),
        finding("mask.expansion", Severity::Warning, 61),
        finding("mask.expansion", Severity::Warning, 175),
        finding("silkscreen.pad_clearance", Severity::Info, 1),
    ]);
    let mut cache = FindingCounts::default();
    let counts = cache.counts(7, &report);
    assert_eq!(counts, [2, 2, 1]);
    let rows = header_rows("Custom 1", Some(counts), false, &localizer());
    assert_eq!(
        header_text(&rows),
        "DFM · Custom 1 · 2 errors · 2 warnings · 1 info"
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
    assert_eq!(rows[0].label, "Trace width");
    assert_eq!(rows[0].value, "0.150 mm");
    assert_eq!(source_text(&rows[0], &localizer()), "template");
    let ipc = rows
        .iter()
        .find(|row| row.source == LimitSource::Ipc)
        .expect("the template leaves one IPC row");
    assert_eq!(source_text(ipc, &localizer()), "IPC-6012F");
    let unchecked = rows
        .iter()
        .find(|row| row.source == LimitSource::Unchecked)
        .expect("the template leaves rows unchecked");
    assert_eq!(source_text(unchecked, &localizer()), "not checked");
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

/// A dock drawn by the real widget, with everything the view borrows.
struct Probe {
    profile: Option<etcharion_dfm::Profile>,
    chips: Vec<String>,
    report: Option<Report>,
    counts: Option<[usize; 3]>,
    age: Option<std::time::Duration>,
    top: Vec<(String, usize)>,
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
        top,
        actions: Vec::new(),
        used: 0.0,
    }
}

impl Probe {
    fn view(&self) -> PanelView<'_> {
        PanelView {
            profile: self.profile.as_ref(),
            profile_name: Some("Custom 1"),
            report: self.report.as_ref(),
            counts: self.counts,
            top_rules: &self.top,
            profile_chips: &self.chips,
            report_age: self.age,
            attachment: None,
            nets: None,
            netlist_error: None,
            objects: 38_063,
            layers: 11,
            stale: false,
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

#[test]
fn the_narrow_row_puts_the_source_under_the_value() {
    let profile = template_profile();
    let rows = crate::windows::limit_rows(&profile, &localizer());
    assert_eq!(source_text(&rows[0], &localizer()), "template");
    assert_eq!(
        rows.iter()
            .find(|row| row.source == LimitSource::Ipc)
            .map(|row| source_text(row, &localizer()))
            .as_deref(),
        Some("IPC-6012F")
    );

    let mut harness = harness([300.0, 760.0], probe(true, None, Vec::new()));
    for _ in 0..3 {
        harness.run();
    }
    assert_eq!(
        harness.query_all_by_label("IPC-6012F").count(),
        1,
        "the IPC source is a real label under its value at 300"
    );
    assert!(
        harness.query_all_by_label("template").count() > 1,
        "the template rows keep their source label"
    );
}

#[test]
fn the_panel_before_a_run_names_the_setup() {
    let mut harness = harness([430.0, 900.0], probe(true, None, Vec::new()));
    harness.run();
    for label in [
        "Profile",
        "Netlist",
        "Limits",
        "Findings",
        "Run DFM",
        "Резонит",
        "17 template · 1 IPC · 0 manual · 11 not checked",
        "Run DFM to see findings",
    ] {
        assert!(
            harness.query_by_label(label).is_some(),
            "the no-report dock is missing {label}"
        );
    }
    assert!(
        harness.query_by_label("Checklist").is_none(),
        "the checklist action belongs to a finished run"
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
fn a_profile_without_a_report_shows_its_source_summary() {
    let harness = harness([430.0, 900.0], probe(true, None, Vec::new()));
    let summary = harness.query_by_label("17 template · 1 IPC · 0 manual · 11 not checked");
    assert!(
        summary.is_some(),
        "the source summary is shown before a run"
    );
}

#[test]
fn the_section_headings_are_sentence_case() {
    let harness = harness([430.0, 900.0], probe(true, None, Vec::new()));
    for label in ["Profile", "Netlist", "Limits", "Findings"] {
        assert!(
            harness.query_by_label(label).is_some(),
            "the heading {label} is missing"
        );
    }
    for label in ["PROFILE", "NETLIST", "LIMITS", "FINDINGS"] {
        assert!(
            harness.query_by_label(label).is_none(),
            "the heading {label} is still upper case"
        );
    }
}

#[test]
fn the_kicker_names_the_report_and_its_age() {
    let report = report(Vec::new());
    let mut finished = probe(true, Some(report), Vec::new());
    finished.age = Some(std::time::Duration::from_secs(2 * 60));
    let view = finished.view();
    assert_eq!(
        kicker_text(&view, &localizer()),
        "Report · checked 2 min ago"
    );
    assert_eq!(age_text(None, &localizer()), "just now");
    let mut bare = probe(true, None, Vec::new());
    bare.age = None;
    assert_eq!(kicker_text(&bare.view(), &localizer()), "Report · not run");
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

#[test]
fn the_dock_fits_at_430_and_reflows_at_300_without_widening() {
    let rules = vec![("copper.spacing".to_owned(), 96)];
    for (width, narrow) in [(430.0, false), (300.0, true)] {
        let mut harness = harness(
            [width, 760.0],
            probe(true, Some(report(Vec::new())), rules.clone()),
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
        assert_eq!(
            shows_source_column(width),
            !narrow,
            "the source column follows the dock's width"
        );
        assert!(
            harness.query_by_label("Findings").is_some(),
            "the sections are drawn at {width}"
        );
        assert!(
            harness.query_by_label("IPC-6012F").is_some(),
            "the IPC source is drawn at {width}"
        );
    }
}

/// The header drawn alone, so its height can be compared across widths.
struct HeaderProbe {
    report: Report,
    height: f32,
}

fn draw_header(ui: &mut egui::Ui, state: &mut HeaderProbe) {
    let localizer = localizer();
    let top = ui.cursor().top();
    let mut actions = Vec::new();
    let view = PanelView {
        profile: None,
        profile_name: Some("Custom 1"),
        report: Some(&state.report),
        counts: Some([0, 236, 9]),
        top_rules: &[],
        profile_chips: &[],
        report_age: Some(std::time::Duration::from_secs(120)),
        attachment: None,
        nets: None,
        netlist_error: None,
        objects: 38_063,
        layers: 11,
        stale: false,
        dfm_running: false,
        nets_running: false,
    };
    header(
        ui,
        Theme::Dark,
        &localizer,
        &view,
        ui.available_width() < NARROW,
        &mut actions,
    );
    state.height = ui.min_rect().bottom() - top;
}

fn header_height(width: f32) -> f32 {
    let mut harness = Harness::builder().with_size([width, 300.0]).build_ui_state(
        draw_header,
        HeaderProbe {
            report: report(Vec::new()),
            height: 0.0,
        },
    );
    for _ in 0..2 {
        harness.run();
    }
    harness.state().height
}

#[test]
fn the_header_takes_two_lines_at_300_and_one_at_430() {
    let wide = header_height(430.0);
    let narrow = header_height(300.0);
    assert!(
        narrow > wide + 8.0,
        "the header is {narrow:.1} points at 300 and {wide:.1} at 430"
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
        "the warnings row must filter to warnings: {:?}",
        harness.state().actions
    );
}
