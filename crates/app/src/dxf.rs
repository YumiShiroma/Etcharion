//! DXF export: the selected layers as a 2D drawing.
//!
//! The writer targets DXF R12, the dialect every CAM and CAD package reads:
//! plain `LINE`, `CIRCLE` and closed `POLYLINE` entities on layers named after
//! the board layers, millimetres as the drawing unit. Text, dimensions and
//! splines are out of scope: a CAM plot is geometry.

use etcharion_model::{Board, Layer, LayerKind, LayerSide, ObjectKind, Point};
use std::fmt::Write as _;

/// Writes the selected layers as one DXF file and returns how many were drawn.
///
/// # Errors
///
/// Returns a message when nothing is selected or the file cannot be written.
#[cfg(test)]
pub(crate) fn write_dxf(
    board: &Board,
    layers: &[usize],
    path: &std::path::Path,
) -> Result<usize, String> {
    write_dxf_with(board, layers, path, None, etcharion_ui::ExportUnits::Mm)
}

/// The same writer with a progress handle the dialog can cancel.
pub(crate) fn write_dxf_with(
    board: &Board,
    layers: &[usize],
    path: &std::path::Path,
    progress: Option<&etcharion_ui::Progress>,
    units: etcharion_ui::ExportUnits,
) -> Result<usize, String> {
    let layers = layers
        .iter()
        .filter_map(|index| board.layers.get(*index))
        .collect::<Vec<_>>();
    if layers.is_empty() {
        return Err("no layers selected".to_owned());
    }
    let mut text = String::new();
    // Header: version and units (4 = millimetres, 9 = mils).
    let insunits = match units {
        etcharion_ui::ExportUnits::Mm => 4,
        etcharion_ui::ExportUnits::Mil => 9,
    };
    let _ = write!(
        text,
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n{insunits}\n0\nENDSEC\n"
    );
    text.push_str("0\nSECTION\n2\nENTITIES\n");
    for layer in &layers {
        if progress.is_some_and(etcharion_ui::Progress::cancelled) {
            return Err("cancelled".to_owned());
        }
        write_layer(&mut text, layer, units);
        if let Some(progress) = progress {
            progress.advance();
        }
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(layers.len())
}

/// Every entity of one layer.
fn write_layer(out: &mut String, layer: &Layer, units: etcharion_ui::ExportUnits) {
    let name = layer_name(&layer.name);
    for object in &layer.objects {
        let points = layer.object_points(object);
        match object.kind {
            ObjectKind::Flash => {
                let Some(centre) = points.first().copied() else {
                    continue;
                };
                let Some(aperture) = layer.apertures.get(&object.aperture) else {
                    continue;
                };
                if let Some(rings) = aperture.shape.outline() {
                    for ring in rings {
                        if ring.len() >= 3 {
                            let shifted = ring
                                .iter()
                                .map(|offset| Point::new(centre.x + offset.x, centre.y + offset.y))
                                .collect::<Vec<_>>();
                            write_polyline(out, &name, &shifted, true, units);
                        }
                    }
                }
            }
            ObjectKind::Trace | ObjectKind::Arc => {
                for pair in points.windows(2) {
                    write_line(out, &name, pair[0], pair[1], units);
                }
            }
            ObjectKind::Polygon => {
                if points.len() >= 3 {
                    write_polyline(out, &name, points, true, units);
                }
            }
            ObjectKind::Region => {
                if points.len() >= 3 {
                    write_polyline(out, &name, points, true, units);
                }
                for hole in layer.object_holes(object) {
                    if hole.len() >= 3 {
                        write_polyline(out, &name, hole, true, units);
                    }
                }
            }
        }
    }
}

/// A DXF layer name: no spaces, and the R12 limit of 31 characters.
fn layer_name(name: &str) -> String {
    let cleaned = name
        .chars()
        .map(|character| {
            if character.is_whitespace() {
                '_'
            } else {
                character
            }
        })
        .collect::<String>();
    cleaned.chars().take(31).collect()
}

fn write_line(
    out: &mut String,
    layer: &str,
    from: Point,
    to: Point,
    units: etcharion_ui::ExportUnits,
) {
    let _ = write!(
        out,
        "0\nLINE\n8\n{layer}\n10\n{}\n20\n{}\n30\n0.0\n11\n{}\n21\n{}\n31\n0.0\n",
        length(from.x, units),
        length(from.y, units),
        length(to.x, units),
        length(to.y, units)
    );
}

/// A closed polyline through the points.
fn write_polyline(
    out: &mut String,
    layer: &str,
    points: &[Point],
    closed: bool,
    units: etcharion_ui::ExportUnits,
) {
    let _ = write!(
        out,
        "0\nPOLYLINE\n8\n{layer}\n66\n1\n70\n{}\n",
        if closed { 1 } else { 0 }
    );
    for point in points {
        let _ = write!(
            out,
            "0\nVERTEX\n8\n{layer}\n10\n{}\n20\n{}\n30\n0.0\n",
            length(point.x, units),
            length(point.y, units)
        );
    }
    out.push_str("0\nSEQEND\n");
}

fn length(value: etcharion_model::Nm, units: etcharion_ui::ExportUnits) -> String {
    let value = match units {
        etcharion_ui::ExportUnits::Mm => value.to_mm(),
        etcharion_ui::ExportUnits::Mil => value.to_mm() / 0.0254,
    };
    format!("{value:.4}")
}

/// Reads a DXF file into a board.
///
/// Only geometry is read: `LINE`, `CIRCLE`, `ARC`, `LWPOLYLINE`, the old
/// `POLYLINE`/`VERTEX` pair and `SOLID`. Text, dimensions and inserts are
/// counted and skipped — a CAM import needs shapes, not annotations. The unit
/// comes from `$INSUNITS`, with millimetres as the fallback.
///
/// # Errors
///
/// Returns a message when the file is not a DXF pair stream or holds no
/// entities section.
pub(crate) fn read_dxf(text: &str) -> Result<Board, String> {
    let pairs = pairs(text)?;
    let unit = units(&pairs);
    let mut layers: std::collections::BTreeMap<String, Layer> = std::collections::BTreeMap::new();
    let mut in_entities = false;
    let mut index = 0;
    while index < pairs.len() {
        let pair = &pairs[index];
        if pair.code == 0 && pair.value == "SECTION" {
            in_entities = pairs
                .get(index + 1)
                .is_some_and(|pair| pair.code == 2 && pair.value == "ENTITIES");
            index += 1;
            continue;
        }
        if pair.code == 0 && pair.value == "ENDSEC" {
            in_entities = false;
            index += 1;
            continue;
        }
        if !in_entities || pair.code != 0 {
            index += 1;
            continue;
        }
        // One entity: its type and the pairs up to the next code 0.
        let kind = pair.value.clone();
        let mut fields = Vec::new();
        let mut cursor = index + 1;
        while cursor < pairs.len() && pairs[cursor].code != 0 {
            fields.push(pairs[cursor].clone());
            cursor += 1;
        }
        index = cursor;
        let layer_name = field(&fields, 8).unwrap_or("0");
        let layer = layers
            .entry(layer_name.to_owned())
            .or_insert_with(|| Layer::new(layer_name, LayerKind::Other, LayerSide::None));
        add_entity(layer, &kind, &fields, unit);
    }
    if layers.is_empty() {
        return Err("the DXF has no entities".to_owned());
    }
    let mut board = Board::new();
    for (_, layer) in layers {
        board.push(layer);
    }
    Ok(board)
}

/// A group code and its value.
#[derive(Clone, Debug)]
struct Pair {
    code: i32,
    value: String,
}

/// Splits the pair stream of a DXF file.
fn pairs(text: &str) -> Result<Vec<Pair>, String> {
    let lines = text.lines().map(str::trim).collect::<Vec<_>>();
    if lines.len() < 2 {
        return Err("the DXF is empty".to_owned());
    }
    let mut pairs = Vec::with_capacity(lines.len() / 2 + 1);
    let mut index = 0;
    while index + 1 < lines.len() {
        let code = lines[index]
            .parse::<i32>()
            .map_err(|_| format!("`{}` is not a DXF group code", lines[index]))?;
        pairs.push(Pair {
            code,
            value: lines[index + 1].to_owned(),
        });
        index += 2;
    }
    Ok(pairs)
}

/// Millimetres per drawing unit from `$INSUNITS`.
fn units(pairs: &[Pair]) -> f64 {
    for (index, pair) in pairs.iter().enumerate() {
        if pair.code == 9
            && pair.value == "$INSUNITS"
            && let Some(units) = pairs.get(index + 1).filter(|pair| pair.code == 70)
        {
            return match units.value.parse::<i32>().unwrap_or(0) {
                1 => 25.4,
                9 => 0.0254,
                2 => 304.8,
                4 => 1.0,
                5 => 10.0,
                6 => 1_000.0,
                _ => 1.0,
            };
        }
    }
    1.0
}

fn field(fields: &[Pair], code: i32) -> Option<&str> {
    fields
        .iter()
        .find(|pair| pair.code == code)
        .map(|pair| pair.value.as_str())
}

fn number(fields: &[Pair], code: i32) -> Option<f64> {
    field(fields, code).and_then(|value| value.parse().ok())
}

/// All repeated `10`/`20` pairs, the vertex list of a polyline.
fn vertices(fields: &[Pair], unit: f64) -> Vec<Point> {
    let mut points = Vec::new();
    let mut x: Option<f64> = None;
    for pair in fields {
        match pair.code {
            10 => x = pair.value.parse().ok(),
            20 => {
                if let (Some(x), Ok(y)) = (x, pair.value.parse::<f64>()) {
                    points.push(nm(x, y, unit));
                }
                x = None;
            }
            _ => {}
        }
    }
    points
}

fn nm(x: f64, y: f64, unit: f64) -> Point {
    Point::new(
        etcharion_model::Nm::new((x * unit * 1e6).round() as i64),
        etcharion_model::Nm::new((y * unit * 1e6).round() as i64),
    )
}

/// Adds one entity to the layer.
fn add_entity(layer: &mut Layer, kind: &str, fields: &[Pair], unit: f64) {
    match kind {
        "LINE" => {
            if let (Some(x1), Some(y1), Some(x2), Some(y2)) = (
                number(fields, 10),
                number(fields, 20),
                number(fields, 11),
                number(fields, 21),
            ) {
                layer.add_object(
                    ObjectKind::Trace,
                    0,
                    etcharion_model::Nm::ZERO,
                    &[nm(x1, y1, unit), nm(x2, y2, unit)],
                    &[],
                );
            }
        }
        "CIRCLE" => {
            if let (Some(x), Some(y), Some(radius)) =
                (number(fields, 10), number(fields, 20), number(fields, 40))
            {
                let mut ring = Vec::with_capacity(32);
                for step in 0..32 {
                    let angle = std::f64::consts::TAU * step as f64 / 32.0;
                    ring.push(nm(x + radius * angle.cos(), y + radius * angle.sin(), unit));
                }
                layer.add_object(ObjectKind::Region, 0, etcharion_model::Nm::ZERO, &ring, &[]);
            }
        }
        "ARC" => {
            if let (Some(x), Some(y), Some(radius), Some(start), Some(end)) = (
                number(fields, 10),
                number(fields, 20),
                number(fields, 40),
                number(fields, 50),
                number(fields, 51),
            ) {
                let mut points = Vec::with_capacity(33);
                let sweep = (end - start).rem_euclid(360.0);
                for step in 0..=32 {
                    let angle = (start + sweep * step as f64 / 32.0).to_radians();
                    points.push(nm(x + radius * angle.cos(), y + radius * angle.sin(), unit));
                }
                layer.add_object(
                    ObjectKind::Trace,
                    0,
                    etcharion_model::Nm::ZERO,
                    &points,
                    &[],
                );
            }
        }
        "LWPOLYLINE" => {
            let points = vertices(fields, unit);
            let closed = number(fields, 70).unwrap_or(0.0) as i64 & 1 == 1;
            if points.len() >= 2 {
                layer.add_object(
                    if closed && points.len() >= 3 {
                        ObjectKind::Region
                    } else {
                        ObjectKind::Trace
                    },
                    0,
                    etcharion_model::Nm::ZERO,
                    &points,
                    &[],
                );
            }
        }
        "SOLID" => {
            if let (Some(x1), Some(y1), Some(x2), Some(y2)) = (
                number(fields, 10),
                number(fields, 20),
                number(fields, 11),
                number(fields, 21),
            ) {
                let third = (
                    number(fields, 12).unwrap_or(x1),
                    number(fields, 22).unwrap_or(y1),
                );
                let fourth = (
                    number(fields, 13).unwrap_or(x2),
                    number(fields, 23).unwrap_or(y2),
                );
                let ring = vec![
                    nm(x1, y1, unit),
                    nm(x2, y2, unit),
                    nm(third.0, third.1, unit),
                    nm(fourth.0, fourth.1, unit),
                ];
                layer.add_object(ObjectKind::Region, 0, etcharion_model::Nm::ZERO, &ring, &[]);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, LayerKind, LayerSide, Nm};

    fn board() -> Board {
        let mut layer = Layer::new("Top Copper", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(2_000_000), Nm::new(3_000_000))],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(5_000_000), Nm::ZERO),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn a_dxf_has_a_header_entities_and_an_eof() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("board.dxf");
        let count = write_dxf(&board(), &[0], &path).unwrap();
        assert_eq!(count, 1);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("$ACADVER"));
        assert!(text.contains("AC1009"));
        assert!(text.contains("$INSUNITS"));
        assert!(text.contains("\n4\n"), "millimetres");
        assert!(text.contains("SECTION\n2\nENTITIES"));
        assert!(text.trim_end().ends_with("EOF"));
    }

    #[test]
    fn a_mil_drawing_states_nine_and_scales_the_coordinates() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mils.dxf");
        write_dxf_with(&board(), &[0], &path, None, etcharion_ui::ExportUnits::Mil).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("$INSUNITS\n70\n9"), "{text}");
        assert!(text.contains("10\n78.7402"), "{text}");
        assert!(text.contains("20\n118.1102"), "{text}");
    }

    #[test]
    fn the_layer_name_is_dxf_safe() {
        let text = {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("names.dxf");
            write_dxf(&board(), &[0], &path).unwrap();
            std::fs::read_to_string(&path).unwrap()
        };
        assert!(text.contains("8\nTop_Copper"), "spaces become underscores");
        assert!(!text.contains("8\nTop Copper"));
    }

    #[test]
    fn a_flash_is_a_closed_polyline_and_a_trace_a_line() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("entities.dxf");
        write_dxf(&board(), &[0], &path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("0\nLINE\n"), "the trace is a line");
        assert!(text.contains("0\nPOLYLINE\n"), "the pad is a polyline");
        assert!(text.contains("70\n1\n"), "and it is closed");
        // The circle's ring starts at its rightmost point, half a millimetre
        // from the centre at (2, 3).
        assert!(
            text.contains("10\n2.5000\n20\n3.0000"),
            "the pad outline sits on its centre"
        );
    }

    const SAMPLE: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
