//! ODB++ reading.
//!
//! A job is a directory — or a ZIP of one — containing `matrix/matrix`, a
//! per-step `layers/<name>/features` tree and a `netlists` tree. This reader
//! takes the board layers from the matrix, the pads and lines from their
//! features files, and placed components with their pins and nets from the
//! `comp_+_top` and `comp_+_bot` component files. Surfaces and arcs are counted
//! and left for the next slice.
//!
//! The matrix is authoritative for layer order and type; file names are whatever
//! the exporter felt like. That is why a layer is looked up by the matrix name,
//! lowercased, and never by scanning the directory.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod archive;
mod font;
mod symbols;

use archive::find_matrix;
pub use archive::{is_job, read};

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use etcharion_model::{
    ApertureShape, Component, ComponentPin, Deg, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
};
use thiserror::Error;

mod features;

const NM_PER_MM: i64 = 1_000_000;
const NM_PER_INCH: i64 = 25_400_000;

/// What the reader saw, including what it skipped.
#[derive(Clone, Copy, Debug, Default)]
pub struct OdbStats {
    /// Layers taken from the matrix.
    pub layers: usize,
    /// Pads.
    pub pads: usize,
    /// Lines.
    pub lines: usize,
    /// Surfaces turned into regions.
    pub surfaces: usize,
    /// Arcs and other features that are not modelled yet.
    pub skipped_features: usize,
    /// Symbols that could not be turned into an aperture.
    pub unknown_symbols: usize,
    /// Placed components.
    pub components: usize,
    /// Component pins, including unconnected ones.
    pub component_pins: usize,
}

/// A loaded job.
#[derive(Debug)]
pub struct Parsed {
    /// The board.
    pub board: etcharion_model::Board,
    /// Counters.
    pub stats: OdbStats,
}

/// A failure while reading a job.
#[derive(Debug, Error)]
pub enum OdbError {
    /// The path could not be read.
    #[error("cannot read {path}: {source}")]
    Io {
        /// Path involved.
        path: String,
        /// Underlying error.
        source: std::io::Error,
    },
    /// The archive could not be unpacked.
    #[error("cannot unpack the job archive: {0}")]
    Archive(String),
    /// No matrix was found.
    #[error("the job has no matrix/matrix")]
    NoMatrix,
    /// The matrix lists a layer whose features are absent.
    #[error("layer `{0}` has no features file")]
    NoFeatures(String),
}

/// A layer as the matrix describes it.
#[derive(Clone, Debug)]
struct MatrixLayer {
    name: String,
    kind: LayerKind,
    side: LayerSide,
    polarity: etcharion_model::Polarity,
    /// The matrix type word, kept because `POWER_GROUND` says "plane" and the
    /// name does not.
    type_name: String,
}

