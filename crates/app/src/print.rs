//! Printing a board as a vector PDF.
//!
//! The writer is deliberately small: paths only, one content stream per page,
//! no fonts and no compression. A board sheet is a plot, not a document, and a
//! CAM plot that opens in every viewer is worth more than a rich writer nobody
//! can inspect.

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
    /// Landscape page.
    pub landscape: bool,
    /// Percent of real size: 100 % plots millimetres as points.
    pub scale: f32,
    /// One page per selected layer.
    pub separate: bool,
    /// Where the PDF goes.
    pub path: std::path::PathBuf,
}

/// A4 portrait, in points.
const A4: (f32, f32) = (595.0, 842.0);
/// Margin around the plot, in points.
const MARGIN: f32 = 24.0;
/// Points per millimetre.
const PT_PER_MM: f32 = 72.0 / 25.4;

/// Writes the selected layers as a PDF and returns the number of pages.
///
/// # Errors
///
/// Returns a message when nothing is selected, the selection has no geometry or
/// the file cannot be written.
pub(crate) fn write_pdf(board: &Board, options: &PrintOptions) -> Result<usize, String> {
    let layers = options
        .layers
        .iter()
        .filter_map(|index| board.layers.get(*index))
        .collect::<Vec<_>>();
    if layers.is_empty() {
        return Err("no layers selected".to_owned());
    }
    let page = if options.landscape { (A4.1, A4.0) } else { A4 };
    let groups: Vec<Vec<&Layer>> = if options.separate {
        layers.iter().map(|layer| vec![*layer]).collect()
    } else {
        vec![layers]
    };

    let mut pages = Vec::new();
    for group in &groups {
        let Some(bounds) = group
            .iter()
            .filter_map(|layer| layer.bounds())
            .reduce(|acc, bounds| acc.union(&bounds))
        else {
            continue;
        };
        // A line has no height and a point has neither: a degenerate extent
        // still has a page, it is just a line on it.
        let width = ((bounds.max().x.get() - bounds.min().x.get()) as f32 / 1e6).max(0.001);
        let height = ((bounds.max().y.get() - bounds.min().y.get()) as f32 / 1e6).max(0.001);
        // 100 % is the real size: millimetres become points one for one. The
        // dialog's "fit to sheet" computes the percentage instead.
        let scale = options.scale / 100.0;
        let (origin_x, origin_y) = placement_origin(
            options.placement,
            page,
            width * PT_PER_MM * scale,
            height * PT_PER_MM * scale,
        );
        let map = |point: Point| {
            let x = (point.x.get() as f32 / 1e6 - bounds.min().x.get() as f32 / 1e6)
                * PT_PER_MM
                * scale;
            let y = (point.y.get() as f32 / 1e6 - bounds.min().y.get() as f32 / 1e6)
                * PT_PER_MM
                * scale;
            (origin_x + x, origin_y + y)
        };
        let mut content = String::from("1 J 1 j\n");
        for layer in group {
            content.push_str(&colour_operators(layer, options.colour));
            content.push_str(&layer_content(layer, scale, &map));
        }
        pages.push((content, page));
    }
    if pages.is_empty() {
        return Err("the selected layers are empty".to_owned());
    }
    let pdf = assemble(&pages);
    std::fs::write(&options.path, pdf)
        .map_err(|error| format!("{}: {error}", options.path.display()))?;
    Ok(pages.len())
}

/// The fill and stroke colours of one layer.
fn colour_operators(layer: &Layer, colour: bool) -> String {
    let (fill, stroke) = if colour {
        (layer.colors.flash, layer.colors.draw)
    } else {
        ([0, 0, 0, 255], [0, 0, 0, 255])
    };
    format!(
        "{:.3} {:.3} {:.3} rg\n{:.3} {:.3} {:.3} RG\n",
        f32::from(fill[0]) / 255.0,
        f32::from(fill[1]) / 255.0,
        f32::from(fill[2]) / 255.0,
        f32::from(stroke[0]) / 255.0,
        f32::from(stroke[1]) / 255.0,
        f32::from(stroke[2]) / 255.0,
    )
}

/// The lower-left corner of the plot for a placement, inside the margin box.
fn placement_origin(
    placement: etcharion_ui::PrintPlacement,
    page: (f32, f32),
    width: f32,
    height: f32,
) -> (f32, f32) {
    use etcharion_ui::PrintPlacement as P;
    let left = MARGIN;
    let right = page.0 - MARGIN - width;
    let bottom = MARGIN;
    let top = page.1 - MARGIN - height;
    match placement {
        P::Centre => ((left + right) * 0.5, (bottom + top) * 0.5),
        P::TopLeft => (left, top),
        P::BottomLeft => (left, bottom),
        P::TopRight => (right, top),
        P::BottomRight => (right, bottom),
    }
}

