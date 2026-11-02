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
pub(crate) fn write_dxf(
    board: &Board,
    layers: &[usize],
    path: &std::path::Path,
) -> Result<usize, String> {
    let layers = layers
        .iter()
        .filter_map(|index| board.layers.get(*index))
        .collect::<Vec<_>>();
    if layers.is_empty() {
        return Err("no layers selected".to_owned());
    }
    let mut text = String::new();
    // Header: version and units (4 = millimetres).
    text.push_str(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n",
    );
    text.push_str("0\nSECTION\n2\nENTITIES\n");
    for layer in &layers {
        write_layer(&mut text, layer);
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(layers.len())
}

/// Every entity of one layer.
fn write_layer(out: &mut String, layer: &Layer) {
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
                            write_polyline(out, &name, &shifted, true);
                        }
                    }
                }
            }
            ObjectKind::Trace | ObjectKind::Arc => {
                for pair in points.windows(2) {
                    write_line(out, &name, pair[0], pair[1]);
                }
            }
            ObjectKind::Polygon => {
                if points.len() >= 3 {
                    write_polyline(out, &name, points, true);
                }
            }
            ObjectKind::Region => {
                if points.len() >= 3 {
                    write_polyline(out, &name, points, true);
                }
                for hole in layer.object_holes(object) {
                    if hole.len() >= 3 {
                        write_polyline(out, &name, hole, true);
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

fn write_line(out: &mut String, layer: &str, from: Point, to: Point) {
    let _ = write!(
        out,
        "0\nLINE\n8\n{layer}\n10\n{}\n20\n{}\n30\n0.0\n11\n{}\n21\n{}\n31\n0.0\n",
        mm(from.x),
        mm(from.y),
        mm(to.x),
        mm(to.y)
    );
}

/// A closed polyline through the points.
fn write_polyline(out: &mut String, layer: &str, points: &[Point], closed: bool) {
    let _ = write!(
        out,
        "0\nPOLYLINE\n8\n{layer}\n66\n1\n70\n{}\n",
        if closed { 1 } else { 0 }
    );
    for point in points {
        let _ = write!(
            out,
            "0\nVERTEX\n8\n{layer}\n10\n{}\n20\n{}\n30\n0.0\n",
            mm(point.x),
            mm(point.y)
        );
    }
    out.push_str("0\nSEQEND\n");
}

fn mm(value: etcharion_model::Nm) -> String {
    format!("{:.4}", value.get() as f64 / 1e6)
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
        let dir = std::env::temp_dir().join("etcharion-dxf-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("board.dxf");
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
    fn the_layer_name_is_dxf_safe() {
        let text = {
            let dir = std::env::temp_dir().join("etcharion-dxf-test");
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("names.dxf");
            write_dxf(&board(), &[0], &path).unwrap();
            std::fs::read_to_string(&path).unwrap()
        };
        assert!(text.contains("8\nTop_Copper"), "spaces become underscores");
        assert!(!text.contains("8\nTop Copper"));
    }

    #[test]
    fn a_flash_is_a_closed_polyline_and_a_trace_a_line() {
        let dir = std::env::temp_dir().join("etcharion-dxf-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("entities.dxf");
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
    fn nothing_selected_is_an_error() {
        let dir = std::env::temp_dir().join("etcharion-dxf-test");
        let _ = std::fs::create_dir_all(&dir);
        assert!(write_dxf(&board(), &[], &dir.join("none.dxf")).is_err());
    }
}
