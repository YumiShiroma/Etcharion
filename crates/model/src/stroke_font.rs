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
/// Ink a letter or a digit takes, in cell units: 0.59 of the cap height.
///
/// The glyph table draws in a four-unit cell; a P-CAD face is narrower than
/// that, and it is monospaced: two captions of one face differ by exactly one
/// character step, `16.1163 − 14.0208 = 2.0955 mm`, with no regard for which
/// character was added. Every glyph therefore steps the same, and its shape is
/// centred in that step.
const INK: f64 = 3.56;

/// Ink a polarity mark takes: a `+` is drawn one cap height wide.
const MARK_INK: f64 = CELL_H;

/// Gap between two glyphs, in cell units.
///
/// A letter steps by its ink plus this gap - 5.16 units for a six-unit cap
/// height, which is 0.86 of the height. A P-CAD caption frame measures it:
/// `sample` is 16.1163 mm long for eight characters at a 2.438 mm cap height,
/// which is seven steps of 2.097 mm plus one glyph of 1.446.
const GAP: f64 = 5.16 - INK;

/// How wide a glyph's ink is, in cell units.
///
/// A glyph that draws nothing takes a nominal two units, so an unsupported
/// character leaves a gap rather than collapsing the line.
fn ink(character: char) -> (f64, f64) {
    let strokes = glyph(character);
    if strokes.is_empty() {
        return (0.0, CELL_W / 2.0);
    }
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for pair in strokes
        .split([' ', '|'])
        .filter_map(|pair| pair.split_once(','))
    {
        if let Ok(x) = pair.0.parse::<f64>() {
            low = low.min(x);
            high = high.max(x);
        }
    }
    if low > high {
        return (0.0, CELL_W / 2.0);
    }
    (low, high - low)
}

/// The step a glyph takes, in cell units.
///
/// A mark keeps the width the face gives it - `+` is a cap height across - while
/// a letter or a digit takes [`INK`].
fn step_of(character: char) -> f64 {
    if character == '+' { MARK_INK } else { INK }
}

/// The strokes of one character, as polylines `x,y x,y|x,y …`, y down.
fn glyph(character: char) -> &'static str {
    match character.to_ascii_uppercase() {
        'A' => "0,6 0,2 2,0 4,2 4,6|0,4 4,4",
        'B' => "0,0 0,6|0,0 3,0 4,1 4,2 3,3 0,3|3,3 4,4 4,5 3,6 0,6",
        'C' => "4,0 1,0 0,1 0,5 1,6 4,6",
        'D' => "0,0 0,6|0,0 2,0 4,2 4,4 2,6 0,6",
        'E' => "4,0 0,0 0,6 4,6|0,3 3,3",
        'F' => "4,0 0,0 0,6|0,3 3,3",
        'G' => "4,0 1,0 0,1 0,5 1,6 4,6 4,3 2,3",
        'H' => "0,0 0,6|4,0 4,6|0,3 4,3",
        'I' => "1,0 3,0|2,0 2,6|1,6 3,6",
        'J' => "4,0 4,5 3,6 1,6 0,5",
        'K' => "0,0 0,6|4,0 0,4|1,3 4,6",
        'L' => "0,0 0,6 4,6",
        'M' => "0,6 0,0 2,2 4,0 4,6",
        'N' => "0,6 0,0 4,6 4,0",
        'O' => "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0",
        'P' => "0,6 0,0 3,0 4,1 4,2 3,3 0,3",
        'Q' => "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0|2,4 4,6",
        'R' => "0,6 0,0 3,0 4,1 4,2 3,3 0,3|2,3 4,6",
        'S' => "4,0 1,0 0,1 0,2 1,3 3,3 4,4 4,5 3,6 0,6",
        'T' => "0,0 4,0|2,0 2,6",
        'U' => "0,0 0,5 1,6 3,6 4,5 4,0",
        'V' => "0,0 2,6 4,0",
        'W' => "0,0 1,6 2,2 3,6 4,0",
        'X' => "0,0 4,6|4,0 0,6",
        'Y' => "0,0 2,3 4,0|2,3 2,6",
        'Z' => "0,0 4,0 0,6 4,6",
        '0' => "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0",
        '1' => "1,1 2,0 2,6|1,6 3,6",
        '2' => "1,0 3,0 4,1 4,2 0,6 4,6",
        '3' => "0,0 4,0 2,3|2,3 4,3 4,5 3,6 0,6",
        '4' => "3,0 3,6|0,4 4,4|3,0 0,4",
        '5' => "4,0 0,0 0,3 3,3 4,4 4,5 3,6 0,6",
        '6' => "4,0 1,0 0,1 0,5 1,6 3,6 4,5 4,3 3,3 0,3",
        '7' => "0,0 4,0 1,6",
        '8' => "0,0 4,0 4,6 0,6 0,0|0,3 4,3",
        '9' => "0,6 3,6 4,5 4,1 3,0 1,0 0,1 0,3 1,3 4,3",
        '-' => "1,3 3,3",
        '_' => "0,6 4,6",
        '+' => "2,1 2,5|0,3 4,3",
        '/' => "0,6 4,0",
        '\\' => "0,0 4,6",
        '#' => "1,0 1,6|3,0 3,6|0,2 4,2|0,4 4,4",
        '(' => "3,0 1,2 1,4 3,6",
        ')' => "1,0 3,2 3,4 1,6",
        '.' => "2,5 2,6",
        ',' => "2,5 1,6",
        ':' => "2,2 2,3|2,5 2,6",
        '*' => "2,0 2,6|0,2 4,4|4,2 0,4",
        _ => "",
    }
}

