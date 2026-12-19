//! Frames are arithmetic, so the clips are tested without a window or a GPU.

use super::*;
use crate::windows::help::{HelpClips, HelpTopic};
use egui_kittest::kittest::Queryable;

/// The locale keys the painter reads besides the ones a frame carries.
const PAINT_KEYS: [&str; 16] = [
    "help-clip-trace-click",
    "help-clip-trace-place",
    "help-clip-trim-apply",
    "help-clip-quick-part-pick",
    "help-clip-select-add",
    "help-clip-select-shift",
    "help-clip-zoom-wheel",
    "help-clip-layers-dot",
    "help-clip-layers-grip",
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
            (1.5..=3.3).contains(&clip.duration()),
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
fn the_stencil_clip_arms_before_it_opens_the_window() {
    // Bit 0 is the armed tool, bit 1 the window it builds. A clip that opened
    // the window first would show a command acting before it owned the click.
    let armed = HelpClip::StencilAperture.state(0.2).flags;
    assert_eq!(armed & 1, 1, "the tool is armed before the first pad");
    assert_eq!(armed & 2, 0, "the window is not open while pads are picked");
    let end = HelpClip::StencilAperture.state(1.0).flags;
    assert_eq!(end & 1, 1, "the arm stays named through the gesture");
    assert_eq!(end & 2, 2, "the window opens after the last pad");
}

#[test]
fn the_trim_cut_leaves_four_pieces_and_the_line_alone_does_not() {
    assert_eq!(
        HelpClip::TrimLine.state(1.0).count,
        0,
        "the line is a preview"
    );
    assert_eq!(HelpClip::TrimCut.state(0.0).count, 0);
    assert_eq!(HelpClip::TrimCut.state(1.0).count, 4);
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
fn a_recorded_animation_advances_and_rewinds_for_seeking() {
    let asset = crate::windows::help_video::asset(HelpClip::Pan).expect("Pan recording");
    let mut clips = HelpClips::default();
    let first = clips
        .decode_video_frame(HelpClip::Pan, asset, 0, 0)
        .unwrap();
    assert_eq!(first.dimensions(), (1280, 744));
    let next = clips
        .decode_video_frame(HelpClip::Pan, asset, 0, 1)
        .unwrap();
    assert_eq!(next.dimensions(), (1280, 744));
    let last_part = asset.parts().len() - 1;
    let tail = clips
        .decode_video_frame(HelpClip::Pan, asset, last_part, 0)
        .unwrap();
    assert_eq!(tail.dimensions(), (1280, 744));
    let back = clips
        .decode_video_frame(HelpClip::Pan, asset, 0, 0)
        .unwrap();
    assert_eq!(
        back.as_raw(),
        first.as_raw(),
        "rewinding must reproduce the first frame"
    );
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
    let clips = crate::windows::help_blocks::clips();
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
    assert_eq!(HelpTopic::ALL.len(), 53);
    assert_eq!(HelpTopic::default(), HelpTopic::Start);
    let view = &crate::windows::help_view::HELP_WINDOW_SIZE;
    assert_eq!(*view, [1000.0, 780.0]);
    assert_eq!(crate::windows::help_view::HELP_SIDEBAR_WIDTH, 220.0);
    assert_eq!(crate::windows::help_view::HELP_OUTLINE_WIDTH, 200.0);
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
    pan_moves_between_thirty_and_sixty => HelpClip::Pan,
    zoom_at_moves_between_thirty_and_sixty => HelpClip::ZoomAt,
    fit_moves_between_thirty_and_sixty => HelpClip::Fit,
    layers_hide_moves_between_thirty_and_sixty => HelpClip::LayersHide,
    layers_reorder_moves_between_thirty_and_sixty => HelpClip::LayersReorder,
    pick_moves_between_thirty_and_sixty => HelpClip::Pick,
    box_moves_between_thirty_and_sixty => HelpClip::Box,
    measure_moves_between_thirty_and_sixty => HelpClip::Measure,
    trace_draw_moves_between_thirty_and_sixty => HelpClip::TraceDraw,
    trace_place_moves_between_thirty_and_sixty => HelpClip::TracePlace,
    trim_line_moves_between_thirty_and_sixty => HelpClip::TrimLine,
    trim_cut_moves_between_thirty_and_sixty => HelpClip::TrimCut,
    panel_moves_between_thirty_and_sixty => HelpClip::Panel,
    dfm_moves_between_thirty_and_sixty => HelpClip::Dfm,
    dfm_filter_moves_between_thirty_and_sixty => HelpClip::DfmFilter,
    move_moves_between_thirty_and_sixty => HelpClip::Move,
    quick_part_pick_moves_between_thirty_and_sixty => HelpClip::QuickPartPick,
    quick_part_apply_moves_between_thirty_and_sixty => HelpClip::QuickPartApply,
    aperture_edit_moves_between_thirty_and_sixty => HelpClip::ApertureEdit,
    aperture_apply_moves_between_thirty_and_sixty => HelpClip::ApertureApply,
    export_moves_between_thirty_and_sixty => HelpClip::Export,
    stencil_paste_moves_between_thirty_and_sixty => HelpClip::StencilPaste,
    stencil_aperture_moves_between_thirty_and_sixty => HelpClip::StencilAperture,
    ribbon_drag_moves_between_thirty_and_sixty => HelpClip::RibbonDrag,
    preferences_apply_moves_between_thirty_and_sixty => HelpClip::PreferencesApply,
    datum_stencil_moves_between_thirty_and_sixty => HelpClip::DatumStencil,
}

#[test]
fn a_running_clip_asks_for_the_next_frame_and_a_paused_one_does_not() {
    let localizer = crate::test_support::english();
    let mut harness = egui_kittest::Harness::new_ui_state(
        |ui, clips: &mut HelpClips| {
            draw_help_clip(
                ui,
                HelpClip::Pan,
                2,
                4,
                0.0,
                clips,
                true,
                Theme::Dark,
                &localizer,
            );
        },
        {
            let mut clips = HelpClips::default();
            clips.set_paused(HelpClip::Pan, true);
            clips
        },
    );
    // Paused: the page draws once and settles.
    harness.run();
    assert!(!harness.ctx.has_requested_repaint());

    harness.state_mut().set_paused(HelpClip::Pan, false);
    harness.step();
    assert!(
        harness.ctx.has_requested_repaint(),
        "a running clip must ask for a frame"
    );
}

#[test]
fn a_hidden_help_page_asks_for_no_repaint() {
    let localizer = crate::test_support::english();
    let mut harness = egui_kittest::Harness::new_ui_state(
        |ui, clips: &mut HelpClips| {
            draw_help_clip(
                ui,
                HelpClip::Pan,
                2,
                4,
                0.0,
                clips,
                false,
                Theme::Dark,
                &localizer,
            );
        },
        HelpClips::default(),
    );
    harness.run();
    assert!(
        !harness.ctx.has_requested_repaint(),
        "a page that is not on screen must not hold the frame loop"
    );
}

#[test]
fn a_clip_scrolled_out_of_view_asks_for_no_repaint() {
    let localizer = crate::test_support::english();
    let mut harness = egui_kittest::Harness::new_ui_state(
        |ui, clips: &mut HelpClips| {
            ui.set_clip_rect(egui::Rect::NOTHING);
            draw_help_clip(
                ui,
                HelpClip::Pan,
                2,
                4,
                0.0,
                clips,
                true,
                Theme::Dark,
                &localizer,
            );
        },
        HelpClips::default(),
    );
    harness.run();
    assert!(
        !harness.ctx.has_requested_repaint(),
        "a clip outside the scroll viewport must not ask for a frame"
    );
}

#[test]
fn all_clips_start_paused_until_the_reader_starts_one() {
    let mut clips = HelpClips::default();
    for clip in HelpClip::ALL {
        assert!(clips.is_paused(clip), "{clip:?} started playing by itself");
    }
    clips.set_paused(HelpClip::ZoomAt, false);
    for step in 0..=5 {
        let now = 1.0 + step as f32 * 0.1;
        clips.advance(HelpClip::Pan, now);
        clips.advance(HelpClip::ZoomAt, now);
    }
    assert!(clips.is_paused(HelpClip::Pan));
    assert!(!clips.is_paused(HelpClip::ZoomAt));
    assert!(clips.phase(HelpClip::Pan, 4.0) < 0.01);
    assert!((clips.phase(HelpClip::ZoomAt, 4.0) - 0.125).abs() < 0.02);
}

#[test]
fn clicking_a_clip_card_opens_the_enlarged_video() {
    let localizer = crate::test_support::english();
    let mut harness = egui_kittest::Harness::new_ui_state(
        |ui, clips: &mut HelpClips| {
            draw_help_clip(
                ui,
                HelpClip::Pan,
                2,
                4,
                0.0,
                clips,
                true,
                Theme::Dark,
                &localizer,
            );
        },
        {
            let mut clips = HelpClips::default();
            clips.set_paused(HelpClip::Pan, true);
            clips
        },
    );
    harness.run();
    harness.get_by_label("Open enlarged video").click();
    harness.step();
    assert_eq!(harness.state().open_video, Some((HelpClip::Pan, 2, 4)));
    assert!(
        harness.state().is_paused(HelpClip::Pan),
        "opening the modal must not start playback by itself"
    );
}

#[test]
fn the_clip_pause_button_starts_only_that_clip() {
    let localizer = crate::test_support::english();
    let mut harness = egui_kittest::Harness::new_ui_state(
        |ui, clips: &mut HelpClips| {
            draw_help_clip(
                ui,
                HelpClip::Pan,
                2,
                4,
                0.0,
                clips,
                true,
                Theme::Dark,
                &localizer,
            );
        },
        {
            let mut clips = HelpClips::default();
            clips.set_paused(HelpClip::Pan, true);
            clips
        },
    );
    harness.run();
    assert!(harness.state().is_paused(HelpClip::ZoomAt));
    harness.get_by_label("Play this clip").click();
    harness.step();
    assert!(!harness.state().is_paused(HelpClip::Pan));
    assert!(
        harness.state().is_paused(HelpClip::ZoomAt),
        "another clip must stay stopped"
    );
}

#[test]
fn the_enlarged_video_closes_without_closing_help() {
    let localizer = crate::test_support::english();
    let mut harness = egui_kittest::Harness::new_ui_state(
        |ui, clips: &mut HelpClips| {
            crate::windows::help_view::help_video_overlay(ui.ctx(), clips, Theme::Dark, &localizer);
        },
        {
            let mut clips = HelpClips {
                open_video: Some((HelpClip::Pan, 1, 1)),
                ..HelpClips::default()
            };
            clips.set_paused(HelpClip::Pan, true);
            clips
        },
    );
    harness.run();
    harness.get_by_label("Close enlarged video").click();
    harness.step();
    assert_eq!(harness.state().open_video, None);
}

#[test]
fn closing_the_enlarged_video_stops_playback() {
    let localizer = crate::test_support::english();
    let mut harness = egui_kittest::Harness::new_ui_state(
        |ui, clips: &mut HelpClips| {
            crate::windows::help_view::help_video_overlay(ui.ctx(), clips, Theme::Dark, &localizer);
        },
        {
            let mut clips = HelpClips {
                open_video: Some((HelpClip::Pan, 1, 1)),
                ..HelpClips::default()
            };
            clips.set_paused(HelpClip::Pan, false);
            clips
        },
    );
    harness.step();
    harness.step();
    assert!(!harness.state().is_paused(HelpClip::Pan));
    harness.get_by_label("Close enlarged video").click();
    harness.step();
    assert_eq!(harness.state().open_video, None);
    assert!(
        harness.state().is_paused(HelpClip::Pan),
        "collapsing the full video must stop the clip"
    );
}

#[test]
fn the_enlarged_video_lies_above_the_help_window() {
    let localizer = crate::test_support::english();
    struct Probe {
        clips: HelpClips,
        top: Option<egui::LayerId>,
    }
    let help_layer = egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new(("floating-window", "help")),
    );
    let mut harness = egui_kittest::Harness::new_ui_state(
        |ui, probe: &mut Probe| {
            let ctx = ui.ctx().clone();
            egui::Window::new("Help")
                .id(egui::Id::new(("floating-window", "help")))
                .order(egui::Order::Foreground)
                .fixed_pos([0.0, 0.0])
                .show(&ctx, |ui| {
                    ui.label(localizer.tr("help-terms"));
                });
            ctx.move_to_top(help_layer);
            crate::windows::help_view::help_video_overlay(
                &ctx,
                &mut probe.clips,
                Theme::Dark,
                &localizer,
            );
            probe.top = ctx.layer_id_at(ctx.content_rect().center());
        },
        Probe {
            clips: {
                let mut clips = HelpClips {
                    open_video: Some((HelpClip::Pan, 1, 1)),
                    ..HelpClips::default()
                };
                clips.set_paused(HelpClip::Pan, true);
                clips
            },
            top: None,
        },
    );
    for _ in 0..3 {
        harness.run();
    }
    let modal = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("help-video-overlay"));
    assert_eq!(harness.state().top, Some(modal));
}