pub(crate) fn read_job(root: &Path) -> Result<Parsed, OdbError> {
    let matrix = find_matrix(root).ok_or(OdbError::NoMatrix)?;
    let job_root = matrix
        .parent()
        .and_then(Path::parent)
        .ok_or(OdbError::NoMatrix)?
        .to_path_buf();

    let text = std::fs::read_to_string(&matrix).map_err(|source| OdbError::Io {
        path: matrix.display().to_string(),
        source,
    })?;

    let (step, layers) = parse_matrix(&text);
    let step_root = job_root.join("steps").join(step.to_lowercase());

    // The job's stroke font draws any text feature; a job without one falls
    // back to the model's font.
    let font = std::fs::read_to_string(job_root.join("fonts/standard"))
        .ok()
        .map(|text| font::parse_font(&text));
    if std::env::var_os("ETCHARION_DEBUG_ODB").is_some() {
        eprintln!(
            "odb font: {} glyphs",
            font.as_ref().map_or(0, font::Font::count)
        );
    }

    let mut board = etcharion_model::Board::new();
    let mut stats = OdbStats::default();

    for entry in layers {
        let features = step_root
            .join("layers")
            .join(entry.name.to_lowercase())
            .join("features");
        let text = match std::fs::read_to_string(&features) {
            Ok(text) => text,
            Err(_) => {
                // A drill or documentation layer with no features is not an
                // error; a copper layer without geometry would be.
                if !features.exists() {
                    continue;
                }
                return Err(OdbError::NoFeatures(entry.name));
            }
        };

        let mut layer = Layer::new(&entry.name, entry.kind, entry.side);
        // A power or ground plane is a copper layer drawn as a plane; the name
        // alone ("GND", "PWR") never says so.
        if matches!(entry.type_name.as_str(), "POWER_GROUND" | "POWER" | "PLANE") {
            layer.ty = etcharion_model::LayerType::NegativePlane;
        }
        layer.polarity = entry.polarity;
        let result = features::parse_features_with_font(&text, &mut layer, font.as_ref());
        stats.pads += result.pads;
        stats.lines += result.lines;
        stats.surfaces += result.surfaces;
        stats.skipped_features += result.skipped;
        stats.unknown_symbols += result.unknown;

        // Every layer the matrix lists is part of the stack, even when it
        // carries no features: the reference program shows such a layer with
        // `Contains Data` cleared, and dropping it makes the stack disagree
        // with the job.
        stats.layers += 1;
        board.push(layer);
    }

    // Components and nets are optional: a job with only artwork is still a job.
    let netlist = parse_netlist(&step_root.join("netlists/cadnet/netlist"));
    for (directory, fallback) in [
        ("comp_+_top", LayerSide::Top),
        ("comp_+_bot", LayerSide::Bottom),
    ] {
        let path = step_root.join("layers").join(directory).join("components");
        if let Ok(text) = std::fs::read_to_string(&path) {
            let mut components = parse_components(&text, fallback, &netlist);
            stats.components += components.len();
            stats.component_pins += components
                .iter()
                .map(|component| component.pins.len())
                .sum::<usize>();
            board.components.append(&mut components);
        }
    }
    board
        .components
        .sort_by(|left, right| left.reference.cmp(&right.reference));

    // The matrix says `SIGNAL` for a plane layer and the name says nothing, so
    // a copper layer with no side that follows a top is a mid-stack layer, not
    // a second top. Named planes keep the plane type the matrix gave them.
    let mut seen_top = false;
    for layer in &mut board.layers {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        if layer.ty == etcharion_model::LayerType::Top {
            if layer.side == LayerSide::None && seen_top {
                layer.ty = etcharion_model::LayerType::Internal;
            } else {
                seen_top = true;
            }
        }
    }

    etcharion_model::order_for_render(&mut board);

    Ok(Parsed { board, stats })
}

/// Reads `$<id> <name>` net definitions.
fn parse_netlist(path: &Path) -> BTreeMap<usize, String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    let mut nets = BTreeMap::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix('$') else {
            continue;
        };
        if let Some((id, name)) = rest.split_once(char::is_whitespace)
            && let Ok(id) = id.parse::<usize>()
        {
            nets.insert(id, name.trim().to_owned());
        }
    }
    nets
}

fn mm_to_nm(value: &str) -> i64 {
    (value.parse::<f64>().unwrap_or(0.0) * NM_PER_MM as f64).round() as i64
}

fn point(x: &str, y: &str) -> Point {
    Point::new(Nm::new(mm_to_nm(x)), Nm::new(mm_to_nm(y)))
}

/// Parses one `components` file.
fn parse_components(
    text: &str,
    fallback_side: LayerSide,
    nets: &BTreeMap<usize, String>,
) -> Vec<Component> {
    let mut result = Vec::new();
    let mut current: Option<Component> = None;

    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("CMP ") {
            if let Some(component) = current.take() {
                result.push(component);
            }
            let fields = rest.split_whitespace().collect::<Vec<_>>();
            if fields.len() < 7 {
                continue;
            }
            let side = if fields[4] == "M" {
                LayerSide::Bottom
            } else if fields[4] == "N" {
                LayerSide::Top
            } else {
                fallback_side
            };
            current = Some(Component::new(
                fields[5],
                "",
                fields[6],
                side,
                point(fields[1], fields[2]),
                Deg::new(fields[3].parse().unwrap_or(0.0)),
            ));
        } else if let Some(rest) = line.strip_prefix("PRP ") {
            let Some(component) = current.as_mut() else {
                continue;
            };
            let (key, value) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            let value = value.trim().trim_matches('\'').to_owned();
            if key == "Value" {
                component.value.clone_from(&value);
            }
            component.properties.insert(key.to_owned(), value);
        } else if let Some(rest) = line.strip_prefix("TOP ") {
            let Some(component) = current.as_mut() else {
                continue;
            };
            let fields = rest.split_whitespace().collect::<Vec<_>>();
            if fields.len() < 8 {
                continue;
            }
            let mut pin = ComponentPin::new(fields[7], point(fields[1], fields[2]));
            pin.rotation = Deg::new(fields[3].parse().unwrap_or(0.0));
            let index = fields[5].parse::<usize>().unwrap_or(0);
            pin.net = nets.get(&index).and_then(|name| {
                let name = name.trim();
                if name.is_empty() || name == "$NONE$" || name.starts_with("unconnected-") {
                    None
                } else {
                    Some(name.to_owned())
                }
            });
            component.pins.push(pin);
        }
    }

    if let Some(component) = current {
        result.push(component);
    }
    result
}

