//! Pointer gestures, one table per device profile.
//!
//! The canvas used to decide inline: any drag pans, any scroll zooms. On a
//! touchpad that is wrong — two-finger scroll is the pan gesture everybody
//! expects — and there was no way to say "I am on a laptop today". The decision
//! is a pure function now, so both profiles are testable without a window.

use super::layout::InputProfile;
use eframe::egui;

/// Below this a scroll or pinch is treated as noise.
const SCROLL_EPSILON: f32 = 0.01;
/// A pinch that moves the scale by less than this is noise.
const ZOOM_EPSILON: f32 = 0.0001;
/// Wheel steps are exponential: one notch is about 1.5% of the scale.
const WHEEL_STEP: f32 = 1.001_5;

/// What the pointer did this frame, in points.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Pointer {
    /// A button is held and the pointer moved (left or middle).
    pub dragging: bool,
    /// Movement since the previous frame.
    pub delta: [f32; 2],
    /// Wheel or two-finger scroll for this frame.
    pub scroll: [f32; 2],
    /// Pinch factor, `1.0` when there is no pinch.
    pub zoom: f32,
    /// Shift is held.
    pub shift: bool,
    /// Control is held.
    pub ctrl: bool,
}

impl Default for Pointer {
    fn default() -> Self {
        Self {
            dragging: false,
            delta: [0.0, 0.0],
            scroll: [0.0, 0.0],
            zoom: 1.0,
            shift: false,
            ctrl: false,
        }
    }
}

/// What the camera should do with it.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct Reaction {
    /// Pan in points; zero means "stay".
    pub pan: [f32; 2],
    /// Scale factor; `1.0` means "stay".
    pub zoom: f32,
}

impl Reaction {
    const NONE: Self = Self {
        pan: [0.0, 0.0],
        zoom: 1.0,
    };
}

/// Whether a drag the canvas saw earlier still has a button under it.
///
/// egui keeps the widget a drag started on as the dragged one until it sees the
/// release, and a device unplugged mid-gesture never sends one. The buttons are
/// the truth, not the drag: without one the canvas must not pan and must not
/// keep the wheel for itself.
pub(crate) fn still_held(dragging: bool, any_button_down: bool) -> bool {
    dragging && any_button_down
}

/// Stops egui from classifying the wheel as a zoom.
///
/// egui decides from `WheelState::modifiers` — the modifiers at the *start* of
/// a scroll — whether a wheel gesture is a zoom, and clears that snapshot only
/// for `Smoothing`, never for `InTouch`. A gesture that opens with a `Start`
/// phase, which is what a touchpad and a smooth-scrolling mouse report, keeps
/// the Control bit for good: later events are `|=`-ed into it, every notch
/// after a Ctrl+wheel is a zoom, `smooth_scroll_delta` stays zero and no
/// `ScrollArea` ever receives it. The canvas reads Control+wheel from the
/// scroll delta itself, so egui does not need the distinction.
pub(crate) fn disable_scroll_zoom(ctx: &egui::Context) {
    ctx.options_mut(|options| options.input_options.zoom_modifier = egui::Modifiers::NONE);
}

/// The zoom a Control+wheel asks for, if any.
///
/// Both profiles share it: it is the one gesture a wheel and a two-finger
/// scroll both make, and since egui no longer splits it out it arrives as
/// ordinary scroll with Control held.
fn control_zoom(scroll: [f32; 2]) -> Reaction {
    Reaction {
        pan: [0.0, 0.0],
        zoom: WHEEL_STEP.powf(scroll[1]),
    }
}

