//! Smoothing polygonised arcs in regions.
//!
//! Some CAD exporters write every arc in a region as a chain of chords: a
//! clearance around a pad arrives as a regular 16-, 32- or 40-gon, a rounded
//! corner as a short fan of segments, and a stroked cap as a coarse polygon.
//! Rendering those chords faithfully at a close zoom shows every facet, so the
//! display recognises vertices that lie on one circle and resamples the arc at
//! the chord sagitta the eye needs. Full-turn rings and partial arc runs are
//! handled alike; straight edges and genuine corners stay exactly as the file
//! wrote them, and only the rendered `Scene` is refined.

use etcharion_model::{Nm, Point};

/// Fewest vertices a closed ring needs before it can be a polygonised circle.
const MIN_VERTICES: usize = 16;
/// Largest radial spread a closed ring may have and still count as one circle,
/// as a fraction of its radius.
const MAX_SPREAD: f64 = 0.002;
/// Largest chord sagitta the resampled arcs keep, in nanometres.
///
/// Two micrometres was already smooth at normal zoom, but at the viewer's
/// close zooms a facet a few micrometres high reads as a polygon corner.
const SAGITTA_NM: f64 = 200.0;
/// Largest radial error four consecutive vertices may have to start an arc.
const ARC_FIT_NM: f64 = 2_500.0;
/// Smallest sine of the turn between three vertices that still reads as an arc.
const MIN_TURN_SIN: f64 = 1e-4;
/// Bounds on the resampled side count.
const MIN_SEGMENTS: usize = 32;
const MAX_SEGMENTS: usize = 1024;

/// Drops consecutive and closing duplicates and vertices within two nanometres
/// of the chord through their neighbours.
///
/// Display only: the model keeps the file geometry. KiCad's pours carry many
/// nearly collinear points on every clearance; removing sub-pixel vertices
/// keeps the picture and makes a hole-heavy plane triangulate an order of
/// magnitude faster.
pub(crate) fn simplify_ring(ring: &[Point]) -> Vec<Point> {
    let mut clean: Vec<Point> = Vec::with_capacity(ring.len());
    for &point in ring {
        if clean.last() != Some(&point) {
            clean.push(point);
        }
    }
    if clean.len() > 1 && clean.first() == clean.last() {
        clean.pop();
    }
    let n = clean.len();
    if n < 4 {
        return clean;
    }
    let mut out = Vec::with_capacity(n);
    for index in 0..n {
        let a = clean[(index + n - 1) % n];
        let b = clean[index];
        let c = clean[(index + 1) % n];
        let abx = i128::from(b.x.get()) - i128::from(a.x.get());
        let aby = i128::from(b.y.get()) - i128::from(a.y.get());
        let acx = i128::from(c.x.get()) - i128::from(a.x.get());
        let acy = i128::from(c.y.get()) - i128::from(a.y.get());
        let cross = abx * acy - aby * acx;
        let length_sq = acx * acx + acy * acy;
        if cross * cross > length_sq * 4 {
            out.push(b);
        }
    }
    if out.len() < 3 { clean } else { out }
}

/// Returns a refined contour when `ring` is a polygonised circle or carries
/// polygonised arc runs; `None` leaves every other contour alone.
pub(crate) fn smooth_ring(ring: &[Point]) -> Option<Vec<Point>> {
    if let Some(refined) = smooth_circle(ring) {
        return Some(refined);
    }
    smooth_arcs(ring)
}

/// Resamples a complete, nearly uniform circle ring.
fn smooth_circle(ring: &[Point]) -> Option<Vec<Point>> {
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
            circle_point(centre_x, centre_y, radius, angle)
        })
        .collect();
    Some(ring)
}

