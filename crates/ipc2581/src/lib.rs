//! IPC-2581 reading.
//!
//! The dialect is the one the reference implementation emits: `CadData` layer
//! definitions, a `Step` with a standard-primitive dictionary, a line
//! dictionary, and `LayerFeature` blocks holding pads, lines, polylines and
//! polygons.
//!
//! Placed components and their pins are read from `Step/Component`; logical
//! nets are reported per pin, not as a separate netlist object.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use etcharion_model::{
    Aperture, ApertureShape, Board, Component, ComponentPin, Deg, Layer, LayerKind, LayerSide, Nm,
    ObjectKind, Point,
};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use thiserror::Error;

mod parser;
pub use parser::parse;

const NM_PER_MM: i64 = 1_000_000;
const NM_PER_INCH: i64 = 25_400_000;

/// What the reader saw.
#[derive(Clone, Copy, Debug, Default)]
pub struct IpcStats {
    /// Layers with geometry.
    pub layers: usize,
    /// Pads.
    pub pads: usize,
    /// Lines and polylines.
    pub traces: usize,
    /// Polygons.
    pub regions: usize,
    /// Stackup entries seen but not stored.
    pub stackup_entries: usize,
    /// Placed components.
    pub components: usize,
    /// Component pins.
    pub component_pins: usize,
    /// Distinct net names the document stated for its copper.
    pub nets: usize,
    /// Objects two contradictory net scopes named; left unattributed.
    pub net_conflicts: usize,
}

/// A loaded document.
#[derive(Debug)]
pub struct Parsed {
    /// The board.
    pub board: Board,
    /// Counters.
    pub stats: IpcStats,
}

/// A failure while reading a document.
#[derive(Debug, Error)]
pub enum IpcError {
    /// The file could not be read.
    #[error("cannot access {path}: {source}")]
    Io {
        /// Path involved.
        path: String,
        /// Underlying error.
        source: std::io::Error,
    },
    /// The XML is malformed.
    #[error("cannot read IPC-2581: {0}")]
    Xml(String),
}

/// Reports whether a path looks like an IPC-2581 document.
#[must_use]
pub fn is_ipc2581(path: &Path) -> bool {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    lower.ends_with(".xml") || lower.ends_with(".cvg")
}

/// Reads a document.
///
/// # Errors
///
/// Returns [`IpcError`] when the file cannot be read or the XML is malformed.
pub fn read(path: &Path) -> Result<Parsed, IpcError> {
    let text = std::fs::read_to_string(path).map_err(|source| IpcError::Io {
        path: path.display().to_string(),
        source,
    })?;
    parse(&text)
}

/// The element name without its XML namespace prefix.
///
/// The name borrows the reader's buffer, so an element start and end cost no
/// allocation: the local part is a suffix of the qualified name.
fn local<'a>(start: &'a BytesStart<'_>) -> &'a str {
    local_bytes(start.name().into_inner())
}

