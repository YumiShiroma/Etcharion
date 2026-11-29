//! Tests for the dock's text grammar, without a frame.
//!
//! The drawing tests live in `tests`; these pin the strings and folds the
//! panel composes before a single widget is allocated.

use super::tests::{chips, finding_at, localizer, netlist_report, report, template_profile};
use super::view::stale_note;
use super::*;
use crate::panels::TopRules;
use etcharion_dfm::Severity;
use etcharion_model::{Layer, LayerKind, LayerSide};
use std::sync::Arc;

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
        finding_at("copper.spacing", Severity::Warning, 96, "F.Cu"),
        finding_at("copper.spacing", Severity::Warning, 10, "In1.Cu"),
        finding_at("mask.expansion", Severity::Warning, 61, "F.Mask"),
        finding_at(
            "silkscreen.pad_clearance",
            Severity::Warning,
            43,
            "B.Silkscreen",
        ),
        finding_at("drill.annular_ring", Severity::Warning, 10, "F.Cu"),
    ]);
    let mut cache = TopRules::default();
    let top = cache.top(4, &report);
    assert_eq!(cache.folded, 4, "the first call folds every rule");
    assert_eq!(
        top.iter()
            .map(|rule| (rule.rule.as_str(), rule.count))
            .collect::<Vec<_>>(),
        [
            ("copper.spacing", 106),
            ("mask.expansion", 61),
            ("silkscreen.pad_clearance", 43),
        ]
    );
    assert_eq!(
        top[0].layers,
        ["F.Cu", "In1.Cu"],
        "a rule keeps every layer it names"
    );
    assert_eq!(top[0].severity, Severity::Warning);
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