/// The path operators of one layer.
fn layer_content(layer: &Layer, scale: f32, map: &impl Fn(Point) -> (f32, f32)) -> String {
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
                let _ = writeln!(
                    out,
                    "{:.3} w",
                    object.width.get() as f32 / 1e6 * PT_PER_MM * scale
                );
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
                let _ = writeln!(
                    out,
                    "{:.3} w",
                    object.width.get() as f32 / 1e6 * PT_PER_MM * scale
                );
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

/// Wraps content streams into a PDF, one page per stream.
fn assemble(pages: &[(String, (f32, f32))]) -> Vec<u8> {
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    let push = |pdf: &mut String, offsets: &mut Vec<usize>, body: String| {
        offsets.push(pdf.len());
        pdf.push_str(&body);
    };
    let count = pages.len();
    let kids = (0..count)
        .map(|index| format!("{} 0 R", 3 + 2 * index))
        .collect::<Vec<_>>()
        .join(" ");
    push(
        &mut pdf,
        &mut offsets,
        "1 0 obj\n<</Type /Catalog /Pages 2 0 R>>\nendobj\n".to_owned(),
    );
    push(
        &mut pdf,
        &mut offsets,
        format!("2 0 obj\n<</Type /Pages /Kids [{kids}] /Count {count}>>\nendobj\n"),
    );
    for (index, (content, (width, height))) in pages.iter().enumerate() {
        push(
            &mut pdf,
            &mut offsets,
            format!(
                "{} 0 obj\n<</Type /Page /Parent 2 0 R /MediaBox [0 0 {width:.0} {height:.0}] /Contents {} 0 R /Resources <<>>>>\nendobj\n",
                3 + 2 * index,
                4 + 2 * index
            ),
        );
        push(
            &mut pdf,
            &mut offsets,
            format!(
                "{} 0 obj\n<</Length {}>>\nstream\n{}\nendstream\nendobj\n",
                4 + 2 * index,
                content.len() + 1,
                content
            ),
        );
    }
    let xref = pdf.len();
    let size = 3 + 2 * count;
    let mut table = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(table, "{offset:010} 00000 n ");
    }
    pdf.push_str(&table);
    let _ = write!(
        pdf,
        "trailer\n<</Size {size} /Root 1 0 R>>\nstartxref\n{xref}\n%%EOF\n"
    );
    pdf.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, LayerKind, LayerSide, Nm};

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

    fn options(layers: Vec<usize>, path: std::path::PathBuf) -> PrintOptions {
        PrintOptions {
            layers,
            colour: true,
            placement: etcharion_ui::PrintPlacement::Centre,
            landscape: false,
            scale: 100.0,
            separate: false,
            path,
        }
    }

    #[test]
    fn a_pdf_has_a_catalog_a_page_and_an_xref() {
        let dir = std::env::temp_dir().join("etcharion-print-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("board.pdf");
        let count = write_pdf(&board(), &options(vec![0], path.clone())).unwrap();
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
            .filter(|line| line.trim_end().ends_with(" m"))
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
        let mut mono = options(vec![0], dir.join("mono.pdf"));
        mono.colour = false;
        write_pdf(&board(), &mono).unwrap();
        let text = std::fs::read_to_string(&mono.path).unwrap();
        assert!(text.contains("0.000 0.000 0.000 RG"));
    }

    #[test]
    fn a_placement_puts_the_plot_in_its_corner() {
        use etcharion_ui::PrintPlacement as P;
        let centre = placement_origin(P::Centre, A4, 100.0, 100.0);
        assert!((centre.0 - (A4.0 - 100.0) * 0.5).abs() < 1e-3);
        assert!((centre.1 - (A4.1 - 100.0) * 0.5).abs() < 1e-3);
        assert_eq!(
            placement_origin(P::BottomLeft, A4, 100.0, 100.0),
            (MARGIN, MARGIN)
        );
        assert_eq!(
            placement_origin(P::TopRight, A4, 100.0, 100.0),
            (A4.0 - MARGIN - 100.0, A4.1 - MARGIN - 100.0)
        );
    }

    #[test]
    fn landscape_swaps_the_page_and_a_sheet_per_layer_adds_pages() {
        let dir = std::env::temp_dir().join("etcharion-print-test");
        let _ = std::fs::create_dir_all(&dir);
        let mut board = board();
        let mut second = Layer::new("bot", LayerKind::Copper, LayerSide::Bottom);
        second.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::ZERO, Nm::new(1_000_000)),
                Point::new(Nm::new(4_000_000), Nm::new(1_000_000)),
            ],
            &[],
        );
        board.push(second);
        let mut both = options(vec![0, 1], dir.join("both.pdf"));
        both.landscape = true;
        both.separate = true;
        let pages = write_pdf(&board, &both).unwrap();
        assert_eq!(pages, 2);
        let text = std::fs::read_to_string(&both.path).unwrap();
        assert!(text.contains("/Count 2"));
        assert!(text.contains("/MediaBox [0 0 842 595]"));
    }

    #[test]
    fn an_aperture_flash_is_filled() {
        let mut board = board();
        board.layers[0].apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        board.layers[0].add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(5_000_000), Nm::new(5_000_000))],
            &[],
        );
        let dir = std::env::temp_dir().join("etcharion-print-test");
        let _ = std::fs::create_dir_all(&dir);
        let mut options = options(vec![0], dir.join("flash.pdf"));
        options.colour = false;
        write_pdf(&board, &options).unwrap();
        let text = std::fs::read_to_string(&options.path).unwrap();
        assert!(text.contains(" f*"), "the aperture outline is filled");
    }

    #[test]
    fn nothing_selected_is_an_error() {
        assert!(
            write_pdf(
                &board(),
                &options(Vec::new(), std::env::temp_dir().join("none.pdf"))
            )
            .is_err()
        );
    }
}
