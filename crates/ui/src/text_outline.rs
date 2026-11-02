//! Text as filled contours, for the Add text tool.
//!
//! Glyph outlines come from the font files egui already ships — the same two
//! faces the interface draws with — so a project made here needs no font on the
//! machine that opens it. Each glyph contributes its outer contours and their
//! holes, in nanometres, y up, with the baseline at zero; the caller moves them
//! onto the layer.

use ab_glyph::Font;
use etcharion_model::{Nm, Point};
use std::sync::OnceLock;

/// Which bundled face a text uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Face {
    /// The proportional interface face (Ubuntu Light).
    #[default]
    Proportional,
    /// The monospace face (Hack), for codes and part numbers.
    Monospace,
}

static PROPORTIONAL: OnceLock<Vec<u8>> = OnceLock::new();
static MONOSPACE: OnceLock<Vec<u8>> = OnceLock::new();

/// The bytes of a bundled face, read from egui's own font table.
pub(crate) fn face_bytes(face: Face) -> &'static [u8] {
    let cell = match face {
        Face::Proportional => &PROPORTIONAL,
        Face::Monospace => &MONOSPACE,
    };
    cell.get_or_init(|| {
        let name = match face {
            Face::Proportional => "Ubuntu-Light",
            Face::Monospace => "Hack",
        };
        eframe::egui::FontDefinitions::default()
            .font_data
            .get(name)
            .map(|data| data.font.to_vec())
            .unwrap_or_default()
    })
}

/// One filled shape of the text: an outer ring and its holes, in nanometres.
pub(crate) type GlyphShape = (Vec<Point>, Vec<Vec<Point>>);