fn local_bytes(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn attr(event: &BytesStart<'_>, name: &str) -> Option<String> {
    event
        .attributes()
        .flatten()
        .find(|attribute| key_is(attribute.key.as_ref(), name))
        .and_then(|attribute| {
            attribute
                .normalized_value(quick_xml::XmlVersion::Explicit1_0)
                .ok()
                .map(|value| value.into_owned())
        })
}

/// Whether an attribute key names `name`, ignoring an XML namespace prefix.
fn key_is(key: &str, name: &str) -> bool {
    key.rsplit(':').next().unwrap_or(key) == name
}

fn units_scale(event: &BytesStart<'_>, fallback: i64) -> i64 {
    match attr(event, "units").as_deref() {
        Some("INCH") => NM_PER_INCH,
        Some(_) => NM_PER_MM,
        None => fallback,
    }
}

fn point_named(event: &BytesStart<'_>, x_name: &str, y_name: &str, scale: i64) -> Option<Point> {
    let x: f64 = attr(event, x_name)?.parse().ok()?;
    let y: f64 = attr(event, y_name)?.parse().ok()?;
    Some(Point::new(
        Nm::new((x * scale as f64).round() as i64),
        Nm::new((y * scale as f64).round() as i64),
    ))
}

fn length_attr(event: &BytesStart<'_>, name: &str, scale: i64) -> Nm {
    let value: f64 = attr(event, name)
        .and_then(|value| value.parse().ok())
        .unwrap_or(0.0);
    Nm::new((value * scale as f64).round() as i64)
}

fn layer_kind(function: &str) -> LayerKind {
    match function {
        "CONDUCTOR" | "SIGNAL" => LayerKind::Copper,
        "SILKSCREEN" | "LEGEND" => LayerKind::Silkscreen,
        "SOLDERMASK" => LayerKind::SolderMask,
        "SOLDERPASTE" | "PASTEMASK" => LayerKind::Paste,
        "BOARD_OUTLINE" => LayerKind::Outline,
        "DRILL" => LayerKind::Drill,
        "ASSEMBLY" | "DOCUMENT" => LayerKind::Mechanical,
        _ => LayerKind::Other,
    }
}

fn layer_side(side: &str) -> LayerSide {
    match side {
        "TOP" => LayerSide::Top,
        "BOTTOM" => LayerSide::Bottom,
        "INTERNAL" => LayerSide::Inner,
        _ => LayerSide::None,
    }
}

/// Renders a board as an IPC-2581 document.
///
/// Every layer becomes a `LayerFeature`. Apertures are written into a per-layer
/// standard dictionary and traces reference a line width dictionary. Region
/// holes are not written yet: the reader does not model them either, so a
/// round trip would lose the distinction.
#[must_use]
pub fn to_string(board: &Board) -> String {
    let mut text = String::new();
    text.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    text.push_str("<IPC-2581 revision=\"C\" xmlns=\"http://webstds.ipc.org/2581\">\n");
    text.push_str("  <Content>\n    <CadHeader units=\"MILLIMETER\"/>\n    <CadData>\n");

    write_layer_list(&mut text, board);
    text.push_str("      <Step name=\"board\">\n");
    write_standard_dictionary(&mut text, board);
    write_layer_features(&mut text, board);
    text.push_str("      </Step>\n    </CadData>\n  </Content>\n</IPC-2581>\n");
    text
}

/// The flat list of layers the step refers to.
fn write_layer_list(text: &mut String, board: &Board) {
    for layer in &board.layers {
        text.push_str(&format!(
            "      <Layer name=\"{}\" layerFunction=\"{}\" side=\"{}\"/>\n",
            escape(&layer.name),
            function_name(layer.kind()),
            side_name(layer.side)
        ));
    }
}

/// The standard primitive and line-width dictionaries.
fn write_standard_dictionary(text: &mut String, board: &Board) {
    text.push_str("        <DictionaryStandard units=\"MILLIMETER\">\n");
    for component in &board.components {
        write_component_marker(text, board, component);
    }
    for (index, layer) in board.layers.iter().enumerate() {
        for (code, aperture) in &layer.apertures {
            if let Some(body) = primitive_body(&aperture.shape) {
                text.push_str(&format!(
                    "          <EntryStandard id=\"a{index}_{code}\">{body}</EntryStandard>\n"
                ));
            }
        }
    }
    text.push_str("        </DictionaryStandard>\n");

    text.push_str("        <DictionaryLineDesc units=\"MILLIMETER\">\n");
    for (width, index) in &line_widths(board) {
        let _ = write!(
            text,
            "          <EntryLineDesc id=\"l{index}\"><LineDesc lineWidth=\""
        );
        push_mm(text, *width);
        text.push_str("\"/></EntryLineDesc>\n");
    }
    text.push_str("        </DictionaryLineDesc>\n");
}

/// One component's marker, its placement and its pins.
fn write_component_marker(text: &mut String, board: &Board, component: &Component) {
    let layer_ref = board
        .layers
        .iter()
        .find(|layer| layer.kind() == LayerKind::Copper && layer.side == component.side)
        .map_or("board", |layer| layer.name.as_str());
    text.push_str(&format!(
        "        <Component refDes=\"{}\" part=\"{}\" footprint=\"{}\" layerRef=\"{}\">\n",
        escape(&component.reference),
        escape(&component.value),
        escape(&component.footprint),
        escape(layer_ref)
    ));
    text.push_str("          <Location x=\"");
    push_mm(text, component.position.x.get());
    text.push_str("\" y=\"");
    push_mm(text, component.position.y.get());
    text.push_str("\"/>\n");
    let _ = writeln!(
        text,
        "          <Xform rotation=\"{}\"/>",
        component.rotation.get()
    );
    for pin in &component.pins {
        let net = pin
            .net
            .as_ref()
            .map_or_else(String::new, |net| format!(" net=\"{}\"", escape(net)));
        let _ = write!(
            text,
            "          <Pin number=\"{}\"{net}><Location x=\"",
            escape(&pin.number)
        );
        push_mm(text, pin.position.x.get());
        text.push_str("\" y=\"");
        push_mm(text, pin.position.y.get());
        text.push_str("\"/></Pin>\n");
    }
    text.push_str("        </Component>\n");
}

/// Trace widths, each once, numbered in order of first appearance.
fn line_widths(board: &Board) -> BTreeMap<i64, usize> {
    let mut widths: BTreeMap<i64, usize> = BTreeMap::new();
    for layer in &board.layers {
        for object in &layer.objects {
            if matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
                let entry = widths.len();
                widths.entry(object.width.get()).or_insert(entry);
            }
        }
    }
    widths
}

