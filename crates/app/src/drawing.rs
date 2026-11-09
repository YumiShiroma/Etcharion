//! The assembly drawing: a sheet with a frame, a title block, the assembly
//! artwork, reference designators and fabrication notes.
//!
//! A plot answers "where is the copper"; a drawing answers "what do I fit, where,
//! and what must I not do". The release package needs the second, because a
//! technician assembling a board works from it.
//!
//! The page is A4 landscape with a border and a title block in the corner, the
//! artwork fitted into what is left, a marker and a designator at every
//! component, and numbered notes in the block. It shares the PDF writer with the
//! plot (`print.rs`), so there is one assembler and one font resource.

use etcharion_model::{Board, Component, Layer, LayerKind, Point};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::print::{assemble, colour_operators, layer_content, text_operator};

/// A4 landscape, in points: a drawing is wider than it is tall.
const SHEET: (f32, f32) = (842.0, 595.0);
/// Distance from the page edge to the border.
const BORDER: f32 = 14.0;
/// The title block, in points, in the bottom-right corner.
const BLOCK: (f32, f32) = (360.0, 132.0);
/// Points per millimetre.
const PT_PER_MM: f32 = 72.0 / 25.4;

/// What a drawing carries.
#[derive(Clone, Debug)]
pub(crate) struct DrawingOptions {
    /// Where the PDF goes.
    pub path: PathBuf,
    /// Board name in the title block.
    pub title: String,
    /// Layers to draw, in draw order. Empty means every silkscreen layer and the
    /// outline.
    pub layers: Vec<usize>,
    /// Fabrication notes, in the order they are numbered.
    pub notes: Vec<String>,
}

impl DrawingOptions {
    /// A drawing of `board` at `path`, with the default layers and notes.
    #[must_use]
    pub(crate) fn new(board: &Board, title: String, path: PathBuf) -> Self {
        Self {
            path,
            title,
            layers: assembly_layers(board),
            notes: default_notes(board),
        }
    }
}

/// The layers an assembly sheet draws: silkscreen and the outline.
///
/// Paste or copper would hide the parts under a blanket of pads; the outline is
/// what says where the board ends.
#[must_use]
pub(crate) fn assembly_layers(board: &Board) -> Vec<usize> {
    board
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| matches!(layer.kind(), LayerKind::Silkscreen | LayerKind::Outline))
        .map(|(index, _)| index)
        .collect()
}

/// The notes a drawing carries when the caller has none of its own.
///
/// They say what the sheet is and what it is not: a technician who mistakes the
/// top side for the bottom fits every part upside down.
fn default_notes(board: &Board) -> Vec<String> {
    let mut notes = vec![
        "Parts are placed on the side shown.".to_owned(),
        "Not to scale; dimensions are millimetres.".to_owned(),
    ];
    let components = board.components.len();
    notes.push(match components {
        1 => "1 component.".to_owned(),
        count => format!("{count} components."),
    });
    notes
}

/// Writes the drawing and returns the file it wrote.
///
/// # Errors
///
/// Returns a message when the board has no geometry to draw or the file cannot be
/// written.
pub(crate) fn write_assembly_drawing(
    board: &Board,
    options: &DrawingOptions,
) -> Result<PathBuf, String> {
    let pdf = build_assembly_pdf(board, options)?;
    std::fs::write(&options.path, pdf)
        .map_err(|error| format!("{}: {error}", options.path.display()))?;
    Ok(options.path.clone())
}

