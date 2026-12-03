//! Sampling a circular arc into a polyline.
//!
//! Every format states an arc as a centre, two ends and a direction; the model
//! stores strokes as points, so the reader samples. One sampler keeps the
//! spacing, the cap on segments and the rounding the same in all of them, which
//! is what makes two exports of one board produce the same picture.

use crate::geometry::Point;
use crate::object::ArcSpec;
use crate::units::Nm;

/// Longest segment an arc is sampled with: a twentieth of a millimetre.
pub const ARC_SPACING: Nm = Nm::new(50_000);

/// Most segments one arc may use, so a full circle of a huge radius stays sane.
const ARC_MAX_STEPS: usize = 256;
/// Fewest segments, so a small arc still reads as a curve.
const ARC_MIN_STEPS: usize = 2;

/// Samples the arc that runs from `from` to `to` around `centre`.
///
/// `clockwise` follows the file's own word rather than the screen's: the
/// formats draw in a coordinate system where y grows upwards.
pub fn sample(centre: Point, from: Point, to: Point, clockwise: bool) -> Vec<Point> {
    let offset = |point: Point| {
        (
            point.x.get().saturating_sub(centre.x.get()) as f64,
            point.y.get().saturating_sub(centre.y.get()) as f64,
        )
    };
    let (sx, sy) = offset(from);
    let (ex, ey) = offset(to);
    let radius = sx.hypot(sy);
    if radius < 1.0 {
        return vec![from, to];
    }
    let start = sy.atan2(sx);
    let end = ey.atan2(ex);
    let mut sweep = if clockwise { start - end } else { end - start };
    // A start equal to the end is a full circle, which a zero sweep would
    // otherwise collapse to nothing.
    while sweep <= 0.0 {
        sweep += std::f64::consts::TAU;
    }
    if sweep > std::f64::consts::TAU {
        sweep = std::f64::consts::TAU;
    }
    let steps = step_count(radius, sweep);
    let direction = if clockwise { -1.0 } else { 1.0 };
    (0..=steps)
        .map(|step| {
            let angle = start + direction * sweep * step as f64 / steps as f64;
            Point::new(
                Nm::new(
                    centre
                        .x
                        .get()
                        .saturating_add((radius * angle.cos()).round() as i64),
                ),
                Nm::new(
                    centre
                        .y
                        .get()
                        .saturating_add((radius * angle.sin()).round() as i64),
                ),
            )
        })
        .collect()
}

fn step_count(radius: f64, sweep: f64) -> usize {
    let steps = ((sweep * radius / ARC_SPACING.get() as f64).ceil() as usize)
        .clamp(ARC_MIN_STEPS, ARC_MAX_STEPS);
    // An even number puts a sample at the middle of the sweep. A half-circle
    // then keeps its neck point, and a quarter its 45-degree point, instead of
    // stepping past the place a caller measures.
    if steps % 2 == 1 {
        (steps + 1).min(ARC_MAX_STEPS)
    } else {
        steps
    }
}

