#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! The home plate's five right edges: one box, one shape each, every cut depth.

use etcharion_model::{ApertureShape, Deg, HomePlateVariant as V, Nm, Point};

const WIDTH: i64 = 2_000_000;
const HEIGHT: i64 = 1_000_000;
const HALF_WIDTH: i64 = WIDTH / 2;
const HALF_HEIGHT: i64 = HEIGHT / 2;
const MIDDLE: i64 = 300_000;
const VARIANTS: [V; 5] = [V::Plain, V::Inverted, V::Flat, V::Radius, V::RadiusInverted];

fn plate_with(
    width: i64,
    height: i64,
    variant: V,
    cut: i64,
    corner_radius: i64,
    rotation: f64,
) -> Vec<Point> {
    ApertureShape::HomePlate {
        width: Nm::new(width),
        height: Nm::new(height),
        cut: Nm::new(cut),
        corner_radius: Nm::new(corner_radius),
        rotation: Deg::new(rotation),
        variant,
    }
    .outline()
    .expect("a home plate has an outline")
    .into_iter()
    .next()
    .expect("the outline is one ring")
}

fn plate_sized(width: i64, height: i64, variant: V, cut: i64, rotation: f64) -> Vec<Point> {
    plate_with(width, height, variant, cut, 0, rotation)
}

fn plate(variant: V, cut: i64, rotation: f64) -> Vec<Point> {
    plate_sized(WIDTH, HEIGHT, variant, cut, rotation)
}

fn has(ring: &[Point], x: i64, y: i64) -> bool {
    ring.iter()
        .any(|point| point.x.get() == x && point.y.get() == y)
}

fn bounds(ring: &[Point]) -> (i64, i64) {
    let mut min_x = i64::MAX;
    let mut min_y = i64::MAX;
    let mut max_x = i64::MIN;
    let mut max_y = i64::MIN;
    for point in ring {
        min_x = min_x.min(point.x.get());
        min_y = min_y.min(point.y.get());
        max_x = max_x.max(point.x.get());
        max_y = max_y.max(point.y.get());
    }
    (max_x - min_x, max_y - min_y)
}

/// Every point inside the plate's nominal box.
fn inside(ring: &[Point], width: i64, height: i64) {
    let (half_width, half_height) = (width / 2, height / 2);
    for point in ring {
        assert!(
            point.x.get() >= -half_width
                && point.x.get() <= half_width
                && point.y.get() >= -half_height
                && point.y.get() <= half_height,
            "{point:?} is outside {width}×{height}"
        );
    }
}

/// Every point inside the plate's own box, whatever the turn.
///
/// The ring is turned back rather than compared with an axis-aligned box, so a
/// diagonal rotation is checked in the frame the width and height belong to.
fn check_box(ring: &[Point], width: i64, height: i64, rotation: f64, radius: i64) {
    let (sin, cos) = (-rotation).to_radians().sin_cos();
    for point in ring {
        let (x, y) = (point.x.get() as f64, point.y.get() as f64);
        let (own_x, own_y) = (x * cos - y * sin, x * sin + y * cos);
        assert!(
            own_x.abs() <= width as f64 / 2.0 + 2.0 && own_y.abs() <= height as f64 / 2.0 + 2.0,
            "{point:?} is outside {width}×{height} at rotation {rotation}"
        );
    }
    // The nails of an axis-aligned box are exact; a diagonal one is not.
    let expected = match rotation {
        0.0 => Some((width, height)),
        90.0 | -90.0 => Some((height, width)),
        _ => None,
    };
    if radius == 0
        && let Some(expected) = expected
    {
        assert_eq!(bounds(ring), expected, "at rotation {rotation}");
    }
}

fn area(ring: &[Point]) -> i128 {
    let mut sum = 0i128;
    for index in 0..ring.len() {
        let current = ring[index];
        let next = ring[(index + 1) % ring.len()];
        sum += i128::from(current.x.get()) * i128::from(next.y.get())
            - i128::from(next.x.get()) * i128::from(current.y.get());
    }
    sum
}