/// Builds the PDF of the assembly sheet.
fn build_assembly_pdf(board: &Board, options: &DrawingOptions) -> Result<Vec<u8>, String> {
    let bounds = board
        .bounds()
        .ok_or_else(|| "the board has no geometry to draw".to_owned())?;
    let width_mm = (bounds.max().x.get() - bounds.min().x.get()) as f32 / 1e6;
    let height_mm = (bounds.max().y.get() - bounds.min().y.get()) as f32 / 1e6;
    if width_mm <= 0.0 || height_mm <= 0.0 {
        return Err("the board has no area to draw".to_owned());
    }

    // The drawing area is the frame minus the title block along the bottom.
    let area = (
        BORDER + 6.0,
        SHEET.0 - 2.0 * (BORDER + 6.0),
        SHEET.1 - 2.0 * (BORDER + 6.0) - BLOCK.1,
    );
    // Points per millimetre: the area is already measured in points, so the
    // ratio that fits it needs no conversion of its own.
    let scale = (area.1 / width_mm).min(area.2 / height_mm);
    let drawn = (width_mm * scale, height_mm * scale);
    // Centred in the area, so a small board does not sit in a corner.
    let origin = (
        area.0 + (area.1 - drawn.0) * 0.5,
        BORDER + 6.0 + BLOCK.1 + (area.2 - drawn.1) * 0.5,
    );
    let map = |point: Point| {
        (
            origin.0 + (point.x.get() - bounds.min().x.get()) as f32 / 1e6 * scale,
            origin.1 + (point.y.get() - bounds.min().y.get()) as f32 / 1e6 * scale,
        )
    };

    let mut content = String::from("1 J 1 j\n");
    content.push_str(&frame(options, scale, drawn));
    let layers = options
        .layers
        .iter()
        .filter_map(|index| board.layers.get(*index))
        .collect::<Vec<&Layer>>();
    for layer in &layers {
        content.push_str(&colour_operators(layer, false));
        content.push_str(&layer_content(layer, scale / PT_PER_MM, &map));
    }
    content.push_str(&designators(board, &map, scale));
    pages_of(content)
        .map(|content| (content, SHEET))
        .ok_or_else(|| "the drawing has no content".to_owned())
        .map(|page| assemble(&[page]))
}

/// The border, the title block and its cells.
fn frame(options: &DrawingOptions, scale: f32, drawn: (f32, f32)) -> String {
    let mut out = String::new();
    out.push_str("0 0 0 RG 0.8 w\n");
    let _ = writeln!(
        out,
        "{BORDER:.3} {BORDER:.3} {:.3} {:.3} re S",
        SHEET.0 - 2.0 * BORDER,
        SHEET.1 - 2.0 * BORDER
    );
    // The title block: a rectangle split into a title row and a data row.
    let (left, bottom) = (SHEET.0 - BORDER - BLOCK.0, BORDER);
    let _ = writeln!(
        out,
        "{left:.3} {bottom:.3} {:.3} {:.3} re S",
        BLOCK.0, BLOCK.1
    );
    let _ = writeln!(
        out,
        "{left:.3} {:.3} m {:.3} {:.3} l S",
        bottom + BLOCK.1 - 26.0,
        left + BLOCK.0,
        bottom + BLOCK.1 - 26.0
    );
    let top = bottom + BLOCK.1;
    out.push_str(&text_operator(left + 8.0, top - 18.0, 11.0, &options.title));
    out.push_str(&text_operator(
        left + 8.0,
        top - 36.0,
        7.5,
        &format!(
            "ASSEMBLY DRAWING   SCALE 1:{:.1}   DRAWN {:.1} x {:.1} mm",
            100.0 / (scale / PT_PER_MM),
            drawn.0 / PT_PER_MM,
            drawn.1 / PT_PER_MM
        ),
    ));
    out.push_str(&text_operator(
        left + 8.0,
        top - 48.0,
        7.5,
        &format!("ETCHARION {}   SHEET 1/1", env!("CARGO_PKG_VERSION")),
    ));
    // The notes fill the rest of the block, numbered and wrapped to its width.
    let mut y = top - 60.0;
    for (index, note) in options.notes.iter().enumerate() {
        for (line_number, line) in wrap(note, 78).into_iter().enumerate() {
            if y < bottom + 3.0 {
                return out;
            }
            let prefix = if line_number == 0 {
                format!("{}. ", index + 1)
            } else {
                "   ".to_owned()
            };
            out.push_str(&text_operator(
                left + 8.0,
                y,
                6.0,
                &format!("{prefix}{line}"),
            ));
            y -= 7.0;
        }
    }
    out
}

/// A marker and a designator at every component.
///
/// The marker is a filled dot so a part with no silkscreen outline is still
/// findable; the designator sits up and to the right of it, where a dense board
/// has the most room.
fn designators(board: &Board, map: &impl Fn(Point) -> (f32, f32), scale: f32) -> String {
    let mut out = String::from("0 0 0 rg\n");
    for component in &board.components {
        out.push_str(&designator(component, map, scale));
    }
    out
}

/// One component's marker and label.
fn designator(component: &Component, map: &impl Fn(Point) -> (f32, f32), scale: f32) -> String {
    let (x, y) = map(component.position);
    let radius = (0.35 * scale).clamp(1.2, 3.0);
    let label = component.reference.trim();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{:.3} {:.3} {:.3} {:.3} re f",
        x - radius,
        y - radius,
        radius * 2.0,
        radius * 2.0
    );
    if !label.is_empty() {
        out.push_str(&text_operator(x + radius + 1.5, y + radius, 6.0, label));
    }
    out
}

