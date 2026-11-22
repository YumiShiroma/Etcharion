//! The geometry of a hand-placed tab.
//!
//! A placed tab is a rectangle turned about its centre: `width_mm` runs along
//! the cut and `depth_mm` across it. The row of holes lies on the centre line,
//! so placing, hit testing and painting all read the same axes the build uses.

use super::*;

/// How close a click must be to a cut line to snap onto it, in millimetres.
pub const SEAM_SNAP_MM: f64 = 1.0;

impl Tab {
    /// The default perforated tab at `at`: 2.0 × 2.0 mm, four 0.5 mm holes at
    /// a 0.75 mm pitch on a copper-free bridge.
    #[must_use]
    pub fn default_at(at: [f64; 2]) -> Self {
        Self {
            at,
            angle_deg: 0.0,
            depth_mm: 2.0,
            width_mm: 2.0,
            holes: 4,
            pitch_mm: 0.75,
            hole_mm: 0.5,
            copper_free: true,
        }
    }
}

/// The tab's corners, counter-clockwise from the lower-left one, in panel
/// millimetres.
#[must_use]
pub fn tab_corners(tab: &Tab) -> [[f64; 2]; 4] {
    let placement = Placement::of(tab);
    let half_w = tab.width_mm.max(0.0) / 2.0;
    let half_d = tab.depth_mm.max(0.0) / 2.0;
    [
        placement.mm_point(-half_w, -half_d),
        placement.mm_point(half_w, -half_d),
        placement.mm_point(half_w, half_d),
        placement.mm_point(-half_w, half_d),
    ]
}

/// Whether a panel-space point lies inside the tab's bridge.
#[must_use]
pub fn tab_contains(tab: &Tab, point: [f64; 2]) -> bool {
    let (sin, cos) = tab.angle_deg.to_radians().sin_cos();
    let dx = point[0] - tab.at[0];
    let dy = point[1] - tab.at[1];
    let along = dx * cos + dy * sin;
    let across = -dx * sin + dy * cos;
    // A point on the edge belongs to the bridge; 1e-9 keeps the test exact
    // instead of losing the edge to a rounding step.
    along.abs() <= tab.width_mm.max(0.0) / 2.0 + 1e-9
        && across.abs() <= tab.depth_mm.max(0.0) / 2.0 + 1e-9
}

/// The hole centres of the tab's perforation row, in panel millimetres.
#[must_use]
pub fn tab_hole_centres(tab: &Tab) -> Vec<[f64; 2]> {
    if tab.pitch_mm <= 0.0 || tab.hole_mm <= 0.0 {
        return Vec::new();
    }
    let placement = Placement::of(tab);
    let offsets = hole_offsets(tab.holes, mm(tab.pitch_mm).get(), mm(tab.width_mm).get());
    offsets
        .into_iter()
        .map(|offset| placement.mm_point(offset / 1e6, 0.0))
        .collect()
}

/// The nearest point on a cut line within [`SEAM_SNAP_MM`], else `point`.
///
/// A vertical line keeps the click's `y` and takes the line's `x`; a diagonal
/// takes the perpendicular foot. Outside the tolerance the click is free, so a
/// tab can sit across a rail where no seam runs.
#[must_use]
pub fn snap_to_seam(lines: &[CutLine], point: [f64; 2]) -> [f64; 2] {
    let mut best = point;
    let mut best_distance = SEAM_SNAP_MM;
    for ((ax, ay), (bx, by)) in lines {
        let (ax, ay) = (*ax as f64 / 1e6, *ay as f64 / 1e6);
        let (bx, by) = (*bx as f64 / 1e6, *by as f64 / 1e6);
        let (dx, dy) = (bx - ax, by - ay);
        let length_sq = dx * dx + dy * dy;
        let (px, py) = if length_sq <= f64::EPSILON {
            (ax, ay)
        } else {
            let t = (((point[0] - ax) * dx + (point[1] - ay) * dy) / length_sq).clamp(0.0, 1.0);
            (ax + t * dx, ay + t * dy)
        };
        let distance = ((point[0] - px).hypot(point[1] - py)).abs();
        if distance <= best_distance {
            best_distance = distance;
            best = [px, py];
        }
    }
    best
}

/// A placed tab's centre and unit axes.
///
/// The build and the interface both ask where a point of the bridge lands, so
/// the transform lives here once.
pub(super) struct Placement {
    centre: (f64, f64),
    /// Along the width, the direction the hole row runs.
    u: (f64, f64),
    /// Across the width, the direction the bridge spans.
    v: (f64, f64),
}

impl Placement {
    pub(super) fn of(tab: &Tab) -> Self {
        let (sin, cos) = tab.angle_deg.to_radians().sin_cos();
        Self {
            centre: (tab.at[0], tab.at[1]),
            u: (cos, sin),
            v: (-sin, cos),
        }
    }

