//! IPC-2581 parser state machine.

use super::*;
use quick_xml::events::BytesEnd;

struct State {
    scale: i64,
    layers: BTreeMap<String, (LayerKind, LayerSide)>,
    primitives: BTreeMap<String, ApertureShape>,
    line_widths: BTreeMap<String, Nm>,
    board: Board,
    stats: IpcStats,
    layer: Option<Layer>,
    primitive_id: Option<String>,
    pad_primitive: Option<String>,
    pad_location: Option<Point>,
    line_width: Option<Nm>,
    line_ref: Option<String>,
    pending_width: Option<Nm>,
    polygon: Vec<Point>,
    polyline: Vec<Point>,
    in_polygon: bool,
    line_start: Option<Point>,
    line_end: Option<Point>,
    component: Option<Component>,
    pin: Option<ComponentPin>,
}

impl State {
    fn new() -> Self {
        Self {
            scale: NM_PER_MM,
            layers: BTreeMap::new(),
            primitives: BTreeMap::new(),
            line_widths: BTreeMap::new(),
            board: Board::new(),
            stats: IpcStats::default(),
            layer: Default::default(),
            primitive_id: Default::default(),
            pad_primitive: Default::default(),
            pad_location: Default::default(),
            line_width: Default::default(),
            line_ref: Default::default(),
            pending_width: Default::default(),
            polygon: Vec::new(),
            polyline: Vec::new(),
            in_polygon: false,
            line_start: Default::default(),
            line_end: Default::default(),
            component: Default::default(),
            pin: Default::default(),
        }
    }

