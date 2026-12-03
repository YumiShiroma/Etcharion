use super::*;

#[test]
fn the_helpers_get_a_displacement_in_pixels() {
    // A negative displacement is how the pointer comes back left and up.
    let commands = helpers([-40.4, 88.6]);
    assert_eq!(commands[0].0, "wlrctl");
    assert_eq!(commands[0].1, ["pointer", "move", "-40", "89"]);
}

#[test]
fn no_input_means_no_warp_in_the_first_frames() {
    // The owner starts the programme and does nothing: every frame asks for
    // a warp, and every frame must leave the pointer where it was.
    for frame in 0..WARP_WARMUP_FRAMES {
        let view = WarpView {
            index: frame,
            ..WarpView::default()
        };
        assert!(
            !should_warp(false, true, &view),
            "frame {frame} warped without a gesture"
        );
    }
    assert!(!should_warp(
        false,
        true,
        &WarpView {
            index: 10_000,
            ..WarpView::default()
        }
    ));
}

#[test]
fn a_button_held_at_startup_does_not_arm_a_warp() {
    let press = egui::Event::PointerButton {
        pos: egui::pos2(5.0, 5.0),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::default(),
    };
    assert!(!arms_warp(&[], WARP_WARMUP_FRAMES));
    assert!(
        !arms_warp(std::slice::from_ref(&press), 0),
        "a launch click is not a gesture"
    );
    assert!(arms_warp(&[press], WARP_WARMUP_FRAMES));
}

#[test]
fn a_gesture_may_warp_only_over_the_canvas_and_after_the_warm_up() {
    // Armed and pending, but the window is still settling.
    assert!(!should_warp(
        true,
        true,
        &WarpView {
            index: WARP_WARMUP_FRAMES - 1,
            ..WarpView::default()
        }
    ));
    // Armed and past the warm-up, but the target is not on the canvas.
    assert!(!should_warp(
        true,
        true,
        &WarpView {
            over_canvas: false,
            ..WarpView::default()
        }
    ));
    // Nothing was requested: arming a gesture does not move the pointer by
    // itself.
    assert!(!should_warp(true, false, &WarpView::default()));
    // The gesture, the request and the canvas: the warp may go.
    assert!(should_warp(true, true, &WarpView::default()));
}

#[test]
fn a_pointer_over_the_canvas_cannot_ask_for_its_own_warp() {
    // The request did not come from an operator edit, the pointer is over
    // the board: moving it would feed the readout that asked for the move.
    let hover = WarpView {
        in_stage: true,
        operator: false,
        ..WarpView::default()
    };
    assert_eq!(refusal(true, &hover), Some(WarpRefusal::CanvasHover));
    assert!(!should_warp(true, true, &hover));
    // A committed coordinate edit is the one request that may move it.
    let edit = WarpView {
        operator: true,
        ..hover
    };
    assert!(should_warp(true, true, &edit));
    // A button down still wins over the edit.
    assert!(!should_warp(true, true, &WarpView { held: true, ..edit }));
}

#[test]
fn a_button_down_refuses_a_warp_and_drops_the_request() {
    let mut gate = WarpGate::default();
    gate.arm();
    gate.begin_edit();
    assert!(gate.request([100.0, 100.0]));
    let mut calls = 0;
    let settlement = gate.settle(
        WarpFrame {
            index: 10,
            held: true,
            ..WarpFrame::default()
        },
        |_| {
            calls += 1;
            Ok("stub")
        },
    );
    assert_eq!(settlement.action, WarpAction::Dropped(WarpRefusal::Held));
    assert_eq!(calls, 0, "a refused warp never reaches the helper");
    assert_eq!(gate.pending_target(), None, "the request is dropped");
    assert!(
        !gate.request([100.0, 100.0]),
        "the dropped request does not come back"
    );
}

#[test]
fn one_edit_has_exactly_one_warp() {
    let mut gate = WarpGate::default();
    gate.arm();
    gate.begin_edit();
    assert!(gate.request([10.0, 20.0]));
    assert!(
        !gate.request([10.0, 20.0]),
        "the same edit may not queue twice"
    );
    let mut calls = 0;
    let first = gate.settle(
        WarpFrame {
            index: 10,
            helper: false,
            ..WarpFrame::default()
        },
        |_| {
            calls += 1;
            Ok("stub")
        },
    );
    assert_eq!(first.action, WarpAction::Viewport([10.0, 20.0]));
    assert_eq!(calls, 0);
    assert!(!gate.request([10.0, 20.0]), "the edit already had its warp");
    gate.begin_edit();
    assert!(gate.request([10.0, 20.0]), "a new edit may ask again");
}