/// How much a glyph's strokes are squeezed when they leave the table's cell.
///
/// The table draws in a four-unit cell and a P-CAD face is narrower than that.
const SQUEEZE: f64 = INK / CELL_W;

/// One glyph's place in a line, in cell units.
struct Placed {
    character: char,
    /// Where its ink starts, measured from the line's pen.
    start: f64,
    /// How wide its ink is.
    ink: f64,
    /// Where its strokes begin in the table's cell, so they can be moved to
    /// `start`.
    left: f64,
}

/// Where every glyph of a line sits, in cell units.
///
/// The face is monospaced - every glyph takes [`step_of`] - and its shape is
/// centred in that step, which is what a stroke face does and what the P-CAD
/// caption extents measure.
fn layout(text: &str) -> Vec<Placed> {
    let mut out = Vec::new();
    let mut pen = 0.0;
    for character in text.chars() {
        let (left, raw) = ink(character);
        let step = step_of(character);
        let ink_width = raw * SQUEEZE;
        out.push(Placed {
            character,
            start: pen + (step - ink_width) / 2.0 - left * SQUEEZE,
            ink: ink_width,
            left,
        });
        pen += step + GAP;
    }
    out
}

/// Segments of one line of text, from the ink's left end.
///
/// `height` is the cap height, so the cell's six units scale to it; the stroke
/// width is the caller's, because a font has no thickness of its own.
pub fn text_segments(text: &str, height: Nm) -> Vec<(Point, Point)> {
    let scale = height.get() as f64 / CELL_H;
    let placed = layout(text);
    let shift = placed.first().map_or(0.0, |glyph| glyph.start);
    let mut out = Vec::new();
    for glyph in &placed {
        let at = glyph.start - shift;
        for polyline in self::glyph(glyph.character).split('|') {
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
                let point = (
                    (at + (x - glyph.left) * SQUEEZE) * scale,
                    (CELL_H - y) * scale,
                );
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
    let placed = layout(text);
    let width = match (placed.first(), placed.last()) {
        (Some(first), Some(last)) => (last.start + last.ink) - first.start,
        _ => 0.0,
    };
    Nm::new((width * scale).max(0.0).round() as i64)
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
    fn a_caption_comes_out_the_length_the_file_states() {
        // Two P-CAD captions of one face: 16.1163 mm for eight characters and
        // 14.0208 for seven, at the 2.438 mm the capitals of a 3.048 mm style
        // reach. One step is their difference, 2.0955 mm - 0.875 of the height.
        // The style states 3.048 mm of line height, so the capitals are 2.438.
        let height = Nm::new(2_438_000);
        let step = (text_width("88", height).get() - text_width("8", height).get()) as f64
            / height.get() as f64;
        assert!((step - 0.86).abs() < 0.01, "step {step}");
        let long = text_width("sample", height).get() as f64 / 1e6;
        let short = text_width("SAP223P", height).get() as f64 / 1e6;
        assert!((long - 16.1163).abs() < 0.05, "sample {long}");
        assert!((short - 14.0208).abs() < 0.05, "SAP223P {short}");
    }

    #[test]
    fn every_glyph_steps_the_same() {
        // The face is monospaced: the file states one step for its captions
        // whatever character is added, so a `1` takes the room of an `8` and its
        // shape sits centred in that room.
        let height = Nm::new(2_438_000);
        let step = |text: &str| {
            let one = text_width(&text[..1], height).get() as f64;
            let two = text_width(&text[..2], height).get() as f64;
            (two - one) / height.get() as f64
        };
        assert!((step("..") - step("88")).abs() < 0.001, "a dot and a digit");
        assert!(
            (step("11") - step("88")).abs() < 0.001,
            "a one and an eight"
        );
    }

    #[test]
    fn an_unknown_character_draws_nothing() {
        let segments = text_segments("\u{4e2d}", Nm::new(1_000_000));
        assert!(segments.is_empty());
    }
}