    /// A point `along` the width and `across` the depth, in panel millimetres.
    pub(super) fn mm_point(&self, along: f64, across: f64) -> [f64; 2] {
        [
            self.centre.0 + along * self.u.0 + across * self.v.0,
            self.centre.1 + along * self.u.1 + across * self.v.1,
        ]
    }

    /// A point `along` and `across` given in nanometres, rounded to the
    /// nanometre the model stores.
    pub(super) fn point(&self, along: f64, across: f64) -> Point {
        let [x, y] = self.mm_point(along / 1e6, across / 1e6);
        Point::new(
            Nm::new((x * 1e6).round() as i64),
            Nm::new((y * 1e6).round() as i64),
        )
    }

    /// A centred rectangle, counter-clockwise from the lower-left corner.
    pub(super) fn rectangle(&self, half_width: f64, half_depth: f64) -> [Point; 4] {
        [
            self.point(-half_width, -half_depth),
            self.point(half_width, -half_depth),
            self.point(half_width, half_depth),
            self.point(-half_width, half_depth),
        ]
    }
}

/// Offsets of the hole centres from the tab centre, in nanometres.
///
/// A hole may sit at most half a pitch beyond the half-width, because the row
/// is a break line and the bridge corner is trimmed to the first hole. Beyond
/// that the count is reduced one hole at a time; the pitch never changes.
pub(super) fn hole_offsets(holes: u32, pitch: i64, width: i64) -> Vec<f64> {
    if holes == 0 || pitch <= 0 || width <= 0 {
        return Vec::new();
    }
    let limit = (width as f64 / 2.0 + pitch as f64 / 2.0).min(width as f64);
    let mut count = holes;
    while count > 1 && (count - 1) as f64 / 2.0 * pitch as f64 > limit {
        count -= 1;
    }
    (0..count)
        .map(|index| (f64::from(index) - f64::from(count - 1) / 2.0) * pitch as f64)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines() -> Vec<((i64, i64), (i64, i64))> {
        // A vertical seam at x = 50 and a horizontal one at y = 20, in nm.
        vec![
            ((50_000_000, 0), (50_000_000, 100_000_000)),
            ((0, 20_000_000), (100_000_000, 20_000_000)),
        ]
    }

    #[test]
    fn a_click_within_a_millimetre_snaps_to_the_seam_and_keeps_the_other_axis() {
        let snapped = snap_to_seam(&lines(), [50.6, 33.0]);
        assert_eq!(snapped, [50.0, 33.0], "x takes the line, y stays the click");
        let below = snap_to_seam(&lines(), [12.0, 20.4]);
        assert_eq!(below, [12.0, 20.0]);
    }

    #[test]
    fn a_click_further_than_a_millimetre_stays_where_it_was() {
        assert_eq!(snap_to_seam(&lines(), [51.4, 33.0]), [51.4, 33.0]);
        assert_eq!(snap_to_seam(&[], [12.0, 34.0]), [12.0, 34.0]);
    }

    #[test]
    fn the_default_template_is_the_two_millimetre_four_hole_tab() {
        let tab = Tab::default_at([10.0, 20.0]);
        assert_eq!(tab.depth_mm, 2.0);
        assert_eq!(tab.width_mm, 2.0);
        assert_eq!(tab.holes, 4);
        assert_eq!(tab.pitch_mm, 0.75);
        assert_eq!(tab.hole_mm, 0.5);
        assert!(tab.copper_free);
        assert_eq!(tab.angle_deg, 0.0);
        assert_eq!(tab_hole_centres(&tab).len(), 4);
    }

    #[test]
    fn the_hit_test_takes_the_tab_under_the_cursor_and_not_one_five_millimetres_away() {
        let tab = Tab::default_at([10.0, 10.0]);
        assert!(tab_contains(&tab, [10.0, 10.0]));
        assert!(tab_contains(&tab, [10.9, 9.1]), "inside the 2 × 2 bridge");
        assert!(!tab_contains(&tab, [15.0, 10.0]), "five millimetres away");
        let mut turned = tab;
        turned.angle_deg = 90.0;
        assert!(tab_contains(&turned, [10.0, 10.9]), "width turns to y");
        assert!(
            !tab_contains(&turned, [11.2, 10.0]),
            "depth is 1 mm each way"
        );
    }

    #[test]
    fn turning_a_tab_swaps_the_hole_row_orientation() {
        let tab = Tab::default_at([0.0, 0.0]);
        let row = tab_hole_centres(&tab);
        assert!(row.iter().all(|point| point[1].abs() < 1e-9), "along x");
        let mut turned = tab;
        turned.angle_deg = 90.0;
        let row = tab_hole_centres(&turned);
        assert!(row.iter().all(|point| point[0].abs() < 1e-9), "along y");
    }
}
