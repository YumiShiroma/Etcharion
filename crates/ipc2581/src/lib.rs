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

use std::collections::{BTreeMap, BTreeSet};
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

/// What the writer emitted and what it could not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IpcWriteStats {
    /// Pads written.
    pub pads: usize,
    /// Standard primitives written into the dictionaries.
    pub apertures: usize,
    /// Aperture shapes the writer cannot express, by shape name.
    ///
    /// A shape with several disjoint rings has no single IPC-2581 standard
    /// primitive, and the reader reduces an outline entry to its largest ring.
    /// Such a shape is counted here and its pads are not written, because a
    /// pad whose primitive is missing would vanish on read without a trace.
    pub skipped_shapes: BTreeMap<String, usize>,
    /// Pads skipped because their aperture shape was not written.
    pub pads_without_shape: usize,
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

fn layer_kind(name: &str, function: &str) -> LayerKind {
    // Some full-mode Altium exports mark dielectric stack layers as
    // `CONDUCTOR`; the layer is still an insulator and its slots are not
    // copper. Keep the bucket consistent with the `DIELCORE` spelling.
    if name.to_ascii_lowercase().contains("dielectric") {
        return LayerKind::Other;
    }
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
/// standard dictionary and traces reference a line width dictionary. A shape
/// that has no single-ring outline is counted in [`IpcWriteStats`] instead of
/// being written without its primitive; use [`to_string_with_stats`] to see it.
#[must_use]
pub fn to_string(board: &Board) -> String {
    to_string_with_stats(board).0
}

/// Renders a board and reports what could not be represented.
#[must_use]
pub fn to_string_with_stats(board: &Board) -> (String, IpcWriteStats) {
    let mut stats = IpcWriteStats::default();
    let mut text = String::new();
    text.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    text.push_str("<IPC-2581 revision=\"C\" xmlns=\"http://webstds.ipc.org/2581\">\n");
    text.push_str("  <Content>\n    <CadHeader units=\"MILLIMETER\"/>\n    <CadData>\n");

    write_layer_list(&mut text, board);
    text.push_str("      <Step name=\"board\">\n");
    let emitted = write_standard_dictionary(&mut text, board, &mut stats);
    write_components(&mut text, board);
    write_layer_features(&mut text, board, &emitted, &mut stats);
    text.push_str("      </Step>\n    </CadData>\n  </Content>\n</IPC-2581>\n");
    (text, stats)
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
///
/// Returns the `(layer index, aperture code)` pairs that got an entry: a pad
/// whose shape could not be written must not reference a missing primitive.
fn write_standard_dictionary(
    text: &mut String,
    board: &Board,
    stats: &mut IpcWriteStats,
) -> BTreeSet<(usize, u32)> {
    let mut emitted = BTreeSet::new();
    text.push_str("        <DictionaryStandard units=\"MILLIMETER\">\n");
    for (index, layer) in board.layers.iter().enumerate() {
        for (code, aperture) in &layer.apertures {
            if let Some(body) = primitive_body(&aperture.shape) {
                text.push_str(&format!(
                    "          <EntryStandard id=\"a{index}_{code}\">{body}</EntryStandard>\n"
                ));
                emitted.insert((index, *code));
                stats.apertures += 1;
            } else {
                *stats
                    .skipped_shapes
                    .entry(shape_name(&aperture.shape).to_owned())
                    .or_default() += 1;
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
    emitted
}

/// The placed components, at the step level where the schema expects them.
///
/// A `Component` is a sibling of the dictionaries and the layer features, not a
/// standard-primitive dictionary entry. Writing it inside `DictionaryStandard`
/// made the local reader accept it and a conforming reader reject the document.
fn write_components(text: &mut String, board: &Board) {
    for component in &board.components {
        write_component_marker(text, board, component);
    }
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

/// The net an object carries in its `.N` attribute, when it has one.
///
/// Gerber stores this key and both format readers restore it, so a save must
/// write it back instead of dropping the name on the floor.
fn object_net<'a>(
    layer: &'a etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
) -> Option<&'a str> {
    layer
        .object_attributes(object)
        .and_then(|attributes| attributes.get(".N"))
        .map(String::as_str)
}

/// Trace widths, each once, numbered in order of first appearance.
fn line_widths(board: &Board) -> BTreeMap<i64, usize> {
    let mut widths: BTreeMap<i64, usize> = BTreeMap::new();
    for layer in &board.layers {
        for object in &layer.objects {
            if matches!(
                object.kind,
                ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon
            ) {
                let entry = widths.len();
                widths.entry(object.width.get()).or_insert(entry);
            }
        }
    }
    widths
}

/// One `LayerFeature` block per layer.
fn write_layer_features(
    text: &mut String,
    board: &Board,
    emitted: &BTreeSet<(usize, u32)>,
    stats: &mut IpcWriteStats,
) {
    let widths = line_widths(board);
    for (index, layer) in board.layers.iter().enumerate() {
        text.push_str(&format!(
            "        <LayerFeature layerRef=\"{}\">\n",
            escape(&layer.name)
        ));
        for object in &layer.objects {
            // A pad whose primitive was skipped would dangle: the reader drops
            // a pad whose `StandardPrimitiveRef` is not in the dictionary,
            // which is a silent loss.
            if object.kind == ObjectKind::Flash && !emitted.contains(&(index, object.aperture)) {
                stats.pads_without_shape += 1;
                continue;
            }
            let net = object_net(layer, object);
            if let Some(net) = &net {
                text.push_str("          <Set net=\"");
                text.push_str(&escape(net));
                text.push_str("\">\n");
            }
            match object.kind {
                ObjectKind::Flash => {
                    let points = layer.object_points(object);
                    if let Some(centre) = points.first() {
                        text.push_str("          <Pad><StandardPrimitiveRef id=\"a");
                        let _ = write!(text, "{index}_{}\"/><Location x=\"", object.aperture);
                        push_mm(text, centre.x.get());
                        text.push_str("\" y=\"");
                        push_mm(text, centre.y.get());
                        text.push_str("\"/></Pad>\n");
                        stats.pads += 1;
                    }
                }
                ObjectKind::Trace | ObjectKind::Arc => {
                    write_trace_feature(text, layer, object, &widths);
                }
                ObjectKind::Polygon => {
                    write_polygon_feature(text, layer, object, &widths);
                }
                ObjectKind::Region => write_region_feature(text, layer, object),
            }
            if net.is_some() {
                text.push_str("          </Set>\n");
            }
        }
        text.push_str("        </LayerFeature>\n");
    }
}

/// One pour, as a filled polygon or a contour when it carries cut-outs.
fn write_region_feature(
    text: &mut String,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
) {
    let points = layer.object_points(object);
    if points.len() < 3 {
        return;
    }
    let holes = layer.object_holes(object).collect::<Vec<_>>();
    if holes.is_empty() {
        write_polygon_element(text, points);
        return;
    }
    // A region with clearance is a contour: the reader models the openings as
    // `Cutout` rings, and writing only the outer ring turned every pour into
    // solid copper.
    text.push_str("          <Contour>\n");
    write_polygon_element(text, points);
    for hole in holes {
        if hole.len() < 3 {
            continue;
        }
        text.push_str("            <Cutout>\n");
        write_steps(text, hole);
        text.push_str("            </Cutout>\n");
    }
    text.push_str("          </Contour>\n");
}

/// A closed filled polygon: `PolyBegin` and one `PolyStepSegment` per point.
fn write_polygon_element(text: &mut String, points: &[etcharion_model::Point]) {
    text.push_str("          <Polygon>\n");
    text.push_str("            <PolyBegin x=\"");
    push_mm(text, points[0].x.get());
    text.push_str("\" y=\"");
    push_mm(text, points[0].y.get());
    text.push_str("\"/>\n");
    write_steps(text, &points[1..]);
    text.push_str("          </Polygon>\n");
}

/// The remaining points of a ring as `PolyStepSegment` elements.
fn write_steps(text: &mut String, points: &[etcharion_model::Point]) {
    for point in points {
        text.push_str("            <PolyStepSegment x=\"");
        push_mm(text, point.x.get());
        text.push_str("\" y=\"");
        push_mm(text, point.y.get());
        text.push_str("\"/>\n");
    }
}

/// Writes a board to a file and reports what could not be represented.
///
/// # Errors
///
/// Returns [`IpcError::Io`] when the file cannot be written.
pub fn write(board: &Board, path: &Path) -> Result<IpcWriteStats, IpcError> {
    let (text, stats) = to_string_with_stats(board);
    std::fs::write(path, text).map_err(|source| IpcError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(stats)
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

/// Writes a closed stroked polygon as a closed polyline.
///
/// IPC-2581 has no stroked `Polygon`: the reader treats every `<Polygon>` as a
/// filled region. A `Polyline` with a line width is the shape the reader turns
/// back into a stroke, so the closing point is written explicitly.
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
    text.push_str("          <Polyline>\n");
    let _ = writeln!(text, "            <LineDescRef id=\"l{width_id}\"/>");
    text.push_str("            <PolyBegin x=\"");
    push_mm(text, points[0].x.get());
    text.push_str("\" y=\"");
    push_mm(text, points[0].y.get());
    text.push_str("\"/>\n");
    write_steps(text, &points[1..]);
    text.push_str("            <PolyStepSegment x=\"");
    push_mm(text, points[0].x.get());
    text.push_str("\" y=\"");
    push_mm(text, points[0].y.get());
    text.push_str("\"/>\n");
    text.push_str("          </Polyline>\n");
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
        // A polygon pad and an explicit outline have one ring, which the
        // reader accepts as an `EntryStandard` contour. The imported shape
        // comes back as `Outline`, not as the original polygon, but the copper
        // is the same and that is what a save must preserve.
        ApertureShape::Polygon { .. }
        | ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. } => return outline_primitive(shape),
        ApertureShape::Unsupported => return None,
    }
    Some(text)
}

/// A single-ring pad as the contour primitive the reader folds back to a shape.
///
/// A multi-ring shape (a donut, a D-pack) cannot be one contour: the reader
/// keeps only the largest ring, so writing it would drop the rest of the pad.
/// Returning `None` makes the writer report the shape instead.
fn outline_primitive(shape: &ApertureShape) -> Option<String> {
    let rings = shape.outline()?;
    let [ring] = rings.as_slice() else {
        return None;
    };
    if ring.len() < 3 {
        return None;
    }
    let mut text = String::from("<Contour><Polygon>");
    text.push_str("<PolyBegin x=\"");
    push_mm(&mut text, ring[0].x.get());
    text.push_str("\" y=\"");
    push_mm(&mut text, ring[0].y.get());
    text.push_str("\"/>");
    for point in &ring[1..] {
        text.push_str("<PolyStepSegment x=\"");
        push_mm(&mut text, point.x.get());
        text.push_str("\" y=\"");
        push_mm(&mut text, point.y.get());
        text.push_str("\"/>");
    }
    text.push_str("</Polygon></Contour>");
    Some(text)
}

/// The shape name a skipped aperture is reported under.
fn shape_name(shape: &ApertureShape) -> &'static str {
    match shape {
        ApertureShape::Circle { .. } => "circle",
        ApertureShape::Rectangle { .. } => "rectangle",
        ApertureShape::RoundedRectangle { .. } => "rounded-rectangle",
        ApertureShape::Obround { .. } => "obround",
        ApertureShape::Polygon { .. } => "polygon",
        ApertureShape::Outline { .. } => "outline",
        ApertureShape::Macro { .. } => "macro",
        ApertureShape::Donut { .. } => "donut",
        ApertureShape::Thermal { .. } => "thermal",
        ApertureShape::DPack { .. } => "dpack",
        ApertureShape::HomePlate { .. } => "home-plate",
        ApertureShape::Unsupported => "unsupported",
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod user_shape_tests;
