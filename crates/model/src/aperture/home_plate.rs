//! The home plate's five shaped edges and the rounded convex corners.
//!
//! Kept out of the parent module, which carries every other aperture family:
//! the body is always a rectangle and only the right edge changes with the
//! variant, so the plate reads as its own small piece of geometry.

use crate::board::CORNER_STEPS;
use crate::{HomePlateVariant, Nm, Point, Ring};

use super::{clean_ring, rotate_ring};

/// One of the reference's five home plates.
///
/// The body is a rectangle; the right edge carries the variant: a point
/// (`HomePlate`), a notch (`Invt`), a truncated point (`Flat`) or the rounded
/// versions of the first two. `cut` is how far the shaped edge reaches into the
/// body, and `HomePlateVariant::cut_limit` says how far each variant may go.
/// `corner_radius` rounds every convex vertex the finished ring can carry;
/// zero leaves them square, exactly as every plate was before the field existed.
pub(super) fn home_plate_ring(
    width: Nm,
    height: Nm,
    cut: Nm,
    corner_radius: Nm,
    variant: HomePlateVariant,
    degrees: f64,
) -> Ring {
    let width_nm = width.get().max(1);
    let height_nm = height.get().max(1);
    let left = -(width_nm / 2);
    let right = left + width_nm;
    let bottom = -(height_nm / 2);
    let top = bottom + height_nm;
    let legal_cut = variant.clamp_cut(cut, width, height);
    let cut = legal_cut.get();
    let radius = variant
        .clamp_corner_radius(corner_radius, width, height)
        .get();
    let ring = if cut == 0 {
        home_plate_box(left, right, bottom, top)
    } else {
        match variant {
            HomePlateVariant::Plain => home_plate_point(left, right, bottom, top, cut),
            HomePlateVariant::Inverted => home_plate_notch(left, right, bottom, top, cut),
            HomePlateVariant::Flat => home_plate_flat(left, right, bottom, top, cut),
            HomePlateVariant::Radius => home_plate_rounded(left, right, bottom, top, cut, false),
            HomePlateVariant::RadiusInverted => {
                home_plate_rounded(left, right, bottom, top, cut, true)
            }
        }
    };
    let rounded = round_corners(ring, radius);
    rotate_ring(clean_ring(rounded), degrees)
}

/// A convex vertex replaced by its tangent arc.
struct Corner {
    /// Points of the arc, both tangent ends included.
    arc: Vec<Point>,
    /// Distance from the vertex to either tangent point along its edge.
    tangent: f64,
}

/// Replaces every convex vertex whose two edges can carry `radius` by an arc.
///
/// Concave vertices keep their notch. A vertex stays sharp when either edge is
/// shorter than `2 * radius`, when the tangent offset would not fit before the
/// next vertex, or when two neighbouring arcs would meet on the same edge, so
/// the ring never deforms or crosses itself. `radius` is already clamped only
/// to half the shorter side; this pass decides what the geometry can take.
fn round_corners(ring: Ring, radius: i64) -> Ring {
    if radius <= 0 || ring.len() < 3 {
        return ring;
    }
    let count = ring.len();
    let mut corners: Vec<Option<Corner>> = (0..count)
        .map(|index| {
            let previous = ring[(index + count - 1) % count];
            let next = ring[(index + 1) % count];
            corner_at(previous, ring[index], next, radius)
                .filter(|corner| arc_stays_inside(&corner.arc, &ring, index))
        })
        .collect();
    for index in 0..count {
        let next = (index + 1) % count;
        let (Some(left), Some(right)) = (&corners[index], &corners[next]) else {
            continue;
        };
        let edge = distance(ring[index], ring[next]);
        // Equal tangents meet at one point; two arcs sharing a vertex would
        // leave a repeated point in a ring that must stay simple.
        if left.tangent + right.tangent >= edge {
            corners[index] = None;
            corners[next] = None;
        }
    }
    let mut rounded = Vec::with_capacity(count * CORNER_STEPS);
    for (index, corner) in corners.into_iter().enumerate() {
        match corner {
            Some(corner) => rounded.extend(corner.arc),
            None => rounded.push(ring[index]),
        }
    }
    rounded
}