/// Smooths every run of vertices that lies on one circle.
fn smooth_arcs(ring: &[Point]) -> Option<Vec<Point>> {
    let n = ring.len();
    if n < 4 {
        return None;
    }
    let fits = (0..n)
        .map(|index| window_fits_circle(ring, index))
        .collect::<Vec<_>>();
    if !fits.iter().any(|&fit| fit) {
        return None;
    }
    if fits.iter().all(|&fit| fit) {
        return smooth_partial_circle(ring);
    }
    let anchor = fits.iter().position(|&fit| !fit)?;
    let start = (anchor + 1) % n;
    let mut skip = vec![false; n];
    let mut insert_after: Vec<Vec<Point>> = vec![Vec::new(); n];
    let mut changed = false;
    let mut offset = 0;
    while offset < n {
        let window = (start + offset) % n;
        if !fits[window] {
            offset += 1;
            continue;
        }
        let run_start = offset;
        while offset < n && fits[(start + offset) % n] {
            offset += 1;
        }
        let run_end = offset - 1;
        // A run of `count` windows covers `count + 3` consecutive vertices.
        let count = run_end - run_start + 4;
        // A ring whose every vertex but one was on a circle is an irregular
        // polygon, not an arc drawn between straight edges. A run over all
        // vertices is an arc closed by a chord, which is fine as long as it did
        // not double back past the break.
        if count > n || count == n - 1 {
            continue;
        }
        let first = (start + run_start) % n;
        let run = (0..count)
            .map(|step| ring[(first + step) % n])
            .collect::<Vec<_>>();
        let Some(interior) = refine_arc(&run) else {
            continue;
        };
        for step in 1..count - 1 {
            skip[(first + step) % n] = true;
        }
        insert_after[first] = interior;
        changed = true;
    }
    if !changed {
        return None;
    }
    let origin = (0..n).find(|&index| !skip[index])?;
    let mut out = Vec::with_capacity(n);
    for step in 0..n {
        let index = (origin + step) % n;
        if skip[index] {
            continue;
        }
        out.push(ring[index]);
        out.extend_from_slice(&insert_after[index]);
    }
    Some(out)
}