/// Samples the arc from `start` to `end` that passes through `through`.
///
/// Three points name one circle but two arcs; the third point says which one is
/// meant. This is the gesture a CAM operator uses when tracing artwork: the two
/// ends first, then a point on the curve, so neither the centre nor the
/// direction has to be guessed.
///
/// Returns `None` when the three points are coincident or collinear, where no
/// circle exists; the caller then refuses the edit instead of placing a
/// straight line that is not the shape it was asked for.
#[must_use]
pub fn through(start: Point, end: Point, through: Point) -> Option<(Vec<Point>, ArcSpec)> {
    if start == end || through == start || through == end {
        return None;
    }
    let (ax, ay) = (start.x.get() as f64, start.y.get() as f64);
    let (bx, by) = (end.x.get() as f64, end.y.get() as f64);
    let (cx, cy) = (through.x.get() as f64, through.y.get() as f64);

    // A relative test, because absolute nanometre areas are huge for ordinary
    // boards and tiny for closely spaced clicks; an exact zero would miss the
    // near-collinear case that has no usable radius.
    let area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    let span = (bx - ax)
        .abs()
        .max((by - ay).abs())
        .max((cx - ax).abs().max((cy - ay).abs()));
    if span == 0.0 || area.abs() <= span * span * 1e-9 {
        return None;
    }

    let a2 = ax * ax + ay * ay;
    let b2 = bx * bx + by * by;
    let c2 = cx * cx + cy * cy;
    let divisor = 2.0 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by));
    let ux = (a2 * (by - cy) + b2 * (cy - ay) + c2 * (ay - by)) / divisor;
    let uy = (a2 * (cx - bx) + b2 * (ax - cx) + c2 * (bx - ax)) / divisor;
    let centre = Point::new(Nm::new(ux.round() as i64), Nm::new(uy.round() as i64));

    let angle = |point: Point| (point.y.get() as f64 - uy).atan2(point.x.get() as f64 - ux);
    let start_angle = angle(start);
    let end_angle = angle(end);
    let through_angle = angle(through);
    // The counter-clockwise sweep from start to end; `through` inside it means
    // the arc turns counter-clockwise, outside it means the other way round.
    let ccw = (end_angle - start_angle).rem_euclid(std::f64::consts::TAU);
    let to_through = (through_angle - start_angle).rem_euclid(std::f64::consts::TAU);
    let clockwise = to_through > ccw;

    Some((
        sample(centre, start, end, clockwise),
        ArcSpec { centre, clockwise },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn a_quarter_circle_starts_and_ends_where_it_was_told() {
        let points = sample(point(0, 0), point(1_000_000, 0), point(0, 1_000_000), false);
        assert_eq!(points.first().copied(), Some(point(1_000_000, 0)));
        let last = points.last().copied().unwrap();
        assert!(last.x.get().abs() <= 1);
        assert!((last.y.get() - 1_000_000).abs() <= 1);
        assert!(points.len() > 4);
    }

    #[test]
    fn a_start_equal_to_the_end_is_a_full_circle() {
        let points = sample(point(0, 0), point(1_000_000, 0), point(1_000_000, 0), false);
        assert!(points.len() > 32, "{} samples", points.len());
        // The far side of the circle is sampled, which a zero sweep would miss.
        assert!(points.iter().any(|p| p.x.get() < -900_000));
    }

    #[test]
    fn the_direction_changes_the_way_round() {
        let clockwise = sample(point(0, 0), point(1_000_000, 0), point(0, 1_000_000), true);
        // Clockwise from (1,0) to (0,1) is the long way round: it passes (0,-1).
        assert!(clockwise.iter().any(|p| p.y.get() < -500_000));
    }

    #[test]
    fn three_points_choose_the_arc_that_passes_through_the_third() {
        let (minor, spec) = through(
            point(1_000_000, 0),
            point(0, 1_000_000),
            point(707_107, 707_107),
        )
        .expect("three points on a circle");
        assert!(!spec.clockwise, "the quarter through (1,1) turns CCW");
        assert!(spec.centre.x.get().abs() <= 1 && spec.centre.y.get().abs() <= 1);
        assert!(minor.iter().any(|p| p.x.get() > 0 && p.y.get() > 0));

        let (major, spec) = through(
            point(1_000_000, 0),
            point(0, 1_000_000),
            point(-707_107, -707_107),
        )
        .expect("three points on a circle");
        assert!(spec.clockwise, "the long way round turns CW");
        assert!(major.iter().any(|p| p.x.get() < 0 && p.y.get() < 0));
    }

    #[test]
    fn extreme_coordinates_are_sampled_without_overflow() {
        // Found by the panic sweep: an IPC-2581 or ODB++ arc may name a centre
        // and an end at opposite `i64` limits, and subtracting them overflowed
        // a debug build.
        let points = sample(
            point(i64::MIN, 0),
            point(i64::MAX, 0),
            point(0, i64::MAX),
            false,
        );
        assert!(points.len() >= 2);
        let far = sample(
            point(0, 0),
            point(i64::MIN, i64::MIN),
            point(i64::MAX, i64::MAX),
            true,
        );
        assert!(far.len() >= 2);
    }

    #[test]
    fn collinear_points_have_no_arc() {
        assert!(through(point(0, 0), point(1_000_000, 0), point(2_000_000, 0)).is_none());
        assert!(through(point(0, 0), point(0, 0), point(1_000_000, 0)).is_none());
    }
}