/// The page content, or nothing when there is no content to draw.
fn pages_of(content: String) -> Option<String> {
    (!content.trim().is_empty()).then_some(content)
}

/// Breaks a note into lines of at most `width` characters, at word boundaries.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if line.is_empty() {
            line.push_str(word);
        } else if line.chars().count() + 1 + word.chars().count() <= width {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(std::mem::take(&mut line));
            line.push_str(word);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The drawing as a string, for a caller that wants to inspect it.
#[cfg(test)]
pub(crate) fn drawing_text(board: &Board, options: &DrawingOptions) -> String {
    let pdf = build_assembly_pdf(board, options).expect("the test board draws");
    String::from_utf8_lossy(&pdf).into_owned()
}

/// The default file name of a release drawing.
#[must_use]
pub(crate) fn drawing_path(directory: &Path, board_name: &str) -> PathBuf {
    directory.join(format!("{board_name}-assembly.pdf"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, LayerSide, Nm, ObjectKind};

    fn board() -> Board {
        let mut layer = Layer::new("F.SilkS", LayerKind::Silkscreen, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(200_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::new(0)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut outline = Layer::new("Edge.Cuts", LayerKind::Outline, LayerSide::None);
        outline.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::new(8_000_000)),
                Point::new(Nm::ZERO, Nm::new(8_000_000)),
                Point::new(Nm::ZERO, Nm::ZERO),
            ],
            &[],
        );
        board.push(outline);
        board.components.push(Component {
            reference: "R1".to_owned(),
            value: "10k".to_owned(),
            footprint: "0402".to_owned(),
            side: LayerSide::Top,
            position: Point::new(Nm::new(2_000_000), Nm::new(4_000_000)),
            rotation: etcharion_model::Deg::ZERO,
            pins: Vec::new(),
            properties: std::collections::BTreeMap::new(),
        });
        board
    }

    fn options() -> DrawingOptions {
        DrawingOptions::new(&board(), "probe".to_owned(), PathBuf::from("assembly.pdf"))
    }

    #[test]
    fn a_drawing_is_a_pdf_with_a_frame_a_title_and_a_designator() {
        let text = drawing_text(&board(), &options());
        assert!(text.starts_with("%PDF-1.4\n"));
        assert!(
            text.contains("/BaseFont /Helvetica"),
            "a drawing needs text"
        );
        assert!(
            text.contains("(probe) Tj"),
            "the title block names the board"
        );
        assert!(text.contains("(R1) Tj"), "the designator is on the sheet");
        assert!(text.contains("ASSEMBLY DRAWING"));
        assert!(text.trim_end().ends_with("%%EOF"));
    }

    #[test]
    fn the_sheet_draws_the_silkscreen_and_the_outline_only() {
        let layers = assembly_layers(&board());
        assert_eq!(layers.len(), 2, "silkscreen and outline, nothing else");
        let mut paste = Layer::new("F.Paste", LayerKind::Paste, LayerSide::Top);
        paste.add_object(
            ObjectKind::Flash,
            0,
            Nm::new(100_000),
            &[Point::new(Nm::ZERO, Nm::ZERO)],
            &[],
        );
        let mut board = board();
        board.push(paste);
        assert_eq!(assembly_layers(&board).len(), 2, "paste is not assembly");
    }

    #[test]
    fn the_notes_say_what_the_sheet_is_and_how_many_parts_it_carries() {
        let notes = default_notes(&board());
        assert!(notes.iter().any(|note| note.contains("Not to scale")));
        assert!(notes.iter().any(|note| note == "1 component."), "{notes:?}");
    }

    #[test]
    fn text_that_pdf_would_read_as_syntax_is_escaped() {
        assert_eq!(crate::print::escape_text("a(b)c\\d"), "a\\(b\\)c\\\\d");
        assert_eq!(
            crate::print::escape_text("Ω"),
            "?",
            "a base-14 font cannot show it"
        );
        assert!(text_operator(10.0, 20.0, 9.0, "x").starts_with("BT /F1 9.0 Tf"));
    }

    #[test]
    fn a_long_note_wraps_at_word_boundaries() {
        let wrapped = wrap("one two three four five", 9);
        assert_eq!(wrapped, vec!["one two", "three", "four five"]);
    }

    #[test]
    fn a_board_without_geometry_is_refused() {
        let empty = Board::new();
        let error = build_assembly_pdf(&empty, &options()).unwrap_err();
        assert!(error.contains("no geometry"), "{error}");
    }
}
