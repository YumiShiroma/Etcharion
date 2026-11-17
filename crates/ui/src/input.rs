//! Pointer gestures, one table per device profile.
//!
//! The canvas used to decide inline: any drag pans, any scroll zooms. On a
//! touchpad that is wrong — two-finger scroll is the pan gesture everybody
//! expects — and there was no way to say "I am on a laptop today". The decision
//! is a pure function now, so both profiles are testable without a window.

use super::layout::InputProfile;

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
                    return Reaction {
                        pan: [0.0, 0.0],
                        zoom: WHEEL_STEP.powf(pointer.scroll[1]),
                    };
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
    fn ctrl_wheel_zooms_in_both_profiles() {
        // egui turns Control+wheel into a zoom factor before either profile
        // sees it, so the pinch rule carries it in both.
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
    fn a_drag_without_a_button_is_dropped() {
        assert!(!still_held(true, false), "an unplugged mouse keeps no drag");
        assert!(still_held(true, true));
        assert!(!still_held(false, true));
    }
}
