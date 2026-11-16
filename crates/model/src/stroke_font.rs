//! A stroke font, so a format that carries text can draw it.
//!
//! Some formats store silkscreen text as strokes and some name a font: ODB++
//! points at a font file, Gerber draws the glyphs itself. A reader that has only
//! a name cannot do anything with a name, so the model carries one small face of
//! its own - capitals, digits, the lower case of the reference texts and the
//! punctuation a designator uses - and the ODB++ and IPC-2581 readers draw text
//! with it.
//!
//! The glyphs are measured, not drawn by hand. They were taken from the
//! silkscreen of a board whose Gerber export states the same strings, by
//! `etcharion glyphs`, which cuts every string into characters and writes each
//! one into a cell. A cell is one step across and, from the baseline, as tall as
//! the line's ink, a thousand units each way.
//!
//! A capital or a digit steps [`STEP`] of the cap height and its ink is [`INK`]
//! of it; a lower-case letter steps its own measured share, because the
//! exporter's caption face is proportional. The capitals and digits were
//! measured on a board where the export draws a 1.42 mm cap: the step is
//! 1.351 mm and the ink 1.826 mm including the pen, which the exporter makes
//! 0.254 mm for every string whatever its style says.

use crate::geometry::Point;
use crate::units::Nm;

/// How tall a glyph's ink is, as a part of the cap height.
///
/// Measured, not chosen: a designator of a 1.42 mm cap comes out of the export
/// with a 1.35 mm tall ink, and one of a 1.22 mm cap with 1.16 mm.
const INK: f64 = 0.951;

/// How far a character steps, as a part of the cap height.
///
/// The step is shorter than the ink: a string drawn by the exporter is about a
/// tenth shorter than the same string drawn with one step per ink height, which
/// is what the printed board shows.
const STEP: f64 = 0.89;

/// The table states a thousand units across a step and up from the baseline.
const UNIT: f64 = 1000.0;

/// The stroke face a style names.
///
/// The legacy ASCII designs this table was taken from carry two: `QUALITY`,
/// which their designators use and which draws an octagonal `0` and a square
/// `R`, and `Quality`, which their captions use and which draws the same letters
/// round. One table cannot hold both, so
/// the reader says which it wants and the model picks the drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Face {
    /// The face the file names `QUALITY`: square, the designators' own.
    #[default]
    Sharp,
    /// The face the file names `Quality`: round, the captions' own.
    Round,
}

/// The strokes of one character, as polylines `x,y x,y|x,y …`.
///
/// `x` runs across the character's own step and `y` up from the baseline, so a
/// glyph keeps the place in its cell that the exporter gave it. A character the
/// face does not have draws nothing, which leaves a gap in the line.
fn glyph(character: char, face: Face) -> &'static str {
    let strokes = table(character, face);
    if strokes.is_empty() && character.is_ascii_lowercase() {
        return table(character.to_ascii_uppercase(), face);
    }
    strokes
}

/// The table itself.
fn table(character: char, face: Face) -> &'static str {
    match face {
        Face::Round => rounding(character),
        Face::Sharp => sharp(character),
    }
}

