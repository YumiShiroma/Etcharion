//! The home plate's five shaped edges and the rounded outer corners.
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
/// `corner_radius` rounds the two corners of the outer edge, opposite the cut;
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
        .clamp_corner_radius(corner_radius, width, height, legal_cut)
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
    let rounded = round_outer_corners(ring, left, bottom, top, radius);
    rotate_ring(clean_ring(rounded), degrees)
}

/// Samples a quarter circle at an outer corner, both ends included.
///
/// The point count is `CORNER_STEPS`, the same constant ADR 0004 freezes for a
/// rounded rectangle, so a home plate's corners sample like every other ring.
fn corner_arc(centre_x: i64, centre_y: i64, radius: i64, start_degrees: f64) -> Vec<Point> {
    let radius = radius as f64;
    (0..CORNER_STEPS)
        .map(|step| {
            let angle =
                (start_degrees + 90.0 * step as f64 / (CORNER_STEPS - 1) as f64).to_radians();
            Point::new(
                Nm::new((centre_x as f64 + radius * angle.cos()).round() as i64),
                Nm::new((centre_y as f64 + radius * angle.sin()).round() as i64),
            )
        })
        .collect()
}

/// Replaces the two left corners of a home plate with sampled arcs.
///
/// `radius` is already clamped: `2 * radius <= width - cut` keeps each corner
/// clear of the cut and `2 * radius <= height` keeps the two corners apart, so
/// the arcs cannot touch anything but their own straight edges.
fn round_outer_corners(ring: Ring, left: i64, bottom: i64, top: i64, radius: i64) -> Ring {
    if radius <= 0 || ring.len() < 3 {
        return ring;
    }
    let mut rounded = corner_arc(left + radius, bottom + radius, radius, 180.0);
    rounded.extend_from_slice(&ring[1..ring.len() - 1]);
    rounded.extend(corner_arc(left + radius, top - radius, radius, 90.0));
    rounded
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
