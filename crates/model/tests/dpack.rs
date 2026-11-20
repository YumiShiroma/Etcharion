#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! A D-pack pad's corners: the old square ring, the maximum radius, and every
//! legal pad size in between.

use etcharion_model::{ApertureShape, Deg, Nm, Point, Ring};

fn pack(
    width: i64,
    height: i64,
    gap: i64,
    columns: u32,
    rows: u32,
    corner: i64,
    rotation: f64,
) -> Vec<Ring> {
    ApertureShape::DPack {
        width: Nm::new(width),
        height: Nm::new(height),
        gap_x: Nm::new(gap),
        gap_y: Nm::new(gap),
        columns,
        rows,
        corner: Nm::new(corner),
        rotation: Deg::new(rotation),
    }
    .outline()
    .expect("a D-pack has an outline")
}

/// The ring the grid produced before the corner field existed.
fn square_pack(
    width: i64,
    height: i64,
    gap: i64,
    columns: u32,
    rows: u32,
    rotation: f64,
) -> Vec<Ring> {
    let columns = columns.max(1);
    let rows = rows.max(1);
    let step = width + gap;
    let mut rings = Vec::new();
    for column in 0..columns {
        for row in 0..rows {
            let centre_x = i64::from(column) * step - (i64::from(columns) - 1) * step / 2;
            let centre_y =
                i64::from(row) * (height + gap) - (i64::from(rows) - 1) * (height + gap) / 2;
            rings.push(rotate(
                vec![
                    Point::new(
                        Nm::new(centre_x - width / 2),
                        Nm::new(centre_y - height / 2),
                    ),
                    Point::new(
                        Nm::new(centre_x + width / 2),
                        Nm::new(centre_y - height / 2),
                    ),
                    Point::new(
                        Nm::new(centre_x + width / 2),
                        Nm::new(centre_y + height / 2),
                    ),
                    Point::new(
                        Nm::new(centre_x - width / 2),
                        Nm::new(centre_y + height / 2),
                    ),
                ],
                rotation,
            ));
        }
    }
    rings
}