/// One `LayerFeature` block per layer.
fn write_layer_features(text: &mut String, board: &Board) {
    let widths = line_widths(board);
    for (index, layer) in board.layers.iter().enumerate() {
        text.push_str(&format!(
            "        <LayerFeature layerRef=\"{}\">\n",
            escape(&layer.name)
        ));
        for object in &layer.objects {
            match object.kind {
                ObjectKind::Flash => {
                    let points = layer.object_points(object);
                    let Some(centre) = points.first() else {
                        continue;
                    };
                    text.push_str("          <Pad><StandardPrimitiveRef id=\"a");
                    let _ = write!(text, "{index}_{}\"/><Location x=\"", object.aperture);
                    push_mm(text, centre.x.get());
                    text.push_str("\" y=\"");
                    push_mm(text, centre.y.get());
                    text.push_str("\"/></Pad>\n");
                }
                ObjectKind::Trace | ObjectKind::Arc => {
                    write_trace_feature(text, layer, object, &widths);
                }
                ObjectKind::Polygon => {
                    write_polygon_feature(text, layer, object, &widths);
                }
                ObjectKind::Region => write_region_feature(text, layer, object),
            }
        }
        text.push_str("        </LayerFeature>\n");
    }
}

/// One pour, as a closed polygon of segments.
fn write_region_feature(
    text: &mut String,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
) {
    let points = layer.object_points(object);
    if points.len() < 3 {
        return;
    }
    text.push_str("          <Polygon>\n");
    text.push_str("            <PolyBegin x=\"");
    push_mm(text, points[0].x.get());
    text.push_str("\" y=\"");
    push_mm(text, points[0].y.get());
    text.push_str("\"/>\n");
    for point in &points[1..] {
        text.push_str("            <PolyStepSegment x=\"");
        push_mm(text, point.x.get());
        text.push_str("\" y=\"");
        push_mm(text, point.y.get());
        text.push_str("\"/>\n");
    }
    text.push_str("          </Polygon>\n");
}

/// Writes a board to a file.
///
/// # Errors
///
/// Returns [`IpcError::Io`] when the file cannot be written.
pub fn write(board: &Board, path: &Path) -> Result<(), IpcError> {
    std::fs::write(path, to_string(board)).map_err(|source| IpcError::Io {
        path: path.display().to_string(),
        source,
    })
}

