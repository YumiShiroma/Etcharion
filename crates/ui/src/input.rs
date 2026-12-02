//! Pointer gestures, one table per device profile.
//!
//! The canvas used to decide inline: any drag pans, any scroll zooms. On a
//! touchpad that is wrong — two-finger scroll is the pan gesture everybody
//! expects — and there was no way to say "I am on a laptop today". The decision
//! is a pure function now, so both profiles are testable without a window.
//!
//! One frame resolves to exactly one [`Reaction`]: a pinch, a scroll and a drag
//! can all be reported together, and applying two of them is what made the board
//! jump.

use super::layout::InputProfile;
use eframe::egui;

/// Below this a scroll or pinch is treated as noise.
const SCROLL_EPSILON: f32 = 0.01;
/// A pinch that moves the scale by less than this is noise.
const ZOOM_EPSILON: f32 = 0.0001;
/// Wheel steps are exponential: one notch is about 1.5% of the scale.
///
/// The stackup pane reads the same step for its own wheel, so a notch turns the
/// board and the diagram by the same fraction.
pub(crate) const WHEEL_STEP: f32 = 1.001_5;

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

/// The one thing the camera does with this frame.
///
/// A pan/zoom pair lets a frame carry both, and the canvas then applies both:
/// that is how the scroll beside a pinch turned into a second movement. One
/// gesture has one effect, so the type has one effect.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum Reaction {
    /// The view stays put.
    None,
    /// Pan by this many points.
    Pan([f32; 2]),
    /// Scale by this factor.
    Zoom(f32),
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

/// Whether a pinch factor is bigger than noise.
///
/// One rule for the canvas: a pinch must not also pan.
pub(crate) fn is_pinch(zoom: f32) -> bool {
    (zoom - 1.0).abs() > ZOOM_EPSILON
}

/// Whether a scroll axis carries a real movement rather than noise.
fn scrolled(value: f32) -> bool {
    value.abs() > SCROLL_EPSILON
}

/// A drag, and nothing else.
///
/// A held button with no movement is not an effect: returning `Pan([0, 0])`
/// would still be a pan, and sub-point noise must not move the board.
fn drag(pointer: Pointer) -> Reaction {
    if pointer.dragging && (scrolled(pointer.delta[0]) || scrolled(pointer.delta[1])) {
        Reaction::Pan(pointer.delta)
    } else {
        Reaction::None
    }
}

/// The zoom a Control+wheel asks for, if any.
///
/// Both profiles share it: it is the one gesture a wheel and a two-finger
/// scroll both make, and since egui no longer splits it out it arrives as
/// ordinary scroll with Control held.
fn control_zoom(scroll: [f32; 2]) -> Reaction {
    Reaction::Zoom(WHEEL_STEP.powf(scroll[1]))
}

