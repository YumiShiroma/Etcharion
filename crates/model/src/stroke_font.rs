//! A stroke font, so a format that carries text can draw it.
//!
//! Some formats store silkscreen text as strokes and some name a font: ODB++
//! points at a font file, Gerber draws the glyphs itself. A reader that has only
//! a name cannot do anything with a name, so the model carries one small face of
//! its own - capitals, digits, the lower case of the reference texts and the
//! punctuation a designator uses - and the P-CAD, ODB++ and IPC-2581 readers
//! draw text with it.
//!
//! The glyphs are measured, not drawn by hand. They were taken from the
//! silkscreen of a board whose Gerber export states the same strings, by
//! `etcharion glyphs`, which cuts every string into characters and writes each
//! one into a cell. A cell is one step across and, from the baseline, as tall as
//! the line's ink, a thousand units each way.
//!
//! The face is monospaced: a character steps [`FACE`] of the cap height and its
//! ink is the same height. Both were measured on a board where the export draws
//! a 1.42 mm cap: the step is 1.351 mm and the ink 1.826 mm including the pen,
//! which the exporter makes 0.254 mm for every string whatever its style says.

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
/// A P-CAD design carries two: `QUALITY`, which its designators use and which
/// draws an octagonal `0` and a square `R`, and `Quality`, which its captions
/// use and which draws the same letters round. One table cannot hold both, so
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
            "627,1000 804,833|804,833 804,167|804,167 627,0|627,0 272,0|272,0 95,167|95,833 272,1000|272,1000 627,1000"
        }
        '1' => "257,0 601,0|601,0 429,0|429,0 429,1000|429,1000 257,833",
        '2' => {
            "774,833 610,1000|610,1000 281,1000|281,1000 116,833|116,0 774,667|774,667 774,833|774,0 116,0"
        }
        '3' => {
            "164,162 311,0|311,0 605,0|605,0 752,162|752,162 752,812|752,812 605,975|605,975 311,975|311,975 164,812"
        }
        '4' => "100,500 838,500|654,1000 100,500|654,1000 654,0",
        '5' => {
            "777,167 615,0|615,0 293,0|293,0 131,167|131,833 293,1000|293,1000 615,1000|615,1000 777,833|777,833 777,167"
        }
        '6' => {
            "95,167 266,0|266,0 607,0|607,0 777,167|777,167 777,333|777,333 607,500|607,500 95,500|95,500 436,833|436,833 777,1000"
        }
        '7' => "163,0 163,167|163,167 837,833|837,833 837,1000|837,1000 163,1000",
        '8' => {
            "116,333 282,500|282,500 116,667|116,833 282,1000|282,1000 615,1000|615,1000 782,833|782,833 782,667|782,667 615,500|615,500 782,333|782,333 782,167|782,167 615,0|615,0 282,0|282,0 116,167|615,500 282,500"
        }
        '9' => {
            "160,167 339,0|339,0 697,0|697,0 875,167|875,167 875,833|875,833 697,1000|697,1000 339,1000|339,1000 160,833|160,833 160,667|160,667 339,500|339,500 875,500"
        }
        'A' => "810,667 397,1000|397,1000 -17,667|-17,500 810,500|810,667 810,0",
        'C' => {
            "176,167 338,0|338,0 662,0|662,0 824,167|824,833 662,1000|662,1000 338,1000|338,1000 176,833"
        }
        'D' => "914,667 914,0|914,0 914,500|500,0 86,0|86,0 293,0|293,0 293,1000|293,1000 500,833",
        'H' => "164,0 164,500|164,500 836,500|836,500 836,1000|836,1000 836,0|164,1000 164,0",
        'K' => "245,0 245,333|245,333 973,1000|973,1000 427,500|427,500 973,0|245,1000 245,0",
        'L' => "1051,0 316,0|316,0 316,1000",
        'M' => "36,0 36,1500|36,1500 500,0|500,0 964,1500|964,1500 964,0",
        'N' => {
            "1744,1000 1744,839 1122,839 1744,175 1744,0 953,0 953,161 1577,161 953,830 953,1000 1744,1000 1744,1000"
        }
        'P' => {
            "20,1000 20,0|20,0 470,0|470,0 620,48|620,48 670,95|670,95 720,190|720,190 720,333|720,333 670,429|670,429 620,476|620,476 470,524|470,524 20,524"
        }
        'R' => {
            "759,0 429,333|594,333 99,333|99,0 99,1000|99,1000 594,1000|594,1000 759,833|759,833 759,500|759,500 594,333"
        }
        'S' => {
            "754,0 554,0|554,0 404,48|404,48 304,143|304,143 304,238|304,238 354,333|354,333 404,381|404,381 504,429|504,429 804,524|804,524 903,571|903,952 754,1000|754,1000 554,1000|554,1000 404,952|404,952 304,857|903,48 754,0"
        }
        'T' => "439,1000 439,0|803,1000 439,1000|76,1000 803,1000",
        'U' => {
            "890,1000 408,1000|408,1000 247,833|247,833 247,500|247,500 408,333|408,333 890,333|890,0 890,1000|569,333 247,0"
        }
        'V' => "864,1000 864,333|864,333 500,0|500,0 136,333|136,333 136,1000",
        'X' => "864,0 136,1000|864,1000 136,0",
        'a' => {
            "235,214 351,71|351,71 467,0|467,0 641,0|641,0 757,71|757,71 873,214|873,0 873,1000|873,786 757,929|757,929 641,1000|641,1000 467,1000|467,1000 351,929|351,929 235,786|235,786 177,571|177,571 177,429|177,429 235,214"
        }
        'c' => {
            "75,0 191,71|191,71 307,214|627,214 743,71|743,71 859,0|859,1000 743,929|743,929 627,786|627,786 569,571|569,571 569,429|569,429 627,214|307,786 191,929|191,929 75,1000"
        }
        'i' => {
            "217,1000 217,0|159,1500 217,1429|217,1429 275,1500|275,1500 217,1571|217,1571 159,1500|664,929 548,786|548,786 490,571|490,571 490,429|490,429 548,214|548,214 664,71|664,71 780,0|780,0 954,0|954,1000 780,1000|780,1000 664,929"
        }
        'm' => {
            "-54,1000 120,1000|120,1000 236,929|236,929 294,714|294,714 294,0|294,714 468,929|468,929 584,1000|584,1000 758,1000|758,1000 874,929|874,929 933,714|933,714 933,0"
        }
        'o' => {
            "68,0 242,0|242,0 358,71|358,71 474,214|474,214 532,429|532,429 532,571|532,571 474,786|474,786 358,929|358,929 242,1000|242,1000 68,1000|799,1000 799,0|799,714 974,929|974,929 1090,1000"
        }
        'x' => "181,0 819,1000|819,0 181,1000",

        // A dash has no height to measure, so it sits at the middle of the cap.
        '-' => "200,500 800,500",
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

