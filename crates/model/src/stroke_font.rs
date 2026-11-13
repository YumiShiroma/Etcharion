//! A stroke font, so a format that carries text can draw it.
//!
//! Some formats store silkscreen text as strokes and some name a font: ODB++
//! points at a font file, Gerber draws the glyphs itself. A reader that has only
//! strokes cannot do anything with a name, so the model carries one small font
//! of its own — a 4x6 cell, capitals, digits and the punctuation that appears
//! in reference designators — and the ODB++ reader draws text with it.
//!
//! It is a drawing font, not a metric one: the cell is fixed, so a line of text
//! is a row of boxes and an `i` is as wide as an `m`. That is what a viewer
//! needs and it costs no file loading.

use crate::geometry::Point;
use crate::units::Nm;

/// Glyph cell: four units wide, six tall, y down.
const CELL_W: f64 = 4.0;
const CELL_H: f64 = 6.0;
/// Gap between two glyphs, in the same units.
///
/// The cell is four units wide, so the step is 5.25 units for a six-unit cap
/// height. A P-CAD style names a height and a *stroke* width, and its own
/// caption frames say what the step is: the frame around `SAP223P` is 15.6 mm
/// for seven characters at a 2.54 mm height, which is a step of 0.87 heights.
/// A wider step makes the string overrun the frame it was drawn for.
const GAP: f64 = 1.25;

/// The strokes of one character, as polylines `x,y x,y|x,y …`, y down.
fn glyph(character: char) -> &'static str {
    match character.to_ascii_uppercase() {
        '0' => "0,0 4,0 4,6 0,6 0,0|4,0 0,6",
        '1' => "1,1 2,0 2,6|0,6 4,6",
        '2' => "0,0 4,0 4,3 0,3 0,6 4,6",
        '3' => "0,0 4,0 4,6 0,6|4,3 0,3",
        '4' => "0,0 0,3 4,3|4,0 4,6",
        '5' => "4,0 0,0 0,3 4,3 4,6 0,6",
        '6' => "4,0 0,0 0,6 4,6 4,3 0,3",
        '7' => "0,0 4,0 4,6",
        '8' => "0,0 4,0 4,6 0,6 0,0|0,3 4,3",
        '9' => "4,3 0,3 0,0 4,0 4,6",
        'A' => "0,6 0,2 2,0 4,2 4,6|0,4 4,4",
        'B' => "0,0 0,6 3,6 4,5 4,4 3,3 0,3|3,3 4,2 4,1 3,0 0,0",
        'C' => "4,0 1,0 0,1 0,5 1,6 4,6",
        'D' => "0,0 0,6 2,6 4,4 4,2 2,0 0,0",
        'E' => "4,0 0,0 0,6 4,6|0,3 3,3",
        'F' => "4,0 0,0 0,6|0,3 3,3",
        'G' => "4,0 1,0 0,1 0,5 1,6 4,6 4,3 2,3",
        'H' => "0,0 0,6|4,0 4,6|0,3 4,3",
        'I' => "1,0 3,0|2,0 2,6|1,6 3,6",
        'J' => "4,0 4,5 3,6 1,6 0,5",
        'K' => "0,0 0,6|4,0 0,4|1,3 4,6",
        'L' => "0,0 0,6 4,6",
        'M' => "0,6 0,0 2,3 4,0 4,6",
        'N' => "0,6 0,0 4,5 4,0",
        'O' => "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0",
        'P' => "0,6 0,0 3,0 4,1 4,2 3,3 0,3",
        'Q' => "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0|2,4 4,6",
        'R' => "0,6 0,0 3,0 4,1 4,2 3,3 0,3|2,3 4,6",
        'S' => "4,0 0,0 0,3 4,3 4,6 0,6",
        'T' => "0,0 4,0|2,0 2,6",
        'U' => "0,0 0,5 1,6 3,6 4,5 4,0",
        'V' => "0,0 2,6 4,0",
        'W' => "0,0 1,6 2,1 3,6 4,0",
        'X' => "0,0 4,6|4,0 0,6",
        'Y' => "0,0 2,3 4,0|2,3 2,6",
        'Z' => "0,0 4,0 0,6 4,6",
        '-' => "1,3 3,3",
        '_' => "0,6 4,6",
        '+' => "2,1 2,5|0,3 4,3",
        '/' => "0,6 4,0",
        '#' => "1,0 1,6|3,0 3,6|0,2 4,2|0,4 4,4",
        '(' => "3,0 1,2 1,4 3,6",
        ')' => "1,0 3,2 3,4 1,6",
        '.' => "2,5 2,6",
        ',' => "2,5 1,7",
        ':' => "2,2 2,3|2,5 2,6",
        '*' => "2,0 2,6|0,2 4,4|4,2 0,4",
        _ => "",
    }
}

