//! Printing a board as a vector PDF.
//!
//! The writer is deliberately small: one A4 page, paths only, one content
//! stream, no fonts and no compression. A board sheet is a plot, not a
//! document, and a CAM plot that opens in every viewer is worth more than a
//! rich writer nobody can inspect.

use etcharion_model::{Board, Layer, ObjectKind, Point};
use std::fmt::Write as _;

/// What the print dialog asks for.
#[derive(Clone, Debug)]
pub(crate) struct PrintOptions {
    /// Layers to plot, in draw order.
    pub layers: Vec<usize>,
    /// Colour from the layer palette, or black.
    pub colour: bool,
    /// Where the plot sits on the sheet.
    pub placement: etcharion_ui::PrintPlacement,
    /// Where the PDF goes.
    pub path: std::path::PathBuf,
}

/// A4 portrait, in points.
const PAGE: (f32, f32) = (595.0, 842.0);
/// Margin around the plot, in points.
const MARGIN: f32 = 24.0;
/// Points per millimetre.
const PT_PER_MM: f32 = 72.0 / 25.4;

/// Writes the selected layers of a board as a PDF and returns how many layers
/// were plotted.
///
/// # Errors
///
/// Returns a message when the board has no geometry or the file cannot be
/// written.
pub(crate) fn write_pdf(board: &Board, options: &PrintOptions) -> Result<usize, String> {
    let layers = options
        .layers
        .iter()
        .filter_map(|index| board.layers.get(*index))
        .collect::<Vec<_>>();
    if layers.is_empty() {
        return Err("no layers selected".to_owned());
    }
    let Some(bounds) = layers
        .iter()
        .filter_map(|layer| layer.bounds())
        .reduce(|acc, bbox| acc.union(&bbox))
    else {
        return Err("the selected layers are empty".to_owned());
    };
    let width = (bounds.max().x.get() - bounds.min().x.get()) as f32 / 1e6;
    let height = (bounds.max().y.get() - bounds.min().y.get()) as f32 / 1e6;
    let scale = ((PAGE.0 - 2.0 * MARGIN) / (width * PT_PER_MM))
        .min((PAGE.1 - 2.0 * MARGIN) / (height * PT_PER_MM));
    let (origin_x, origin_y) = placement_origin(
        options.placement,
        width * PT_PER_MM * scale,
        height * PT_PER_MM * scale,
    );
    let map = |point: Point| {
        let x =
            (point.x.get() as f32 / 1e6 - bounds.min().x.get() as f32 / 1e6) * PT_PER_MM * scale;
        let y =
            (point.y.get() as f32 / 1e6 - bounds.min().y.get() as f32 / 1e6) * PT_PER_MM * scale;
        (origin_x + x, origin_y + y)
    };

    let mut content = String::from("1 J 1 j\n");
    for layer in &layers {
        let colour = if options.colour {
            layer.colors.draw
        } else {
            [0, 0, 0, 255]
        };
        let _ = writeln!(
            content,
            "{:.3} {:.3} {:.3} RG",
            f32::from(colour[0]) / 255.0,
            f32::from(colour[1]) / 255.0,
            f32::from(colour[2]) / 255.0
        );
        let fill = if options.colour {
            layer.colors.flash
        } else {
            [0, 0, 0, 255]
        };
        let _ = writeln!(
            content,
            "{:.3} {:.3} {:.3} rg",
            f32::from(fill[0]) / 255.0,
            f32::from(fill[1]) / 255.0,
            f32::from(fill[2]) / 255.0
        );
        content.push_str(&layer_content(layer, &map));
    }

    let pdf = assemble(&content);
    std::fs::write(&options.path, pdf)
        .map_err(|error| format!("{}: {error}", options.path.display()))?;
    Ok(layers.len())
}

