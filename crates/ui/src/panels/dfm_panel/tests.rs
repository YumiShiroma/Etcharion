//! Tests for the DFM dock: the two states, Setup and the two widths.

use super::before::hero_meta_text;
use super::view::dfm_panel_view;
use super::*;
use crate::panels::TopRule;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use etcharion_dfm::{Finding, Level, Report, Severity, Template, WaivedFinding};

pub(super) fn localizer() -> Localizer {
    Localizer::new("en").expect("the test locale loads")
}

fn template() -> Template {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/templates/rezonit-rigid.json");
    Template::read(&path).expect("the example template is valid")
}

pub(super) fn template_profile() -> etcharion_dfm::Profile {
    template().create_profile("custom-1", "Custom 1", Level::Advanced, 35, 2)
}

pub(super) fn chips() -> Vec<String> {
    profile_chips(&template_profile(), &[template()], &localizer())
}

fn finding(rule: &str, severity: Severity, count: usize) -> Finding {
    finding_at(rule, severity, count, "F.Cu")
}

pub(super) fn finding_at(rule: &str, severity: Severity, count: usize, layer: &str) -> Finding {
    Finding {
        rule: rule.to_owned(),
        severity,
        layer: layer.to_owned(),
        layer_index: None,
        count,
        measured_nm: 50_000,
        limit_nm: 100_000,
        position_nm: [0, 0],
        message: "close pair".to_owned(),
        sites: Vec::new(),
    }
}