/// Decides between pan and zoom for one frame.
///
/// A pinch wins over everything: a touchpad reports a small drag beside the
/// pinch, and using both makes the board fly away from the cursor. That rule is
/// the same in both profiles, because it is a property of the device, not of
/// the preference.
pub(crate) fn resolve(profile: InputProfile, pointer: Pointer) -> Reaction {
    if (pointer.zoom - 1.0).abs() > ZOOM_EPSILON {
        return Reaction {
            pan: [0.0, 0.0],
            zoom: pointer.zoom,
        };
    }

    match profile {
        InputProfile::Mouse => {
            // The wheel pans by default; Shift swaps the axis, Control zooms.
            // Scrolling down moves the view down, so the content goes up.
            if pointer.scroll[1].abs() > SCROLL_EPSILON {
                if pointer.ctrl {
                    return control_zoom(pointer.scroll);
                }
                return Reaction {
                    pan: if pointer.shift {
                        [pointer.scroll[1], 0.0]
                    } else {
                        [0.0, pointer.scroll[1]]
                    },
                    zoom: 1.0,
                };
            }
            if pointer.dragging {
                return Reaction {
                    pan: pointer.delta,
                    zoom: 1.0,
                };
            }
        }
        InputProfile::Touchpad => {
            // Control is held: the two fingers drive the same zoom a wheel
            // does, so Ctrl+wheel keeps its meaning on both devices.
            if pointer.ctrl && pointer.scroll[1].abs() > SCROLL_EPSILON {
                return control_zoom(pointer.scroll);
            }
            // FreeCAD's touchpad style: two fingers pan, pinch zooms. The
            // content follows the fingers, the same direction as a drag.
            if pointer.scroll[0].abs() > SCROLL_EPSILON || pointer.scroll[1].abs() > SCROLL_EPSILON
            {
                return Reaction {
                    pan: pointer.scroll,
                    zoom: 1.0,
                };
            }
            if pointer.dragging {
                return Reaction {
                    pan: pointer.delta,
                    zoom: 1.0,
                };
            }
        }
    }

    Reaction::NONE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drag(delta: [f32; 2]) -> Pointer {
        Pointer {
            dragging: true,
            delta,
            ..Pointer::default()
        }
    }

    #[test]
    fn a_mouse_wheel_pans_vertically() {
        let up = resolve(
            InputProfile::Mouse,
            Pointer {
                scroll: [0.0, 40.0],
                ..Pointer::default()
            },
        );
        assert_eq!(up.pan, [0.0, 40.0]);
        assert_eq!(up.zoom, 1.0);
        let down = resolve(
            InputProfile::Mouse,
            Pointer {
                scroll: [0.0, -40.0],
                ..Pointer::default()
            },
        );
        assert_eq!(down.pan, [0.0, -40.0], "wheel down moves the view down");
    }

    #[test]
    fn shift_swaps_the_wheel_axis() {
        let right = resolve(
            InputProfile::Mouse,
            Pointer {
                scroll: [0.0, -40.0],
                shift: true,
                ..Pointer::default()
            },
        );
        assert_eq!(right.pan, [-40.0, 0.0], "shift + wheel down goes right");
        assert_eq!(right.zoom, 1.0);
    }

    #[test]
    fn control_zooms_with_the_wheel() {
        let reaction = resolve(
            InputProfile::Mouse,
            Pointer {
                scroll: [0.0, 120.0],
                ctrl: true,
                ..Pointer::default()
            },
        );
        assert!(reaction.zoom > 1.0, "ctrl + wheel up zooms in");
        assert_eq!(reaction.pan, [0.0, 0.0]);
        let out = resolve(
            InputProfile::Mouse,
            Pointer {
                scroll: [0.0, -120.0],
                ctrl: true,
                ..Pointer::default()
            },
        );
        assert!(out.zoom < 1.0, "ctrl + wheel down zooms out");
    }

    #[test]
    fn a_mouse_drag_pans() {
        let reaction = resolve(InputProfile::Mouse, drag([12.0, -3.0]));
        assert_eq!(reaction.pan, [12.0, -3.0]);
        assert_eq!(reaction.zoom, 1.0);
    }

    #[test]
    fn a_touchpad_two_finger_scroll_pans() {
        let reaction = resolve(
            InputProfile::Touchpad,
            Pointer {
                scroll: [5.0, 40.0],
                ..Pointer::default()
            },
        );
        assert_eq!(reaction.pan, [5.0, 40.0]);
        assert_eq!(reaction.zoom, 1.0, "a two-finger scroll must not zoom");
    }

    #[test]
    fn a_touchpad_pinch_zooms_and_suppresses_the_pan() {
        let reaction = resolve(
            InputProfile::Touchpad,
            Pointer {
                zoom: 1.08,
                dragging: true,
                delta: [3.0, -2.0],
                ..Pointer::default()
            },
        );
        assert!((reaction.zoom - 1.08).abs() < 1e-6);
        assert_eq!(reaction.pan, [0.0, 0.0]);
    }

    #[test]
    fn a_mouse_without_movement_does_nothing() {
        assert_eq!(
            resolve(InputProfile::Mouse, drag([0.0, 0.0])),
            Reaction::NONE
        );
        assert_eq!(
            resolve(InputProfile::Touchpad, Pointer::default()),
            Reaction::NONE
        );
    }

    #[test]
    fn a_discrete_wheel_notch_pans_in_both_profiles() {
        // A mouse notch and a two-finger flick arrive as the same scroll, and
        // both move the view with the content, not against it.
        for profile in [InputProfile::Mouse, InputProfile::Touchpad] {
            let reaction = resolve(
                profile,
                Pointer {
                    scroll: [0.0, -120.0],
                    ..Pointer::default()
                },
            );
            assert_eq!(reaction.pan, [0.0, -120.0], "{profile:?}");
            assert_eq!(reaction.zoom, 1.0, "{profile:?}: a wheel never zooms alone");
        }
    }

    #[test]
    fn a_stale_drag_loses_to_the_wheel() {
        // A device swapped mid-gesture leaves egui's drag flag set, and the
        // next wheel notch arrives beside it. The wheel is a new gesture: it
        // pans by its own amount and the stale pointer delta is ignored.
        for profile in [InputProfile::Mouse, InputProfile::Touchpad] {
            let reaction = resolve(
                profile,
                Pointer {
                    dragging: true,
                    delta: [300.0, 300.0],
                    scroll: [0.0, 40.0],
                    ..Pointer::default()
                },
            );
            assert_eq!(reaction.pan, [0.0, 40.0], "{profile:?}: the wheel wins");
            assert_eq!(reaction.zoom, 1.0, "{profile:?}");
        }
    }

    #[test]
    fn a_pinch_zooms_in_both_profiles() {
        // A trackpad pinch arrives as a zoom factor before either profile sees
        // it, so the pinch rule carries it in both.
        for profile in [InputProfile::Mouse, InputProfile::Touchpad] {
            let reaction = resolve(
                profile,
                Pointer {
                    zoom: 1.2,
                    ..Pointer::default()
                },
            );
            assert!(reaction.zoom > 1.0, "{profile:?}");
            assert_eq!(reaction.pan, [0.0, 0.0], "{profile:?}");
        }
    }

    #[test]
    fn control_zooms_a_touchpad_scroll_too() {
        // egui no longer splits Control+wheel out, so both profiles read the
        // Control bit from the ordinary scroll: it still means zoom.
        let reaction = resolve(
            InputProfile::Touchpad,
            Pointer {
                scroll: [0.0, 120.0],
                ctrl: true,
                ..Pointer::default()
            },
        );
        assert!(reaction.zoom > 1.0);
        assert_eq!(reaction.pan, [0.0, 0.0]);
    }

    #[test]
    fn a_wheel_after_a_control_zoom_still_reaches_the_panels() {
        // One Control+wheel whose gesture opens with `Start` — a touchpad, or
        // a smooth-scrolling mouse — used to leave egui's wheel modifiers with
        // the Control bit set for good, and every later notch came back as a
        // zoom: `smooth_scroll_delta` zero, no panel scrolled, no canvas either.
        let ctx = egui::Context::default();
        disable_scroll_zoom(&ctx);
        let mut time = 0.0;
        let start = wheel_frame(
            &ctx,
            2.0,
            egui::TouchPhase::Start,
            egui::Modifiers::CTRL,
            &mut time,
        );
        assert_eq!(start.0, 0.0, "a start phase carries no delta");
        let (scroll, zoom) = wheel_frame(
            &ctx,
            2.0,
            egui::TouchPhase::Move,
            egui::Modifiers::CTRL,
            &mut time,
        );
        assert!(scroll > 0.0, "Control+wheel reaches the scroll, not a zoom");
        assert_eq!(zoom, 1.0, "the canvas reads Control itself");
        let (scroll, _) = wheel_frame(
            &ctx,
            2.0,
            egui::TouchPhase::Move,
            egui::Modifiers::NONE,
            &mut time,
        );
        assert!(scroll > 0.0, "the next plain notch still scrolls");
    }

    /// One frame of wheel input, with the clock advancing as a real frame does.
    fn wheel_frame(
        ctx: &egui::Context,
        delta: f32,
        phase: egui::TouchPhase,
        modifiers: egui::Modifiers,
        time: &mut f64,
    ) -> (f32, f32) {
        *time += 1.0 / 60.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 800.0),
            )),
            events: vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, delta),
                phase,
                modifiers,
            }],
            time: Some(*time),
            predicted_dt: 1.0 / 60.0,
            ..Default::default()
        };
        let mut seen = (0.0, 1.0);
        let mut output = ctx.run_ui(input, |ui| {
            seen = ui
                .ctx()
                .input(|input| (input.smooth_scroll_delta.y, input.zoom_delta()));
        });
        output.textures_delta.clear();
        seen
    }

    #[test]
    fn a_drag_without_a_button_is_dropped() {
        assert!(!still_held(true, false), "an unplugged mouse keeps no drag");
        assert!(still_held(true, true));
        assert!(!still_held(false, true));
    }
}
