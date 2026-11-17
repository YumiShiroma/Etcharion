//! Writing a board as an ODB++ job directory.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use etcharion_model::{ApertureShape, Nm, ObjectKind, Point};

use crate::OdbError;

/// Writes a board as an ODB++ job directory.
///
/// The layout is the one the reader expects: `matrix/matrix` plus
/// `steps/pcb/layers/<name>/features`. Symbol sizes are written in micrometres,
/// matching the KiCad convention the reader assumes.
///
/// # Errors
///
/// Returns [`OdbError::Io`] when the directory cannot be created or written.
pub fn write(board: &etcharion_model::Board, root: &Path) -> Result<(), OdbError> {
    let steps = root.join("steps").join("pcb");
    std::fs::create_dir_all(root.join("matrix")).map_err(|source| io(root, source))?;
    std::fs::create_dir_all(steps.join("layers")).map_err(|source| io(root, source))?;

    write_matrix(root, board)?;

    for layer in &board.layers {
        let directory = steps.join("layers").join(layer.name.to_lowercase());
        std::fs::create_dir_all(&directory).map_err(|source| io(&directory, source))?;
        write_layer(&directory, layer)?;
    }

    if !board.components.is_empty() {
        write_components(&steps, board)?;
    }

    Ok(())
}

/// The `matrix/matrix` file: one LAYER block per board layer.
fn write_matrix(root: &Path, board: &etcharion_model::Board) -> Result<(), OdbError> {
    let mut matrix = String::from("STEP {\n    COL=1\n    NAME=PCB\n}\n\n");
    for (row, layer) in board.layers.iter().enumerate() {
        let _ = write!(
            matrix,
            "LAYER {{\n    ROW={}\n    CONTEXT=BOARD\n    TYPE={}\n    NAME={}\n    POLARITY={}\n}}\n\n",
            row + 1,
            odb_type(layer.kind()),
            layer.name,
            match layer.polarity {
                etcharion_model::Polarity::Negative => "NEGATIVE",
                etcharion_model::Polarity::Positive => "POSITIVE",
            }
        );
    }
    std::fs::write(root.join("matrix").join("matrix"), matrix).map_err(|source| io(root, source))
}

/// One layer's `features` file.
fn write_layer(directory: &Path, layer: &etcharion_model::Layer) -> Result<(), OdbError> {
    let text = features_text(layer);
    std::fs::write(directory.join("features"), text).map_err(|source| io(directory, source))
}

/// The `features` file of one layer, count included.
///
/// The header counts what the body writes, not what the layer holds: a shape
/// without an ODB++ symbol - a polygon, a macro, a donut - is left out, and a
/// count that included it made a reader expect features that are not there.
fn features_text(layer: &etcharion_model::Layer) -> String {
    let mut codes = BTreeMap::new();
    let mut symbols = String::new();
    for (index, (code, aperture)) in layer.apertures.iter().enumerate() {
        if let Some(symbol) = symbol_text(&aperture.shape) {
            let _ = writeln!(symbols, "${index} {symbol}");
            codes.insert(*code, index);
        }
    }
    let mut body = String::new();
    let mut features = 0usize;
    for object in &layer.objects {
        let before = body.len();
        match object.kind {
            ObjectKind::Flash => {
                let points = layer.object_points(object);
                let Some(centre) = points.first() else {
                    continue;
                };
                let Some(index) = codes.get(&object.aperture) else {
                    continue;
                };
                body.push_str("P ");
                push_mm_text(&mut body, centre.x.get());
                body.push(' ');
                push_mm_text(&mut body, centre.y.get());
                let _ = writeln!(body, " {index} P 0 8 0.0");
            }
            ObjectKind::Trace | ObjectKind::Arc => {
                write_trace_feature(&mut body, layer, object, &codes);
            }
            ObjectKind::Polygon => {
                write_polygon_feature(&mut body, layer, object, &codes);
            }
            ObjectKind::Region => {}
        }
        if body.len() > before {
            features += 1;
        }
    }
    let mut text = String::from("UNITS=MM\n");
    text.push_str(&symbols);
    let _ = writeln!(text, "F {features}\n");
    text.push_str(&body);
    text
}

