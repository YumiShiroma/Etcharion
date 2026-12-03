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
        RibbonAction::Rotate,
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
        RibbonAction::Tool(Tool::Move),
        RibbonAction::Copy,
        RibbonAction::Mirror,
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

/// Three rows as the right pane draws them, one 24-point row each.
fn drag_rows(
    entries: &[crate::ribbon::RibbonEntry],
) -> Vec<(crate::ribbon::RibbonEntry, egui::Rect)> {
    entries
        .iter()
        .copied()
        .enumerate()
        .map(|(index, entry)| {
            let top = 100.0 + index as f32 * 24.0;
            (
                entry,
                egui::Rect::from_min_size(egui::pos2(0.0, top), egui::vec2(200.0, 24.0)),
            )
        })
        .collect()
}

#[test]
fn a_drag_dims_only_the_row_it_lifted() {
    use super::ribbon_editor::drag::{DragEnd, RowDrag, RowKind, row_ink};
    use crate::ribbon::{RibbonAction, RibbonEntry};

    let theme = Theme::Dark;
    let entries = [
        RibbonEntry::Action(RibbonAction::New),
        RibbonEntry::Action(RibbonAction::Origins),
        RibbonEntry::Action(RibbonAction::Save),
    ];
    let rows = drag_rows(&entries);
    let before: Vec<_> = entries
        .iter()
        .map(|_| row_ink(theme, RowKind::Applies, false, false))
        .collect();

    let mut drag = RowDrag::default();
    assert!(!drag.armed(), "no drag before the grip is pressed");
    drag = drag.lift(entries[1], 1);
    assert!(drag.armed());
    // The pointer sits in the last row's upper half: the drop lands before it.
    drag.follow(&rows, Some(egui::pos2(20.0, 150.0)));
    assert_eq!(drag.drop_at(), Some(2));

    // What each row paints while the gesture holds: only the source row dims.
    for (index, entry) in entries.iter().enumerate() {
        let ink = row_ink(theme, RowKind::Applies, false, drag.lifted(*entry));
        assert_eq!(ink.lifted, index == 1, "{} paints lifted", entry.key());
        if index == 1 {
            assert_ne!(
                ink.label, before[index].label,
                "the lifted row keeps full ink"
            );
        } else {
            assert_eq!(
                ink,
                before[index],
                "{} changed while another row was dragged",
                entry.key()
            );
        }
    }

    assert_eq!(drag.settle(DragEnd::Dropped), Some((1, 2)));
    assert!(!drag.armed(), "the drop leaves nothing armed");
    assert_eq!(drag.drop_at(), None);
    for (index, entry) in entries.iter().enumerate() {
        assert_eq!(
            row_ink(theme, RowKind::Applies, false, drag.lifted(*entry)),
            before[index],
            "{} did not return to its own ink after the drop",
            entry.key()
        );
    }
}

#[test]
fn a_moved_row_keeps_the_colour_it_had_before_the_move() {
    use super::ribbon_editor::drag::{DragEnd, RowDrag, RowKind, row_ink};
    use crate::ribbon::{self, RibbonEntry};

    let theme = Theme::Dark;
    let mut layout = Layout::default();
    let mode = Mode::Cam;
    layout.ribbons.insert(
        mode,
        RibbonArrangement {
            order: vec!["new".to_owned(), "save".to_owned(), "origins".to_owned()],
            hidden: Vec::new(),
        },
    );
    let before: Vec<(RibbonEntry, _)> = ribbon::order(&layout, mode)
        .into_iter()
        .map(|entry| (entry, row_ink(theme, RowKind::Applies, false, false)))
        .collect();
    let rows = drag_rows(&ribbon::order(&layout, mode));

    let mut drag = RowDrag::read(&PreferencesUi::default()).lift(rows[0].0, 0);
    drag.follow(&rows, Some(egui::pos2(20.0, 900.0)));
    let (from, to) = drag.settle(DragEnd::Dropped).expect("a drop applies");
    assert!(ribbon::move_to(&mut layout, mode, from, to));

    let after = ribbon::order(&layout, mode);
    assert_eq!(after.len(), before.len(), "a move keeps every row");
    for (entry, before) in before {
        let lift = RowDrag::read(&PreferencesUi::default()).lifted(entry);
        let ink = row_ink(theme, RowKind::Applies, false, lift);
        assert_eq!(
            ink.label,
            before.label,
            "{} changed colour after the move",
            entry.key()
        );
        assert_eq!(ink.number, before.number);
        assert_eq!(ink.italic, before.italic);
        assert!(
            !ink.lifted,
            "{} is still dimmed after the move",
            entry.key()
        );
        assert!(after.contains(&entry), "{} left the list", entry.key());
    }
}

#[test]
fn escape_during_a_drag_restores_the_order_and_clears_the_state() {
    use super::ribbon_editor::drag::{DragEnd, RowDrag};
    use crate::ribbon::{self, RibbonEntry};

    let mut layout = Layout::default();
    let mode = Mode::Cam;
    layout.ribbons.insert(
        mode,
        RibbonArrangement {
            order: vec!["new".to_owned(), "save".to_owned(), "origins".to_owned()],
            hidden: Vec::new(),
        },
    );
    let order = ribbon::order(&layout, mode);
    let rows = drag_rows(&order);

    let mut prefs = PreferencesUi::default();
    RowDrag::read(&prefs)
        .lift(RibbonEntry::Action(crate::ribbon::RibbonAction::Save), 1)
        .write(&mut prefs);
    assert!(RowDrag::read(&prefs).armed());

    let mut drag = RowDrag::read(&prefs);
    drag.follow(&rows, Some(egui::pos2(20.0, 900.0)));
    assert_eq!(drag.settle(DragEnd::Cancelled), None, "Esc moves nothing");
    drag.write(&mut prefs);

    assert_eq!(ribbon::order(&layout, mode), order, "Esc changed the order");
    assert_eq!(prefs.ribbon_drag, None);
    assert_eq!(prefs.ribbon_from, None);
    assert_eq!(prefs.ribbon_drop, None);
    assert!(!RowDrag::read(&prefs).armed());
}

#[test]
fn a_skipped_row_stays_skipped_and_is_never_dimmed() {
    use super::ribbon_editor::drag::{RowKind, row_ink};
    use crate::ribbon::RibbonAction;

    for theme in [Theme::Dark, Theme::Midnight, Theme::Light] {
        let skipped = row_ink(theme, RowKind::Skipped, false, false);
        assert_eq!(skipped.label, theme.text_tertiary());
        assert!(skipped.italic, "a skipped row stays italic");
        assert!(!skipped.lifted, "a skipped row is not the lifted row");
        assert_eq!(
            row_ink(theme, RowKind::Applies, false, false).label,
            theme.text()
        );

        // A skipped command in this mode reads as skipped, not as disabled,
        // even while another row is the one being dragged.
        let kind = if RibbonAction::Report.applies(Mode::Dfm) {
            RowKind::Applies
        } else {
            RowKind::Skipped
        };
        let ink = row_ink(theme, kind, false, false);
        assert!(ink.italic && !ink.lifted);
        assert_eq!(ink.label, theme.text_tertiary());
    }
}

#[test]
fn the_ribbon_editor_never_disables_a_row() {
    let body = include_str!("ribbon_editor.rs");
    for call in [
        ".add_enabled(",
        ".add_enabled_ui(",
        ".set_enabled(",
        ".disable(",
        "is_enabled",
    ] {
        assert!(
            !body.contains(call),
            "the ribbon editor dims a row by disabling it: `{call}`"
        );
    }
}