/// Segments of one line of text, from the baseline's left end.
///
/// `height` is the cap height, so the cell's six units scale to it; the stroke
/// width is the caller's, because a font has no thickness of its own.
pub fn text_segments(text: &str, height: Nm) -> Vec<(Point, Point)> {
    let scale = height.get() as f64 / CELL_H;
    let advance = (CELL_W + GAP) * scale;
    let mut out = Vec::new();
    for (index, character) in text.chars().enumerate() {
        let origin = advance * index as f64;
        for polyline in glyph(character).split('|') {
            let mut previous: Option<(f64, f64)> = None;
            for pair in polyline.split_whitespace() {
                let Some((x, y)) = pair.split_once(',') else {
                    continue;
                };
                let (Ok(x), Ok(y)) = (x.parse::<f64>(), y.parse::<f64>()) else {
                    continue;
                };
                // The font's y runs down from the top of the cell; a board's
                // runs up from the baseline, so the cell flips and sits on it.
                let point = (origin + x * scale, (CELL_H - y) * scale);
                if let Some(from) = previous {
                    out.push((
                        Point::new(
                            Nm::new(from.0.round() as i64),
                            Nm::new(from.1.round() as i64),
                        ),
                        Point::new(
                            Nm::new(point.0.round() as i64),
                            Nm::new(point.1.round() as i64),
                        ),
                    ));
                }
                previous = Some(point);
            }
        }
    }
    out
}

/// How wide a line of text is, so a caller can centre it.
pub fn text_width(text: &str, height: Nm) -> Nm {
    let scale = height.get() as f64 / CELL_H;
    let advance = (CELL_W + GAP) * scale;
    // The last glyph carries no gap.
    let width = (advance * text.chars().count() as f64) - GAP * scale;
    Nm::new(width.max(0.0).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_digit_is_drawn_from_segments() {
        let segments = text_segments("1", Nm::new(1_000_000));
        assert!(!segments.is_empty());
        // The cap height is the cell height, so the text stands on the baseline
        // and reaches a metre above it.
        assert!(segments.iter().any(|(_, to)| to.y.get() == 1_000_000));
        assert!(
            segments
                .iter()
                .all(|(from, to)| from.y.get() >= 0 && to.y.get() >= 0)
        );
    }

    #[test]
    fn a_line_grows_with_its_length() {
        let one = text_width("1", Nm::new(1_000_000));
        let three = text_width("123", Nm::new(1_000_000));
        assert!(three.get() > one.get() * 2);
    }

    #[test]
    fn the_step_leaves_room_for_the_next_glyph() {
        // The step is what a caption frame in a P-CAD file measures: 0.875 of
        // the cap height. A wider one makes a caption overrun its own frame.
        let height = Nm::new(2_540_000);
        let one = text_width("1", height).get() as f64 / height.get() as f64;
        let two = text_width("11", height).get() as f64 / height.get() as f64;
        let step = two - one;
        assert!((step - 0.875).abs() < 0.01, "step {step}");
    }

    #[test]
    fn an_unknown_character_draws_nothing() {
        let segments = text_segments("\u{4e2d}", Nm::new(1_000_000));
        assert!(segments.is_empty());
    }
}
