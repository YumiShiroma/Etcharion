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
        text.push_str(&format!(
            "          <EntryLineDesc id=\"l{index}\"><LineDesc lineWidth=\"{}\"/></EntryLineDesc>\n",
            mm(*width)
        ));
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
                    text.push_str(&format!(
                        "          <Pad><StandardPrimitiveRef id=\"a{index}_{}\"/><Location x=\"{}\" y=\"{}\"/></Pad>\n",
                        object.aperture,
                        mm(centre.x.get()),
                        mm(centre.y.get())
                    ));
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
    text.push_str(&format!("            <LineDescRef id=\"l{width_id}\"/>\n"));
    for point in points {
        text.push_str(&format!(
            "            <PolyStepSegment x=\"{}\" y=\"{}\"/>\n",
            mm(point.x.get()),
            mm(point.y.get())
        ));
    }
    text.push_str(&format!(
        "            <PolyStepSegment x=\"{}\" y=\"{}\"/>\n",
        mm(points[0].x.get()),
        mm(points[0].y.get())
    ));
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
    match shape {
        ApertureShape::Circle { diameter } => {
            Some(format!("<Circle diameter=\"{}\"/>", mm(diameter.get())))
        }
        ApertureShape::Rectangle { width, height, .. } => Some(format!(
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
        ApertureShape::Obround { width, height, .. } => Some(format!(
            "<Oval width=\"{}\" height=\"{}\"/>",
            mm(width.get()),
            mm(height.get())
        )),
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
        assert_eq!(layer.kind(), LayerKind::Copper);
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

    const POUR_WITH_A_CUTOUT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <CadData>
      <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
      <Step name="board">
        <LayerFeature layerRef="top_copper">
          <Contour>
            <Polygon>
              <PolyBegin x="0" y="0"/>
              <PolyStepSegment x="10" y="0"/>
              <PolyStepSegment x="10" y="10"/>
              <PolyStepSegment x="0" y="10"/>
            </Polygon>
            <Cutout>
              <PolyBegin x="2" y="2"/>
              <PolyStepSegment x="4" y="2"/>
              <PolyStepSegment x="4" y="4"/>
            </Cutout>
          </Contour>
        </LayerFeature>
      </Step>
    </CadData>
  </Content>
</IPC-2581>"#;

    #[test]
    fn a_pour_keeps_the_cutouts_that_open_it() {
        let parsed = parse(POUR_WITH_A_CUTOUT).unwrap();
        assert_eq!(parsed.stats.regions, 1);
        let layer = &parsed.board.layers[0];
        let region = layer
            .objects
            .iter()
            .find(|object| object.kind == ObjectKind::Region)
            .unwrap();
        let rings = layer.object_holes(region).collect::<Vec<_>>();
        assert_eq!(rings.len(), 1);
        assert_eq!(rings[0].len(), 3);
    }

    const OUTLINE_PRIMITIVE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <CadData>
      <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
      <Step name="board">
        <DictionaryStandard units="MILLIMETER">
          <EntryStandard id="POLYLINE_1">
            <Contour>
              <Polygon>
                <PolyBegin x="-1" y="-0.5"/>
                <PolyStepSegment x="1" y="-0.5"/>
                <PolyStepSegment x="1" y="0.5"/>
                <PolyStepSegment x="-1" y="0.5"/>
              </Polygon>
            </Contour>
          </EntryStandard>
        </DictionaryStandard>
        <LayerFeature layerRef="top_copper">
          <Pad>
            <StandardPrimitiveRef id="POLYLINE_1"/>
            <Location x="5" y="5"/>
          </Pad>
        </LayerFeature>
      </Step>
    </CadData>
  </Content>
</IPC-2581>"#;

    #[test]
    fn a_primitive_described_by_its_outline_becomes_a_pad() {
        let parsed = parse(OUTLINE_PRIMITIVE).unwrap();
        assert_eq!(parsed.stats.pads, 1);
        // The dictionary outline is a pad shape, not a piece of copper.
        assert_eq!(parsed.stats.regions, 0);
        let layer = &parsed.board.layers[0];
        let aperture = layer.apertures.values().next().unwrap();
        match &aperture.shape {
            etcharion_model::ApertureShape::Outline { points } => assert_eq!(points.len(), 4),
            other => panic!("expected an outline, got {other:?}"),
        }
    }

    const PAD_STACK: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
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
          <Line startX="0" startY="0" endX="5" endY="0"><LineDescRef id="l1"/></Line>
        </LayerFeature>
        <PadStack net="GND">
          <LayerPad layerRef="top_copper">
            <Location x="3" y="4"/>
            <StandardPrimitiveRef id="c1"/>
          </LayerPad>
        </PadStack>
      </Step>
    </CadData>
  </Content>
</IPC-2581>"#;

    #[test]
    fn a_pad_stack_pad_lands_where_the_file_puts_it() {
        let parsed = parse(PAD_STACK).unwrap();
        assert_eq!(parsed.stats.pads, 1);
        let layer = &parsed.board.layers[0];
        let pad = layer
            .objects
            .iter()
            .find(|object| object.kind == ObjectKind::Flash)
            .unwrap();
        assert_eq!(
            layer.object_points(pad),
            &[Point::new(Nm::new(3_000_000), Nm::new(4_000_000))]
        );
    }

    const INLINE_WIDTH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <CadData>
      <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
      <Step name="board">
        <LayerFeature layerRef="top_copper">
          <Line startX="0" startY="0" endX="5" endY="0">
            <LineDesc lineEnd="ROUND" lineWidth="0.17"/>
          </Line>
        </LayerFeature>
      </Step>
    </CadData>
  </Content>
</IPC-2581>"#;

    #[test]
    fn a_line_carries_the_width_of_its_own_descriptor() {
        let parsed = parse(INLINE_WIDTH).unwrap();
        let layer = &parsed.board.layers[0];
        let trace = layer
            .objects
            .iter()
            .find(|object| object.kind == ObjectKind::Trace)
            .unwrap();
        // 0.17 mm, not the 0.1 mm fallback a missing descriptor leaves behind.
        assert_eq!(trace.width, Nm::new(170_000));
    }

    const ARC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <CadData>
      <Layer name="top_silk" layerFunction="LEGEND" side="TOP"/>
      <Step name="board">
        <LayerFeature layerRef="top_silk">
          <Arc startX="1" startY="0" endX="0" endY="1" centerX="0" centerY="0" clockwise="false">
            <LineDesc lineEnd="ROUND" lineWidth="0.2"/>
          </Arc>
        </LayerFeature>
      </Step>
    </CadData>
  </Content>
</IPC-2581>"#;

    #[test]
    fn an_arc_becomes_a_stroked_polyline() {
        let parsed = parse(ARC).unwrap();
        let layer = &parsed.board.layers[0];
        let object = &layer.objects[0];
        assert_eq!(object.kind, ObjectKind::Arc);
        assert_eq!(object.width, Nm::new(200_000));
        let points = layer.object_points(object);
        assert!(points.len() > 4, "the quarter circle is sampled");
        assert_eq!(
            points.first().copied(),
            Some(Point::new(Nm::new(1_000_000), Nm::ZERO))
        );
        let last = points.last().copied().unwrap();
        // The sampling lands on the end of the quarter circle within a nanometre.
        assert!(last.x.get().abs() <= 1 && (last.y.get() - 1_000_000).abs() <= 1);
    }

    #[test]
    fn a_curved_contour_step_becomes_a_sampled_arc() {
        let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <CadData>
      <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
      <Step name="board">
        <LayerFeature layerRef="top_copper">
          <Polygon>
            <PolyBegin x="1" y="0"/>
            <PolyStepCurve x="0" y="1" centerX="0" centerY="0" clockwise="false"/>
            <PolyStepSegment x="0" y="0"/>
          </Polygon>
        </LayerFeature>
      </Step>
    </CadData>
  </Content>
</IPC-2581>"#;
        let parsed = parse(text).unwrap();
        let layer = &parsed.board.layers[0];
        let region = &layer.objects[0];
        let points = layer.object_points(region);
        assert!(points.len() > 4, "the quarter circle is sampled");
        assert_eq!(points[0], Point::new(Nm::new(1_000_000), Nm::ZERO));
        let corner = points
            .iter()
            .position(|point| {
                point.x.get().abs() <= 1000 && (point.y.get() - 1_000_000).abs() <= 1000
            })
            .expect("the curve reaches its end");
        assert!(corner > 1, "the end is not the first sample");
    }

    #[test]
    fn a_self_closing_arc_is_drawn_not_skipped() {
        let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <CadData>
      <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
      <Step name="board">
        <LayerFeature layerRef="top_copper">
          <Arc startX="1" startY="0" endX="0" endY="1" centerX="0" centerY="0" clockwise="false"/>
        </LayerFeature>
      </Step>
    </CadData>
  </Content>
</IPC-2581>"#;
        let parsed = parse(text).unwrap();
        assert_eq!(parsed.stats.skipped, 0);
        let layer = &parsed.board.layers[0];
        assert_eq!(layer.objects.len(), 1);
        assert_eq!(layer.objects[0].kind, ObjectKind::Arc);
        assert!(layer.object_points(&layer.objects[0]).len() > 4);
    }

    #[test]
    fn a_dictionary_states_its_own_units() {
        let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <CadData>
      <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
      <Step name="board">
        <DictionaryStandard units="INCH">
          <EntryStandard id="c1"><Circle diameter="0.04"/></EntryStandard>
        </DictionaryStandard>
        <DictionaryStandard>
          <EntryStandard id="c2"><Circle diameter="1.0"/></EntryStandard>
        </DictionaryStandard>
        <LayerFeature layerRef="top_copper">
          <Pad><StandardPrimitiveRef id="c1"/><Location x="1" y="1"/></Pad>
          <Pad><StandardPrimitiveRef id="c2"/><Location x="5" y="5"/></Pad>
        </LayerFeature>
      </Step>
    </CadData>
  </Content>
</IPC-2581>"#;
        let parsed = parse(text).unwrap();
        let layer = &parsed.board.layers[0];
        let diameters = layer
            .apertures
            .values()
            .filter_map(|aperture| match aperture.shape {
                etcharion_model::ApertureShape::Circle { diameter } => Some(diameter.get()),
                _ => None,
            })
            .collect::<Vec<_>>();
        // The inch dictionary gives 0.04" = 1.016 mm; the next one is back on
        // the header's millimetres, so 1.0 stays 1 mm.
        assert!(diameters.contains(&1_016_000), "{diameters:?}");
        assert!(diameters.contains(&1_000_000), "{diameters:?}");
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
        assert_eq!(parsed.board.layers[0].kind(), LayerKind::Copper);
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