pub(super) fn report(findings: Vec<Finding>) -> Report {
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

fn waived(finding: &Finding) -> WaivedFinding {
    WaivedFinding {
        index: 0,
        rule: finding.rule.clone(),
        layer: finding.layer.clone(),
        position_nm: [0, 0],
        reason: None,
    }
}

pub(super) fn netlist_report(nets: usize, propagated: usize) -> etcharion_dfm::NetlistReport {
    etcharion_dfm::NetlistReport {
        label: "board.ipc".to_owned(),
        nets,
        matched: 3286,
        propagated,
        ..etcharion_dfm::NetlistReport::default()
    }
}

fn top_rule(rule: &str, count: usize, severity: Severity, layers: &[&str]) -> TopRule {
    TopRule {
        rule: rule.to_owned(),
        count,
        severity,
        layers: layers.iter().map(|layer| (*layer).to_owned()).collect(),
    }
}

fn three_rules() -> Vec<TopRule> {
    vec![
        top_rule("copper.spacing", 96, Severity::Warning, &["F.Cu", "In1.Cu"]),
        top_rule(
            "mask.expansion",
            61,
            Severity::Warning,
            &["F.Mask", "B.Mask"],
        ),
        top_rule(
            "silkscreen.pad_clearance",
            43,
            Severity::Warning,
            &["B.Silkscreen"],
        ),
    ]
}

#[test]
fn the_hero_meta_lists_only_the_parts_that_are_known() {
    let localizer = localizer();
    let mut attached = probe(true, None, Vec::new());
    attached.nets = Some(634);
    attached.attachment = Some("board.ipc");
    assert_eq!(
        hero_meta_text(&attached.view(), &localizer),
        format!(
            "Custom 1 · {} Advanced · 35 µm · IPC class 2 · 17 template · 11 not checked · 634 nets imported",
            chips()[0]
        )
    );

    let mut extracted = probe(true, None, Vec::new());
    extracted.nets = Some(368);
    assert_eq!(
        hero_meta_text(&extracted.view(), &localizer),
        format!(
            "Custom 1 · {} Advanced · 35 µm · IPC class 2 · 17 template · 11 not checked · 368 nets extracted",
            chips()[0]
        )
    );

    let without_nets = probe(true, None, Vec::new());
    assert!(
        !hero_meta_text(&without_nets.view(), &localizer).contains("nets"),
        "an unknown net count leaves no empty part"
    );

    let without_profile = probe(false, None, Vec::new());
    assert_eq!(
        hero_meta_text(&without_profile.view(), &localizer),
        "",
        "no profile and no nets is no sentence at all"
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
    top: Vec<TopRule>,
    attachment: Option<&'static str>,
    nets: Option<usize>,
    stale: bool,
    actions: Vec<PanelAction>,
    used: f32,
}

fn probe(profile: bool, report: Option<Report>, top: Vec<TopRule>) -> Probe {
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
        nets: None,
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
            nets: self.nets,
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

fn dock(size: [f32; 2], probe: Probe) -> Harness<'static, Probe> {
    Harness::builder()
        .with_size(size)
        .build_ui_state(draw, probe)
}

fn frames(harness: &mut Harness<'static, Probe>) {
    for _ in 0..3 {
        harness.run();
    }
}

#[test]
fn the_before_hero_names_the_kicker_and_the_title() {
    let mut present = dock([430.0, 900.0], probe(true, None, Vec::new()));
    frames(&mut present);
    assert!(
        present.query_by_label("DESIGN FOR MANUFACTURING").is_some(),
        "the kicker is small caps above the title"
    );
    assert!(
        present.query_by_label("Ready to check").is_some(),
        "a profile means the dock is ready"
    );

    let mut absent = dock([430.0, 900.0], probe(false, None, Vec::new()));
    frames(&mut absent);
    assert!(
        absent.query_by_label("DESIGN FOR MANUFACTURING").is_some(),
        "the kicker stays when there is no profile"
    );
    assert!(
        absent.query_by_label("No profile yet").is_some(),
        "without a profile the title says so"
    );
    assert!(
        absent.query_by_label("New profile").is_some(),
        "the title carries the action that creates one"
    );
}

#[test]
fn the_before_action_is_one_wide_run_with_its_sub_line() {
    let mut harness = dock([430.0, 900.0], probe(true, None, Vec::new()));
    frames(&mut harness);
    let run = harness.get_by_label_contains("Run DFM");
    assert!(
        run.rect().width() > 370.0,
        "the run is full width, not inline: {}",
        run.rect().width()
    );
    assert!(
        harness
            .query_by_label_contains("18 checked limits · 38063 objects · 11 layers")
            .is_some(),
        "the action carries its sub-line"
    );
    run.click();
    frames(&mut harness);
    assert!(
        harness.state().actions.contains(&PanelAction::Run),
        "the wide action still runs the checks"
    );
}

#[test]
fn the_before_note_reads_the_netlist_or_its_absence() {
    let mut plain = dock([430.0, 900.0], probe(true, None, Vec::new()));
    frames(&mut plain);
    assert!(
        plain
            .query_by_label_contains("Without a netlist every object is its own net")
            .is_some(),
        "the extracted-nets caveat is the note without a netlist"
    );

    let mut attached = probe(true, None, Vec::new());
    attached.attachment = Some("board.ipc");
    let mut attached = dock([430.0, 900.0], attached);
    frames(&mut attached);
    assert!(
        attached
            .query_by_label_contains("board.ipc attached. Imported names make a short provable")
            .is_some(),
        "an attached netlist changes the note, not the action"
    );

    let mut bare = dock([430.0, 900.0], probe(false, None, Vec::new()));
    frames(&mut bare);
    assert!(
        bare.query_by_label_contains("Create one from a fabricator's capability table")
            .is_some(),
        "no profile explains what to create"
    );
}

#[test]
fn before_a_run_the_only_primary_action_is_run_and_setup_is_closed() {
    let mut probe = probe(true, None, Vec::new());
    probe.attachment = Some("board.ipc");
    probe.nets = Some(634);
    let mut harness = dock([430.0, 900.0], probe);
    frames(&mut harness);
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
            .query_by_label_contains("17 template · 1 IPC · 11 not checked · 634 imported")
            .is_some(),
        "the closed row still names the limit sources and the netlist"
    );
    assert!(
        harness.query_by_label("no report").is_some(),
        "the footer says there is no report"
    );
}

#[test]
fn opening_setup_shows_the_limits_the_profile_and_the_netlist_action() {
    let mut harness = dock([430.0, 1600.0], probe(true, None, Vec::new()));
    frames(&mut harness);
    harness.get_by_label("Setup").click();
    frames(&mut harness);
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
    frames(&mut harness);
    assert!(
        harness
            .state()
            .actions
            .contains(&PanelAction::AttachNetlist),
        "the netlist action must reach the shell"
    );
}

#[test]
fn clicking_the_setup_summary_opens_the_form() {
    let mut harness = dock([430.0, 1600.0], probe(true, None, Vec::new()));
    frames(&mut harness);
    assert!(
        harness.query_by_label("Limits").is_none(),
        "Setup starts closed"
    );
    harness.get_by_label_contains("17 template · 1 IPC").click();
    frames(&mut harness);
    assert!(
        harness.query_by_label("Limits").is_some(),
        "the whole bordered row toggles, not just its label"
    );
}

#[test]
fn setup_remembers_its_open_state_across_repaints() {
    let mut harness = dock([430.0, 900.0], probe(true, None, Vec::new()));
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
    frames(&mut harness);
    assert!(
        harness.query_by_label("Limits").is_none(),
        "Setup closes again on the next click"
    );
}

#[test]
fn the_result_state_shows_the_cards_the_rules_and_two_actions() {
    let mut harness = dock(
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
    frames(&mut harness);
    for label in [
        "ERRORS",
        "WARNINGS",
        "INFO",
        "Open checklist",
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
        harness.query_by_label("Run DFM").is_none(),
        "the run no longer competes with the result while Setup is closed"
    );
    assert!(
        harness.query_by_label("Limits").is_none(),
        "Setup stays collapsed after a run"
    );
    assert!(
        harness.query_by_label("F.CU · IN1.CU").is_some(),
        "a top rule carries its layers under the id"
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
fn the_result_kicker_and_meta_name_the_run_and_its_sources() {
    let mut imported = report(Vec::new());
    imported.nets = 634;
    imported.net_source = Some(etcharion_model::NetSource::Imported);
    let mut harness = dock([430.0, 900.0], probe(true, Some(imported), Vec::new()));
    harness.state_mut().age = Some(std::time::Duration::from_secs(2 * 60));
    frames(&mut harness);
    assert!(
        harness.query_by_label("LAST RUN · 2 MIN AGO").is_some(),
        "the kicker is small caps"
    );
    assert!(
        harness
            .query_by_label("Custom 1 · 18 limits · 634 nets imported · 38063 objects")
            .is_some(),
        "the meta names the profile, the limits, the netlist and the board"
    );

    let mut extracted = report(Vec::new());
    extracted.nets = 368;
    extracted.net_source = Some(etcharion_model::NetSource::Extracted);
    let mut harness = dock([430.0, 900.0], probe(true, Some(extracted), Vec::new()));
    frames(&mut harness);
    assert!(
        harness
            .query_by_label("Custom 1 · 18 limits · 368 extracted · 38063 objects")
            .is_some(),
        "extracted nets keep their own wording"
    );

    let mut harness = dock(
        [430.0, 900.0],
        probe(true, Some(report(Vec::new())), Vec::new()),
    );
    frames(&mut harness);
    assert!(
        harness
            .query_by_label("Custom 1 · 18 limits · no netlist · 38063 objects")
            .is_some(),
        "no netlist is named, not left blank"
    );
}

#[test]
fn the_waived_line_appears_only_with_waivers_and_names_its_scope() {
    let mut none = dock(
        [430.0, 900.0],
        probe(true, Some(report(Vec::new())), Vec::new()),
    );
    frames(&mut none);
    assert!(
        none.query_by_label_contains("waived").is_none(),
        "nothing waived means no line"
    );

    let accepted = finding("copper.spacing", Severity::Warning, 12);
    let mut accepted_report = report(vec![accepted.clone()]);
    accepted_report.waived = vec![waived(&accepted)];
    let mut some = dock(
        [430.0, 900.0],
        probe(true, Some(accepted_report), three_rules()),
    );
    frames(&mut some);
    assert!(
        some.query_by_label("12 waived").is_some(),
        "the accepted instances are counted"
    );
    assert!(
        some.query_by_label("1 rules · F.CU").is_some(),
        "the line names the rules and the layers"
    );

    let accepted = finding("copper.spacing", Severity::Warning, 12);
    let mut narrow_report = report(vec![accepted.clone()]);
    narrow_report.waived = vec![waived(&accepted)];
    let mut narrow = dock(
        [300.0, 900.0],
        probe(true, Some(narrow_report), three_rules()),
    );
    frames(&mut narrow);
    let count = narrow.get_by_label("12 waived").rect().center().y;
    let scope = narrow.get_by_label("1 rules · F.CU").rect().center().y;
    assert!(
        (count - scope).abs() < 2.0,
        "a short scope keeps the mockup's right-hand line at 300: {count}, {scope}"
    );
    assert!(
        narrow.state().used <= 300.5,
        "the waived line stays inside 300: {}",
        narrow.state().used
    );
}

#[test]
fn a_scope_too_wide_for_the_row_drops_under_the_count() {
    let layers = [
        "F.Silkscreen.Courtyard",
        "B.Silkscreen.Courtyard",
        "F.Mask.Courtyard.Top",
        "B.Mask.Courtyard.Bottom",
    ];
    let mut findings = Vec::new();
    let mut waived_rows = Vec::new();
    for layer in layers {
        let index = findings.len();
        findings.push(finding_at(
            "silkscreen.pad_clearance",
            Severity::Warning,
            1,
            layer,
        ));
        waived_rows.push(WaivedFinding {
            index,
            rule: "silkscreen.pad_clearance".to_owned(),
            layer: layer.to_owned(),
            position_nm: [0, 0],
            reason: None,
        });
    }
    let mut long_report = report(findings);
    long_report.waived = waived_rows;
    let mut harness = dock(
        [300.0, 900.0],
        probe(true, Some(long_report), three_rules()),
    );
    frames(&mut harness);
    let count = harness.get_by_label("4 waived").rect().center().y;
    let scope = harness
        .get_by_label_contains("1 rules · ")
        .rect()
        .center()
        .y;
    assert!(
        scope > count + 4.0,
        "a scope that cannot fit shares no row: {count}, {scope}"
    );
}

#[test]
fn a_rerun_lives_in_setup_after_a_report() {
    let mut harness = dock(
        [430.0, 1600.0],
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
    frames(&mut harness);
    assert!(
        harness.query_by_label("Run DFM").is_none(),
        "re-running is not one of the result actions"
    );
    harness.get_by_label("Setup").click();
    frames(&mut harness);
    harness.get_by_label("Run DFM").click();
    frames(&mut harness);
    assert!(
        harness.state().actions.contains(&PanelAction::Run),
        "the Setup action re-runs the checks"
    );
}

#[test]
fn last_run_is_named_in_the_header_before_a_new_run_and_after_one() {
    let mut before = probe(true, None, Vec::new());
    before.last_run_age = Some(std::time::Duration::from_secs(2 * 60));
    let mut before_dock = dock([430.0, 900.0], before);
    frames(&mut before_dock);
    assert!(
        before_dock.query_by_label("2 min ago").is_some(),
        "the header pill carries the last-run age"
    );

    let mut finished = probe(true, Some(report(Vec::new())), Vec::new());
    finished.age = Some(std::time::Duration::from_secs(2 * 60));
    let mut after_dock = dock([430.0, 900.0], finished);
    frames(&mut after_dock);
    assert!(
        after_dock.query_by_label("LAST RUN · 2 MIN AGO").is_some(),
        "the result state names its age"
    );
}

#[test]
fn a_profile_without_a_report_shows_the_no_profile_title_and_its_action() {
    let mut harness = dock([430.0, 900.0], probe(false, None, Vec::new()));
    frames(&mut harness);
    assert!(
        harness.query_by_label("No profile yet").is_some(),
        "the hero says there is no profile"
    );
    harness.get_by_label("New profile").click();
    frames(&mut harness);
    assert!(
        harness.state().actions.contains(&PanelAction::NewProfile),
        "the hero action opens the creation wizard"
    );
}

#[test]
fn the_dock_fits_at_430_and_stacks_its_actions_at_300() {
    for width in [430.0, 300.0] {
        let mut harness = dock(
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
        frames(&mut harness);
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

    let mut wide = dock(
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
    frames(&mut wide);
    let checklist = wide.get_by_label("Open checklist").rect().center().y;
    let waive = wide.get_by_label("Waive…").rect().center().y;
    assert!(
        (checklist - waive).abs() < 2.0,
        "the two result actions share a row at 430: {checklist}, {waive}"
    );

    let mut narrow = dock(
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
    frames(&mut narrow);
    let checklist = narrow.get_by_label("Open checklist").rect().center().y;
    let waive = narrow.get_by_label("Waive…").rect().center().y;
    assert!(
        checklist < waive,
        "the result actions stack at 300: {checklist}, {waive}"
    );
}

#[test]
fn the_before_dock_keeps_the_run_full_width_at_430_and_300() {
    for width in [430.0, 300.0] {
        let mut dock = dock([width, 900.0], probe(true, None, Vec::new()));
        frames(&mut dock);
        assert!(
            dock.state().used <= width + 0.5,
            "the before dock is {} points wide at {width}",
            dock.state().used
        );
        let run = dock.get_by_label_contains("Run DFM").rect().width();
        assert!(
            run > width - 40.0,
            "the run keeps its width at {width}: {run}"
        );
    }
}

#[test]
fn the_before_block_centres_and_a_result_stays_under_the_header() {
    for width in [430.0, 300.0] {
        let mut short = dock([width, 430.0], probe(true, None, Vec::new()));
        frames(&mut short);
        let short_y = short.get_by_label("DESIGN FOR MANUFACTURING").rect().min.y;
        let mut tall = dock([width, 900.0], probe(true, None, Vec::new()));
        frames(&mut tall);
        let tall_y = tall.get_by_label("DESIGN FOR MANUFACTURING").rect().min.y;
        assert!(
            tall_y - short_y > 60.0,
            "a tall body centres the before block at {width}: {short_y}, {tall_y}"
        );
        let setup = tall.get_by_label("Setup").rect();
        assert!(
            setup.bottom() < 900.0 - 30.0,
            "the spacer keeps Setup inside the body: {}",
            setup.bottom()
        );
    }

    let ages = |width| {
        let mut probe = probe(
            true,
            Some(report(vec![finding(
                "copper.spacing",
                Severity::Warning,
                96,
            )])),
            three_rules(),
        );
        probe.age = Some(std::time::Duration::from_secs(120));
        (width, probe)
    };
    let (_, short_probe) = ages(430.0);
    let mut short = dock([430.0, 430.0], short_probe);
    frames(&mut short);
    let short_y = short.get_by_label("LAST RUN · 2 MIN AGO").rect().min.y;
    let (_, tall_probe) = ages(430.0);
    let mut tall = dock([430.0, 900.0], tall_probe);
    frames(&mut tall);
    let tall_y = tall.get_by_label("LAST RUN · 2 MIN AGO").rect().min.y;
    assert!(
        (short_y - tall_y).abs() < 2.0,
        "a result stays top-aligned in any body: {short_y}, {tall_y}"
    );
}

#[test]
fn the_footer_state_matches_the_header() {
    let mut before = dock([430.0, 900.0], probe(true, None, Vec::new()));
    frames(&mut before);
    assert_eq!(
        before.query_all_by_label("no report").count(),
        1,
        "the before footer reports the missing run once"
    );
    assert!(
        before.query_by_label("not run").is_some(),
        "the header says not run"
    );

    let mut stale = probe(
        true,
        Some(report(vec![finding(
            "copper.spacing",
            Severity::Warning,
            96,
        )])),
        three_rules(),
    );
    stale.stale = true;
    let mut stale = dock([430.0, 900.0], stale);
    frames(&mut stale);
    assert_eq!(
        stale.query_all_by_label("stale").count(),
        2,
        "the header and the footer agree on a stale report"
    );
    assert!(
        stale.query_by_label("38063 objects · 11 layers").is_some(),
        "the footer keeps the board line"
    );

    let mut current = dock(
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
    frames(&mut current);
    assert_eq!(
        current.query_all_by_label("current").count(),
        2,
        "the header and the footer agree on a current report"
    );
}

#[test]
fn clicking_a_top_rule_asks_to_filter_the_checklist() {
    let report = report(vec![
        finding("copper.spacing", Severity::Warning, 96),
        finding("mask.expansion", Severity::Warning, 61),
    ]);
    let top = vec![
        top_rule("copper.spacing", 96, Severity::Warning, &["F.Cu"]),
        top_rule("mask.expansion", 61, Severity::Warning, &["F.Mask"]),
    ];
    let mut harness = dock([430.0, 900.0], probe(false, Some(report), top));
    harness.run();
    harness.get_by_label("copper.spacing").click();
    frames(&mut harness);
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
    let mut harness = dock(
        [430.0, 900.0],
        probe(false, Some(report(Vec::new())), Vec::new()),
    );
    harness.run();
    harness.get_by_label("WARNINGS").click();
    frames(&mut harness);
    assert!(
        harness
            .state()
            .actions
            .contains(&PanelAction::Severity(Severity::Warning)),
        "the warnings card must filter to warnings: {:?}",
        harness.state().actions
    );
}