/// The square face, measured from the designators of the reference board.
fn sharp(character: char) -> &'static str {
    match character {
        '0' => {
            "318,0 136,167|136,167 136,833|136,833 318,1000|318,1000 682,1000|682,1000 864,833|864,833 864,167|864,167 682,0|682,0 318,0"
        }
        '1' => "500,1000 318,833|500,1000 500,0|500,0 682,0|682,0 318,0",
        '2' => {
            "152,833 326,1000|326,1000 674,1000|674,1000 848,833|848,833 848,667|848,667 152,0|152,0 848,0"
        }
        '3' => {
            "833,167 667,0|667,0 333,0|333,0 167,167|333,1000 667,1000|667,1000 833,833|833,833 833,667|833,667 667,500|667,500 500,500|500,500 667,500|667,500 833,333|833,333 833,167|333,1000 167,833"
        }
        '4' => "833,1000 167,500|167,500 833,500|711,1000 711,0",
        // Seven characters could not be cut from the export - the cells around
        // them swallow a wall or a neighbour on every line - so they are traced
        // on the proportions the measured `0` gives: a cell a cap high and a step
        // wide, with the 167-unit chamfers the exporter uses. They are the only
        // drawn part of a face that is otherwise measured.
        '5' => {
            "833,1000 167,1000|167,1000 167,500|167,500 667,500|667,500 833,333|833,333 833,167|833,167 667,0|667,0 167,0"
        }
        '6' => {
            "667,1000 333,1000|333,1000 167,833|167,833 167,167|167,167 333,0|333,0 667,0|667,0 833,167|833,167 833,333|833,333 667,500|667,500 167,500"
        }
        '7' => "167,1000 833,1000|833,1000 167,0",
        '8' => {
            "808,253 808,127|808,127 654,0|654,0 346,0|346,0 192,127|192,127 192,253|192,253 346,380|346,380 192,507|192,507 192,633|192,633 346,760|346,760 654,760|654,760 808,633|808,633 808,507|808,507 654,380|654,380 808,253|654,380 346,380"
        }
        '9' => {
            "167,500 167,833|167,833 333,1000|333,1000 667,1000|667,1000 833,833|833,833 833,167|833,167 667,0|667,0 333,0|333,0 167,167|167,167 167,500|833,500 167,500"
        }
        'A' => "810,667 397,1000|397,1000 -17,667|-17,500 810,500|810,667 810,0",
        'C' => {
            "833,833 667,1000|667,1000 333,1000|333,1000 167,833|167,833 167,167|167,167 333,0|333,0 667,0|667,0 833,167"
        }
        'D' => {
            "167,0 167,1000|167,1000 667,1000|667,1000 833,833|833,833 833,167|833,167 667,0|667,0 167,0"
        }
        'H' => "167,0 167,1000|833,0 833,1000|167,500 833,500",
        'K' => "136,0 136,333|136,333 864,1000|864,1000 318,500|318,500 864,0|136,1000 136,0",
        'L' => "864,0 136,0|136,0 136,1000",
        // A measured capital that came out one and a half cells tall, read
        // again from the export's `Maxicom`.
        'M' => "136,0 136,955|136,955 499,0|499,0 863,955|863,955 863,0",
        'N' => "167,0 167,1000|167,1000 833,0|833,0 833,1000",
        'P' => "167,0 167,1000|167,1000 667,1000|667,1000 833,833|833,833 667,667|667,667 167,667",
        'R' => {
            "167,0 167,1000|167,1000 667,1000|667,1000 833,833|833,833 667,667|667,667 167,667|667,667 833,0"
        }
        'S' => {
            "816,1000 395,1000|395,1000 184,833|184,833 184,667|184,667 395,500|395,500 816,500|816,0 395,0|395,0 184,167"
        }
        'T' => "500,1000 500,0|864,1000 500,1000|136,1000 864,1000",
        'U' => "167,1000 167,167|167,167 333,0|333,0 667,0|667,0 833,167|833,167 833,1000",
        'V' => "500,0 926,290|74,290 500,0|74,290 74,871",
        'X' => "921,0 79,1000|921,1000 79,0",
        // The lower case sits on an x-height two thirds of the cap, which is
        // what the export's `Maxicom` measures: 1.428 mm for a 2.245 mm cap.
        'a' => {
            "681,500 590,591 500,636 363,636 272,591 181,500 136,363 136,273 181,136 272,45 363,0 500,0 590,45 681,136 681,500|681,0 681,636"
        }
        'c' => {
            "681,500 591,591 500,636 363,636 272,591 181,500 136,363 136,273 181,136 272,45 363,0 500,0 590,45 681,136"
        }
        'i' => "500,0 500,636|455,909 500,955 545,909 500,864 455,909",
        'm' => {
            "0,454 136,591 227,636 364,636 454,591 500,454 636,591 727,636 863,636 955,591 1000,454 1000,0|0,0 0,636|500,0 500,454"
        }
        'o' => {
            "181,136 272,45 363,0 499,0 590,45 681,136 727,273 727,363 681,500 590,591 499,636 363,636 272,591 181,500 136,363 136,273 181,136"
        }
        'x' => "250,0 750,636|750,0 250,636",
        // A dash has no height to measure, so it sits at the middle of the cap.
        '-' => "200,500 800,500",
        // A polarity mark: a cross of 866 units, which is what the export
        // draws in a 1.45 mm style - the mark itself is smaller than the cap.
        '+' => "500,67 500,933|67,500 933,500",
        _ => "",
    }
}

/// The round face, measured from the captions of the same board.
///
/// No caption has been measured yet, so the square face stands in for all of
/// them rather than half a face being drawn.
fn rounding(character: char) -> &'static str {
    sharp(character)
}

/// Where a character's ink starts and ends, in step units.
fn ink(character: char, face: Face) -> (f64, f64) {
    let strokes = glyph(character, face);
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
        return (0.0, 0.0);
    }
    (low, high)
}

/// How far a character advances, in thousandths of a step.
///
/// The capitals and digits a designator uses fill one step exactly, but a
/// caption's lower case is proportional: the export draws `Maxicom` with an `i`
/// a quarter of a cell wide and an `o` at nine tenths. The shares are measured
/// from that caption.
fn advance(character: char) -> f64 {
    match character {
        'i' => 240.0,
        'c' => 840.0,
        'a' | 'o' => 900.0,
        'x' => 940.0,
        'm' => 1050.0,
        _ => UNIT,
    }
}

/// Where a character's own cell starts, and how far the pen moves after it.
///
/// The glyph is centred in the cell its advance gives it, which is the same
/// inset a full step gives: a capital 728 units wide starts at 136.
fn cell(character: char, face: Face) -> (f64, f64) {
    let (from, to) = ink(character, face);
    let advance = advance(character);
    ((advance - (to - from)) / 2.0 - from, advance)
}

