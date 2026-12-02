//! The end of a frame asks for another only when the loop owes one.

use super::*;
use crate::layout_io::due;

#[test]
fn a_layout_change_waits_for_the_debounce_window() {
    let changed = 10.0;
    assert!(
        !due(changed + 0.1, changed, true),
        "a change wrote before the window closed"
    );
    assert!(!due(changed + 0.39, changed, true));
    assert!(
        due(changed + 0.4, changed, true),
        "a settled change never wrote"
    );
}

#[test]
fn a_second_change_moves_the_deadline() {
    let first = 10.0;
    let second = first + 0.3;
    assert!(due(first + 0.4, first, true), "the first deadline came");
    assert!(
        !due(first + 0.4, second, true),
        "the old deadline ignored the second change"
    );
    assert!(
        due(second + 0.4, second, true),
        "the moved deadline never wrote"
    );
}

#[test]
fn a_clean_layout_is_never_due() {
    assert!(!due(100.0, 0.0, false));
}

#[test]
fn an_idle_frame_asks_for_no_repaint() {
    let ctx = egui::Context::default();
    // Let the first frames settle fonts and layout: a fresh context asks for
    // its own first paint, and that request is not this predicate's.
    for _ in 0..2 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.separator();
        });
        output.textures_delta.clear();
    }
    let mut closed = false;
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        closed = finish_frame(ui.ctx(), None, 1);
    });
    assert!(!closed, "an unset limit closed the window");
    assert!(
        !ctx.has_requested_repaint(),
        "an idle window must not ask for the next frame"
    );

    // Under a limit the same predicate asks for the next frame until the Nth,
    // so the zero above is a decision and not a dead branch.
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        closed = finish_frame(ui.ctx(), Some(3), 1);
    });
    assert!(!closed, "frame 1 of 3 reported the close");
    assert!(
        ctx.has_requested_repaint(),
        "a frame before the limit never asked for the next one"
    );
}

#[test]
fn a_frame_limit_draws_exactly_n_frames_and_closes() {
    let ctx = egui::Context::default();
    let mut frames = 0;
    let mut closed_at = None;
    let mut closing = false;
    for step in 1..=10 {
        // Run the loop by hand: a real event loop closes the window on Close,
        // while egui's own `send_viewport_cmd` would otherwise ask for another
        // frame in a harness that has no window to close.
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            frames += 1;
            closing = finish_frame(ui.ctx(), Some(3), frames);
        });
        output.textures_delta.clear();
        if output
            .viewport_output
            .values()
            .any(|viewport| viewport.commands.contains(&egui::ViewportCommand::Close))
        {
            closed_at = Some(step);
            break;
        }
    }
    assert_eq!(closed_at, Some(3), "Close arrives on frame N");
    assert_eq!(frames, 3, "the run stopped after exactly N frames");
    assert!(closing, "the Nth frame reported that it is closing");
}