fn parse_matrix(text: &str) -> (String, Vec<MatrixLayer>) {
    let mut step = String::from("pcb");
    let mut layers = Vec::new();
    let mut block = String::new();
    let mut fields: BTreeMap<String, String> = BTreeMap::new();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.ends_with('{') {
            block = line.trim_end_matches('{').trim().to_owned();
            fields.clear();
            continue;
        }
        if line == "}" {
            if block == "STEP"
                && let Some(name) = fields.get("NAME")
            {
                step = name.clone();
            }
            // `BOARD` is the copper and mask stack, `MISC` the documentation and
            // mechanical layers. Both belong to the job: dropping MISC layers is
            // how a stack came out with half of its layers missing.
            if block == "LAYER"
                && matches!(
                    fields.get("CONTEXT").map(String::as_str),
                    Some("BOARD" | "MISC")
                )
                && let (Some(type_name), Some(name)) = (fields.get("TYPE"), fields.get("NAME"))
            {
                let (kind, side) = classify(type_name, name);
                let polarity = match fields.get("POLARITY").map(String::as_str) {
                    Some("NEGATIVE") => etcharion_model::Polarity::Negative,
                    _ => etcharion_model::Polarity::Positive,
                };
                layers.push(MatrixLayer {
                    name: name.clone(),
                    kind,
                    side,
                    polarity,
                    type_name: type_name.clone(),
                });
            }
            block.clear();
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            fields.insert(key.trim().to_owned(), value.trim().to_owned());
        }
    }

    (step, layers)
}

