//! Sampling a circular arc into a polyline.
//!
//! Every format states an arc as a centre, two ends and a direction; the model
//! stores strokes as points, so the reader samples. One sampler keeps the
//! spacing, the cap on segments and the rounding the same in all of them, which
//! is what makes two exports of one board produce the same picture.

use crate::geometry::Point;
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
            (point.x.get() - centre.x.get()) as f64,
            (point.y.get() - centre.y.get()) as f64,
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
                Nm::new(centre.x.get() + (radius * angle.cos()).round() as i64),
                Nm::new(centre.y.get() + (radius * angle.sin()).round() as i64),
            )
        })
        .collect()
}

fn step_count(radius: f64, sweep: f64) -> usize {
    ((sweep * radius / ARC_SPACING.get() as f64).ceil() as usize)
        .clamp(ARC_MIN_STEPS, ARC_MAX_STEPS)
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
}