/// The net names and the component files, when the board has components.
fn write_components(steps: &Path, board: &etcharion_model::Board) -> Result<(), OdbError> {
    let mut nets = BTreeMap::new();
    for component in &board.components {
        for pin in &component.pins {
            if let Some(net) = &pin.net
                && !nets.contains_key(net)
            {
                let index = nets.len() + 1;
                nets.insert(net.clone(), index);
            }
        }
    }
    if !nets.is_empty() {
        let directory = steps.join("netlists").join("cadnet");
        std::fs::create_dir_all(&directory).map_err(|source| io(&directory, source))?;
        let mut text = String::from("$0 $NONE$\n");
        for (name, index) in &nets {
            let _ = writeln!(text, "${index} {name}");
        }
        std::fs::write(directory.join("netlist"), text).map_err(|source| io(&directory, source))?;
    }

    let mut top = String::from("UNITS=MM\n\n");
    let mut bottom = String::from("UNITS=MM\n\n");
    let mut top_id = 0;
    let mut bottom_id = 0;
    for component in &board.components {
        let (text, id) = if component.side == etcharion_model::LayerSide::Bottom {
            bottom_id += 1;
            (&mut bottom, bottom_id - 1)
        } else {
            top_id += 1;
            (&mut top, top_id - 1)
        };
        write_component(text, component, id, &nets);
    }
    for (name, text, count) in [
        ("comp_+_top", &top, top_id),
        ("comp_+_bot", &bottom, bottom_id),
    ] {
        if count == 0 {
            continue;
        }
        let directory = steps.join("layers").join(name);
        std::fs::create_dir_all(&directory).map_err(|source| io(&directory, source))?;
        std::fs::write(directory.join("components"), text)
            .map_err(|source| io(&directory, source))?;
    }
    Ok(())
}

/// One `CMP` record with its properties and `TOP` pins.
fn write_component(
    text: &mut String,
    component: &etcharion_model::Component,
    id: usize,
    nets: &BTreeMap<String, usize>,
) {
    let side = if component.side == etcharion_model::LayerSide::Bottom {
        "M"
    } else {
        "N"
    };
    let _ = write!(text, "CMP {id} ");
    push_mm_text(text, component.position.x.get());
    text.push(' ');
    push_mm_text(text, component.position.y.get());
    let _ = writeln!(
        text,
        " {} {side} {} {} ;0=1",
        component.rotation.get(),
        component.reference,
        component.footprint.replace(' ', "_")
    );
    let _ = writeln!(text, "PRP Value '{}'", component.value.replace('\'', ""));
    for (key, value) in &component.properties {
        if key == "Value" {
            continue;
        }
        let _ = writeln!(text, "PRP {key} '{}'", value.replace('\'', ""));
    }
    for (pin_index, pin) in component.pins.iter().enumerate() {
        let net = pin
            .net
            .as_ref()
            .and_then(|name| nets.get(name))
            .copied()
            .unwrap_or(0);
        let _ = write!(text, "TOP {pin_index} ");
        push_mm_text(text, pin.position.x.get());
        text.push(' ');
        push_mm_text(text, pin.position.y.get());
        let _ = writeln!(
            text,
            " {} {side} {net} 0 {}",
            pin.rotation.get(),
            pin.number.replace(' ', "_")
        );
    }
}

/// The I/O error the writer reports, with the path it failed on.
fn io(path: &Path, source: std::io::Error) -> OdbError {
    OdbError::Io {
        path: path.display().to_string(),
        source,
    }
}

/// Writes a trace as one line feature.
fn write_trace_feature(
    text: &mut String,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    codes: &BTreeMap<u32, usize>,
) {
    let points = layer.object_points(object);
    if points.len() < 2 {
        return;
    }
    let Some(index) = codes.get(&object.aperture) else {
        return;
    };
    push_line_feature(text, points[0], points[1], *index);
}

/// Writes one line feature between two points.
fn push_line_feature(text: &mut String, from: Point, to: Point, index: usize) {
    text.push_str("L ");
    push_mm_text(text, from.x.get());
    text.push(' ');
    push_mm_text(text, from.y.get());
    text.push(' ');
    push_mm_text(text, to.x.get());
    text.push(' ');
    push_mm_text(text, to.y.get());
    let _ = writeln!(text, " {index} P 0");
}

/// Writes a closed stroked polygon as one line feature per edge.
fn write_polygon_feature(
    text: &mut String,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    codes: &BTreeMap<u32, usize>,
) {
    let points = layer.object_points(object);
    if points.len() < 3 {
        return;
    }
    let Some(index) = codes.get(&object.aperture) else {
        return;
    };
    for pair in points.windows(2) {
        push_line_feature(text, pair[0], pair[1], *index);
    }
    let last = points[points.len() - 1];
    push_line_feature(text, last, points[0], *index);
}

fn odb_type(kind: etcharion_model::LayerKind) -> &'static str {
    use etcharion_model::LayerKind;
    match kind {
        LayerKind::Copper => "SIGNAL",
        LayerKind::SolderMask => "SOLDER_MASK",
        LayerKind::Silkscreen => "SILK_SCREEN",
        LayerKind::Paste => "SOLDER_PASTE",
        LayerKind::Drill => "DRILL",
        LayerKind::Outline => "ROUT",
        LayerKind::Mechanical => "DOCUMENT",
        LayerKind::Other => "DOCUMENT",
    }
}