/// A ring whose every vertex lies on one circle but which is not a full-turn
/// circle: refines the arc between its two ends, leaving the closing chord as
/// the file drew it.
fn smooth_partial_circle(ring: &[Point]) -> Option<Vec<Point>> {
    let n = ring.len();
    let (centre_x, centre_y, _radius) = circle_lsq(ring)?;
    let angles = ring
        .iter()
        .map(|point| angle_of(*point, centre_x, centre_y))
        .collect::<Vec<_>>();
    let mut gaps = Vec::with_capacity(n);
    let mut total = 0.0_f64;
    for index in 0..n {
        let gap = angle_gap(angles[index], angles[(index + 1) % n]);
        gaps.push(gap);
        total += gap;
    }
    if (total.abs() - std::f64::consts::TAU).abs() > 0.05 {
        return None;
    }
    let (largest_index, largest) = gaps
        .iter()
        .enumerate()
        .max_by(|(_, left), (_, right)| {
            left.abs()
                .partial_cmp(&right.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(index, gap)| (index, gap.abs()))?;
    let rest = (total.abs() - largest).max(1e-9) / (n - 1) as f64;
    // A uniform polygon is deliberate geometry, not a sampled arc with a chord.
    if largest <= rest * 2.5 {
        return None;
    }
    let start = (largest_index + 1) % n;
    let run = (0..n)
        .map(|step| ring[(start + step) % n])
        .collect::<Vec<_>>();
    let interior = refine_arc(&run)?;
    let end = (start + n - 1) % n;
    let mut out = Vec::with_capacity(n + interior.len());
    out.push(ring[start]);
    out.extend(interior);
    out.push(ring[end]);
    Some(out)
}

/// Whether the four vertices from `index` lie on one circle with a usable turn.
fn window_fits_circle(ring: &[Point], index: usize) -> bool {
    let n = ring.len();
    let p0 = ring[index];
    let p1 = ring[(index + 1) % n];
    let p2 = ring[(index + 2) % n];
    let p3 = ring[(index + 3) % n];
    if p0 == p1 || p1 == p2 || p2 == p3 {
        return false;
    }
    // Arc samples follow one another at comparable spacing. A long straight
    // edge followed by a few tiny corner samples must not define a huge circle
    // that bends the straight edge across the board.
    let edge = |a: Point, b: Point| {
        let dx = (b.x.get() - a.x.get()) as f64;
        let dy = (b.y.get() - a.y.get()) as f64;
        dx.hypot(dy)
    };
    let e0 = edge(p0, p1);
    let e1 = edge(p1, p2);
    let e2 = edge(p2, p3);
    let shortest = e0.min(e1).min(e2);
    let longest = e0.max(e1).max(e2);
    if shortest < 1.0 || longest > shortest * 4.0 {
        return false;
    }
    let ax = (p1.x.get() - p0.x.get()) as f64;
    let ay = (p1.y.get() - p0.y.get()) as f64;
    let bx = (p2.x.get() - p0.x.get()) as f64;
    let by = (p2.y.get() - p0.y.get()) as f64;
    let cross = ax * by - ay * bx;
    let scale = (ax.hypot(ay) * bx.hypot(by)).max(1.0);
    if cross.abs() <= scale * MIN_TURN_SIN {
        return false;
    }
    let a2 = ax * ax + ay * ay;
    let b2 = bx * bx + by * by;
    let cx = p0.x.get() as f64 + (a2 * by - b2 * ay) / (2.0 * cross);
    let cy = p0.y.get() as f64 + (ax * b2 - bx * a2) / (2.0 * cross);
    let radius = (cx - p0.x.get() as f64).hypot(cy - p0.y.get() as f64);
    if !radius.is_finite() || radius < 1_000.0 {
        return false;
    }
    let distance = (p3.x.get() as f64 - cx).hypot(p3.y.get() as f64 - cy);
    (distance - radius).abs() <= ARC_FIT_NM
}

/// Refines the interior of one arc run, keeping its first and last point.
fn refine_arc(run: &[Point]) -> Option<Vec<Point>> {
    if run.len() < 4 {
        return None;
    }
    let (centre_x, centre_y, radius) = circle_lsq(run)?;
    for point in run {
        let distance = (point.x.get() as f64 - centre_x).hypot(point.y.get() as f64 - centre_y);
        if (distance - radius).abs() > ARC_FIT_NM {
            return None;
        }
    }
    let angles = run
        .iter()
        .map(|point| angle_of(*point, centre_x, centre_y))
        .collect::<Vec<_>>();
    let mut sign = 0.0_f64;
    let mut sweep = 0.0_f64;
    for pair in angles.windows(2) {
        let gap = angle_gap(pair[0], pair[1]);
        if gap.abs() <= 1e-9 {
            return None;
        }
        // Four points on a circle can be the corners of a rectangle as well
        // as arc samples. A right angle or more between neighbours is a
        // corner, not a sampled arc; resampling it as one turned a comb-shaped
        // mask opening into a rounded blob.
        if gap.abs() >= std::f64::consts::FRAC_PI_2 {
            return None;
        }
        let direction = gap.signum();
        if sign == 0.0 {
            sign = direction;
        } else if sign != direction {
            return None;
        }
        sweep += gap;
    }
    if sweep.abs() >= std::f64::consts::TAU {
        return None;
    }
    let steps = arc_segment_count(radius, sweep.abs());
    if steps < run.len() {
        return None;
    }
    let mut out = Vec::with_capacity(steps.saturating_sub(1));
    let mut last = run[0];
    let end = run[run.len() - 1];
    for step in 1..steps {
        let angle = angles[0] + sweep * step as f64 / steps as f64;
        let point = circle_point(centre_x, centre_y, radius, angle);
        if point == last || point == end {
            continue;
        }
        out.push(point);
        last = point;
    }
    // A tiny arc can round down to nothing between its fixed ends.
    if out.is_empty() {
        return None;
    }
    Some(out)
}

/// Least-squares circle through a run of points.
fn circle_lsq(points: &[Point]) -> Option<(f64, f64, f64)> {
    let count = points.len() as f64;
    let (mut mean_x, mut mean_y) = (0.0_f64, 0.0_f64);
    for point in points {
        mean_x += point.x.get() as f64;
        mean_y += point.y.get() as f64;
    }
    mean_x /= count;
    mean_y /= count;
    let (mut suu, mut svv, mut suv) = (0.0_f64, 0.0_f64, 0.0_f64);
    let (mut suuu, mut svvv, mut suvv, mut svuu) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for point in points {
        let u = point.x.get() as f64 - mean_x;
        let v = point.y.get() as f64 - mean_y;
        let u2 = u * u;
        let v2 = v * v;
        suu += u2;
        svv += v2;
        suv += u * v;
        suuu += u2 * u;
        svvv += v2 * v;
        suvv += u * v2;
        svuu += v * u2;
    }
    let det = suu * svv - suv * suv;
    if det.abs() <= (suu * svv).abs() * 1e-12 || det == 0.0 {
        return None;
    }
    let rhs_x = 0.5 * (suuu + suvv);
    let rhs_y = 0.5 * (svvv + svuu);
    let cx = (rhs_x * svv - rhs_y * suv) / det;
    let cy = (suu * rhs_y - suv * rhs_x) / det;
    let centre_x = mean_x + cx;
    let centre_y = mean_y + cy;
    let mut radius = 0.0_f64;
    for point in points {
        radius += (point.x.get() as f64 - centre_x).hypot(point.y.get() as f64 - centre_y);
    }
    radius /= count;
    if !radius.is_finite() || radius < 1_000.0 {
        return None;
    }
    Some((centre_x, centre_y, radius))
}

fn angle_of(point: Point, centre_x: f64, centre_y: f64) -> f64 {
    (point.y.get() as f64 - centre_y).atan2(point.x.get() as f64 - centre_x)
}

fn angle_gap(from: f64, to: f64) -> f64 {
    let mut gap = to - from;
    while gap <= -std::f64::consts::PI {
        gap += std::f64::consts::TAU;
    }
    while gap > std::f64::consts::PI {
        gap -= std::f64::consts::TAU;
    }
    gap
}

fn circle_point(centre_x: f64, centre_y: f64, radius: f64, angle: f64) -> Point {
    Point::new(
        Nm::new((centre_x + radius * angle.cos()).round() as i64),
        Nm::new((centre_y + radius * angle.sin()).round() as i64),
    )
}

/// Whether the vertices go around the centre once without doubling back.
fn turns_once(ring: &[Point], centre_x: f64, centre_y: f64) -> bool {
    // The direction check below needs at least one step, and a full turn
    // bounds every gap so clustered points cannot pass as a circle. A large
    // chord among otherwise-even steps is a partial arc closed by a line, not
    // a full circle.
    let Some(dir) = direction(ring, centre_x, centre_y) else {
        return false;
    };
    let mut total = 0.0_f64;
    let mut largest_gap = 0.0_f64;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        let angle_a = angle_of(a, centre_x, centre_y);
        let angle_b = angle_of(b, centre_x, centre_y);
        let gap = angle_gap(angle_a, angle_b);
        if gap * dir <= 0.0 {
            return false;
        }
        total += gap.abs();
        largest_gap = largest_gap.max(gap.abs());
    }
    let average = std::f64::consts::TAU / ring.len() as f64;
    (total - std::f64::consts::TAU).abs() < 0.05 && largest_gap <= average * 2.5
}

/// The winding of the ring around the centre: +1 counter-clockwise, -1
/// clockwise, or `None` when it doubles back.
fn direction(ring: &[Point], centre_x: f64, centre_y: f64) -> Option<f64> {
    let mut positive = 0_usize;
    let mut negative = 0_usize;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        let angle_a = angle_of(a, centre_x, centre_y);
        let angle_b = angle_of(b, centre_x, centre_y);
        let gap = angle_gap(angle_a, angle_b);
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

/// Sides needed for an arc of the given sweep on a circle of `radius`.
fn arc_segment_count(radius: f64, sweep: f64) -> usize {
    let full = segment_count(radius) as f64;
    ((full * sweep / std::f64::consts::TAU).ceil() as usize).clamp(2, MAX_SEGMENTS)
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
            assert!(
                smoothed.len() >= 100,
                "{sides}-gon -> {} sides",
                smoothed.len()
            );
            assert!(
                radius_error(&smoothed) < 0.001,
                "{sides}-gon keeps its radius"
            );
        }
    }

    #[test]
    fn a_rounded_corner_is_resampled_without_moving_its_tangents() {
        // A 90° fillet of 0.5 mm sampled with the nine old corner steps,
        // between two straight edges of a 2 mm square.
        let mut ring = vec![
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(2_000_000), Nm::new(0)),
            Point::new(Nm::new(2_000_000), Nm::new(1_500_000)),
        ];
        let centre = (1_500_000.0_f64, 1_500_000.0_f64);
        let radius = 500_000.0_f64;
        for step in 1..=8 {
            let angle = std::f64::consts::FRAC_PI_2 * step as f64 / 8.0;
            ring.push(Point::new(
                Nm::new((centre.0 + radius * angle.cos()).round() as i64),
                Nm::new((centre.1 + radius * angle.sin()).round() as i64),
            ));
        }
        ring.push(Point::new(Nm::new(0), Nm::new(2_000_000)));
        let smoothed = smooth_ring(&ring).expect("the corner is a polygonised arc");
        assert!(smoothed.len() >= ring.len() + 20);
        assert!(smoothed.contains(&ring[2]));
        assert!(smoothed.contains(&ring[10]));
        assert!(smoothed.contains(&ring[11]));
        // Every new point sits on the fillet circle; the edges stay untouched.
        for point in &smoothed {
            if !ring.contains(point) {
                let distance =
                    (point.x.get() as f64 - centre.0).hypot(point.y.get() as f64 - centre.1);
                assert!((distance - radius).abs() < 500.0, "{point:?}");
            }
        }
    }

    #[test]
    fn a_coarse_arc_with_a_closing_chord_keeps_the_chord() {
        // Three quarters of a 1 mm circle, sampled coarsely, closed by a chord.
        let mut ring = Vec::new();
        for step in 0..25 {
            let angle = 0.75 * std::f64::consts::TAU * step as f64 / 24.0;
            ring.push(Point::new(
                Nm::new((1_000_000.0 * angle.cos()).round() as i64),
                Nm::new((1_000_000.0 * angle.sin()).round() as i64),
            ));
        }
        let smoothed = smooth_ring(&ring).expect("the arc is refined, the chord stays");
        assert!(smoothed.len() > ring.len());
        assert!(smoothed.contains(&ring[0]));
        assert!(smoothed.contains(&ring[24]));
        // The missing quarter-turn stays a single gap between boundary points.
        let (cx, cy, radius) = circle_lsq(&smoothed).expect("still on the circle");
        let angles = smoothed
            .iter()
            .map(|point| angle_of(*point, cx, cy))
            .collect::<Vec<_>>();
        let largest = (0..smoothed.len())
            .map(|index| angle_gap(angles[index], angles[(index + 1) % smoothed.len()]).abs())
            .fold(0.0_f64, f64::max);
        assert!(largest > std::f64::consts::FRAC_PI_2 - 0.1, "{largest}");
        assert!(radius > 999_000.0 && radius < 1_001_000.0);
    }

    #[test]
    fn simplify_ring_drops_sub_nanometre_collinear_points_and_duplicates() {
        let ring = vec![
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(0)),
            Point::new(Nm::new(2_000_000), Nm::new(0)),
            Point::new(Nm::new(2_000_000), Nm::new(1_000_000)),
            Point::new(Nm::new(1_000_000), Nm::new(1_000_005)),
            Point::new(Nm::new(0), Nm::new(1_000_000)),
            Point::new(Nm::new(0), Nm::new(0)),
        ];
        let simple = simplify_ring(&ring);
        assert_eq!(
            simple,
            vec![
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(2_000_000), Nm::new(0)),
                Point::new(Nm::new(2_000_000), Nm::new(1_000_000)),
                Point::new(Nm::new(1_000_000), Nm::new(1_000_005)),
                Point::new(Nm::new(0), Nm::new(1_000_000)),
            ]
        );
    }

    #[test]
    fn a_comb_of_right_angle_notches_is_not_turned_into_blobs() {
        // A KiCad mask opening with four rectangular fingers: consecutive
        // corners are four points on one circle, and smoothing them as an arc
        // rounded the whole comb into a blob.
        let ring = vec![
            Point::new(Nm::new(181_885_000), Nm::new(-73_634_500)),
            Point::new(Nm::new(182_292_500), Nm::new(-73_634_500)),
            Point::new(Nm::new(182_292_500), Nm::new(-74_144_500)),
            Point::new(Nm::new(182_547_500), Nm::new(-74_144_500)),
            Point::new(Nm::new(182_547_500), Nm::new(-73_634_500)),
            Point::new(Nm::new(182_952_500), Nm::new(-73_634_500)),
            Point::new(Nm::new(182_952_500), Nm::new(-74_144_500)),
            Point::new(Nm::new(183_207_500), Nm::new(-74_144_500)),
            Point::new(Nm::new(183_207_500), Nm::new(-73_634_500)),
            Point::new(Nm::new(183_612_500), Nm::new(-73_634_500)),
            Point::new(Nm::new(183_612_500), Nm::new(-74_144_500)),
            Point::new(Nm::new(183_867_500), Nm::new(-74_144_500)),
            Point::new(Nm::new(183_867_500), Nm::new(-73_634_500)),
            Point::new(Nm::new(184_275_000), Nm::new(-73_634_500)),
            Point::new(Nm::new(184_275_000), Nm::new(-74_394_500)),
            Point::new(Nm::new(184_197_500), Nm::new(-74_394_500)),
            Point::new(Nm::new(184_197_500), Nm::new(-75_869_500)),
            Point::new(Nm::new(181_962_500), Nm::new(-75_869_500)),
            Point::new(Nm::new(181_962_500), Nm::new(-74_394_500)),
            Point::new(Nm::new(181_885_000), Nm::new(-74_394_500)),
        ];
        assert!(smooth_ring(&ring).is_none());
    }

    #[test]
    fn a_long_edge_beside_a_tiny_corner_is_not_bent_into_an_arc() {
        // A 7.6 mm straight edge followed by a few 5–40 µm corner samples:
        // four points still touch a 26 mm circle, but smoothing that circle
        // would bulge the straight edge millimetres out of place.
        let ring = vec![
            Point::new(Nm::new(67_734_000), Nm::new(-54_355_000)),
            Point::new(Nm::new(67_734_000), Nm::new(-61_962_170)),
            Point::new(Nm::new(67_728_975), Nm::new(-61_997_114)),
            Point::new(Nm::new(67_686_827), Nm::new(-62_070_855)),
            Point::new(Nm::new(66_859_000), Nm::new(-62_104_000)),
            Point::new(Nm::new(66_859_000), Nm::new(-54_355_000)),
        ];
        assert!(smooth_ring(&ring).is_none());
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

    #[test]
    fn a_small_regular_polygon_is_not_turned_into_a_circle() {
        let octagon = regular(1_000_000.0, 8);
        assert!(smooth_ring(&octagon).is_none());
    }
}