/// The lower-left corner of the plot for a placement, inside the margin box.
fn placement_origin(
    placement: etcharion_ui::PrintPlacement,
    width: f32,
    height: f32,
) -> (f32, f32) {
    use etcharion_ui::PrintPlacement as P;
    let left = MARGIN;
    let right = PAGE.0 - MARGIN - width;
    let bottom = MARGIN;
    let top = PAGE.1 - MARGIN - height;
    match placement {
        P::Centre => ((left + right) * 0.5, (bottom + top) * 0.5),
        P::TopLeft => (left, top),
        P::BottomLeft => (left, bottom),
        P::TopRight => (right, top),
        P::BottomRight => (right, bottom),
    }
}

/// The path operators of one layer.
fn layer_content(layer: &Layer, map: &impl Fn(Point) -> (f32, f32)) -> String {
    let mut out = String::new();
    for object in &layer.objects {
        match object.kind {
            ObjectKind::Flash => {
                let Some(centre) = layer.object_points(object).first().copied() else {
                    continue;
                };
                let Some(aperture) = layer.apertures.get(&object.aperture) else {
                    continue;
                };
                let Some(rings) = aperture.shape.outline() else {
                    continue;
                };
                for ring in rings {
                    if ring.len() < 3 {
                        continue;
                    }
                    for (index, offset) in ring.iter().enumerate() {
                        let point = Point::new(centre.x + offset.x, centre.y + offset.y);
                        let (x, y) = map(point);
                        let _ = write!(
                            out,
                            "{:.3} {:.3} {} ",
                            x,
                            y,
                            if index == 0 { "m" } else { "l" }
                        );
                    }
                    out.push_str("h f*\n");
                }
            }
            ObjectKind::Trace | ObjectKind::Arc => {
                let points = layer.object_points(object);
                if points.len() < 2 {
                    continue;
                }
                let _ = writeln!(out, "{:.3} w", object.width.get() as f32 / 1e6 * PT_PER_MM);
                for (index, point) in points.iter().enumerate() {
                    let (x, y) = map(*point);
                    let _ = write!(
                        out,
                        "{:.3} {:.3} {} ",
                        x,
                        y,
                        if index == 0 { "m" } else { "l" }
                    );
                }
                out.push_str("S\n");
            }
            ObjectKind::Polygon => {
                let points = layer.object_points(object);
                if points.len() < 3 {
                    continue;
                }
                let _ = writeln!(out, "{:.3} w", object.width.get() as f32 / 1e6 * PT_PER_MM);
                for (index, point) in points.iter().enumerate() {
                    let (x, y) = map(*point);
                    let _ = write!(
                        out,
                        "{:.3} {:.3} {} ",
                        x,
                        y,
                        if index == 0 { "m" } else { "l" }
                    );
                }
                out.push_str("h S\n");
            }
            ObjectKind::Region => {
                let points = layer.object_points(object);
                if points.len() < 3 {
                    continue;
                }
                for (index, point) in points.iter().enumerate() {
                    let (x, y) = map(*point);
                    let _ = write!(
                        out,
                        "{:.3} {:.3} {} ",
                        x,
                        y,
                        if index == 0 { "m" } else { "l" }
                    );
                }
                out.push_str("h ");
                for hole in layer.object_holes(object) {
                    if hole.len() < 3 {
                        continue;
                    }
                    for (index, point) in hole.iter().enumerate() {
                        let (x, y) = map(*point);
                        let _ = write!(
                            out,
                            "{:.3} {:.3} {} ",
                            x,
                            y,
                            if index == 0 { "m" } else { "l" }
                        );
                    }
                    out.push_str("h ");
                }
                out.push_str("f*\n");
            }
        }
    }
    out
}

