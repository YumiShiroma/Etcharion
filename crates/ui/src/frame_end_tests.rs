//! The end of a frame asks for another only when the loop owes one.

use super::*;
use egui_kittest::Harness;

#[test]
fn an_idle_frame_asks_for_no_repaint() {
    let mut harness = Harness::new_ui(|ui| {
        ui.separator();
        finish_frame(ui.ctx(), None, 1);
    });
    // Let the first frames settle fonts and layout, then draw one more with
    // no input, no animation, no job and no pending warp.
    harness.run();
    harness.step();
    assert!(
        !harness.ctx.has_requested_repaint(),
        "an idle window must not ask for the next frame"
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