fn symbol_text(shape: &ApertureShape) -> Option<String> {
    let um = |value: i64| format!("{:.1}", value as f64 / 1_000.0);
    match shape {
        ApertureShape::Circle { diameter } => Some(format!("r{}", um(diameter.get()))),
        ApertureShape::Rectangle { width, height, .. } => {
            Some(format!("rect{}x{}", um(width.get()), um(height.get())))
        }
        ApertureShape::Obround { width, height, .. } => {
            Some(format!("oval{}x{}", um(width.get()), um(height.get())))
        }
        ApertureShape::RoundedRectangle { width, height, .. } => {
            Some(format!("rect{}x{}", um(width.get()), um(height.get())))
        }
        ApertureShape::Polygon { .. }
        | ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => None,
    }
}

/// Writes a length in millimetres, with trailing zeroes trimmed.
fn push_mm_text(out: &mut String, value: i64) {
    let start = out.len();
    let _ = write!(out, "{:.6}", Nm::new(value).to_mm());
    while out.len() > start && out.ends_with('0') {
        out.pop();
    }
    if out.len() > start && out.ends_with('.') {
        out.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read;
    use etcharion_model::{Deg, Layer, LayerKind, LayerSide};

    #[test]
    fn the_feature_count_skips_what_has_no_symbol() {
        // A donut has no ODB++ symbol, so its flash is left out; counting the
        // layer's objects made the header promise a feature the body lacks.
        use etcharion_model::{
            Aperture, ApertureShape, Deg, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
        };
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        let shapes = [
            ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
            ApertureShape::Donut {
                width: Nm::new(2_000_000),
                height: Nm::new(2_000_000),
                thickness: Nm::new(500_000),
                rotation: Deg::ZERO,
            },
        ];
        for (code, shape) in shapes.into_iter().enumerate() {
            let code = 10 + code as u32;
            layer.apertures.insert(code, Aperture { code, shape });
            layer.add_object(
                ObjectKind::Flash,
                code,
                Nm::ZERO,
                &[Point::new(Nm::ZERO, Nm::ZERO)],
                &[],
            );
        }
        let text = features_text(&layer);
        let header = text.lines().find(|line| line.starts_with("F "));
        assert_eq!(header, Some("F 1"), "{text}");
        assert_eq!(text.matches("\nP ").count(), 1, "{text}");
    }

    #[test]
    fn a_written_job_reads_back() {
        use etcharion_model::{Aperture, ApertureShape};

        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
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
            &[Point::new(Nm::new(1_500_000), Nm::new(-2_000_000))],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(1_000_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(5_000_000), Nm::new(0)),
            ],
            &[],
        );
        let mut board = etcharion_model::Board::new();
        board.push(layer);

        let root = std::env::temp_dir().join("etcharion-odb-write-test");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        write(&board, &root).unwrap();

        let parsed = read(&root).unwrap();
        assert_eq!(parsed.stats.layers, 1);
        assert_eq!(parsed.stats.pads, 1);
        assert_eq!(parsed.stats.lines, 1);
        assert_eq!(parsed.board.layers[0].kind(), LayerKind::Copper);
        assert_eq!(parsed.board.layers[0].side, LayerSide::Top);
        assert_eq!(parsed.board.object_count(), 2);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn components_round_trip_through_the_writer() {
        use etcharion_model::{Aperture, Component, ComponentPin, Nm, Point};

        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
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
            &[Point::new(Nm::new(1_000_000), Nm::new(1_000_000))],
            &[],
        );
        let mut board = etcharion_model::Board::new();
        board.push(layer);

        let mut component = Component::new(
            "R1",
            "10k",
            "R0402",
            LayerSide::Top,
            Point::new(Nm::new(5_000_000), Nm::new(6_000_000)),
            Deg::ZERO,
        );
        let mut first = ComponentPin::new("1", Point::new(Nm::new(5_000_000), Nm::new(6_000_000)));
        first.net = Some("GND".to_owned());
        let mut second = ComponentPin::new("2", Point::new(Nm::new(6_000_000), Nm::new(6_000_000)));
        second.net = Some("VCC".to_owned());
        component.pins.push(first);
        component.pins.push(second);
        board.components.push(component);

        let root = std::env::temp_dir().join(format!("etcharion-odb-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        write(&board, &root).unwrap();
        let parsed = read(&root).unwrap();
        assert_eq!(parsed.board.components.len(), 1);
        assert_eq!(parsed.board.components[0].reference, "R1");
        assert_eq!(parsed.board.components[0].value, "10k");
        assert_eq!(parsed.board.components[0].pins.len(), 2);
        assert_eq!(
            parsed.board.components[0].pins[0].net.as_deref(),
            Some("GND")
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
