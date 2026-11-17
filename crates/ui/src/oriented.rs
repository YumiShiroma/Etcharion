//! Positions as the operator reads them, against the space origin.
//!
//! A board keeps absolute file coordinates: the project archive, the exports and
//! every number that leaves the program stay in the file's frame. On screen the
//! space origin is where the operator said zero is, so a figure is shown as a
//! distance from it. The shift happens first and the unit scale second, which
//! keeps a mil readout as far from the origin as the millimetre one.

/// Shifts a world point, in millimetres, into the space origin's frame.
///
/// A point left of or below the origin comes back negative; the sign is part of
/// the answer and must be printed, not clamped.
#[must_use]
pub(crate) fn relative(point: [f32; 2], origin: [f32; 2]) -> [f32; 2] {
    [point[0] - origin[0], point[1] - origin[1]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_read_as_its_distance_from_the_space_origin() {
        assert_eq!(relative([13.5, 25.0], [10.0, 20.0]), [3.5, 5.0]);
    }

    #[test]
    fn a_point_left_of_the_origin_keeps_its_negative_sign() {
        let [x, y] = relative([7.0, 25.0], [10.0, 20.0]);
        assert!((x + 3.0).abs() < 1e-6, "left of the origin is negative");
        assert!((y - 5.0).abs() < 1e-6);
    }

    #[test]
    fn the_mil_scale_follows_the_shift() {
        let [x, y] = relative([13.5, 25.0], [10.0, 20.0]);
        let scale = crate::unit_scale(true) as f32;
        assert!(
            (x * scale - 3.5 * crate::MIL_PER_MM as f32).abs() < 1e-3,
            "the same distance, counted in mils"
        );
        assert!((y * scale - 5.0 * crate::MIL_PER_MM as f32).abs() < 1e-3);
        assert!(
            x * scale > 0.0 && y * scale > 0.0,
            "scaling does not turn the point around"
        );
    }
}