/// Segments of one line of text, from its anchor.
///
/// `height` is the cap height, so a cell scales to [`STEP`] of it; the stroke
/// width is the caller's, because a face has no thickness of its own.
pub fn text_segments(text: &str, height: Nm, face: Face) -> Vec<(Point, Point)> {
    let scale = height.get() as f64 * INK / UNIT;
    let across = height.get() as f64 * STEP / UNIT;
    // The line starts where its ink starts, so a caller that centres a string by
    // its width centres the drawing and not the empty step before the first
    // character.
    // The line starts where its ink starts. A leading space has none, so the
    // first inked character sets the origin - the same character `text_width`
    // measures from, or a caller that centres a string would be centring a
    // different drawing. The characters before it still step the pen.
    let mut lead_pen = 0.0;
    let mut origin = 0.0;
    for character in text.chars() {
        let (from, to) = ink(character, face);
        if to > from {
            let (lead, _) = cell(character, face);
            origin = -(lead_pen + lead + from) * across;
            break;
        }
        lead_pen += advance(character);
    }
    let mut pen = origin;
    let mut out = Vec::new();
    for character in text.chars() {
        let (lead, advance) = cell(character, face);
        for polyline in glyph(character, face).split('|') {
            let mut previous: Option<(f64, f64)> = None;
            for pair in polyline.split_whitespace() {
                let Some((x, y)) = pair.split_once(',') else {
                    continue;
                };
                let (Ok(x), Ok(y)) = (x.parse::<f64>(), y.parse::<f64>()) else {
                    continue;
                };
                let point = (pen + (lead + x) * across, y * scale);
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
        pen += height.get() as f64 * STEP * advance / UNIT;
    }
    out
}

/// How wide a line of text is, so a caller can centre it.
///
/// The width is the ink, not the steps: the face centres a glyph in its cell, so
/// the ends of a line are the ink of its first and last characters.
pub fn text_width(text: &str, height: Nm, face: Face) -> Nm {
    let across = height.get() as f64 * STEP / UNIT;
    let step = height.get() as f64 * STEP;
    let mut pen = 0.0;
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for character in text.chars() {
        let (lead, advance) = cell(character, face);
        let (from, to) = ink(character, face);
        if to > from {
            low = low.min(pen + (lead + from) * across);
            high = high.max(pen + (lead + to) * across);
        }
        pen += step * advance / UNIT;
    }
    if low > high {
        return Nm::ZERO;
    }
    Nm::new((high - low).max(0.0).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_digit_is_drawn_from_segments() {
        let segments = text_segments("1", Nm::new(1_000_000), Face::Sharp);
        assert!(!segments.is_empty());
        // The ink is nine tenths of the cap, so the text stands on the baseline
        // and stops below the metre the cap height names.
        assert!(
            segments
                .iter()
                .all(|(from, to)| from.y.get() >= 0 && to.y.get() >= 0)
        );
        // The ink reaches nine tenths of the cap, whichever end of a stroke the
        // top of the digit happens to be.
        let tallest = segments
            .iter()
            .flat_map(|(from, to)| [from.y.get(), to.y.get()])
            .max()
            .unwrap_or(0);
        assert!(tallest > 900_000, "the tallest point is {tallest}");
    }

    #[test]
    fn a_line_grows_with_its_length() {
        let one = text_width("1", Nm::new(1_000_000), Face::Sharp);
        let three = text_width("123", Nm::new(1_000_000), Face::Sharp);
        assert!(three.get() > one.get() * 2, "{} {}", one.get(), three.get());
    }

    #[test]
    fn a_digit_steps_the_same_whatever_it_is() {
        // The export states one step per digit, so a `1` takes the room of an
        // `8`; a letter of a caption may step less, which the next test covers.
        let height = Nm::new(2_438_000);
        let step = |text: &str| {
            let one = text_width(&text[..1], height, Face::Sharp).get() as f64;
            let two = text_width(&text[..2], height, Face::Sharp).get() as f64;
            (two - one) / height.get() as f64
        };
        assert!(
            (step("11") - step("88")).abs() < 0.001,
            "a one and an eight"
        );
        assert!((step("88") - STEP).abs() < 0.02, "step {}", step("88"));
    }

    #[test]
    fn an_unknown_character_draws_nothing() {
        let segments = text_segments("\u{4e2d}", Nm::new(1_000_000), Face::Sharp);
        assert!(segments.is_empty());
    }

    #[test]
    fn a_line_that_starts_with_a_space_keeps_its_width() {
        // The drawing starts at its first ink, and `text_width` measures the
        // same ink: a leading space must not push the line half a step away
        // from the width its caller centres it by.
        let height = Nm::new(1_000_000);
        let leftmost = |text: &str| {
            text_segments(text, height, Face::Sharp)
                .iter()
                .map(|(from, to)| from.x.get().min(to.x.get()) as f64)
                .fold(f64::INFINITY, f64::min)
        };
        assert!((leftmost(" A") - 0.0).abs() < 1_000.0, "{}", leftmost(" A"));
        assert!((leftmost("A") - 0.0).abs() < 1_000.0);
    }
}