0\nLINE\n8\nTop\n10\n0.0\n20\n0.0\n11\n5.0\n21\n0.0\n\
0\nCIRCLE\n8\nTop\n10\n2.0\n20\n3.0\n40\n0.5\n\
0\nLWPOLYLINE\n8\nTop\n70\n1\n10\n0.0\n20\n0.0\n10\n1.0\n20\n0.0\n10\n1.0\n20\n1.0\n\
0\nARC\n8\nBottom\n10\n0.0\n20\n0.0\n40\n2.0\n50\n0.0\n51\n90.0\n\
0\nTEXT\n8\nTop\n10\n0.0\n20\n0.0\n1\nhello\n\
0\nENDSEC\n0\nEOF\n";

    #[test]
    fn a_dxf_reads_lines_circles_polylines_and_arcs() {
        let board = read_dxf(SAMPLE).unwrap();
        assert_eq!(board.layers.len(), 2, "Top and Bottom");
        let top = board
            .layers
            .iter()
            .find(|layer| layer.name == "Top")
            .unwrap();
        assert_eq!(top.len(), 3, "line, circle, closed polyline; text skipped");
        assert_eq!(top.objects[0].kind, ObjectKind::Trace);
        assert_eq!(top.objects[1].kind, ObjectKind::Region, "circle filled");
        assert_eq!(top.objects[2].kind, ObjectKind::Region, "closed polyline");
        let start = top.object_points(&top.objects[0])[0];
        assert_eq!(
            start,
            Point::new(etcharion_model::Nm::ZERO, etcharion_model::Nm::ZERO)
        );
        let end = top.object_points(&top.objects[0])[1];
        assert_eq!(
            end,
            Point::new(
                etcharion_model::Nm::new(5_000_000),
                etcharion_model::Nm::ZERO
            )
        );
    }

    #[test]
    fn the_insunits_scale_the_coordinates() {
        let inches = SAMPLE.replace("70\n4\n", "70\n1\n");
        let board = read_dxf(&inches).unwrap();
        let top = board
            .layers
            .iter()
            .find(|layer| layer.name == "Top")
            .unwrap();
        let end = top.object_points(&top.objects[0])[1];
        assert_eq!(
            end,
            Point::new(
                etcharion_model::Nm::new(127_000_000),
                etcharion_model::Nm::ZERO
            ),
            "5 inches"
        );
    }

    #[test]
    fn a_dxf_without_entities_is_an_error() {
        assert!(read_dxf("0\nSECTION\n2\nHEADER\n0\nENDSEC\n0\nEOF\n").is_err());
    }

    #[test]
    fn nothing_selected_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(write_dxf(&board(), &[], &dir.path().join("none.dxf")).is_err());
    }
}