/// Writes a length in millimetres, with trailing zeroes trimmed.
fn push_mm(out: &mut String, value: i64) {
    let start = out.len();
    let _ = write!(out, "{:.6}", Nm::new(value).to_mm());
    while out.len() > start && out.ends_with('0') {
        out.pop();
    }
    if out.len() > start && out.ends_with('.') {
        out.pop();
    }
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Writes a trace as an IPC-2581 polyline with its line width.
fn write_trace_feature(
    text: &mut String,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    widths: &BTreeMap<i64, usize>,
) {
    let points = layer.object_points(object);
    if points.len() < 2 {
        return;
    }
    let width_id = widths.get(&object.width.get()).copied().unwrap_or(0);
    text.push_str("          <Polyline>\n");
    let _ = writeln!(text, "            <LineDescRef id=\"l{width_id}\"/>");
    text.push_str("            <PolyBegin x=\"");
    push_mm(text, points[0].x.get());
    text.push_str("\" y=\"");
    push_mm(text, points[0].y.get());
    text.push_str("\"/>\n");
    for point in &points[1..] {
        text.push_str("            <PolyStepSegment x=\"");
        push_mm(text, point.x.get());
        text.push_str("\" y=\"");
        push_mm(text, point.y.get());
        text.push_str("\"/>\n");
    }
    text.push_str("          </Polyline>\n");
}

/// Writes a closed stroked polygon as an IPC-2581 polygon with a line width.
fn write_polygon_feature(
    text: &mut String,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    widths: &BTreeMap<i64, usize>,
) {
    let points = layer.object_points(object);
    if points.len() < 3 {
        return;
    }
    let width_id = widths.get(&object.width.get()).copied().unwrap_or(0);
    text.push_str("          <Polygon>\n");
    let _ = writeln!(text, "            <LineDescRef id=\"l{width_id}\"/>");
    for point in points {
        text.push_str("            <PolyStepSegment x=\"");
        push_mm(text, point.x.get());
        text.push_str("\" y=\"");
        push_mm(text, point.y.get());
        text.push_str("\"/>\n");
    }
    text.push_str("            <PolyStepSegment x=\"");
    push_mm(text, points[0].x.get());
    text.push_str("\" y=\"");
    push_mm(text, points[0].y.get());
    text.push_str("\"/>\n");
    text.push_str("          </Polygon>\n");
}

fn function_name(kind: LayerKind) -> &'static str {
    match kind {
        LayerKind::Copper => "CONDUCTOR",
        LayerKind::Silkscreen => "SILKSCREEN",
        LayerKind::SolderMask => "SOLDERMASK",
        LayerKind::Paste => "SOLDERPASTE",
        LayerKind::Outline => "BOARD_OUTLINE",
        LayerKind::Drill => "DRILL",
        LayerKind::Mechanical => "ASSEMBLY",
        LayerKind::Other => "DOCUMENT",
    }
}

fn side_name(side: LayerSide) -> &'static str {
    match side {
        LayerSide::Top => "TOP",
        LayerSide::Bottom => "BOTTOM",
        LayerSide::Inner => "INTERNAL",
        LayerSide::None => "NONE",
    }
}

fn primitive_body(shape: &ApertureShape) -> Option<String> {
    let mut text = String::new();
    match shape {
        ApertureShape::Circle { diameter } => {
            text.push_str("<Circle diameter=\"");
            push_mm(&mut text, diameter.get());
            text.push_str("\"/>");
        }
        ApertureShape::Rectangle { width, height, .. } => {
            text.push_str("<RectCenter width=\"");
            push_mm(&mut text, width.get());
            text.push_str("\" height=\"");
            push_mm(&mut text, height.get());
            text.push_str("\"/>");
        }
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            ..
        } => {
            text.push_str("<RectRound width=\"");
            push_mm(&mut text, width.get());
            text.push_str("\" height=\"");
            push_mm(&mut text, height.get());
            text.push_str("\" radius=\"");
            push_mm(&mut text, radius.get());
            text.push_str("\"/>");
        }
        ApertureShape::Obround { width, height, .. } => {
            text.push_str("<Oval width=\"");
            push_mm(&mut text, width.get());
            text.push_str("\" height=\"");
            push_mm(&mut text, height.get());
            text.push_str("\"/>");
        }
        ApertureShape::Polygon { .. }
        | ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => return None,
    }
    Some(text)
}

#[cfg(test)]
mod tests;