/// Decides the single effect of one frame.
///
/// The order is the rule, and it is the same in both profiles because it is a
/// property of the device, not of the preference:
///
/// 1. a pinch zooms and drops the drag and the scroll reported beside it;
/// 2. Control+wheel zooms;
/// 3. a wheel or a two-finger scroll pans;
/// 4. a drag pans only when no scroll and no pinch came with it.
///
/// A touchpad reports a small drag beside a two-finger scroll, and a small drag
/// and a scroll beside a pinch. Applying two of those in one frame is what made
/// the board jump, so exactly one of them is returned.
pub(crate) fn resolve(profile: InputProfile, pointer: Pointer) -> Reaction {
    if is_pinch(pointer.zoom) {
        return Reaction::Zoom(pointer.zoom);
    }
    let scroll = pointer.scroll;
    match profile {
        InputProfile::Mouse => {
            // The wheel pans by default; Shift swaps the axis, Control zooms.
            // Scrolling down moves the view down, so the content goes up.
            if scrolled(scroll[1]) {
                if pointer.ctrl {
                    return control_zoom(scroll);
                }
                return Reaction::Pan(if pointer.shift {
                    [scroll[1], 0.0]
                } else {
                    [0.0, scroll[1]]
                });
            }
            // A platform that splits the wheel itself reports a horizontal
            // scroll for Shift+wheel — Windows does — so the axis is already
            // decided and the pan follows it. Without this the board ignored a
            // Shift+wheel on Windows entirely.
            if !pointer.ctrl && scrolled(scroll[0]) {
                return Reaction::Pan([scroll[0], 0.0]);
            }
            drag(pointer)
        }
        InputProfile::Touchpad => {
            // Control is held: the two fingers drive the same zoom a wheel
            // does, so Ctrl+wheel keeps its meaning on both devices.
            if pointer.ctrl && scrolled(scroll[1]) {
                return control_zoom(scroll);
            }
            // FreeCAD's touchpad style: two fingers pan, pinch zooms.
            if scrolled(scroll[0]) || scrolled(scroll[1]) {
                return Reaction::Pan(scroll);
            }
            drag(pointer)
        }
    }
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

    /// The zoom factor inside a `Reaction::Zoom`, or a panic naming the arm.
    fn zoom_of(profile: InputProfile, reaction: Reaction) -> f32 {
        match reaction {
            Reaction::Zoom(factor) => factor,
            other => panic!("{profile:?}: expected a zoom, got {other:?}"),
        }
    }

    #[test]
    fn a_mouse_wheel_notch_still_pans_in_both_profiles() {
        // The wheel keeps the meaning it has today: it pans with the content.
        // Control is what makes it a zoom, in both profiles.
        for profile in [InputProfile::Mouse, InputProfile::Touchpad] {
            let down = resolve(
                profile,
                Pointer {
                    scroll: [0.0, -40.0],
                    ..Pointer::default()
                },
            );
            assert_eq!(down, Reaction::Pan([0.0, -40.0]), "{profile:?}");
            let up = resolve(
                profile,
                Pointer {
                    scroll: [0.0, 40.0],
                    ..Pointer::default()
                },
            );
            assert_eq!(up, Reaction::Pan([0.0, 40.0]), "{profile:?}");
        }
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
        assert_eq!(right, Reaction::Pan([-40.0, 0.0]), "shift + wheel down");
    }

    #[test]
    fn a_platform_horizontal_scroll_pans_across() {
        // Windows turns Shift+wheel into a horizontal scroll before egui sees
        // it: the axis is already decided, so the pan follows it.
        let right = resolve(
            InputProfile::Mouse,
            Pointer {
                scroll: [40.0, 0.0],
                shift: true,
                ..Pointer::default()
            },
        );
        assert_eq!(right, Reaction::Pan([40.0, 0.0]));
        let plain = resolve(
            InputProfile::Mouse,
            Pointer {
                scroll: [-40.0, 0.0],
                ..Pointer::default()
            },
        );
        assert_eq!(plain, Reaction::Pan([-40.0, 0.0]));
    }

    #[test]
    fn control_zooms_with_the_wheel() {
        let profile = InputProfile::Mouse;
        let reaction = resolve(
            profile,
            Pointer {
                scroll: [0.0, 120.0],
                ctrl: true,
                ..Pointer::default()
            },
        );
        assert!(zoom_of(profile, reaction) > 1.0, "ctrl + wheel up zooms in");
        let out = resolve(
            profile,
            Pointer {
                scroll: [0.0, -120.0],
                ctrl: true,
                ..Pointer::default()
            },
        );
        assert!(zoom_of(profile, out) < 1.0, "ctrl + wheel down zooms out");
    }

    #[test]
    fn a_drag_alone_pans() {
        for profile in [InputProfile::Mouse, InputProfile::Touchpad] {
            let reaction = resolve(profile, drag([12.0, -3.0]));
            assert_eq!(reaction, Reaction::Pan([12.0, -3.0]), "{profile:?}");
        }
    }

    #[test]
    fn a_touchpad_two_finger_scroll_pans_once() {
        let reaction = resolve(
            InputProfile::Touchpad,
            Pointer {
                scroll: [5.0, 40.0],
                ..Pointer::default()
            },
        );
        assert_eq!(reaction, Reaction::Pan([5.0, 40.0]), "one pan, no zoom");
    }

    #[test]
    fn a_touchpad_pinch_zooms_and_suppresses_the_pan() {
        let profile = InputProfile::Touchpad;
        let reaction = resolve(
            profile,
            Pointer {
                zoom: 1.08,
                dragging: true,
                delta: [3.0, -2.0],
                ..Pointer::default()
            },
        );
        assert!((zoom_of(profile, reaction) - 1.08).abs() < 1e-6);
    }

    #[test]
    fn a_mouse_without_movement_does_nothing() {
        assert_eq!(
            resolve(InputProfile::Mouse, drag([0.0, 0.0])),
            Reaction::None
        );
        assert_eq!(
            resolve(InputProfile::Touchpad, Pointer::default()),
            Reaction::None
        );
    }

    #[test]
    fn a_drag_beside_a_scroll_applies_only_the_scroll() {
        // A device swapped mid-gesture leaves egui's drag flag set and the
        // next notch arrives beside it, and a touchpad reports a small drag
        // beside a two-finger scroll. The scroll is the gesture: it pans by its
        // own amount and the pointer delta is not applied as well.
        for profile in [InputProfile::Mouse, InputProfile::Touchpad] {
            let reaction = resolve(
                profile,
                Pointer {
                    dragging: true,
                    delta: [300.0, 300.0],
                    scroll: [5.0, 40.0],
                    ..Pointer::default()
                },
            );
            let expected = match profile {
                // The wheel profile pans vertically; the touchpad follows both
                // fingers.
                InputProfile::Mouse => Reaction::Pan([0.0, 40.0]),
                InputProfile::Touchpad => Reaction::Pan([5.0, 40.0]),
            };
            assert_eq!(reaction, expected, "{profile:?}: the scroll wins");
        }
    }

    #[test]
    fn a_pinch_beside_a_drag_and_a_scroll_applies_only_the_zoom() {
        // The frame the owner saw: two fingers report a drag, a scroll and a
        // pinch at once. One effect may leave it, or the board moves twice.
        for profile in [InputProfile::Mouse, InputProfile::Touchpad] {
            let reaction = resolve(
                profile,
                Pointer {
                    dragging: true,
                    delta: [3.0, -2.0],
                    scroll: [5.0, 40.0],
                    zoom: 1.08,
                    ..Pointer::default()
                },
            );
            assert!(
                (zoom_of(profile, reaction) - 1.08).abs() < 1e-6,
                "{profile:?}"
            );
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
            assert!(zoom_of(profile, reaction) > 1.0, "{profile:?}");
        }
    }

    #[test]
    fn a_pinch_wins_over_a_control_wheel() {
        // A pinch that also arrives as Control+scroll must not be scaled twice:
        // the pinch factor is the only zoom in the frame.
        let profile = InputProfile::Touchpad;
        let reaction = resolve(
            profile,
            Pointer {
                zoom: 1.2,
                scroll: [0.0, 120.0],
                ctrl: true,
                ..Pointer::default()
            },
        );
        assert!((zoom_of(profile, reaction) - 1.2).abs() < 1e-6);
    }

    #[test]
    fn control_zooms_a_touchpad_scroll_too() {
        // egui no longer splits Control+wheel out, so both profiles read the
        // Control bit from the ordinary scroll: it still means zoom.
        let profile = InputProfile::Touchpad;
        let reaction = resolve(
            profile,
            Pointer {
                scroll: [0.0, 120.0],
                ctrl: true,
                ..Pointer::default()
            },
        );
        assert!(zoom_of(profile, reaction) > 1.0);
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
