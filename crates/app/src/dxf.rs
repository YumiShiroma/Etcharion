//! DXF export: the selected layers as a 2D drawing.
//!
//! The writer targets DXF R12, the dialect every CAM and CAD package reads:
//! plain `LINE`, `CIRCLE` and closed `POLYLINE` entities on layers named after
//! the board layers, millimetres as the drawing unit. Text, dimensions and
//! splines are out of scope: a CAM plot is geometry.

use etcharion_model::{Board, Layer, ObjectKind, Point};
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

    #[test]
    fn the_written_drawing_reads_back_as_geometry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("roundtrip.dxf");
        write_dxf(&board(), &[0], &path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let read = etcharion_dxf::read_dxf(&text).unwrap();
        assert_eq!(read.layers.len(), 1);
        let layer = &read.layers[0];
        assert_eq!(layer.name, "Top_Copper");
        assert_eq!(layer.len(), 2, "the pad outline and the trace");
        assert!(
            layer
                .objects
                .iter()
                .any(|object| object.kind == ObjectKind::Region)
        );
        assert!(
            layer
                .objects
                .iter()
                .any(|object| object.kind == ObjectKind::Trace)
        );
    }

    #[test]
    fn nothing_selected_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(write_dxf(&board(), &[], &dir.path().join("none.dxf")).is_err());
    }
}