fn classify(type_name: &str, name: &str) -> (LayerKind, LayerSide) {
    let kind = match type_name {
        "SIGNAL" | "POWER_GROUND" | "MIXED" => LayerKind::Copper,
        "SOLDER_MASK" => LayerKind::SolderMask,
        "SILK_SCREEN" => LayerKind::Silkscreen,
        "SOLDER_PASTE" => LayerKind::Paste,
        "DRILL" => LayerKind::Drill,
        "ROUT" => LayerKind::Outline,
        "COMPONENT" | "DOCUMENT" => LayerKind::Mechanical,
        _ => LayerKind::Other,
    };
    let lower = name.to_ascii_lowercase();
    let side = if lower.starts_with("f.") || lower.contains("top") {
        LayerSide::Top
    } else if lower.starts_with("b.") || lower.contains("bot") {
        LayerSide::Bottom
    } else if lower.contains("in") {
        LayerSide::Inner
    } else {
        LayerSide::None
    };
    (kind, side)
}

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
    let _ = write!(out, "{:.6}", value as f64 / 1_000_000.0);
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

    const MATRIX: &str = "STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=F.CU\n    POLARITY=POSITIVE\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SOLDER_MASK\n    NAME=B.MASK\n    POLARITY=NEGATIVE\n}\n";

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
    fn the_matrix_names_and_types_layers() {
        let (step, layers) = parse_matrix(MATRIX);
        assert_eq!(step, "PCB");
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].name, "F.CU");
        assert_eq!(layers[0].kind, LayerKind::Copper);
        assert_eq!(layers[0].side, LayerSide::Top);
        assert_eq!(layers[1].kind, LayerKind::SolderMask);
        assert_eq!(layers[1].side, LayerSide::Bottom);
        assert_eq!(layers[1].polarity, etcharion_model::Polarity::Negative);
    }

    #[test]
    fn a_surface_becomes_a_region_and_its_islands_become_holes() {
        let text = "UNITS=MM\n\
S P 0\n\
OB 0.0 0.0 I\n\
OS 1.0 0.0\n\
OS 1.0 1.0\n\
OS 0.0 1.0\n\
OE\n\
OB 0.2 0.2 I\n\
OS 0.4 0.2\n\
OS 0.4 0.4\n\
OS 0.2 0.4\n\
OE\n\
SE\n";
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        let stats = features::parse_features_with_font(text, &mut layer, None);

        assert_eq!(stats.surfaces, 1);
        assert_eq!(layer.objects.len(), 1);
        let object = &layer.objects[0];
        assert_eq!(object.kind, etcharion_model::ObjectKind::Region);
        assert_eq!(layer.object_points(object).len(), 4);
        assert_eq!(layer.object_holes(object).count(), 1, "the second island");
    }

    #[test]
    fn an_inch_surface_keeps_the_file_units() {
        // The pour reader had its own millimetre factor while every other
        // feature read `UNITS=`; an inch job came out 25.4 times too small.
        let text = "UNITS=INCH\n\
S P 0\n\
OB 0.0 0.0 I\n\
OS 0.1 0.0\n\
OS 0.1 0.1\n\
OS 0.0 0.1\n\
OE\n\
SE\n";
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        let stats = features::parse_features_with_font(text, &mut layer, None);
        assert_eq!(stats.surfaces, 1);
        let object = &layer.objects[0];
        let points = layer.object_points(object);
        // 0.1 inch is 2.54 mm, i.e. 2 540 000 nanometres.
        assert_eq!(points[1].x.get(), 2_540_000);
        assert_eq!(points[2].x.get(), 2_540_000);
        assert_eq!(points[2].y.get(), 2_540_000);
    }

    #[test]
    fn a_miscellaneous_layer_belongs_to_the_job() {
        let text = "STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=MISC\n    TYPE=DOCUMENT\n    NAME=EDGE.CUTS\n    POLARITY=POSITIVE\n}\n";
        let (_, layers) = parse_matrix(text);
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].name, "EDGE.CUTS");
        assert_eq!(layers[0].kind, LayerKind::Mechanical);
    }

    #[test]
    fn pads_and_lines_become_objects() {
        let text = "UNITS=MM\n\
$0 r100.0\n\
$1 rect1700.0x1700.0\n\
@0 GND\n\
P 10.0 20.0 0 P 0 8 270.0\n\
L 0.0 0.0 5.0 0.0 0 P 0\n";
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        let stats = features::parse_features_with_font(text, &mut layer, None);

        assert_eq!(stats.pads, 1);
        assert_eq!(stats.lines, 1);
        assert_eq!(layer.objects.len(), 2);
        assert_eq!(layer.apertures.len(), 1);
        let point = layer.object_points(&layer.objects[0])[0];
        assert_eq!(point, Point::new(Nm::new(10_000_000), Nm::new(20_000_000)));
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
    fn unknown_symbols_are_counted_not_guessed() {
        let text = "UNITS=MM\n$0 trap900.0x500.0x100.0\nP 0 0 0 P 0 8 0.0\n";
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        let stats = features::parse_features_with_font(text, &mut layer, None);
        assert_eq!(stats.unknown, 1);
        assert_eq!(stats.pads, 0);
        assert!(layer.is_empty());
    }
}

#[cfg(test)]
mod component_tests {
    use super::*;

    #[test]
    fn a_component_block_yields_placement_and_nets() {
        let text = "UNITS=MM\n\
CMP 0 10.0 -20.0 90.0 N R1 R0402 ;0=1\n\
PRP Value '10k'\n\
PRP LCSC_Part 'C1'\n\
TOP 0 10.0 -21.0 90.0 N 1 0 1\n\
TOP 1 11.0 -20.0 90.0 N 2 0 2\n";
        let mut nets = BTreeMap::new();
        nets.insert(0, "$NONE$".to_owned());
        nets.insert(1, "GND".to_owned());
        nets.insert(2, "unconnected-(R1-Pad2)".to_owned());

        let components = parse_components(text, LayerSide::Top, &nets);
        assert_eq!(components.len(), 1);
        let component = &components[0];
        assert_eq!(component.reference, "R1");
        assert_eq!(component.value, "10k");
        assert_eq!(component.side, LayerSide::Top);
        assert_eq!(component.position.x.get(), 10_000_000);
        assert_eq!(component.position.y.get(), -20_000_000);
        assert_eq!(component.pins.len(), 2);
        assert_eq!(component.pins[0].net.as_deref(), Some("GND"));
        assert_eq!(component.pins[1].net, None);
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
