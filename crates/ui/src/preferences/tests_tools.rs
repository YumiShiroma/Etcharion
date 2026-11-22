//! The Tools page's width: its panes, its hint and the window it may not move.

use super::*;
use crate::windows::topic_window::{RectForce, TOPIC_WINDOW, keep_window_rect};
use crate::*;

#[test]
fn the_tools_page_claims_no_more_width_than_the_card_gives_it() {
    use super::ribbon_editor::{STACK_WIDTH, pane_fit, pane_widths, panes_width, stacked};

    let scroll = egui::style::ScrollStyle::floating();
    // The detail card's 14-point margin on each side; the window's own chrome
    // only takes more, so the page here is the widest it can be in that window.
    for window in [620.0, 860.0] {
        let page = window - 28.0;
        assert!(!stacked(page), "a {window}-point window stacks the panes");
        assert!(
            panes_width(page) <= page,
            "the two panes and their gap claim {} of {page}",
            panes_width(page)
        );
        let (left, right) = pane_widths(page);
        for pane in [left, right] {
            let (content, _) = pane_fit(pane, &scroll);
            assert!(
                content + crate::widgets::scroll_bar_width(&scroll) <= pane + 1e-3,
                "a pane's content and bar exceed its {pane} points"
            );
        }
    }
    assert!(stacked(STACK_WIDTH - 0.5));
}

#[test]
fn the_not_applicable_note_only_reaches_a_command_the_mode_skips() {
    use super::ribbon_editor::applicability_hint;
    use crate::ribbon::RibbonAction;

    let localizer = en();
    let note = localizer.tr("prefs-ribbon-not-applicable");
    for action in [
        RibbonAction::Tool(Tool::Move),
        RibbonAction::Copy,
        RibbonAction::Rotate,
        RibbonAction::Mirror,
        RibbonAction::Tool(Tool::Delete),
        RibbonAction::Tool(Tool::BuildPanel),
        RibbonAction::Tool(Tool::PlaceTab),
    ] {
        let hint = applicability_hint(&localizer, Mode::Panelize, action);
        assert_eq!(
            hint,
            action.key(),
            "{} was given the skipped note",
            action.key()
        );
        assert_ne!(hint, note);
    }
    for action in [
        RibbonAction::Tool(Tool::Checklist),
        RibbonAction::Tool(Tool::ExtractNets),
        RibbonAction::Tool(Tool::Via),
        RibbonAction::Tool(Tool::DrawTrace),
    ] {
        assert_eq!(
            applicability_hint(&localizer, Mode::Panelize, action),
            note,
            "{} is a DFM check and must carry the skipped note",
            action.key()
        );
    }
}

/// A probe that draws the Tools page's two-pane skeleton in the real frame.
struct ToolsProbe {
    target: egui::Rect,
    force: RectForce,
    tools: bool,
    seen: Option<egui::Rect>,
    page: f32,
    drawn: f32,
}

/// The page as `ribbon_editor` lays it out: equal panes, each reserving its bar.
fn tools_page_skeleton(ui: &mut egui::Ui) {
    use super::ribbon_editor::{pane_fit, pane_row, stacked};

    let width = ui.available_width();
    ui.set_max_width(width);
    // The page's own hint is the longest single line Tools draws.
    hint(ui, &en().tr("prefs-ribbon-hint"), egui::Color32::GRAY);
    if stacked(width) {
        ui.add_space(40.0);
        return;
    }
    pane_row(ui, 48.0, |ui, _right| {
        let (content, _) = pane_fit(ui.available_width(), &ui.spacing().scroll);
        ui.set_width(content);
        ui.add(
            egui::Label::new("a catalogue row long enough to run past the pane and its bar")
                .truncate(),
        );
    });
}

fn tools_probe(ui: &mut egui::Ui, state: &mut ToolsProbe) {
    let mut open = true;
    let forcing = state.force.step(open, state.target);
    let window =
        preferences_frame("preferences-tools-probe", state.target, forcing).open(&mut open);
    let shown = window.show(ui.ctx(), |ui| {
        let inner = ui.available_width();
        ui.set_max_width(inner);
        ui.set_min_height(400.0);
        if state.tools {
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    state.page = ui.available_width();
                    tools_page_skeleton(ui);
                    state.drawn = ui.min_rect().width();
                });
        } else {
            ui.add_space(12.0);
        }
    });
    let _ = keep_window_rect(
        &mut state.force,
        TOPIC_WINDOW,
        window_rect(&shown),
        state.target,
        forcing,
        ui.ctx().content_rect(),
    );
    state.seen = shown.map(|inner| inner.response.rect);
}

fn tools_probe_harness(tools: bool, size: [f32; 2]) -> egui_kittest::Harness<'static, ToolsProbe> {
    egui_kittest::Harness::builder()
        .with_size([1000.0, 1000.0])
        .build_ui_state(
            tools_probe,
            ToolsProbe {
                target: egui::Rect::from_min_size(egui::pos2(40.0, 60.0), size.into()),
                force: RectForce::default(),
                tools,
                seen: None,
                page: 0.0,
                drawn: 0.0,
            },
        )
}

#[test]
fn opening_the_tools_page_does_not_move_or_resize_the_window() {
    let mut closed = tools_probe_harness(false, [860.0, 700.0]);
    for _ in 0..4 {
        closed.run();
    }
    let before = closed.state().seen.expect("the card grid was shown");
    let mut opened = tools_probe_harness(true, [860.0, 700.0]);
    for _ in 0..4 {
        opened.run();
    }
    let after = opened.state().seen.expect("the Tools page was shown");
    assert_eq!(
        before, after,
        "opening Tools moved or resized the Preferences window"
    );
    let state = opened.state();
    let (page, drawn) = (state.page, state.drawn);
    assert!(
        drawn <= page + 0.5,
        "the Tools page wants {drawn} points of a {page}-point card"
    );
    assert!(super::ribbon_editor::panes_width(page) <= page + 1e-3);
}

#[test]
fn a_620_point_window_does_not_widen_for_the_tools_page() {
    let mut harness = tools_probe_harness(true, [620.0, 500.0]);
    for _ in 0..4 {
        harness.run();
    }
    let state = harness.state();
    let rect = state.seen.expect("the Tools page was shown");
    let outer = state.force.outer_rect(rect);
    assert!(
        (outer.width() - 620.0).abs() <= 2.0,
        "the window widened to {} for Tools",
        outer.width()
    );
    assert!(
        state.drawn <= state.page + 0.5,
        "the Tools page wants {} points of a {}-point card",
        state.drawn,
        state.page
    );
}