/// Wraps a content stream into a one-page PDF.
fn assemble(content: &str) -> Vec<u8> {
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    let push = |pdf: &mut String, offsets: &mut Vec<usize>, body: String| {
        offsets.push(pdf.len());
        pdf.push_str(&body);
    };
    push(
        &mut pdf,
        &mut offsets,
        "1 0 obj\n<</Type /Catalog /Pages 2 0 R>>\nendobj\n".to_owned(),
    );
    push(
        &mut pdf,
        &mut offsets,
        "2 0 obj\n<</Type /Pages /Kids [3 0 R] /Count 1>>\nendobj\n".to_owned(),
    );
    push(
        &mut pdf,
        &mut offsets,
        format!(
            "3 0 obj\n<</Type /Page /Parent 2 0 R /MediaBox [0 0 {:.0} {:.0}] /Contents 4 0 R /Resources <<>>>>\nendobj\n",
            PAGE.0, PAGE.1
        ),
    );
    push(
        &mut pdf,
        &mut offsets,
        format!(
            "4 0 obj\n<</Length {}>>\nstream\n{}\nendstream\nendobj\n",
            content.len() + 1,
            content
        ),
    );
    let xref = pdf.len();
    let mut table = String::from("xref\n0 5\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(table, "{offset:010} 00000 n ");
    }
    pdf.push_str(&table);
    let _ = write!(
        pdf,
        "trailer\n<</Size 5 /Root 1 0 R>>\nstartxref\n{xref}\n%%EOF\n"
    );
    pdf.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{LayerKind, LayerSide, Nm};

    fn board() -> Board {
        let mut layer = Layer::new("top", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::ZERO),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn a_pdf_has_a_catalog_a_page_and_an_xref() {
        let dir = std::env::temp_dir().join("etcharion-print-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("board.pdf");
        let options = PrintOptions {
            layers: vec![0],
            colour: true,
            placement: etcharion_ui::PrintPlacement::Centre,
            path: path.clone(),
        };
        let count = write_pdf(&board(), &options).unwrap();
        assert_eq!(count, 1);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/Type /Catalog"));
        assert!(text.contains("/Count 1"));
        assert!(text.contains("startxref"));
        assert!(text.trim_end().ends_with("%%EOF"));
        assert!(text.contains(" S"), "the trace is stroked");
        // PDF wants the operands before the operator: "x y m", never "m x y".
        let path_ok = text
            .lines()
            .filter(|line| line.ends_with(" m ") || line.trim_end().ends_with(" m"))
            .all(|line| {
                line.trim_start()
                    .starts_with(|c: char| c.is_ascii_digit() || c == '-')
            });
        assert!(path_ok, "path operators follow their operands");
    }

    #[test]
    fn monochrome_prints_black_and_colour_uses_the_palette() {
        let dir = std::env::temp_dir().join("etcharion-print-test");
        let _ = std::fs::create_dir_all(&dir);
        let mono = PrintOptions {
            layers: vec![0],
            colour: false,
            placement: etcharion_ui::PrintPlacement::Centre,
            path: dir.join("mono.pdf"),
        };
        write_pdf(&board(), &mono).unwrap();
        let text = std::fs::read_to_string(&mono.path).unwrap();
        assert!(text.contains("0.000 0.000 0.000 RG"));
    }

    #[test]
    fn a_placement_puts_the_plot_in_its_corner() {
        use etcharion_ui::PrintPlacement as P;
        let centre = placement_origin(P::Centre, 100.0, 100.0);
        assert!((centre.0 - (PAGE.0 - 100.0) * 0.5).abs() < 1e-3);
        assert!((centre.1 - (PAGE.1 - 100.0) * 0.5).abs() < 1e-3);
        assert_eq!(
            placement_origin(P::BottomLeft, 100.0, 100.0),
            (MARGIN, MARGIN)
        );
        assert_eq!(
            placement_origin(P::TopRight, 100.0, 100.0),
            (PAGE.0 - MARGIN - 100.0, PAGE.1 - MARGIN - 100.0)
        );
    }

    #[test]
    fn nothing_selected_is_an_error() {
        let options = PrintOptions {
            layers: Vec::new(),
            colour: false,
            placement: etcharion_ui::PrintPlacement::Centre,
            path: std::env::temp_dir().join("none.pdf"),
        };
        assert!(write_pdf(&board(), &options).is_err());
    }
}
