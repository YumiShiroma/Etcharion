//! Smoothing polygonised circles in Gerber regions.
//!
//! Some CAD exporters write every arc in a region as a chain of chords: a
//! clearance around a pad arrives as a regular 16-, 32- or 40-gon even though
//! its vertices sit on one circle to a micrometre. Rendering that polygon
//! faithfully at a close zoom shows every chord, so the display recognises a
//! ring whose vertices are a uniform, full-turn circle and resamples it at the
//! chord tolerance the eye needs. Everything else stays exactly as the file
//! wrote it.

use etcharion_model::{Nm, Point};

/// Fewest vertices a ring needs before it can be a polygonised circle.
const MIN_VERTICES: usize = 16;
/// Largest radial spread a ring may have and still count as one circle, as a
/// fraction of its radius.
const MAX_SPREAD: f64 = 0.002;
/// Largest chord sagitta the resampled circle keeps, in nanometres.
const SAGITTA_NM: f64 = 2_000.0;
/// Bounds on the resampled side count.
const MIN_SEGMENTS: usize = 32;
const MAX_SEGMENTS: usize = 256;

/// Returns a circle ring when `ring` is a polygonised circle, keeping its
/// centre, radius and direction; `None` leaves every other contour alone.
pub(crate) fn smooth_ring(ring: &[Point]) -> Option<Vec<Point>> {
    if ring.len() < MIN_VERTICES {
        return None;
    }
    let count = ring.len() as f64;
    let (mut sum_x, mut sum_y) = (0.0_f64, 0.0_f64);
    for point in ring {
        sum_x += point.x.get() as f64;
        sum_y += point.y.get() as f64;
    }
    let (centre_x, centre_y) = (sum_x / count, sum_y / count);
    let mut radius_sum = 0.0_f64;
    let mut min_radius = f64::INFINITY;
    let mut max_radius = 0.0_f64;
    for point in ring {
        let dx = point.x.get() as f64 - centre_x;
        let dy = point.y.get() as f64 - centre_y;
        let radius = dx.hypot(dy);
        radius_sum += radius;
        min_radius = min_radius.min(radius);
        max_radius = max_radius.max(radius);
    }
    let radius = radius_sum / count;
    if radius < 1_000.0 || (max_radius - min_radius) / radius > MAX_SPREAD {
        return None;
    }
    if !turns_once(ring, centre_x, centre_y) {
        return None;
    }
    let start = (ring[0].y.get() as f64 - centre_y).atan2(ring[0].x.get() as f64 - centre_x);
    let direction = direction(ring, centre_x, centre_y)?;
    let steps = segment_count(radius);
    let ring = (0..steps)
        .map(|index| {
            let angle = start + direction * std::f64::consts::TAU * index as f64 / steps as f64;
            Point::new(
                Nm::new((centre_x + radius * angle.cos()).round() as i64),
                Nm::new((centre_y + radius * angle.sin()).round() as i64),
            )
        })
        .collect();
    Some(ring)
}

/// Whether the vertices go around the centre once without doubling back.
fn turns_once(ring: &[Point], centre_x: f64, centre_y: f64) -> bool {
    // The direction check below needs at least one step, and a full turn
    // bounds every gap so clustered points cannot pass as a circle.
    let Some(dir) = direction(ring, centre_x, centre_y) else {
        return false;
    };
    let mut total = 0.0_f64;
    let mut largest_gap = 0.0_f64;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        let angle_a = (a.y.get() as f64 - centre_y).atan2(a.x.get() as f64 - centre_x);
        let angle_b = (b.y.get() as f64 - centre_y).atan2(b.x.get() as f64 - centre_x);
        let mut gap = angle_b - angle_a;
        while gap <= -std::f64::consts::PI {
            gap += std::f64::consts::TAU;
        }
        while gap > std::f64::consts::PI {
            gap -= std::f64::consts::TAU;
        }
        if gap * dir <= 0.0 {
            return false;
        }
        total += gap.abs();
        largest_gap = largest_gap.max(gap.abs());
    }
    (total - std::f64::consts::TAU).abs() < 0.05 && largest_gap <= std::f64::consts::FRAC_PI_2
}

