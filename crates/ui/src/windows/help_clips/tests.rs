//! Frames are arithmetic, so the clips are tested without a window or a GPU.

use super::*;
use crate::windows::help::HelpTopic;

/// The locale keys the painter reads besides the ones a frame carries.
const PAINT_KEYS: [&str; 10] = [
    "help-clip-trace-click",
    "help-clip-trim-apply",
    "help-clip-quick-part-pick",
    "help-clip-rmb",
    "help-clip-pause",
    "help-clip-play",
    "panel-gap",
    "panel-rail",
    "dfm-spacing",
    "dfm-annular",
];

#[test]
fn every_clip_moves_from_start_to_end() {
    for clip in HelpClip::ALL {
        let start = clip.state(0.0);
        let end = clip.state(1.0);
        assert_ne!(start, end, "{clip:?} is frozen");
        assert_eq!(start.progress, 0.0, "{clip:?}");
        assert_eq!(end.progress, 1.0, "{clip:?}");
        assert!(
            (4.0..=6.0).contains(&clip.duration()),
            "{clip:?} lasts {} s",
            clip.duration()
        );
    }
}

#[test]
fn progress_is_clamped_and_monotonic() {
    for clip in HelpClip::ALL {
        assert_eq!(clip.state(-3.0), clip.state(0.0), "{clip:?} clamps below");
        assert_eq!(clip.state(4.0), clip.state(1.0), "{clip:?} clamps above");
        let mut previous = 0.0;
        for step in 0..=40 {
            let frame = clip.state(step as f32 / 40.0);
            assert!(
                frame.progress >= previous,
                "{clip:?} went backwards at {step}"
            );
            previous = frame.progress;
        }
    }
}

#[test]
fn the_same_progress_gives_the_same_frame() {
    for clip in HelpClip::ALL {
        for progress in [0.0, 0.13, 0.5, 0.77, 1.0] {
            assert_eq!(
                clip.state(progress),
                clip.state(progress),
                "{clip:?} at {progress}"
            );
        }
    }
}

#[test]
fn trim_leaves_four_pieces() {
    let clip = HelpClip::Trim;
    assert_eq!(clip.state(0.0).count, 0);
    // The solid line at 0.5 is still a preview; the pieces exist only after
    // the right button applies the cut.
    assert_eq!(clip.state(0.5).count, 0);
    assert_eq!(clip.state(1.0).count, 4);
}

#[test]
fn panel_has_three_holes_and_three_fiducials() {
    let frame = HelpClip::Panel.state(1.0);
    assert_eq!(frame.count, 4, "four boards");
    assert_eq!(frame.extra, 6, "both sides: six fiducial pads");
    assert_eq!(frame.aux, 3, "three fiducial marks");
}

#[test]
fn export_reports_its_file_count() {
    let frame = HelpClip::Export.state(1.0);
    assert_eq!(frame.count, 12);
    assert_eq!(frame.values[0] as u32, frame.count);
    assert_eq!(frame.status, Some("status-exported"));
}

#[test]
fn pausing_stops_the_phase() {
    let held = 2.0;
    let duration = 5.0;
    assert_eq!(
        clip_phase(true, held, 10.0, duration),
        clip_phase(true, held, 120.0, duration),
        "a pause must not drift with the clock"
    );
    assert_ne!(
        clip_phase(false, held, 10.0, duration),
        clip_phase(false, held, 11.0, duration),
        "a running clip follows the clock"
    );
}

#[test]
fn a_resume_continues_from_the_paused_frame() {
    // Frame one at 10.0 s, frame two 16 ms later.
    let (time, last) = advance_clip(false, 0.0, 0.0, 10.0);
    let (time, last) = advance_clip(false, time, last, 10.016);
    assert!((time - 0.016).abs() < 1e-6);
    // Paused for two seconds: the elapsed time does not move.
    let (frozen, last) = advance_clip(true, time, last, 12.0);
    assert_eq!(frozen, time);
    // The next running frame adds one frame, not the two paused seconds.
    let (resumed, _) = advance_clip(false, frozen, last, 12.016);
    assert!(
        (resumed - 0.032).abs() < 1e-6,
        "resume jumped to the live clock: {resumed}"
    );
}

