//! The `fonts/standard` file: one job's stroke font, glyph by glyph.
//!
//! ODB++ does not draw letters; it names a font and leaves the shapes in the
//! job. The file lists the cell size and then each character as a run of
//! `LINE x1 y1 x2 y2 …` records between `CHAR` and `ECHAR`, in units of the
//! cell, so a glyph scales with whatever height the text asks for.
//!
//! Reading it means a text feature of another job draws with the shapes its
//! author chose instead of a font this build made up.

use std::collections::BTreeMap;

/// One job's font, in the file's own cell units.
#[derive(Debug, Default)]
pub(crate) struct Font {
    /// Cell size the coordinates are relative to.
    height: f64,
    /// Cell width, which is also the advance between two characters.
    width: f64,
    /// Strokes per character, in cell units.
    glyphs: BTreeMap<char, Vec<[(f64, f64); 2]>>,
    /// Stroke width, in cell units, as the file's most common value.
    stroke: f64,
}

impl Font {
    /// The strokes of one character, if this font has it.
    pub(crate) fn glyph(&self, character: char) -> Option<&[[(f64, f64); 2]]> {
        self.glyphs.get(&character).map(Vec::as_slice)
    }

    /// How many characters the font defines.
    pub(crate) fn count(&self) -> usize {
        self.glyphs.len()
    }

    /// The cell height the coordinates are drawn against.
    pub(crate) fn height(&self) -> f64 {
        if self.height > 0.0 { self.height } else { 1.0 }
    }

    /// The distance from one character to the next, in cell units.
    pub(crate) fn advance(&self) -> f64 {
        if self.width > 0.0 {
            self.width
        } else {
            self.height()
        }
    }

    /// The stroke width in the same units.
    pub(crate) fn stroke(&self) -> f64 {
        self.stroke
    }
}

/// Reads the font file; an unreadable one is simply an empty font.
pub(crate) fn parse_font(text: &str) -> Font {
    let mut font = Font::default();
    let mut current: Option<char> = None;
    let mut strokes: Vec<[(f64, f64); 2]> = Vec::new();
    let mut widths = Vec::new();

    for line in text.lines() {
        let mut fields = line.split_whitespace();
        match fields.next() {
            Some("YSIZE") => {
                font.height = fields
                    .next()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0.0);
            }
            Some("XSIZE") => {
                font.width = fields
                    .next()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0.0);
            }
            Some("CHAR") => {
                current = fields.next().and_then(|value| value.chars().next());
                strokes.clear();
            }
            Some("ECHAR") => {
                if let Some(character) = current.take() {
                    font.glyphs.insert(character, std::mem::take(&mut strokes));
                }
            }
            Some("LINE") => {
                let numbers = (0..6)
                    .filter_map(|_| fields.next())
                    .filter_map(|value| value.parse::<f64>().ok())
                    .collect::<Vec<_>>();
                // `LINE x1 y1 x2 y2 P R <width>`: the width is the last field.
                let width = line
                    .split_whitespace()
                    .last()
                    .and_then(|value| value.parse::<f64>().ok());
                if let [x1, y1, x2, y2] = numbers[..] {
                    strokes.push([(x1, y1), (x2, y2)]);
                    if let Some(width) = width {
                        widths.push(width);
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(width) = widths.first() {
        font.stroke = *width;
    }
    font
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "XSIZE  0.302000\n\
YSIZE  0.302000\n\
OFFSET 0.000000\n\
CHAR A\n\
LINE -0.100000 -0.100000 0.000000 0.200000 P R 0.012000\n\
LINE 0.000000 0.200000 0.100000 -0.100000 P R 0.012000\n\
ECHAR\n\
CHAR B\n\
LINE 0.100000 -0.100000 -0.100000 -0.100000 P R 0.012000\n\
ECHAR\n";

    #[test]
    fn a_character_is_a_run_of_lines() {
        let font = parse_font(SAMPLE);
        assert_eq!(font.height(), 0.302);
        assert_eq!(font.stroke(), 0.012);
        let glyph = font.glyph('A').expect("A is defined");
        assert_eq!(glyph.len(), 2);
        assert_eq!(glyph[0][1], (0.0, 0.2));
        assert!(font.glyph('B').is_some());
    }

    #[test]
    fn a_missing_character_is_missing() {
        let font = parse_font(SAMPLE);
        assert!(font.glyph('Z').is_none());
    }
}
