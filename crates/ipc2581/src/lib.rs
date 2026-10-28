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
use std::path::Path;

use etcharion_model::{
    Aperture, ApertureShape, Board, Component, ComponentPin, Deg, Layer, LayerKind, LayerSide, Nm,
    ObjectKind, Point,
};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use thiserror::Error;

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
    /// Features this build does not model, such as arcs.
    pub skipped: usize,
    /// Placed components.
    pub components: usize,
    /// Component pins.
    pub component_pins: usize,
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

/// Parses a document from memory.
///
/// # Errors
///
/// Returns [`IpcError::Xml`] on malformed input.
pub fn parse(text: &str) -> Result<Parsed, IpcError> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);

    let mut scale = NM_PER_MM;
    let mut layers: BTreeMap<String, (LayerKind, LayerSide)> = BTreeMap::new();
    let mut primitives: BTreeMap<String, ApertureShape> = BTreeMap::new();
    let mut line_widths: BTreeMap<String, Nm> = BTreeMap::new();
    let mut board = Board::new();
    let mut stats = IpcStats::default();

    let mut layer: Option<Layer> = None;
    let mut primitive_id: Option<String> = None;
    let mut pad_primitive: Option<String> = None;
    let mut pad_location: Option<Point> = None;
    let mut line_width: Option<Nm> = None;
    let mut line_ref: Option<String> = None;
    let mut pending_width: Option<Nm> = None;
    let mut polygon: Vec<Point> = Vec::new();
    let mut polyline: Vec<Point> = Vec::new();
    let mut in_polygon = false;
    let mut line_start: Option<Point> = None;
    let mut line_end: Option<Point> = None;
    let mut component: Option<Component> = None;
    let mut pin: Option<ComponentPin> = None;

    let mut buffer = Vec::new();
    loop {
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|error| IpcError::Xml(error.to_string()))?;

        match event {
            Event::Start(start) => {
                let name = local(&start);
                match name.as_str() {
                    "CadHeader" => scale = units_scale(&start, scale),
                    "Layer" => {
                        let layer_name = attr(&start, "name").unwrap_or_default();
                        let kind = layer_kind(&attr(&start, "layerFunction").unwrap_or_default());
                        let side = layer_side(&attr(&start, "side").unwrap_or_default());
                        layers.insert(layer_name, (kind, side));
                    }
                    "LayerFeature" => {
                        let reference = attr(&start, "layerRef").unwrap_or_default();
                        let (kind, side) = layers
                            .get(&reference)
                            .copied()
                            .unwrap_or((LayerKind::Other, LayerSide::None));
                        layer = Some(Layer::new(reference, kind, side));
                    }
                    "Component" => {
                        let reference = attr(&start, "refDes").unwrap_or_default();
                        let part = attr(&start, "part").unwrap_or_default();
                        let footprint = attr(&start, "footprint")
                            .or_else(|| attr(&start, "package"))
                            .unwrap_or_else(|| part.clone());
                        let side = attr(&start, "layerRef")
                            .and_then(|reference| layers.get(&reference).map(|(_, side)| *side))
                            .unwrap_or(LayerSide::Top);
                        component = Some(Component::new(
                            reference,
                            part,
                            footprint,
                            side,
                            Point::ORIGIN,
                            Deg::ZERO,
                        ));
                    }
                    "Pin" => {
                        if component.is_some() {
                            let number = attr(&start, "number")
                                .or_else(|| attr(&start, "name"))
                                .unwrap_or_default();
                            let mut created = ComponentPin::new(number, Point::ORIGIN);
                            created.net = attr(&start, "net");
                            pin = Some(created);
                        }
                    }
                    "Xform" => {
                        if let Some(component) = component.as_mut() {
                            component.rotation = Deg::new(
                                attr(&start, "rotation")
                                    .and_then(|value| value.parse().ok())
                                    .unwrap_or(0.0),
                            );
                        }
                    }
                    "EntryStandard" => primitive_id = attr(&start, "id"),
                    "EntryLineDesc" => line_ref = attr(&start, "id"),
                    "Polygon" => {
                        polygon.clear();
                        in_polygon = true;
                    }
                    "Polyline" => {
                        polyline.clear();
                        in_polygon = false;
                    }
                    "PolyBegin" => {
                        if let Some(point) = point_named(&start, "x", "y", scale) {
                            if in_polygon {
                                polygon.push(point);
                            } else {
                                polyline.push(point);
                            }
                        }
                    }
                    "Line" => {
                        line_start = point_named(&start, "startX", "startY", scale);
                        line_end = point_named(&start, "endX", "endY", scale);
                        pending_width = None;
                    }
                    "Pad" => {
                        pad_primitive = None;
                        pad_location = None;
                    }
                    _ => {}
                }
            }
            Event::Empty(empty) => {
                let name = local(&empty);
                match name.as_str() {
                    "Layer" => {
                        let layer_name = attr(&empty, "name").unwrap_or_default();
                        let kind = layer_kind(&attr(&empty, "layerFunction").unwrap_or_default());
                        let side = layer_side(&attr(&empty, "side").unwrap_or_default());
                        layers.insert(layer_name, (kind, side));
                    }
                    "Circle" => {
                        primitives.insert(
                            primitive_id.clone().unwrap_or_default(),
                            ApertureShape::Circle {
                                diameter: length_attr(&empty, "diameter", scale),
                            },
                        );
                    }
                    "RectCenter" => {
                        primitives.insert(
                            primitive_id.clone().unwrap_or_default(),
                            ApertureShape::Rectangle {
                                width: length_attr(&empty, "width", scale),
                                height: length_attr(&empty, "height", scale),
                            },
                        );
                    }
                    "RectRound" => {
                        primitives.insert(
                            primitive_id.clone().unwrap_or_default(),
                            ApertureShape::RoundedRectangle {
                                width: length_attr(&empty, "width", scale),
                                height: length_attr(&empty, "height", scale),
                                radius: length_attr(&empty, "radius", scale),
                                rotation: Deg::ZERO,
                            },
                        );
                    }
                    "Oval" => {
                        primitives.insert(
                            primitive_id.clone().unwrap_or_default(),
                            ApertureShape::Obround {
                                width: length_attr(&empty, "width", scale),
                                height: length_attr(&empty, "height", scale),
                            },
                        );
                    }
                    "LineDesc" => {
                        line_width = Some(length_attr(&empty, "lineWidth", scale));
                        if let Some(id) = line_ref.clone() {
                            line_widths.insert(id, length_attr(&empty, "lineWidth", scale));
                        }
                    }
                    "Location" => {
                        let point = point_named(&empty, "x", "y", scale);
                        if let Some(pin) = pin.as_mut() {
                            if let Some(point) = point {
                                pin.position = point;
                            }
                        } else if let Some(component) = component.as_mut() {
                            if let Some(point) = point {
                                component.position = point;
                            }
                        } else {
                            pad_location = point;
                        }
                    }
                    "PolyBegin" => {
                        if let Some(point) = point_named(&empty, "x", "y", scale) {
                            if in_polygon {
                                polygon.push(point);
                            } else {
                                polyline.push(point);
                            }
                        }
                    }
                    "StandardPrimitiveRef" => pad_primitive = attr(&empty, "id"),
                    "LineDescRef" => {
                        if let Some(width) = attr(&empty, "id").and_then(|id| line_widths.get(&id))
                        {
                            pending_width = Some(*width);
                        }
                    }
                    "PolyStepSegment" => {
                        if let Some(point) = point_named(&empty, "x", "y", scale) {
                            if in_polygon {
                                polygon.push(point);
                            } else {
                                polyline.push(point);
                            }
                        }
                    }
                    "Xform" => {
                        if let Some(component) = component.as_mut() {
                            component.rotation = Deg::new(
                                attr(&empty, "rotation")
                                    .and_then(|value| value.parse().ok())
                                    .unwrap_or(0.0),
                            );
                        }
                    }
                    "StackupLayer" => stats.stackup_entries += 1,
                    "Arc" => stats.skipped += 1,
                    _ => {}
                }
            }
            Event::End(end) => {
                let name = local_bytes(end.name().as_ref());
                match name.as_str() {
                    "EntryLineDesc" => {
                        if let (Some(id), Some(width)) = (line_ref.take(), line_width.take()) {
                            line_widths.insert(id, width);
                        }
                    }
                    "Pad" => {
                        if let Some(layer) = layer.as_mut()
                            && let (Some(id), Some(point)) = (pad_primitive.take(), pad_location)
                            && let Some(shape) = primitives.get(&id)
                        {
                            let code = 10 + layer.apertures.len() as u32;
                            layer.apertures.entry(code).or_insert_with(|| Aperture {
                                code,
                                shape: shape.clone(),
                            });
                            layer.add_object_with_polarity(
                                ObjectKind::Flash,
                                code,
                                Nm::ZERO,
                                &[point],
                                &[],
                                false,
                            );
                            stats.pads += 1;
                        }
                    }
                    "Polygon" => {
                        if let Some(layer) = layer.as_mut()
                            && polygon.len() >= 3
                        {
                            layer.add_object_with_polarity(
                                ObjectKind::Region,
                                0,
                                Nm::ZERO,
                                &polygon,
                                &[],
                                false,
                            );
                            stats.regions += 1;
                        }
                        polygon.clear();
                    }
                    "Polyline" => {
                        if let Some(layer) = layer.as_mut()
                            && polyline.len() >= 2
                        {
                            let width = pending_width.unwrap_or(Nm::new(100_000));
                            layer.add_object_with_polarity(
                                ObjectKind::Trace,
                                0,
                                width,
                                &polyline,
                                &[],
                                false,
                            );
                            stats.traces += 1;
                        }
                        polyline.clear();
                    }
                    "Line" => {
                        if let (Some(layer), Some(start), Some(end)) =
                            (layer.as_mut(), line_start.take(), line_end.take())
                        {
                            let width = pending_width.unwrap_or(Nm::new(100_000));
                            layer.add_object_with_polarity(
                                ObjectKind::Trace,
                                0,
                                width,
                                &[start, end],
                                &[],
                                false,
                            );
                            stats.traces += 1;
                        }
                    }
                    "Pin" => {
                        if let Some(component) = component.as_mut()
                            && let Some(pin) = pin.take()
                        {
                            component.pins.push(pin);
                            stats.component_pins += 1;
                        }
                    }
                    "Component" => {
                        if let Some(component) = component.take() {
                            stats.components += 1;
                            board.components.push(component);
                        }
                    }
                    "LayerFeature" => {
                        if let Some(layer) = layer.take()
                            && !layer.is_empty()
                        {
                            stats.layers += 1;
                            board.push(layer);
                        }
                    }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }

    board
        .components
        .sort_by(|left, right| left.reference.cmp(&right.reference));

    Ok(Parsed { board, stats })
}

fn local(start: &BytesStart<'_>) -> String {
    local_bytes(start.name().as_ref())
}

fn local_bytes(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_owned()
}

fn attr(event: &BytesStart<'_>, name: &str) -> Option<String> {
    event
        .attributes()
        .flatten()
        .find(|attribute| local_bytes(attribute.key.as_ref()) == name)
        .and_then(|attribute| {
            attribute
                .normalized_value(quick_xml::XmlVersion::Explicit1_0)
                .ok()
                .map(|value| value.into_owned())
        })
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
        "CONDUCTOR" => LayerKind::Copper,
        "SILKSCREEN" => LayerKind::Silkscreen,
        "SOLDERMASK" => LayerKind::SolderMask,
        "SOLDERPASTE" => LayerKind::Paste,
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

    for layer in &board.layers {
        text.push_str(&format!(
            "      <Layer name=\"{}\" layerFunction=\"{}\" side=\"{}\"/>\n",
            escape(&layer.name),
            function_name(layer.kind),
            side_name(layer.side)
        ));
    }

    text.push_str("      <Step name=\"board\">\n");
    text.push_str("        <DictionaryStandard units=\"MILLIMETER\">\n");
    for component in &board.components {
        let layer_ref = board
            .layers
            .iter()
            .find(|layer| layer.kind == LayerKind::Copper && layer.side == component.side)
            .map_or("board", |layer| layer.name.as_str());
        text.push_str(&format!(
            "        <Component refDes=\"{}\" part=\"{}\" footprint=\"{}\" layerRef=\"{}\">\n",
            escape(&component.reference),
            escape(&component.value),
            escape(&component.footprint),
            escape(layer_ref)
        ));
        text.push_str(&format!(
            "          <Location x=\"{}\" y=\"{}\"/>\n",
            mm(component.position.x.get()),
            mm(component.position.y.get())
        ));
        text.push_str(&format!(
            "          <Xform rotation=\"{}\"/>\n",
            component.rotation.get()
        ));
        for pin in &component.pins {
            let net = pin
                .net
                .as_ref()
                .map_or_else(String::new, |net| format!(" net=\"{}\"", escape(net)));
            text.push_str(&format!(
                "          <Pin number=\"{}\"{net}><Location x=\"{}\" y=\"{}\"/></Pin>\n",
                escape(&pin.number),
                mm(pin.position.x.get()),
                mm(pin.position.y.get())
            ));
        }
        text.push_str("        </Component>\n");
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
    let mut widths: BTreeMap<i64, usize> = BTreeMap::new();
    for layer in &board.layers {
        for object in &layer.objects {
            if matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
                let entry = widths.len();
                widths.entry(object.width.get()).or_insert(entry);
            }
        }
    }
    for (width, index) in &widths {
        text.push_str(&format!(
            "          <EntryLineDesc id=\"l{index}\"><LineDesc lineWidth=\"{}\"/></EntryLineDesc>\n",
            mm(*width)
        ));
    }
    text.push_str("        </DictionaryLineDesc>\n");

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
                    text.push_str(&format!(
                        "          <Pad><StandardPrimitiveRef id=\"a{index}_{}\"/><Location x=\"{}\" y=\"{}\"/></Pad>\n",
                        object.aperture,
                        mm(centre.x.get()),
                        mm(centre.y.get())
                    ));
                }
                ObjectKind::Trace | ObjectKind::Arc => {
                    let points = layer.object_points(object);
                    if points.len() < 2 {
                        continue;
                    }
                    let width_id = widths.get(&object.width.get()).copied().unwrap_or(0);
                    text.push_str("          <Polyline>\n");
                    text.push_str(&format!("            <LineDescRef id=\"l{width_id}\"/>\n"));
                    text.push_str(&format!(
                        "            <PolyBegin x=\"{}\" y=\"{}\"/>\n",
                        mm(points[0].x.get()),
                        mm(points[0].y.get())
                    ));
                    for point in &points[1..] {
                        text.push_str(&format!(
                            "            <PolyStepSegment x=\"{}\" y=\"{}\"/>\n",
                            mm(point.x.get()),
                            mm(point.y.get())
                        ));
                    }
                    text.push_str("          </Polyline>\n");
                }
                ObjectKind::Region => {
                    let points = layer.object_points(object);
                    if points.len() < 3 {
                        continue;
                    }
                    text.push_str("          <Polygon>\n");
                    text.push_str(&format!(
                        "            <PolyBegin x=\"{}\" y=\"{}\"/>\n",
                        mm(points[0].x.get()),
                        mm(points[0].y.get())
                    ));
                    for point in &points[1..] {
                        text.push_str(&format!(
                            "            <PolyStepSegment x=\"{}\" y=\"{}\"/>\n",
                            mm(point.x.get()),
                            mm(point.y.get())
                        ));
                    }
                    text.push_str("          </Polygon>\n");
                }
            }
        }
        text.push_str("        </LayerFeature>\n");
    }

    text.push_str("      </Step>\n    </CadData>\n  </Content>\n</IPC-2581>\n");
    text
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