fn turn(a: Point, b: Point, c: Point) -> i128 {
    (i128::from(b.x.get()) - i128::from(a.x.get()))
        * (i128::from(c.y.get()) - i128::from(a.y.get()))
        - (i128::from(b.y.get()) - i128::from(a.y.get()))
            * (i128::from(c.x.get()) - i128::from(a.x.get()))
}

fn between(a: Point, b: Point, point: Point) -> bool {
    point.x.get() >= a.x.get().min(b.x.get())
        && point.x.get() <= a.x.get().max(b.x.get())
        && point.y.get() >= a.y.get().min(b.y.get())
        && point.y.get() <= a.y.get().max(b.y.get())
}

fn crosses(a: Point, b: Point, c: Point, d: Point) -> bool {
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

/// A simple polygon: no repeated vertex, no edge touching another but its
/// neighbours, and a counter-clockwise turn.
fn simple(ring: &[Point]) {
    let count = ring.len();
    assert!(count >= 3, "a ring needs three points, got {count}");
    for left in 0..count {
        for right in left + 1..count {
            assert_ne!(ring[left], ring[right], "vertex {left} repeats {right}");
        }
    }
    for left in 0..count {
        let a = ring[left];
        let b = ring[(left + 1) % count];
        for right in left + 1..count {
            let adjacent = right == left + 1 || (left == 0 && right == count - 1);
            if adjacent {
                continue;
            }
            let c = ring[right];
            let d = ring[(right + 1) % count];
            assert!(!crosses(a, b, c, d), "edge {left} crosses edge {right}");
        }
    }
    assert!(area(ring) > 0, "the ring is clockwise");
}

#[test]
fn every_variant_is_the_plain_rectangle_at_a_zero_cut() {
    let rectangle = vec![
        Point::new(Nm::new(-HALF_WIDTH), Nm::new(-HALF_HEIGHT)),
        Point::new(Nm::new(HALF_WIDTH), Nm::new(-HALF_HEIGHT)),
        Point::new(Nm::new(HALF_WIDTH), Nm::new(HALF_HEIGHT)),
        Point::new(Nm::new(-HALF_WIDTH), Nm::new(HALF_HEIGHT)),
    ];
    for variant in VARIANTS {
        assert_eq!(plate(variant, 0, 0.0), rectangle, "{variant:?}");
    }
}

#[test]
fn every_variant_keeps_the_box_and_a_simple_ring() {
    for variant in VARIANTS {
        let limit = variant.cut_limit(Nm::new(WIDTH), Nm::new(HEIGHT)).get();
        for cut in [0, limit / 2, limit] {
            let ring = plate(variant, cut, 0.0);
            assert_eq!(bounds(&ring), (WIDTH, HEIGHT), "{variant:?} cut {cut}");
            simple(&ring);
        }
    }
}

#[test]
fn a_point_goes_deeper_than_half_the_short_side() {
    let ring = plate(V::Plain, 800_000, 0.0);
    assert!(has(&ring, HALF_WIDTH, 0), "the point is on the right edge");
    assert!(
        has(&ring, HALF_WIDTH - 800_000, -HALF_HEIGHT),
        "the cut reaches 0.8 mm into the plate"
    );
    assert_eq!(bounds(&ring), (WIDTH, HEIGHT));
    simple(&ring);
}

#[test]
fn each_variant_puts_its_deepest_point_where_the_cut_says() {
    let point = plate(V::Plain, MIDDLE, 0.0);
    assert!(has(&point, HALF_WIDTH, 0));

    let notch = plate(V::Inverted, MIDDLE, 0.0);
    assert!(has(&notch, HALF_WIDTH - MIDDLE, 0));

    let flat = plate(V::Flat, MIDDLE, 0.0);
    assert!(has(&flat, HALF_WIDTH, -MIDDLE / 2));
    assert!(has(&flat, HALF_WIDTH, MIDDLE / 2));
    assert!(
        flat.iter().all(|point| point.x.get() <= HALF_WIDTH),
        "the flat stays on the boundary"
    );

    let round = plate(V::Radius, MIDDLE, 0.0);
    assert!(has(&round, HALF_WIDTH, 0));

    let round_notch = plate(V::RadiusInverted, MIDDLE, 0.0);
    assert!(has(&round_notch, HALF_WIDTH - MIDDLE, 0));
}

#[test]
fn the_limits_are_measured_against_the_body() {
    let width = Nm::new(WIDTH);
    let height = Nm::new(HEIGHT);
    assert_eq!(V::Plain.cut_limit(width, height).get(), WIDTH);
    assert_eq!(V::Radius.cut_limit(width, height).get(), WIDTH);
    assert_eq!(V::Flat.cut_limit(width, height).get(), HEIGHT);
    assert_eq!(V::Inverted.cut_limit(width, height).get(), WIDTH - 1);
    assert_eq!(V::RadiusInverted.cut_limit(width, height).get(), HEIGHT - 1);
    assert_eq!(plate(V::Plain, WIDTH * 2, 0.0), plate(V::Plain, WIDTH, 0.0));
    assert_eq!(
        V::Plain.clamp_cut(Nm::new(WIDTH * 2), width, height).get(),
        WIDTH
    );
    assert_eq!(
        V::RadiusInverted
            .clamp_cut(Nm::new(WIDTH * 2), width, height)
            .get(),
        HEIGHT - 1
    );
}

#[test]
fn every_variant_is_simple_over_the_cut_and_corner_sweep() {
    // The third size is wider than it is tall, so its field limit comes from
    // the height; geometry still decides per vertex whether the arc fits.
    for (width, height) in [
        (1_000_000, 1_000_000),
        (850_000, 950_000),
        (1_200_000, 400_000),
    ] {
        let size = (Nm::new(width), Nm::new(height));
        for variant in VARIANTS {
            for cut in [0, 1, width / 4, width / 2, width - 1, width] {
                let corner = variant.corner_limit(size.0, size.1).get();
                for radius in [0, corner / 8, corner / 2, corner] {
                    // Negative turns reach the direction the field allows but
                    // the earlier sweep never tried: -90 swaps the sides and
                    // -45 puts a tangent arc across a diagonal.
                    for rotation in [0.0, 90.0, -45.0, -90.0] {
                        let ring = plate_with(width, height, variant, cut, radius, rotation);
                        check_box(&ring, width, height, rotation, radius);
                        simple(&ring);
                    }
                }
            }
        }
    }
}

#[test]
fn a_rounded_corner_keeps_every_sample_at_the_radius() {
    let width = 2_000_000;
    let height = 1_000_000;
    let cut = 400_000;
    let radius = 300_000;
    let ring = plate_with(width, height, V::Plain, cut, radius, 0.0);
    let left = -width / 2;
    let bottom = -height / 2;
    // Both corner circles are tangent to the bottom, top and outer edges, so
    // their sampled ends are exactly one radius from the centre.
    for (centre_x, centre_y) in [
        (left + radius, bottom + radius),
        (left + radius, -bottom - radius),
    ] {
        let hits = ring
            .iter()
            .filter(|point| {
                let dx = i128::from(point.x.get()) - i128::from(centre_x);
                let dy = i128::from(point.y.get()) - i128::from(centre_y);
                dx * dx + dy * dy == i128::from(radius) * i128::from(radius)
            })
            .count();
        assert!(
            hits >= 2,
            "a corner arc has points {radius} nm from ({centre_x}, {centre_y})"
        );
    }
    assert!(
        !has(&ring, left, bottom),
        "the square corner is gone from the ring"
    );
    simple(&ring);
}

#[test]
fn a_zero_radius_is_todays_ring_exactly() {
    let expected = vec![
        Point::new(Nm::new(-HALF_WIDTH), Nm::new(-HALF_HEIGHT)),
        Point::new(Nm::new(HALF_WIDTH - MIDDLE), Nm::new(-HALF_HEIGHT)),
        Point::new(Nm::new(HALF_WIDTH), Nm::new(0)),
        Point::new(Nm::new(HALF_WIDTH - MIDDLE), Nm::new(HALF_HEIGHT)),
        Point::new(Nm::new(-HALF_WIDTH), Nm::new(HALF_HEIGHT)),
    ];
    assert_eq!(
        plate_with(WIDTH, HEIGHT, V::Plain, MIDDLE, 0, 0.0),
        expected
    );
    for variant in VARIANTS {
        let limit = variant.cut_limit(Nm::new(WIDTH), Nm::new(HEIGHT)).get();
        for cut in [0, limit / 2, limit] {
            assert_eq!(
                plate_with(WIDTH, HEIGHT, variant, cut, 0, 0.0),
                plate_sized(WIDTH, HEIGHT, variant, cut, 0.0),
                "{variant:?} cut {cut}"
            );
        }
    }
}

#[test]
fn the_corner_limit_is_half_the_shorter_side_for_every_variant() {
    let width = Nm::new(WIDTH);
    let height = Nm::new(HEIGHT);
    for variant in VARIANTS {
        assert_eq!(variant.corner_limit(width, height).get(), HEIGHT / 2);
        assert_eq!(variant.corner_limit(height, width).get(), HEIGHT / 2);
        assert_eq!(
            variant
                .clamp_corner_radius(Nm::new(900_000), width, height)
                .get(),
            HEIGHT / 2
        );
        assert_eq!(
            variant
                .clamp_corner_radius(Nm::new(-5), width, height)
                .get(),
            0
        );
    }
}

#[test]
fn a_radius_inverted_plate_rounds_all_four_vertices() {
    let width = 700_000;
    let height = 800_000;
    let cut = 220_000;
    let radius = 170_000;
    let ring = plate_with(width, height, V::RadiusInverted, cut, radius, 0.0);
    let left = -width / 2;
    let right = width / 2;
    let bottom = -height / 2;
    let top = height / 2;
    let corners = [(left, bottom), (right, bottom), (right, top), (left, top)];
    let rounded = corners.iter().filter(|(x, y)| !has(&ring, *x, *y)).count();
    assert_eq!(rounded, 4, "every convex rectangle corner rounds");
    // The two square corners opposite the notch have a quarter arc centred one
    // radius inside the box; the two beside the notch keep their own tangents.
    for (centre_x, centre_y) in [
        (left + radius, bottom + radius),
        (left + radius, top - radius),
    ] {
        let hits = ring
            .iter()
            .filter(|point| {
                let dx = i128::from(point.x.get()) - i128::from(centre_x);
                let dy = i128::from(point.y.get()) - i128::from(centre_y);
                dx * dx + dy * dy == i128::from(radius) * i128::from(radius)
            })
            .count();
        assert!(hits >= 2, "corner at ({centre_x}, {centre_y}) has an arc");
    }
    inside(&ring, width, height);
    simple(&ring);
}

/// The exact preview that showed a stray edge: a rounded inverted notch at
/// 0.75 × 0.65 mm, cut 0.26 mm, corner 0.176 mm, turned a quarter clockwise.
#[test]
fn a_rotated_radius_inverted_plate_stays_inside_its_own_box() {
    let (width, height) = (750_000, 650_000);
    let rotation = -90.0;
    let ring = plate_with(width, height, V::RadiusInverted, 260_000, 176_000, rotation);
    let (sin, cos) = (-rotation).to_radians().sin_cos();
    for point in &ring {
        let (x, y) = (point.x.get() as f64, point.y.get() as f64);
        let (own_x, own_y) = (x * cos - y * sin, x * sin + y * cos);
        assert!(
            own_x.abs() <= width as f64 / 2.0 + 2.0 && own_y.abs() <= height as f64 / 2.0 + 2.0,
            "{point:?} is outside {width}×{height} once turned back"
        );
    }
    // A jump across the body would be longer than the plate's diagonal.
    let diagonal = ((width * width + height * height) as f64).sqrt();
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        assert_ne!(a, b, "edge {index} repeats a point");
        let length = (((b.x.get() - a.x.get()) as f64).powi(2)
            + ((b.y.get() - a.y.get()) as f64).powi(2))
        .sqrt();
        assert!(
            length <= diagonal,
            "edge {index} is {length} nm, longer than the {diagonal} nm diagonal"
        );
    }
    simple(&ring);
}

#[test]
fn a_quarter_turn_turns_the_whole_ring() {
    for variant in VARIANTS {
        let ring = plate(variant, MIDDLE, 0.0);
        let turned = plate(variant, MIDDLE, 90.0);
        let expected = ring
            .iter()
            .map(|point| Point::new(Nm::new(-point.y.get()), Nm::new(point.x.get())))
            .collect::<Vec<_>>();
        assert_eq!(turned, expected, "{variant:?}");
    }
}