    #[expect(
        unused_variables,
        reason = "the whole state is destructured to keep the handler close to the flat parser"
    )]
    fn start(&mut self, start: &BytesStart<'_>) {
        let Self {
            scale,
            layers,
            primitives,
            line_widths,
            board,
            stats,
            layer,
            primitive_id,
            pad_primitive,
            pad_location,
            line_width,
            line_ref,
            pending_width,
            polygon,
            polyline,
            in_polygon,
            line_start,
            line_end,
            component,
            pin,
        } = self;

        let name = local(start);
        match name.as_str() {
            "CadHeader" => *scale = units_scale(start, *scale),
            "Layer" => {
                let layer_name = attr(start, "name").unwrap_or_default();
                let kind = layer_kind(&attr(start, "layerFunction").unwrap_or_default());
                let side = layer_side(&attr(start, "side").unwrap_or_default());
                layers.insert(layer_name, (kind, side));
            }
            "LayerFeature" => {
                let reference = attr(start, "layerRef").unwrap_or_default();
                let (kind, side) = layers
                    .get(&reference)
                    .copied()
                    .unwrap_or((LayerKind::Other, LayerSide::None));
                *layer = Some(Layer::new(reference, kind, side));
            }
            "Component" => {
                let reference = attr(start, "refDes").unwrap_or_default();
                let part = attr(start, "part").unwrap_or_default();
                let footprint = attr(start, "footprint")
                    .or_else(|| attr(start, "package"))
                    .unwrap_or_else(|| part.clone());
                let side = attr(start, "layerRef")
                    .and_then(|reference| layers.get(&reference).map(|(_, side)| *side))
                    .unwrap_or(LayerSide::Top);
                *component = Some(Component::new(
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
                    let number = attr(start, "number")
                        .or_else(|| attr(start, "name"))
                        .unwrap_or_default();
                    let mut created = ComponentPin::new(number, Point::ORIGIN);
                    created.net = attr(start, "net");
                    *pin = Some(created);
                }
            }
            "Xform" => {
                if let Some(component) = component.as_mut() {
                    component.rotation = Deg::new(
                        attr(start, "rotation")
                            .and_then(|value| value.parse().ok())
                            .unwrap_or(0.0),
                    );
                }
            }
            "EntryStandard" => *primitive_id = attr(start, "id"),
            "EntryLineDesc" => *line_ref = attr(start, "id"),
            "Polygon" => {
                polygon.clear();
                *in_polygon = true;
            }
            "Polyline" => {
                polyline.clear();
                *in_polygon = false;
            }
            "PolyBegin" => {
                if let Some(point) = point_named(start, "x", "y", *scale) {
                    if *in_polygon {
                        polygon.push(point);
                    } else {
                        polyline.push(point);
                    }
                }
            }
            "Line" => {
                *line_start = point_named(start, "startX", "startY", *scale);
                *line_end = point_named(start, "endX", "endY", *scale);
                *pending_width = None;
            }
            "Pad" => {
                *pad_primitive = None;
                *pad_location = None;
            }
            _ => {}
        }
    }

    #[expect(
        unused_variables,
        reason = "the whole state is destructured to keep the handler close to the flat parser"
    )]
    fn empty(&mut self, empty: &BytesStart<'_>) {
        let Self {
            scale,
            layers,
            primitives,
            line_widths,
            board,
            stats,
            layer,
            primitive_id,
            pad_primitive,
            pad_location,
            line_width,
            line_ref,
            pending_width,
            polygon,
            polyline,
            in_polygon,
            line_start,
            line_end,
            component,
            pin,
        } = self;

        let name = local(empty);
        match name.as_str() {
            "Layer" => {
                let layer_name = attr(empty, "name").unwrap_or_default();
                let kind = layer_kind(&attr(empty, "layerFunction").unwrap_or_default());
                let side = layer_side(&attr(empty, "side").unwrap_or_default());
                layers.insert(layer_name, (kind, side));
            }
            "Circle" => {
                primitives.insert(
                    primitive_id.clone().unwrap_or_default(),
                    ApertureShape::Circle {
                        diameter: length_attr(empty, "diameter", *scale),
                    },
                );
            }
            "RectCenter" => {
                primitives.insert(
                    primitive_id.clone().unwrap_or_default(),
                    rectangle_aperture(empty, *scale),
                );
            }
            "RectRound" => {
                primitives.insert(
                    primitive_id.clone().unwrap_or_default(),
                    ApertureShape::RoundedRectangle {
                        width: length_attr(empty, "width", *scale),
                        height: length_attr(empty, "height", *scale),
                        radius: length_attr(empty, "radius", *scale),
                        rotation: Deg::ZERO,
                    },
                );
            }
            "Oval" => {
                primitives.insert(
                    primitive_id.clone().unwrap_or_default(),
                    ApertureShape::Obround {
                        width: length_attr(empty, "width", *scale),
                        height: length_attr(empty, "height", *scale),
                        rotation: etcharion_model::Deg::ZERO,
                    },
                );
            }
            "LineDesc" => {
                *line_width = Some(length_attr(empty, "lineWidth", *scale));
                if let Some(id) = line_ref.clone() {
                    line_widths.insert(id, length_attr(empty, "lineWidth", *scale));
                }
            }
            "Location" => {
                let point = point_named(empty, "x", "y", *scale);
                if let Some(pin) = pin.as_mut() {
                    if let Some(point) = point {
                        pin.position = point;
                    }
                } else if let Some(component) = component.as_mut() {
                    if let Some(point) = point {
                        component.position = point;
                    }
                } else {
                    *pad_location = point;
                }
            }
            "PolyBegin" => {
                if let Some(point) = point_named(empty, "x", "y", *scale) {
                    if *in_polygon {
                        polygon.push(point);
                    } else {
                        polyline.push(point);
                    }
                }
            }
            "StandardPrimitiveRef" => *pad_primitive = attr(empty, "id"),
            "LineDescRef" => {
                if let Some(width) = attr(empty, "id").and_then(|id| line_widths.get(&id)) {
                    *pending_width = Some(*width);
                }
            }
            "PolyStepSegment" => {
                if let Some(point) = point_named(empty, "x", "y", *scale) {
                    if *in_polygon {
                        polygon.push(point);
                    } else {
                        polyline.push(point);
                    }
                }
            }
            "Xform" => {
                if let Some(component) = component.as_mut() {
                    component.rotation = Deg::new(
                        attr(empty, "rotation")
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

    #[expect(
        unused_variables,
        reason = "the whole state is destructured to keep the handler close to the flat parser"
    )]
    fn end(&mut self, end: &BytesEnd<'_>) {
        let Self {
            scale,
            layers,
            primitives,
            line_widths,
            board,
            stats,
            layer,
            primitive_id,
            pad_primitive,
            pad_location,
            line_width,
            line_ref,
            pending_width,
            polygon,
            polyline,
            in_polygon,
            line_start,
            line_end,
            component,
            pin,
        } = self;

        let name = local_bytes(end.name().as_ref());
        match name.as_str() {
            "EntryLineDesc" => {
                if let (Some(id), Some(width)) = (line_ref.take(), line_width.take()) {
                    line_widths.insert(id, width);
                }
            }
            "Pad" => {
                if let Some(layer) = layer.as_mut()
                    && let (Some(id), Some(point)) = (pad_primitive.take(), pad_location.take())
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
                        polygon,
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
                        polyline,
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

    fn finish(self) -> Parsed {
        let mut board = self.board;
        board
            .components
            .sort_by(|left, right| left.reference.cmp(&right.reference));
        Parsed {
            board,
            stats: self.stats,
        }
    }
}

/// Parses a document from memory.
pub fn parse(text: &str) -> Result<Parsed, IpcError> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut state = State::new();
    let mut buffer = Vec::new();
    loop {
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|error| IpcError::Xml(error.to_string()))?;
        match event {
            Event::Start(start) => state.start(&start),
            Event::Empty(empty) => state.empty(&empty),
            Event::End(end) => state.end(&end),
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }
    Ok(state.finish())
}

/// An IPC-2581 rectangle as an aperture: sharp corners, no mirroring.
fn rectangle_aperture(empty: &BytesStart<'_>, scale: i64) -> ApertureShape {
    ApertureShape::Rectangle {
        width: length_attr(empty, "width", scale),
        height: length_attr(empty, "height", scale),
        rotation: etcharion_model::Deg::ZERO,
        corner: etcharion_model::CornerStyle::Square,
        mirror: etcharion_model::Mirror::None,
        corner_size: etcharion_model::Nm::ZERO,
    }
}