fn mm(value: i64) -> String {
    let text = format!("{:.6}", value as f64 / 1_000_000.0);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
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
    match shape {
        ApertureShape::Circle { diameter } => {
            Some(format!("<Circle diameter=\"{}\"/>", mm(diameter.get())))
        }
        ApertureShape::Rectangle { width, height } => Some(format!(
            "<RectCenter width=\"{}\" height=\"{}\"/>",
            mm(width.get()),
            mm(height.get())
        )),
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            ..
        } => Some(format!(
            "<RectRound width=\"{}\" height=\"{}\" radius=\"{}\"/>",
            mm(width.get()),
            mm(height.get()),
            mm(radius.get())
        )),
        ApertureShape::Obround { width, height } => Some(format!(
            "<Oval width=\"{}\" height=\"{}\"/>",
            mm(width.get()),
            mm(height.get())
        )),
        ApertureShape::Polygon { .. }
        | ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Unsupported => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <CadData>
      <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
      <Step name="board">
        <DictionaryStandard units="MILLIMETER">
          <EntryStandard id="c1"><Circle diameter="1.0"/></EntryStandard>
        </DictionaryStandard>
        <DictionaryLineDesc units="MILLIMETER">
          <EntryLineDesc id="l1"><LineDesc lineWidth="0.25"/></EntryLineDesc>
        </DictionaryLineDesc>
        <LayerFeature layerRef="top_copper">
          <Set net="GND">
            <Line startX="0" startY="0" endX="5" endY="0"><LineDescRef id="l1"/></Line>
          </Set>
          <Polygon>
            <PolyBegin x="6" y="0"/>
            <PolyStepSegment x="8" y="0"/>
            <PolyStepSegment x="8" y="2"/>
            <PolyStepSegment x="6" y="2"/>
          </Polygon>
          <Pad>
            <StandardPrimitiveRef id="c1"/>
            <Location x="1" y="1"/>
          </Pad>
        </LayerFeature>
      </Step>
    </CadData>
  </Content>
</IPC-2581>"#;

    #[test]
    fn pads_lines_and_polygons_are_read() {
        let parsed = parse(SAMPLE).unwrap();
        assert_eq!(parsed.stats.layers, 1);
        assert_eq!(parsed.stats.pads, 1);
        assert_eq!(parsed.stats.traces, 1);
        assert_eq!(parsed.stats.regions, 1);

        let layer = &parsed.board.layers[0];
        assert_eq!(layer.kind, LayerKind::Copper);
        assert_eq!(layer.side, LayerSide::Top);
        assert_eq!(layer.objects.len(), 3);

        let pad = layer
            .objects
            .iter()
            .find(|object| object.kind == ObjectKind::Flash)
            .unwrap();
        let point = layer.object_points(pad)[0];
        assert_eq!(point, Point::new(Nm::new(1_000_000), Nm::new(1_000_000)));
        assert_eq!(layer.apertures.len(), 1);
    }

    #[test]
    fn an_empty_document_reads_as_an_empty_board() {
        let parsed = parse("<IPC-2581><Content><CadData/></Content></IPC-2581>").unwrap();
        assert_eq!(parsed.board.layers.len(), 0);
    }

    #[test]
    fn a_written_board_reads_back() {
        use etcharion_model::{Aperture, ApertureShape};

        let mut layer = Layer::new("top_copper", LayerKind::Copper, LayerSide::Top);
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
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(250_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(5_000_000), Nm::new(0)),
            ],
            &[],
        );
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::new(6_000_000), Nm::new(0)),
                Point::new(Nm::new(8_000_000), Nm::new(0)),
                Point::new(Nm::new(8_000_000), Nm::new(2_000_000)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        let text = to_string(&board);
        let parsed = parse(&text).unwrap();
        assert_eq!(parsed.stats.layers, 1);
        assert_eq!(parsed.stats.pads, 1);
        assert_eq!(parsed.stats.traces, 1);
        assert_eq!(parsed.stats.regions, 1);
        assert_eq!(parsed.board.object_count(), 3);
        assert_eq!(parsed.board.layers[0].kind, LayerKind::Copper);
        assert_eq!(parsed.board.layers[0].side, LayerSide::Top);
    }

    #[test]
    fn an_unknown_document_reads_as_an_empty_board() {
        let parsed = parse("<Other><Thing/></Other>").unwrap();
        assert!(parsed.board.layers.is_empty());
        assert_eq!(parsed.stats.pads, 0);
    }
}