#[test]
fn a_cursor_command_may_ask_the_helper_itself() {
    let mut gate = WarpGate::default();
    gate.arm();
    gate.begin_edit();
    assert!(gate.request_with_helper([10.0, 20.0]));
    let mut calls = 0;
    let sent = gate.settle(
        WarpFrame {
            index: 10,
            helper: false,
            ..WarpFrame::default()
        },
        |_| {
            calls += 1;
            Ok("stub")
        },
    );
    assert!(matches!(sent.action, WarpAction::Helper(_)));
    assert_eq!(calls, 1, "the key press is the request");
}

#[test]
fn the_setting_off_never_runs_the_helper() {
    let mut gate = WarpGate::default();
    gate.arm();
    gate.begin_edit();
    assert!(gate.request([100.0, 100.0]));
    let mut calls = 0;
    let settlement = gate.settle(
        WarpFrame {
            index: 10,
            helper: false,
            ..WarpFrame::default()
        },
        |_| {
            calls += 1;
            Ok("stub")
        },
    );
    assert_eq!(settlement.action, WarpAction::Viewport([100.0, 100.0]));
    assert_eq!(calls, 0, "the helper is opt-in");
    assert!(settlement.helper.is_none());
}

#[test]
fn the_diagnostic_switch_refuses_the_gate_the_viewport_and_the_helper() {
    let mut gate = WarpGate::default();
    gate.arm();
    gate.begin_edit();
    assert!(gate.request([100.0, 100.0]));
    let mut calls = 0;
    let settlement = gate.settle(
        WarpFrame {
            index: 10,
            warp_off: true,
            // The setting is on, so only the switch can stop the helper.
            helper: true,
            ..WarpFrame::default()
        },
        |_| {
            calls += 1;
            Ok("stub")
        },
    );
    assert_eq!(
        settlement.action,
        WarpAction::Dropped(WarpRefusal::WarpOff),
        "the switch refuses the built-in command too"
    );
    assert_eq!(calls, 0, "the switch never reaches the helper");
    assert_eq!(gate.pending_target(), None, "the request is dropped");
}

/// A frame in which the helper was asked and the pointer did not move.
fn helper_frame(index: u64) -> WarpFrame {
    WarpFrame {
        index,
        pointer: [10.0, 10.0],
        ..WarpFrame::default()
    }
}

#[test]
fn two_helper_moves_that_do_not_land_disable_the_helper() {
    let mut gate = WarpGate::default();
    gate.arm();
    let mut calls = 0;
    for round in 0..2u64 {
        gate.begin_edit();
        assert!(gate.request([100.0, 100.0]));
        let start = 10 + round * 10;
        let sent = gate.settle(helper_frame(start), |_| {
            calls += 1;
            Ok("stub")
        });
        assert!(matches!(sent.action, WarpAction::Helper(_)));
        // Two quiet frames later the pointer is still where it started.
        let checked = gate.settle(helper_frame(start + 2), |_| {
            calls += 1;
            Ok("stub")
        });
        let arrival = checked.arrival.expect("the move is checked");
        assert!(!arrival.arrived);
        assert_eq!(arrival.disabled_now, round == 1);
    }
    assert!(gate.disabled());
    // A later edit still asks, but the helper is never run again.
    gate.begin_edit();
    assert!(gate.request([100.0, 100.0]));
    let settlement = gate.settle(helper_frame(40), |_| {
        calls += 1;
        Ok("stub")
    });
    assert_eq!(settlement.action, WarpAction::Viewport([100.0, 100.0]));
    assert_eq!(calls, 2, "one helper run per failed round");
}

#[test]
fn a_dragged_coordinate_warps_once_on_release() {
    let mut edit = GotoEdit::default();
    let mut actions = Vec::new();
    for _ in 0..5 {
        actions.push(edit.step(true, false, true, false, false));
    }
    let release = edit.step(false, false, false, true, false);
    assert!(actions.iter().all(|action| action.follow && !action.commit));
    assert!(actions[0].begin);
    assert!(actions[1..].iter().all(|action| !action.begin));
    assert!(release.commit);
    assert!(!release.follow, "the release carries no new figure");
    assert!(
        !release.begin,
        "the release ends the edit, it does not start one"
    );
}