/// The filled contours of `text`, y up, baseline at zero and the pen at zero.
///
/// Bold widens the strokes by drawing the outline twice with a small offset,
/// because the bundled faces carry no bold weight; italic is a shear, which is
/// what an oblique face is.
pub(crate) fn text_rings(
    text: &str,
    face: Face,
    size_mm: f32,
    bold: bool,
    italic: bool,
) -> Vec<GlyphShape> {
    let size_nm = (f64::from(size_mm) * 1e6).clamp(1.0, 1.0e9) as f32;
    let Ok(font) = ab_glyph::FontRef::try_from_slice(face_bytes(face)) else {
        return Vec::new();
    };
    let units = font.units_per_em().unwrap_or(1000.0);
    let factor = size_nm / units;
    let mut shapes = Vec::new();
    let mut pen = 0.0_f32;
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        if let Some(outline) = font.outline(id) {
            let contours = flatten(&outline.curves)
                .into_iter()
                .map(|ring| {
                    // Font units to nanometres, already y up, and slanted when
                    // the face has no italic of its own.
                    ring.into_iter()
                        .map(|[x, y]| {
                            let x = x * factor;
                            let y = y * factor;
                            let x = if italic { x + y * 0.2 } else { x };
                            [x + pen, y]
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let offset = if bold { size_nm * 0.035 } else { 0.0 };
            push_group(&mut shapes, &contours, 0.0);
            if bold {
                push_group(&mut shapes, &contours, offset);
            }
        }
        pen += font.h_advance_unscaled(id) * factor;
    }
    shapes
}

/// Groups contours into shapes with holes and converts them to nanometres.
fn push_group(shapes: &mut Vec<GlyphShape>, contours: &[Vec<[f32; 2]>], dx: f32) {
    let areas = contours
        .iter()
        .map(|ring| signed_area(ring))
        .collect::<Vec<_>>();
    for (index, ring) in contours.iter().enumerate() {
        if ring.len() < 3 {
            continue;
        }
        // A contour inside another one with a larger area is its hole.
        let mut hole_of = None;
        let mut smallest = f32::MAX;
        for (other, candidate) in contours.iter().enumerate() {
            if other == index || areas[other].abs() <= areas[index].abs() {
                continue;
            }
            if inside(ring[0], candidate) && areas[other].abs() < smallest {
                smallest = areas[other].abs();
                hole_of = Some(other);
            }
        }
        if hole_of.is_some() {
            continue;
        }
        let mut holes = Vec::new();
        for (other, candidate) in contours.iter().enumerate() {
            if other != index
                && areas[other].abs() < areas[index].abs()
                && inside(candidate[0], ring)
            {
                holes.push(ring_points(candidate, dx, true));
            }
        }
        // Regions keep their outer ring counter-clockwise and holes clockwise.
        shapes.push((ring_points(ring, dx, false), holes));
    }
}

/// One contour as model points; `clockwise` flips the winding when needed.
fn ring_points(ring: &[[f32; 2]], dx: f32, clockwise: bool) -> Vec<Point> {
    // Outer rings go counter-clockwise (positive area), holes clockwise.
    let reverse = (signed_area(ring) > 0.0) == clockwise;
    let mut ordered = if reverse {
        ring.iter().rev().copied().collect::<Vec<_>>()
    } else {
        ring.to_vec()
    };
    ordered.iter_mut().for_each(|point| point[0] += dx);
    ordered
        .into_iter()
        .map(|[x, y]| Point::new(Nm::new(x.round() as i64), Nm::new(y.round() as i64)))
        .collect()
}

/// Signed area; positive for a counter-clockwise ring in a y-up space.
fn signed_area(ring: &[[f32; 2]]) -> f32 {
    let mut sum = 0.0;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum * 0.5
}

/// Whether a point lies inside a ring, by the even-odd rule.
fn inside(point: [f32; 2], ring: &[[f32; 2]]) -> bool {
    let mut inside = false;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        if (a[1] > point[1]) != (b[1] > point[1]) {
            let x = a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if point[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Chains the font's curves into closed contours, sampling the curved ones.
fn flatten(curves: &[ab_glyph::OutlineCurve]) -> Vec<Vec<[f32; 2]>> {
    const STEPS: usize = 8;
    let mut contours: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut current: Vec<[f32; 2]> = Vec::new();
    let same = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01;
    for curve in curves {
        let (start, rest) = match *curve {
            ab_glyph::OutlineCurve::Line(from, to) => (from, vec![to]),
            ab_glyph::OutlineCurve::Quad(from, control, to) => {
                let mut points = Vec::with_capacity(STEPS);
                for step in 1..=STEPS {
                    let t = step as f32 / STEPS as f32;
                    let u = 1.0 - t;
                    points.push(ab_glyph::point(
                        u * u * from.x + 2.0 * u * t * control.x + t * t * to.x,
                        u * u * from.y + 2.0 * u * t * control.y + t * t * to.y,
                    ));
                }
                (from, points)
            }
            ab_glyph::OutlineCurve::Cubic(from, c1, c2, to) => {
                let mut points = Vec::with_capacity(STEPS);
                for step in 1..=STEPS {
                    let t = step as f32 / STEPS as f32;
                    let u = 1.0 - t;
                    points.push(ab_glyph::point(
                        u * u * u * from.x
                            + 3.0 * u * u * t * c1.x
                            + 3.0 * u * t * t * c2.x
                            + t * t * t * to.x,
                        u * u * u * from.y
                            + 3.0 * u * u * t * c1.y
                            + 3.0 * u * t * t * c2.y
                            + t * t * t * to.y,
                    ));
                }
                (from, points)
            }
        };
        let start = [start.x, start.y];
        if let Some(last) = current.last()
            && !same(*last, start)
        {
            if current.len() >= 3 {
                contours.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
        }
        if current.is_empty() {
            current.push(start);
        }
        for point in rest {
            current.push([point.x, point.y]);
        }
    }
    if current.len() >= 3 {
        contours.push(current);
    }
    contours
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(shapes: &[GlyphShape]) -> ((i64, i64), (i64, i64)) {
        let mut low = (i64::MAX, i64::MAX);
        let mut high = (i64::MIN, i64::MIN);
        for (outer, holes) in shapes {
            for point in outer.iter().chain(holes.iter().flatten()) {
                low.0 = low.0.min(point.x.get());
                low.1 = low.1.min(point.y.get());
                high.0 = high.0.max(point.x.get());
                high.1 = high.1.max(point.y.get());
            }
        }
        (low, high)
    }

    #[test]
    fn an_h_is_one_shape_without_holes() {
        let shapes = text_rings("H", Face::Proportional, 2.0, false, false);
        assert_eq!(shapes.len(), 1);
        assert!(shapes[0].1.is_empty(), "H has no counter");
        let (low, high) = bounds(&shapes);
        assert!(
            low.1 >= 0,
            "the baseline is zero and the text rises from it"
        );
        assert!(high.1 > 1_000_000, "a 2 mm H is taller than a millimetre");
    }

    #[test]
    fn an_o_keeps_its_counter_as_a_hole() {
        let shapes = text_rings("o", Face::Proportional, 2.0, false, false);
        assert_eq!(shapes.len(), 1, "one outer ring");
        assert_eq!(shapes[0].1.len(), 1, "and one hole");
    }

    #[test]
    fn a_space_has_no_shapes_and_advances_the_pen() {
        assert!(text_rings(" ", Face::Proportional, 2.0, false, false).is_empty());
        let words = text_rings("a a", Face::Proportional, 2.0, false, false);
        let tight = text_rings("aa", Face::Proportional, 2.0, false, false);
        assert!(words.len() >= 2);
        let (word_low, word_high) = bounds(&words);
        let (tight_low, tight_high) = bounds(&tight);
        assert!(word_high.0 - word_low.0 > tight_high.0 - tight_low.0);
    }

    #[test]
    fn the_size_scales_the_outline() {
        let small = text_rings("E", Face::Proportional, 1.0, false, false);
        let large = text_rings("E", Face::Proportional, 2.0, false, false);
        let (_, small_high) = bounds(&small);
        let (small_low, _) = bounds(&small);
        let (_, large_high) = bounds(&large);
        let (large_low, _) = bounds(&large);
        let small_height = small_high.1 - small_low.1;
        let large_height = large_high.1 - large_low.1;
        assert!(
            (large_height as f32 / small_height as f32 - 2.0).abs() < 0.05,
            "twice the size, twice the height"
        );
    }

    #[test]
    fn italic_leans_the_top_to_the_right() {
        let upright = text_rings("I", Face::Proportional, 4.0, false, false);
        let italic = text_rings("I", Face::Proportional, 4.0, false, true);
        let top = |shapes: &[GlyphShape]| {
            let mut best = (i64::MIN, 0);
            for (outer, _) in shapes {
                for point in outer {
                    if point.y.get() > best.1 {
                        best = (point.x.get(), point.y.get());
                    }
                }
            }
            best.0
        };
        assert!(
            top(&italic) > top(&upright),
            "the italic top sits further right"
        );
    }

    #[test]
    fn bold_draws_more_than_one_copy() {
        let plain = text_rings("L", Face::Proportional, 2.0, false, false);
        let bold = text_rings("L", Face::Proportional, 2.0, true, false);
        assert!(bold.len() > plain.len(), "bold is the outline drawn twice");
    }

    #[test]
    fn the_bundled_faces_are_present() {
        assert!(!face_bytes(Face::Proportional).is_empty());
        assert!(!face_bytes(Face::Monospace).is_empty());
    }
}