/// The winding of the ring around the centre: +1 counter-clockwise, -1
/// clockwise, or `None` when it doubles back.
fn direction(ring: &[Point], centre_x: f64, centre_y: f64) -> Option<f64> {
    let mut positive = 0_usize;
    let mut negative = 0_usize;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        let angle_a = (a.y.get() as f64 - centre_y).atan2(a.x.get() as f64 - centre_x);
        let angle_b = (b.y.get() as f64 - centre_y).atan2(b.x.get() as f64 - centre_x);
        let mut gap = angle_b - angle_a;
        while gap <= -std::f64::consts::PI {
            gap += std::f64::consts::TAU;
        }
        while gap > std::f64::consts::PI {
            gap -= std::f64::consts::TAU;
        }
        if gap > 0.0 {
            positive += 1;
        } else if gap < 0.0 {
            negative += 1;
        } else {
            return None;
        }
    }
    if positive > 0 && negative == 0 {
        Some(1.0)
    } else if negative > 0 && positive == 0 {
        Some(-1.0)
    } else {
        None
    }
}

/// Sides needed so the circle's sagitta stays under [`SAGITTA_NM`].
fn segment_count(radius: f64) -> usize {
    let ratio = (1.0 - SAGITTA_NM / radius).clamp(-1.0, 0.999_999);
    let steps = (std::f64::consts::PI / ratio.acos()).ceil() as usize;
    let steps = steps.clamp(MIN_SEGMENTS, MAX_SEGMENTS);
    if steps % 2 == 1 {
        (steps + 1).min(MAX_SEGMENTS)
    } else {
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regular(radius_nm: f64, sides: usize) -> Vec<Point> {
        (0..sides)
            .map(|index| {
                let angle = std::f64::consts::TAU * index as f64 / sides as f64;
                Point::new(
                    Nm::new((radius_nm * angle.cos()).round() as i64),
                    Nm::new((radius_nm * angle.sin()).round() as i64),
                )
            })
            .collect()
    }

    fn radius_error(ring: &[Point]) -> f64 {
        let (sx, sy): (f64, f64) = ring.iter().fold((0.0, 0.0), |acc, p| {
            (acc.0 + p.x.get() as f64, acc.1 + p.y.get() as f64)
        });
        let (cx, cy) = (sx / ring.len() as f64, sy / ring.len() as f64);
        let rs: Vec<f64> = ring
            .iter()
            .map(|p| ((p.x.get() as f64 - cx).powi(2) + (p.y.get() as f64 - cy).powi(2)).sqrt())
            .collect();
        let avg = rs.iter().sum::<f64>() / rs.len() as f64;
        rs.iter().map(|r| (r - avg).abs()).fold(0.0, f64::max) / avg
    }

    #[test]
    fn a_polygonised_circle_is_resampled_finer_and_stays_round() {
        for sides in [16, 32, 40] {
            let ring = regular(1_600_000.0, sides);
            let smoothed = smooth_ring(&ring).expect("a regular polygon is a circle");
            assert!(smoothed.len() >= 48, "{sides}-gon -> {}", smoothed.len());
            assert!(
                radius_error(&smoothed) < 0.001,
                "{sides}-gon keeps its radius"
            );
        }
    }

    #[test]
    fn a_square_or_irregular_polygon_is_untouched() {
        let square = vec![
            Point::new(Nm::new(-1_000_000), Nm::new(-1_000_000)),
            Point::new(Nm::new(1_000_000), Nm::new(-1_000_000)),
            Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
            Point::new(Nm::new(-1_000_000), Nm::new(1_000_000)),
        ];
        assert!(smooth_ring(&square).is_none());
        let mut irregular = regular(1_600_000.0, 32);
        irregular[4].x = Nm::new(irregular[4].x.get() + 200_000);
        assert!(smooth_ring(&irregular).is_none());
    }
}
