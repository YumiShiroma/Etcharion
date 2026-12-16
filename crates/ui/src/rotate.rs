//! Rotation controls: the signed angle and the angle label.
//!
//! The ribbon and the Edit menu share one set of controls and one formatting
//! rule, so a custom angle shows the same number and direction in the menu,
//! the status line and the hover hint. The arithmetic lives here, free of
//! `Shell`, so the defaults and signed angles can be tested without a GPU.

use crate::*;

/// The angle a fresh layout starts with, in degrees.
pub(crate) const DEFAULT_ANGLE_DEG: f32 = 90.0;

/// Pulls an angle into the range a rotation field accepts.
#[must_use]
pub(crate) fn clamp_angle(angle: f32) -> f32 {
    if angle.is_finite() {
        angle.clamp(0.0, 360.0)
    } else {
        DEFAULT_ANGLE_DEG
    }
}

/// The signed degrees a magnitude and direction stand for.
///
/// Positive is clockwise in the interface's convention, matching the existing
/// `Pending::Rotate(+90)` / `Pending::Rotate(-90)` pair.
#[must_use]
pub(crate) fn signed_degrees(angle_deg: f32, clockwise: bool) -> f64 {
    let magnitude = f64::from(clamp_angle(angle_deg));
    if clockwise { magnitude } else { -magnitude }
}

/// The edit engine's angle for an interface rotation.
///
/// The interface signs clockwise as positive, while geometry turns
/// counter-clockwise for a positive angle; passing the interface number
/// straight through made the two menu directions and keys swap places.
#[must_use]
pub(crate) fn ops_degrees(degrees: f64) -> f64 {
    -degrees
}

/// Formats degrees without trailing zeros: `45`, `22.5`, `90`.
#[must_use]
pub(crate) fn format_angle(degrees: f64) -> String {
    let rounded = (degrees.abs() * 1_000.0).round() / 1_000.0;
    if (rounded.fract()).abs() < 1e-9 {
        format!("{rounded:.0}")
    } else {
        let text = format!("{rounded:.3}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// The localised rotation sentence for a signed angle.
///
/// The right-angle pair keeps the existing 90° labels; every other angle names
/// its own magnitude and direction.
#[must_use]
pub(crate) fn rotate_label(localizer: &Localizer, degrees: f64) -> String {
    if (degrees.abs() - 90.0).abs() <= 1e-9 {
        return localizer.tr(if degrees >= 0.0 {
            "action-rotate-cw"
        } else {
            "action-rotate-ccw"
        });
    }
    let key = if degrees >= 0.0 {
        "action-rotate-cw-angle"
    } else {
        "action-rotate-ccw-angle"
    };
    localizer.tr_args(key, &[("angle", format_angle(degrees))])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_angle_and_direction_are_ninety_clockwise() {
        let layout = Layout::default();
        assert!((layout.rotate_angle_deg - 90.0).abs() < f32::EPSILON);
        assert!(layout.rotate_clockwise);
        assert!(
            (signed_degrees(layout.rotate_angle_deg, layout.rotate_clockwise) - 90.0).abs() < 1e-9
        );
    }

    #[test]
    fn custom_angles_round_trip_and_old_layouts_open_on_ninety_clockwise() {
        let layout = Layout {
            rotate_angle_deg: 37.5,
            rotate_clockwise: false,
            ..Layout::default()
        };
        let json = serde_json::to_string(&layout).expect("the layout serialises");
        let back: Layout = serde_json::from_str(&json).expect("the layout reads back");
        assert!((back.rotate_angle_deg - 37.5).abs() < f32::EPSILON);
        assert!(!back.rotate_clockwise);

        let mut json = serde_json::to_value(Layout::default()).expect("the layout serialises");
        let object = json.as_object_mut().expect("a layout object");
        object.remove("rotate_angle_deg");
        object.remove("rotate_clockwise");
        let old: Layout = serde_json::from_value(json).expect("the old layout reads");
        assert!((old.rotate_angle_deg - 90.0).abs() < f32::EPSILON);
        assert!(old.rotate_clockwise);
    }

    #[test]
    fn angles_are_clamped_and_signed_by_the_direction() {
        assert_eq!(signed_degrees(45.0, true), 45.0);
        assert_eq!(signed_degrees(45.0, false), -45.0);
        assert_eq!(signed_degrees(500.0, true), 360.0);
        assert_eq!(signed_degrees(-10.0, true), 0.0);
        assert_eq!(ops_degrees(90.0), -90.0);
        assert_eq!(ops_degrees(-90.0), 90.0);
        assert_eq!(ops_degrees(45.0), -45.0);
        assert_eq!(clamp_angle(f32::NAN), 90.0);
        assert_eq!(format_angle(45.0), "45");
        assert_eq!(format_angle(22.5), "22.5");
        assert_eq!(format_angle(90.0), "90");
    }

    #[test]
    fn ninety_keeps_the_old_label_and_other_angles_name_their_magnitude() {
        for (locale, cw, ccw) in [
            ("en", "Rotate 90° clockwise", "Rotate 90° anticlockwise"),
            (
                "ru",
                "Повернуть на 90° по часовой",
                "Повернуть на 90° против часовой",
            ),
        ] {
            let localizer = Localizer::new(locale).expect("the test locale loads");
            assert_eq!(rotate_label(&localizer, 90.0), cw);
            assert_eq!(rotate_label(&localizer, -90.0), ccw);
        }
        let en = crate::test_support::english();
        assert_eq!(rotate_label(&en, 45.0), "Rotate 45° clockwise");
        assert_eq!(rotate_label(&en, -22.5), "Rotate 22.5° anticlockwise");
        let ru = Localizer::new("ru").expect("the test locale loads");
        assert_eq!(rotate_label(&ru, 45.0), "Повернуть на 45° по часовой");
        assert_eq!(
            rotate_label(&ru, -22.5),
            "Повернуть на 22.5° против часовой"
        );
    }
}
