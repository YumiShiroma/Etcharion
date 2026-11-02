//! Hatching for the placement preview.
//!
//! The pad that follows the cursor is drawn in the overlay pass, which takes
//! world-space segments. These are the segments of a hatch pattern clipped to
//! the aperture's rings by the even-odd rule, so a hole in the shape — a donut,
//! a thermal — stays empty.

/// Hatch lines inside `rings`, spaced `spacing` millimetres apart and running at
/// `angle` radians.
pub(crate) fn hatch(
    rings: &[Vec<[f32; 2]>],
    spacing: f32,
    angle: f32,
) -> Vec<([f32; 2], [f32; 2])> {
    let mut segments = Vec::new();
    if spacing <= 0.0 || rings.is_empty() {
        return segments;
    }
    let (sin, cos) = angle.sin_cos();
    // Rotate into "hatch space", where the lines are horizontal, hatch there,
    // and rotate the segments back.
    let rotated = rings
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|[x, y]| [x * cos + y * sin, -x * sin + y * cos])
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let mut min = f32::MAX;
    let mut max = f32::MIN;
    for ring in &rotated {
        for [_, y] in ring {
            min = min.min(*y);
            max = max.max(*y);
        }
    }
    if min > max {
        return segments;
    }
    let mut y = min + spacing * 0.5;
    while y < max {
        let mut crossings = Vec::new();
        for ring in &rotated {
            for pair in ring.windows(2) {
                let ([x1, y1], [x2, y2]) = (pair[0], pair[1]);
                if (y1 <= y) == (y2 <= y) {
                    continue;
                }
                let t = (y - y1) / (y2 - y1);
                crossings.push(x1 + t * (x2 - x1));
            }
            if let (Some(last), Some(first)) = (ring.last(), ring.first()) {
                let ([x1, y1], [x2, y2]) = (*last, *first);
                if (y1 <= y) != (y2 <= y) {
                    let t = (y - y1) / (y2 - y1);
                    crossings.push(x1 + t * (x2 - x1));
                }
            }
        }
        crossings.sort_by(f32::total_cmp);
        // Even-odd: inside between crossings 0-1, 2-3, and so on.
        for pair in crossings.as_chunks::<2>().0 {
            let back = |x: f32| [x * cos - y * sin, x * sin + y * cos];
            segments.push((back(pair[0]), back(pair[1])));
        }
        y += spacing;
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(size: f32) -> Vec<[f32; 2]> {
        vec![[0.0, 0.0], [size, 0.0], [size, size], [0.0, size]]
    }

    #[test]
    fn a_square_is_hatched_by_one_line_per_step() {
        let lines = hatch(&[square(10.0)], 2.0, 0.0);
        assert_eq!(lines.len(), 5, "10 mm at 2 mm steps");
        for (from, to) in &lines {
            assert!(
                ((to[0] - from[0]) - 10.0).abs() < 0.001,
                "each line spans the square"
            );
            assert_eq!(from[1], to[1], "horizontal hatch at angle zero");
        }
    }

    #[test]
    fn a_hole_stays_empty() {
        let mut hole = square(2.0);
        for [x, y] in &mut hole {
            *x += 4.0;
            *y += 4.0;
        }
        let lines = hatch(&[square(10.0), hole], 2.0, 0.0);
        assert_eq!(lines.len(), 6, "the middle row is split by the hole");
        let middle = lines
            .iter()
            .filter(|(from, _)| from[1] > 4.0 && from[1] < 6.0)
            .count();
        assert_eq!(middle, 2, "the row through the hole has two pieces");
    }

    #[test]
    fn a_rotation_turns_the_lines() {
        let lines = hatch(&[square(10.0)], 2.0, std::f32::consts::FRAC_PI_4);
        assert!(!lines.is_empty());
        for (from, to) in &lines {
            let dx = to[0] - from[0];
            let dy = to[1] - from[1];
            assert!((dx - dy).abs() < 0.01, "45 degrees means dx equals dy");
        }
    }

    #[test]
    fn nothing_is_hatched_without_rings_or_spacing() {
        assert!(hatch(&[], 2.0, 0.0).is_empty());
        assert!(hatch(&[square(10.0)], 0.0, 0.0).is_empty());
    }
}