fn rotate(ring: Ring, degrees: f64) -> Ring {
    if degrees == 0.0 {
        return ring;
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    ring.into_iter()
        .map(|point| {
            let x = point.x.get() as f64;
            let y = point.y.get() as f64;
            Point::new(
                Nm::new((x * cos - y * sin).round() as i64),
                Nm::new((x * sin + y * cos).round() as i64),
            )
        })
        .collect()
}

fn pads(width: i64, height: i64, gap: i64, columns: u32, rows: u32) -> Vec<(i64, i64)> {
    let columns = columns.max(1);
    let rows = rows.max(1);
    let step_x = width + gap;
    let step_y = height + gap;
    let mut centres = Vec::new();
    for column in 0..columns {
        for row in 0..rows {
            centres.push((
                i64::from(column) * step_x - (i64::from(columns) - 1) * step_x / 2,
                i64::from(row) * step_y - (i64::from(rows) - 1) * step_y / 2,
            ));
        }
    }
    centres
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

/// No non-adjacent edges of the ring touch or cross.
fn simple(ring: &[Point], label: &str) {
    let count = ring.len();
    for index in 0..count {
        let a = ring[index];
        let b = ring[(index + 1) % count];
        assert_ne!(a, b, "{label}: consecutive points repeat");
        for other in 0..count {
            let next = (other + 1) % count;
            if other == index || other == (index + 1) % count || next == index {
                continue;
            }
            assert!(
                !segments_cross(a, b, ring[other], ring[next]),
                "{label}: edge {index} crosses edge {other}"
            );
        }
    }
}

#[test]
fn a_zero_corner_is_todays_ring_exactly() {
    for (width, height, gap, columns, rows, rotation) in [
        (500_000, 400_000, 200_000, 3, 2, 0.0),
        (501_000, 399_000, 99_000, 2, 3, 90.0),
        (400_000, 300_000, 0, 1, 1, -45.0),
        (2_000_000, 1_000_000, 150_000, 4, 1, 37.5),
    ] {
        assert_eq!(
            pack(width, height, gap, columns, rows, 0, rotation),
            square_pack(width, height, gap, columns, rows, rotation),
            "{width}×{height} at {rotation}°"
        );
    }
}

#[test]
fn a_maximal_corner_lies_on_the_pad_corner_arcs() {
    let width = 2_000_000;
    let height = 1_000_000;
    let radius = 500_000;
    let rings = pack(width, height, 0, 1, 1, radius, 0.0);
    let ring = &rings[0];
    assert!(ring.len() > 4, "the corners are sampled, not squared off");
    // Half the height is the limit, so the two vertical corners meet on the
    // right and left midpoints and both arcs share one centre per side.
    let centres = [(radius, 0), (-radius, 0)];
    for point in ring {
        let nearest = centres
            .iter()
            .map(|(x, y)| {
                let dx = (point.x.get() - x) as f64;
                let dy = (point.y.get() - y) as f64;
                dx.hypot(dy)
            })
            .fold(f64::INFINITY, f64::min);
        assert!(
            (nearest - radius as f64).abs() <= 1.5,
            "{point:?} is {nearest} nm from a pad corner centre, not {radius}"
        );
    }
    for (x, y) in [
        (-width / 2, -height / 2),
        (width / 2, -height / 2),
        (width / 2, height / 2),
        (-width / 2, height / 2),
    ] {
        assert!(
            !ring
                .iter()
                .any(|point| point.x.get() == x && point.y.get() == y),
            "the square corner ({x}, {y}) is gone"
        );
    }
}

#[test]
fn the_corner_is_clamped_and_never_deforms_a_pad() {
    let width = Nm::new(400_000);
    let height = Nm::new(300_000);
    assert_eq!(
        ApertureShape::dpack_corner_limit(width, height).get(),
        150_000
    );
    assert_eq!(
        ApertureShape::clamp_dpack_corner(Nm::new(900_000), width, height).get(),
        150_000
    );
    assert_eq!(
        ApertureShape::clamp_dpack_corner(Nm::new(-5), width, height).get(),
        0
    );
    // An over-limit corner is the legal corner, not a bigger one.
    assert_eq!(
        pack(400_000, 300_000, 50_000, 2, 2, 900_000, 0.0),
        pack(400_000, 300_000, 50_000, 2, 2, 150_000, 0.0)
    );
    // A pad with no room stays sharp.
    for (width, height) in [(0, 400_000), (400_000, 0), (1, 1)] {
        assert_eq!(
            ApertureShape::dpack_corner_limit(Nm::new(width), Nm::new(height)).get(),
            0
        );
        assert_eq!(
            pack(width, height, 10_000, 1, 1, 50_000, 0.0),
            pack(width, height, 10_000, 1, 1, 0, 0.0),
        );
    }
}

#[test]
fn every_legal_pad_and_corner_keeps_a_simple_ccw_ring() {
    let sizes = [
        (400_000, 300_000),
        (600_000, 600_000),
        (700_000, 250_000),
        (2_000_000, 1_000_000),
        (999_999, 500_001),
    ];
    for (width, height) in sizes {
        let limit = width.min(height) / 2;
        for corner in [0, limit / 4, limit] {
            for gap in [0, 50_000, 200_000] {
                for (columns, rows) in [(1, 1), (3, 2)] {
                    for rotation in [0.0, 90.0, -45.0] {
                        check_pack(width, height, gap, columns, rows, corner, rotation);
                    }
                }
            }
        }
    }
}

/// One pack from the sweep: every pad simple, counter-clockwise and in its box.
fn check_pack(
    width: i64,
    height: i64,
    gap: i64,
    columns: u32,
    rows: u32,
    corner: i64,
    rotation: f64,
) {
    let rings = pack(width, height, gap, columns, rows, corner, rotation);
    let centres = pads(width, height, gap, columns, rows);
    assert_eq!(rings.len(), centres.len());
    let label = format!("{width}×{height} gap {gap} corner {corner} at {rotation}°");
    let (sin, cos) = (-rotation).to_radians().sin_cos();
    for (ring, (centre_x, centre_y)) in rings.iter().zip(&centres) {
        assert!(area(ring) > 0, "{label}: a pad is not counter-clockwise");
        simple(ring, &label);
        check_pad_box(ring, width, height, *centre_x, *centre_y, sin, cos, &label);
    }
}

/// Every point inside the pad's own box once the rotation is turned back.
#[allow(clippy::too_many_arguments)]
fn check_pad_box(
    ring: &[Point],
    width: i64,
    height: i64,
    centre_x: i64,
    centre_y: i64,
    sin: f64,
    cos: f64,
    label: &str,
) {
    for point in ring {
        let x = point.x.get() as f64;
        let y = point.y.get() as f64;
        let (own_x, own_y) = (x * cos - y * sin, x * sin + y * cos);
        let dx = own_x - centre_x as f64;
        let dy = own_y - centre_y as f64;
        assert!(
            dx.abs() <= width as f64 / 2.0 + 2.0 && dy.abs() <= height as f64 / 2.0 + 2.0,
            "{label}: {point:?} is outside its pad"
        );
    }
}
