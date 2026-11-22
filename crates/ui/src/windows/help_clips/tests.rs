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
    assert_eq!(clip.state(0.5).count, 2);
    assert_eq!(clip.state(1.0).count, 4);
}

#[test]
fn panel_has_three_holes_and_one_fiducial() {
    let frame = HelpClip::Panel.state(1.0);
    assert_eq!(frame.count, 4, "four boards");
    assert_eq!(frame.extra, 3, "three holes");
    assert_eq!(frame.aux, 1, "one fiducial");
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
fn every_clip_has_exactly_one_topic() {
    let mut seen = Vec::new();
    for topic in HelpTopic::ALL {
        for clip in topic.clips() {
            assert!(!seen.contains(clip), "{clip:?} appears twice");
            seen.push(*clip);
        }
    }
    assert_eq!(seen.len(), HelpClip::ALL.len(), "every clip is reachable");
    assert_eq!(
        HelpTopic::Window.clips(),
        &[HelpClip::Zoom, HelpClip::Layers]
    );
    assert_eq!(HelpTopic::Edit.clips().len(), 4);
    assert!(HelpTopic::Stencil.clips().is_empty());
}

#[test]
fn the_help_list_keeps_its_width_and_topic() {
    assert_eq!(HelpTopic::ALL.len(), 14);
    assert_eq!(HelpTopic::default(), HelpTopic::Start);
    assert_eq!(crate::windows::topic_window::TOPIC_WIDTH, 170.0);
}