/// Segments of one line of text, from its anchor.
///
/// `height` is the cap height, so the cell scales to [`FACE`] of it; the stroke
/// width is the caller's, because a face has no thickness of its own.
pub fn text_segments(text: &str, height: Nm, face: Face) -> Vec<(Point, Point)> {
    let scale = height.get() as f64 * INK / UNIT;
    let across = height.get() as f64 * STEP / UNIT;
    let mut pen = 0.0;
    let mut out = Vec::new();
    for character in text.chars() {
        for polyline in glyph(character, face).split('|') {
            let mut previous: Option<(f64, f64)> = None;
            for pair in polyline.split_whitespace() {
                let Some((x, y)) = pair.split_once(',') else {
                    continue;
                };
                let (Ok(x), Ok(y)) = (x.parse::<f64>(), y.parse::<f64>()) else {
                    continue;
                };
                let point = (pen + x * across, y * scale);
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
        pen += height.get() as f64 * STEP;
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
        let (from, to) = ink(character, face);
        if to > from {
            low = low.min(pen + from * across);
            high = high.max(pen + to * across);
        }
        pen += step;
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
        assert!(segments.iter().any(|(_, to)| to.y.get() > 900_000));
    }

    #[test]
    fn a_line_grows_with_its_length() {
        let one = text_width("1", Nm::new(1_000_000), Face::Sharp);
        let three = text_width("123", Nm::new(1_000_000), Face::Sharp);
        assert!(three.get() > one.get() * 2, "{} {}", one.get(), three.get());
    }

    #[test]
    fn a_character_steps_the_same_whatever_it_is() {
        // The face is monospaced: the export states one step per character, so
        // a `1` takes the room of an `8`.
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
}