#[test]
fn every_clip_key_exists_in_both_languages() {
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).unwrap();
        for clip in HelpClip::ALL {
            let caption = localizer.tr(clip.caption());
            assert!(
                !caption.starts_with('⟦'),
                "{locale}: {} is missing",
                clip.caption()
            );
            for step in 0..=10 {
                let frame = clip.state(step as f32 / 10.0);
                if let Some(key) = frame.status {
                    assert!(
                        !localizer.tr(key).starts_with('⟦'),
                        "{locale}: {key} is missing"
                    );
                }
                for key in frame.labels.iter().take(frame.shown as usize) {
                    assert!(
                        !localizer.tr(key).starts_with('⟦'),
                        "{locale}: {key} is missing"
                    );
                }
            }
        }
        for key in PAINT_KEYS {
            assert!(
                !localizer.tr(key).starts_with('⟦'),
                "{locale}: {key} is missing"
            );
        }
    }
}

#[test]
fn every_clip_has_exactly_one_section() {
    let clips = crate::windows::help_sections::clips();
    assert_eq!(clips.len(), HelpClip::ALL.len(), "every clip is reachable");
    for clip in HelpClip::ALL {
        assert_eq!(
            clips.iter().filter(|seen| **seen == clip).count(),
            1,
            "{clip:?} must have exactly one section"
        );
    }
}

#[test]
fn the_help_list_keeps_its_width_and_topic() {
    assert_eq!(HelpTopic::ALL.len(), 16);
    assert_eq!(HelpTopic::default(), HelpTopic::Start);
    assert_eq!(crate::windows::topic_window::TOPIC_WIDTH, 170.0);
}

/// A frame without its clock and pointer: what else the clip puts on screen.
fn still_life(frame: &ClipFrame) -> ClipFrame {
    let mut copy = *frame;
    copy.progress = 0.0;
    copy.cursor = egui::Pos2::ZERO;
    copy
}

/// The middle of a clip must not be a still picture.
fn assert_moving(clip: HelpClip) {
    let early = clip.state(0.3);
    let late = clip.state(0.6);
    assert_ne!(
        still_life(&early),
        still_life(&late),
        "{clip:?} draws the same picture at 0.3 and 0.6"
    );
}

macro_rules! motion_tests {
    ($($name:ident => $clip:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_moving($clip);
            }
        )+
    };
}

motion_tests! {
    zoom_moves_between_thirty_and_sixty => HelpClip::Zoom,
    layers_move_between_thirty_and_sixty => HelpClip::Layers,
    select_moves_between_thirty_and_sixty => HelpClip::Select,
    measure_moves_between_thirty_and_sixty => HelpClip::Measure,
    trace_moves_between_thirty_and_sixty => HelpClip::Trace,
    trim_moves_between_thirty_and_sixty => HelpClip::Trim,
    panel_moves_between_thirty_and_sixty => HelpClip::Panel,
    dfm_moves_between_thirty_and_sixty => HelpClip::Dfm,
    move_moves_between_thirty_and_sixty => HelpClip::Move,
    quick_part_moves_between_thirty_and_sixty => HelpClip::QuickPart,
    aperture_moves_between_thirty_and_sixty => HelpClip::Aperture,
    export_moves_between_thirty_and_sixty => HelpClip::Export,
}

#[test]
fn a_running_clip_asks_for_the_next_frame_and_a_paused_one_does_not() {
    let localizer = Localizer::new("en").unwrap();
    let mut harness = egui_kittest::Harness::new_ui_state(
        |ui, paused: &mut bool| {
            draw_help_clip(
                ui,
                HelpClip::Zoom,
                1.0,
                paused,
                0.0,
                Theme::Dark,
                &localizer,
            );
        },
        true,
    );
    // Paused: the page draws once and settles.
    harness.run();
    assert!(!harness.ctx.has_requested_repaint());

    *harness.state_mut() = false;
    harness.step();
    assert!(
        harness.ctx.has_requested_repaint(),
        "a running clip must ask for a 16 ms frame"
    );
}