/// The tangent arc at `vertex`, or `None` when the corner is concave or tight.
fn corner_at(previous: Point, vertex: Point, next: Point, radius: i64) -> Option<Corner> {
    let (ax, ay) = (delta(previous.x, vertex.x), delta(previous.y, vertex.y));
    let (bx, by) = (delta(vertex.x, next.x), delta(vertex.y, next.y));
    let in_length = ax.hypot(ay);
    let out_length = bx.hypot(by);
    if in_length == 0.0 || out_length == 0.0 {
        return None;
    }
    let cross = ax * by - ay * bx;
    if cross <= 0.0 {
        return None;
    }
    let diameter = 2.0 * radius as f64;
    if in_length < diameter || out_length < diameter {
        return None;
    }
    let ux = ax / in_length;
    let uy = ay / in_length;
    let wx = bx / out_length;
    let wy = by / out_length;
    let tangent = radius as f64 * (1.0 - ux * wx - uy * wy) / (cross / (in_length * out_length));
    if tangent >= in_length || tangent >= out_length {
        return None;
    }
    let vx = vertex.x.get() as f64;
    let vy = vertex.y.get() as f64;
    let start = (vx - ux * tangent, vy - uy * tangent);
    let end = (vx + wx * tangent, vy + wy * tangent);
    let centre = (start.0 - uy * radius as f64, start.1 + ux * radius as f64);
    let from = (start.1 - centre.1).atan2(start.0 - centre.0);
    let to = (end.1 - centre.1).atan2(end.0 - centre.0);
    let mut sweep = to - from;
    while sweep <= 0.0 {
        sweep += std::f64::consts::TAU;
    }
    let mut arc = Vec::with_capacity(CORNER_STEPS);
    for step in 0..CORNER_STEPS {
        arc.push(if step == 0 {
            point(start)
        } else if step + 1 == CORNER_STEPS {
            point(end)
        } else {
            let angle = from + sweep * step as f64 / (CORNER_STEPS - 1) as f64;
            point((
                centre.0 + radius as f64 * angle.cos(),
                centre.1 + radius as f64 * angle.sin(),
            ))
        });
    }
    Some(Corner { arc, tangent })
}

/// Whether every arc segment avoids the ring edges it does not replace.
///
/// The two edges at the rounded vertex are gone; an arc that reaches any other
/// edge would fold the plate over itself, as happens when the cut runs almost
/// to the opposite side.
fn arc_stays_inside(arc: &[Point], ring: &[Point], vertex: usize) -> bool {
    let count = ring.len();
    let incoming = (vertex + count - 1) % count;
    for pair in arc.windows(2) {
        for edge in 0..count {
            if edge == vertex || edge == incoming {
                continue;
            }
            let next = (edge + 1) % count;
            if segments_cross(pair[0], pair[1], ring[edge], ring[next]) {
                return false;
            }
        }
    }
    true
}

/// Two closed segments that touch or cross.
fn segments_cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let ab_c = turn(a, b, c);
    let ab_d = turn(a, b, d);
    let cd_a = turn(c, d, a);
    let cd_b = turn(c, d, b);
    if ab_c == 0 && between(a, b, c) {
        return true;
    }
    if ab_d == 0 && between(a, b, d) {
        return true;
    }
    if cd_a == 0 && between(c, d, a) {
        return true;
    }
    if cd_b == 0 && between(c, d, b) {
        return true;
    }
    (ab_c > 0) != (ab_d > 0) && (cd_a > 0) != (cd_b > 0)
}

/// The turn from `a` to `b` to `c`, positive when counter-clockwise.
fn turn(a: Point, b: Point, c: Point) -> i128 {
    (i128::from(b.x.get()) - i128::from(a.x.get()))
        * (i128::from(c.y.get()) - i128::from(a.y.get()))
        - (i128::from(b.y.get()) - i128::from(a.y.get()))
            * (i128::from(c.x.get()) - i128::from(a.x.get()))
}

/// Whether `point` lies in the box spanned by `a` and `b`.
fn between(a: Point, b: Point, point: Point) -> bool {
    point.x.get() >= a.x.get().min(b.x.get())
        && point.x.get() <= a.x.get().max(b.x.get())
        && point.y.get() >= a.y.get().min(b.y.get())
        && point.y.get() <= a.y.get().max(b.y.get())
}

/// One difference between two coordinates.
fn delta(from: Nm, to: Nm) -> f64 {
    (to.get() - from.get()) as f64
}

/// The distance between two points.
fn distance(a: Point, b: Point) -> f64 {
    delta(a.x, b.x).hypot(delta(a.y, b.y))
}

/// One rounded coordinate in nanometres.
fn point((x, y): (f64, f64)) -> Point {
    Point::new(Nm::new(x.round() as i64), Nm::new(y.round() as i64))
}

/// The plain rectangle every home plate starts from, counter-clockwise.
fn home_plate_box(left: i64, right: i64, bottom: i64, top: i64) -> Ring {
    vec![
        plate_point(left, bottom),
        plate_point(right, bottom),
        plate_point(right, top),
        plate_point(left, top),
    ]
}

