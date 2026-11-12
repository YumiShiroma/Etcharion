//! Drawing a P-CAD string with the model's stroke font.
//!
//! A P-CAD text record names a style, and the style names a cap height and a
//! stroke width; the glyphs themselves are strokes, which is what the model's
//! font draws. One function serves the three places a string appears: a
//! footprint's own text, the design's captions, and a part's reference
//! designator.

use etcharion_model::{Layer, Nm, ObjectKind, Point};

/// Draws `text` on `layer`, starting at `at` (nanometres) and turned by
/// `degrees`.
pub(crate) fn draw(layer: &mut Layer, text: &str, at: Point, degrees: f64, height: Nm, stroke: Nm) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let turn = |point: Point| {
        let (x, y) = (point.x.get() as f64, point.y.get() as f64);
        Point::new(
            Nm::new(at.x.get() + (x * cos - y * sin).round() as i64),
            Nm::new(at.y.get() + (x * sin + y * cos).round() as i64),
        )
    };
    for (from, to) in etcharion_model::stroke_font::text_segments(text, height) {
        layer.add_object(ObjectKind::Trace, 0, stroke, &[turn(from), turn(to)], &[]);
    }
}

/// A millimetre pair moved into place as a point in nanometres.
pub(crate) fn anchor(at: [f64; 2]) -> Point {
    Point::new(
        Nm::new((at[0] * 1_000_000.0).round() as i64),
        Nm::new((at[1] * 1_000_000.0).round() as i64),
    )
}
