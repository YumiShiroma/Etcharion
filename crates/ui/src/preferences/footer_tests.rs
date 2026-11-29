//! The footer row: its zones, its short-lived sentence and Apply & close.

use super::super::{
    ApplyNote, ApplyOutcome, apply_and_close, apply_enabled, footer, preferences_frame,
};
use super::en;
use crate::windows::topic_window::{
    RectForce, TOPIC_WINDOW, TOPIC_WINDOW_MIN, TOPIC_WINDOW_SIZE, keep_window_rect,
};
use crate::*;

/// One frame of a probe window that draws only the real footer.
struct FooterProbe {
    target: egui::Rect,
    force: RectForce,
    localizer: Localizer,
    armed: bool,
    dirty: bool,
    note: Option<ApplyNote>,
    now: u64,
    content: Option<egui::Rect>,
    drawn: Option<footer::FooterDrawn>,
}

fn footer_probe(ui: &mut egui::Ui, state: &mut FooterProbe) {
    let mut open = true;
    let forcing = state.force.step(open, state.target);
    let window =
        preferences_frame("preferences-footer-probe", state.target, forcing).open(&mut open);
    let shown = window.show(ui.ctx(), |ui| {
        ui.set_max_width(ui.available_width());
        state.drawn = Some(footer::footer(
            ui,
            &state.localizer,
            Theme::Dark,
            footer::FooterState {
                dirty: state.dirty,
                reset_armed: state.armed,
                note: state.note.as_ref(),
                now: state.now,
            },
        ));
        state.content = Some(ui.max_rect());
    });
    let _ = keep_window_rect(
        &mut state.force,
        TOPIC_WINDOW,
        window_rect(&shown),
        state.target,
        forcing,
        ui.ctx().content_rect(),
    );
}

/// The rectangles the footer actually drew, read back from its own responses.
struct FooterRects {
    content: egui::Rect,
    reset: egui::Rect,
    note: Option<egui::Rect>,
    close: egui::Rect,
    apply: egui::Rect,
}

fn footer_harness(
    width: f32,
    armed: bool,
    dirty: bool,
    note: Option<ApplyNote>,
    now: u64,
) -> egui_kittest::Harness<'static, FooterProbe> {
    let mut harness = egui_kittest::Harness::builder()
        .with_size([1200.0, 900.0])
        .build_ui_state(
            footer_probe,
            FooterProbe {
                target: egui::Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(width, 360.0)),
                force: RectForce::default(),
                localizer: en(),
                armed,
                dirty,
                note,
                now,
                content: None,
                drawn: None,
            },
        );
    for _ in 0..4 {
        harness.run();
    }
    harness
}

fn footer_rects(width: f32, armed: bool, note: Option<ApplyNote>, now: u64) -> FooterRects {
    let harness = footer_harness(width, armed, true, note, now);
    let drawn = harness.state().drawn.expect("the footer was drawn");
    FooterRects {
        content: harness.state().content.expect("the footer content"),
        reset: drawn.reset,
        note: drawn.note,
        close: drawn.close,
        apply: drawn.apply,
    }
}

fn assert_one_row(width: f32) {
    let rects = footer_rects(
        width,
        false,
        Some(ApplyNote::after("Saved · 15:42".to_owned(), true, 1_000)),
        1_001,
    );
    let note = rects
        .note
        .unwrap_or_else(|| panic!("the confirmation has no place at {width}"));
    assert!(
        rects.reset.right() <= note.left() + 0.5,
        "at {width}: reset {:?} and the note {note:?} overlap",
        rects.reset
    );
    assert!(
        note.right() <= rects.close.left() + 0.5,
        "at {width}: the note {note:?} and Apply & close {:?} overlap",
        rects.close
    );
    assert!(
        rects.close.right() <= rects.apply.left() + 0.5,
        "at {width}: the two Apply buttons overlap"
    );
    for (what, rect) in [
        ("reset", rects.reset),
        ("note", note),
        ("Apply & close", rects.close),
        ("Apply", rects.apply),
    ] {
        assert!(
            rect.left() >= rects.content.left() - 0.5
                && rect.right() <= rects.content.right() + 0.5,
            "at {width}: {what} {rect:?} is clipped by {:?}",
            rects.content
        );
    }
}

#[test]
fn the_footer_row_does_not_overlap_at_the_default_width_or_the_minimum() {
    for width in [940.0, TOPIC_WINDOW_SIZE[0], TOPIC_WINDOW_MIN[0]] {
        assert_one_row(width);
    }
}