/// A point on the right edge: both right corners are cut back by `cut`.
fn home_plate_point(left: i64, right: i64, bottom: i64, top: i64, cut: i64) -> Ring {
    let middle = (bottom + top) / 2;
    vec![
        plate_point(left, bottom),
        plate_point(right - cut, bottom),
        plate_point(right, middle),
        plate_point(right - cut, top),
        plate_point(left, top),
    ]
}

/// A notch in the right edge: the middle reaches `cut` into the body.
fn home_plate_notch(left: i64, right: i64, bottom: i64, top: i64, cut: i64) -> Ring {
    let middle = (bottom + top) / 2;
    vec![
        plate_point(left, bottom),
        plate_point(right, bottom),
        plate_point(right - cut, middle),
        plate_point(right, top),
        plate_point(left, top),
    ]
}

/// The point truncated by a flat edge of length `cut` on the right boundary.
fn home_plate_flat(left: i64, right: i64, bottom: i64, top: i64, cut: i64) -> Ring {
    let middle = (bottom + top) / 2;
    let half = cut / 2;
    vec![
        plate_point(left, bottom),
        plate_point(right - cut, bottom),
        plate_point(right, middle - half),
        plate_point(right, middle + half),
        plate_point(right - cut, top),
        plate_point(left, top),
    ]
}

/// A point or notch whose deepest point is a circular cap.
///
/// The cap radius is `min(cut, height) / 2`, centred on the centre line, so it
/// is tangent to the two slanted edges. A point puts the circle against the
/// right boundary and sweeps its right half, which is the right half of the
/// body at `cut = width`. A notch puts the circle at the cut depth and sweeps
/// its left half, so the ring is concave but never crosses itself.
fn home_plate_rounded(
    left: i64,
    right: i64,
    bottom: i64,
    top: i64,
    cut: i64,
    inverted: bool,
) -> Ring {
    let height = (top - bottom) as f64;
    let middle = (bottom + top) as f64 / 2.0;
    let radius = ((cut as f64).min(height) / 2.0).max(0.5);
    // The point reaches the right boundary; the notch reaches the cut depth.
    let centre = if inverted {
        (right as f64 - cut as f64 + radius, middle)
    } else {
        (right as f64 - radius, middle)
    };
    let body_x = if inverted { right } else { right - cut };
    let lower = tangent_towards(centre, radius, (body_x as f64, bottom as f64), !inverted);
    let upper = tangent_towards(centre, radius, (body_x as f64, top as f64), !inverted);
    let mut ring = vec![plate_point(left, bottom), plate_point(body_x, bottom)];
    if inverted {
        // The notch's deepest point is on the far side: sweep through -π.
        let far = -std::f64::consts::PI;
        ring.extend(arc_between(centre, radius, lower, far, 3));
        let mut tail = arc_between(centre, radius, far, upper - std::f64::consts::TAU, 3);
        tail.remove(0);
        ring.extend(tail);
        ring.push(plate_point(right, top));
    } else {
        // The tip's deepest point is the rightmost one: sweep through zero.
        ring.extend(arc_between(centre, radius, lower, 0.0, 3));
        let mut tail = arc_between(centre, radius, 0.0, upper, 3);
        tail.remove(0);
        ring.extend(tail);
        ring.push(plate_point(body_x, top));
    }
    ring.push(plate_point(left, top));
    ring
}

/// One point in nanometres.
fn plate_point(x: i64, y: i64) -> Point {
    Point::new(Nm::new(x), Nm::new(y))
}

/// The tangent from `from` to a circle, on the side towards or away from zero.
fn tangent_towards(centre: (f64, f64), radius: f64, from: (f64, f64), right_side: bool) -> f64 {
    let dx = from.0 - centre.0;
    let dy = from.1 - centre.1;
    let distance = (dx * dx + dy * dy).sqrt().max(radius + 1e-9);
    let heading = dy.atan2(dx);
    let spread = (radius / distance).clamp(-1.0, 1.0).acos();
    let (a, b) = (heading - spread, heading + spread);
    if (a.cos() > b.cos()) == right_side {
        a
    } else {
        b
    }
}

/// Sampled points of an arc, ends included.
fn arc_between(centre: (f64, f64), radius: f64, from: f64, to: f64, steps: usize) -> Vec<Point> {
    (0..=steps)
        .map(|step| {
            let angle = from + (to - from) * step as f64 / steps as f64;
            Point::new(
                Nm::new((centre.0 + radius * angle.cos()).round() as i64),
                Nm::new((centre.1 + radius * angle.sin()).round() as i64),
            )
        })
        .collect()
}