#[test]
fn a_typed_coordinate_warps_once_on_enter_or_focus_loss() {
    let mut edit = GotoEdit::default();
    assert!(edit.step(true, true, false, false, false).begin);
    assert!(!edit.step(true, true, false, false, false).commit);
    let enter = edit.step(false, true, false, false, true);
    assert!(enter.commit);
    // Enter again with nothing typed commits nothing.
    assert!(!edit.step(false, true, false, false, true).commit);
    // A second edit commits when the field loses the keyboard.
    assert!(edit.step(true, true, false, false, false).begin);
    assert!(edit.step(false, false, false, false, false).commit);
}

#[test]
fn a_pointer_moving_over_the_canvas_never_warps() {
    let mut edit = GotoEdit::default();
    let mut gate = WarpGate::default();
    gate.arm();
    let mut calls = 0;
    // Ten frames of the pointer moving over the board: the readout changes
    // but the card reports no operator edit, so no warp is asked for.
    for index in 0..10 {
        let action = edit.step(false, false, false, false, false);
        assert_eq!(action, GotoAction::default());
        let settlement = gate.settle(
            WarpFrame {
                index,
                in_stage: true,
                ..WarpFrame::default()
            },
            |_| {
                calls += 1;
                Ok("stub")
            },
        );
        assert_eq!(settlement.action, WarpAction::Idle);
    }
    // A drag follows the camera without asking for the pointer...
    for index in 10..15 {
        let action = edit.step(true, false, true, false, false);
        if action.begin {
            gate.begin_edit();
        }
        assert!(action.follow && !action.commit);
        let settlement = gate.settle(
            WarpFrame {
                index,
                in_stage: false,
                ..WarpFrame::default()
            },
            |_| {
                calls += 1;
                Ok("stub")
            },
        );
        assert_eq!(settlement.action, WarpAction::Idle);
    }
    // ...and the release asks exactly once.
    let release = edit.step(false, false, false, true, false);
    assert!(release.commit);
    gate.arm();
    assert!(gate.request([300.0, 200.0]));
    let sent = gate.settle(
        WarpFrame {
            index: 15,
            pointer: [5.0, 5.0],
            ..WarpFrame::default()
        },
        |_| {
            calls += 1;
            Ok("stub")
        },
    );
    assert!(matches!(sent.action, WarpAction::Helper(_)));
    assert!(!gate.request([300.0, 200.0]), "the release asked once");
    // Hovering the canvas again asks for nothing.
    assert_eq!(
        edit.step(false, false, false, false, false),
        GotoAction::default()
    );
    assert_eq!(
        gate.settle(
            WarpFrame {
                index: 20,
                in_stage: true,
                ..WarpFrame::default()
            },
            |_| {
                calls += 1;
                Ok("stub")
            },
        )
        .action,
        WarpAction::Idle
    );
    assert_eq!(calls, 1);
}

/// The left divider and a floating window above it.
fn splitter_and_window() -> (egui::LayerId, egui::LayerId) {
    (
        egui::LayerId::new(egui::Order::Foreground, egui::Id::new("split-left")),
        egui::LayerId::new(egui::Order::Foreground, egui::Id::new("help")),
    )
}

#[test]
fn the_strip_alone_starts_a_drag() {
    let (splitter, _) = splitter_and_window();
    assert!(splitter_may_drag(Some(splitter), splitter, false));
    assert!(splitter_may_drag(Some(splitter), splitter, true));
}

#[test]
fn a_window_over_the_strip_takes_the_pointer() {
    // Open Help or Preferences sits on the divider: the strip is under the
    // window, so neither a press nor a drag that already started may move
    // the panel behind it.
    let (splitter, window) = splitter_and_window();
    assert!(!splitter_may_drag(Some(window), splitter, false));
    assert!(!splitter_may_drag(Some(window), splitter, true));
}

#[test]
fn a_drag_that_crossed_a_window_is_dropped() {
    // The same drag over the board and over the panel it borders keeps the
    // pointer, because both layers sit under the divider.
    let (splitter, window) = splitter_and_window();
    let board = egui::LayerId::new(egui::Order::Background, egui::Id::new("background"));
    let panel = egui::LayerId::new(egui::Order::Middle, egui::Id::new("layers"));
    assert!(splitter_may_drag(Some(board), splitter, true));
    assert!(splitter_may_drag(Some(panel), splitter, true));
    assert!(splitter_may_drag(None, splitter, true));
    // A frame with no drag may not start over either of them.
    assert!(!splitter_may_drag(Some(board), splitter, false));
    assert!(!splitter_may_drag(Some(panel), splitter, false));
    // And the window still wins once the pointer is over it again.
    assert!(!splitter_may_drag(Some(window), splitter, true));
}