#[test]
fn a_long_confirmation_is_elided_between_the_reset_and_the_buttons() {
    let failure = "Could not save settings: the configuration folder: Permission denied. \
                   Your changes are still here."
        .to_owned();
    let rects = footer_rects(
        TOPIC_WINDOW_MIN[0],
        false,
        Some(ApplyNote::after(failure, false, 1_000)),
        1_001,
    );
    let note = rects.note.expect("the failure sentence has a slot");
    assert!(rects.reset.right() <= note.left() + 0.5);
    assert!(note.right() <= rects.close.left() + 0.5);
    assert!(note.right() <= rects.content.right() + 0.5);
}

#[test]
fn an_apply_sentence_expires_without_moving_the_footer() {
    let shown_at = 1_000;
    let note = ApplyNote::after("Saved · 15:42".to_owned(), true, shown_at);
    assert!(note.visible(shown_at));
    assert!(note.visible(shown_at + footer::NOTE_SECONDS - 1));
    assert!(!note.visible(shown_at + footer::NOTE_SECONDS));

    let live = footer_rects(940.0, false, Some(note), 1_001);
    let gone = footer_rects(940.0, false, None, shown_at + footer::NOTE_SECONDS);
    assert!(live.note.is_some(), "the sentence was not drawn");
    assert!(gone.note.is_none(), "the sentence outlived its timeout");
    for (what, a, b) in [
        ("reset", live.reset, gone.reset),
        ("Apply & close", live.close, gone.close),
        ("Apply", live.apply, gone.apply),
    ] {
        assert!(
            (a.left() - b.left()).abs() < 0.5 && (a.width() - b.width()).abs() < 0.5,
            "{what} moved when the sentence expired: {a:?} then {b:?}"
        );
    }
}

#[test]
fn a_row_without_room_leaves_the_sentence_to_the_status_line() {
    let spacing = 8.0;
    assert!(footer::note_slot(940.0, spacing) > footer::NOTE_MIN_W);
    assert!(footer::note_slot(260.0, spacing) < footer::NOTE_MIN_W);
    assert!(
        260.0 >= footer::APPLY_CLOSE_W + footer::APPLY_W + 2.0 * spacing,
        "the buttons alone no longer fit a narrow row"
    );
}

#[test]
fn apply_and_close_closes_a_clean_window_without_writing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    let layout = Layout::default();
    let mut applied = layout.clone();

    let (outcome, closed) = apply_and_close(&layout, &mut applied, &path, 1_000);
    assert_eq!(outcome, ApplyOutcome::Clean);
    assert!(closed, "a clean Apply & close did not close");
    assert!(
        !path.exists(),
        "a clean close wrote a settings file with nothing to save"
    );
}

#[test]
fn apply_and_close_writes_a_dirty_layout_then_closes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.json");
    let mut layout = Layout::default();
    let mut applied = layout.clone();
    layout.theme = "midnight".to_owned();
    layout.left.width = 511.0;

    let (outcome, closed) = apply_and_close(&layout, &mut applied, &path, 1_000);
    assert!(matches!(outcome, ApplyOutcome::Saved { .. }), "{outcome:?}");
    assert!(closed, "a saved Apply & close did not close");
    assert_eq!(applied, layout);
    let back = Layout::load_from(Some(&path), &crate::privacy::Privacy::default());
    assert_eq!(back.theme, "midnight");
    assert_eq!(back.left.width, 511.0);
}

#[test]
fn a_failed_apply_and_close_stays_open_with_the_change_intact() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("not-a-folder");
    std::fs::write(&blocker, "a file where a folder should be").unwrap();
    let path = blocker.join("layout.json");
    let mut applied = Layout::default();
    let layout = Layout {
        theme: "light".to_owned(),
        ..Layout::default()
    };

    let (outcome, closed) = apply_and_close(&layout, &mut applied, &path, 1_000);
    assert!(!closed, "a failed write closed over a lost change");
    assert!(matches!(outcome, ApplyOutcome::Failed(_)), "{outcome:?}");
    assert_eq!(applied, Layout::default(), "a failed write moved the copy");
    assert!(
        apply_enabled(&layout, &applied),
        "the dirty marker survived the failure"
    );
    let text = outcome.text(&en()).expect("the failure has a sentence");
    assert!(text.starts_with("Could not save settings:"), "{text}");
}

#[test]
fn apply_and_close_is_always_enabled_and_plain_apply_waits_for_a_change() {
    use egui_kittest::kittest::{NodeT as _, Queryable};

    let clean = footer_harness(940.0, false, false, None, 1_000);
    let apply = clean.get_by_label("Apply");
    assert!(
        apply.accesskit_node().is_disabled(),
        "plain Apply is offered on a clean layout"
    );
    let close = clean.get_by_label("Apply & close");
    assert!(
        !close.accesskit_node().is_disabled(),
        "Apply & close cannot close a clean window"
    );

    let dirty = footer_harness(940.0, false, true, None, 1_000);
    assert!(
        !dirty.get_by_label("Apply").accesskit_node().is_disabled(),
        "plain Apply is disabled while the layout differs"
    );
}