#[cfg(test)]
mod component_tests {
    use super::*;

    #[test]
    fn a_component_carries_placement_pins_and_nets() {
        let xml = r#"<?xml version="1.0"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content><CadData>
    <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
    <Step name="board">
      <Component refDes="R1" part="10k" layerRef="top_copper">
        <Location x="1.0" y="2.0"/>
        <Xform rotation="90"/>
        <Pin number="1" name="A" net="GND"><Location x="1.0" y="1.0"/></Pin>
        <Pin number="2" name="B" net="VCC"><Location x="3.0" y="1.0"/></Pin>
      </Component>
    </Step>
  </CadData></Content>
</IPC-2581>"#;
        let parsed = parse(xml).unwrap();
        assert_eq!(parsed.board.components.len(), 1);
        let component = &parsed.board.components[0];
        assert_eq!(component.reference, "R1");
        assert_eq!(component.value, "10k");
        assert_eq!(component.side, LayerSide::Top);
        assert_eq!(component.position.x.get(), 1_000_000);
        assert_eq!(component.position.y.get(), 2_000_000);
        assert_eq!(component.rotation.get(), 90.0);
        assert_eq!(component.pins.len(), 2);
        assert_eq!(component.pins[0].net.as_deref(), Some("GND"));
        assert_eq!(component.pins[1].position.x.get(), 3_000_000);
    }

    #[test]
    fn components_round_trip_through_the_writer() {
        use etcharion_model::{Board, Component, ComponentPin};

        let mut layer = Layer::new("top_copper", LayerKind::Copper, LayerSide::Top);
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
            &[Point::new(Nm::new(0), Nm::new(0))],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut component = Component::new(
            "R1",
            "10k",
            "R0402",
            LayerSide::Top,
            Point::new(Nm::new(1_000_000), Nm::new(2_000_000)),
            Deg::new(90.0),
        );
        let mut pin = ComponentPin::new("1", Point::new(Nm::new(1_000_000), Nm::new(1_000_000)));
        pin.net = Some("GND".to_owned());
        component.pins.push(pin);
        board.components.push(component);

        let text = to_string(&board);
        let parsed = parse(&text).unwrap();
        assert_eq!(parsed.board.components.len(), 1);
        let component = &parsed.board.components[0];
        assert_eq!(component.reference, "R1");
        assert_eq!(component.value, "10k");
        assert_eq!(component.footprint, "R0402");
        assert_eq!(component.rotation.get(), 90.0);
        assert_eq!(component.pins.len(), 1);
        assert_eq!(component.pins[0].net.as_deref(), Some("GND"));
    }
}
