//! IPC-2581 parser state machine.

use super::*;
use quick_xml::events::BytesEnd;
use std::collections::BTreeSet;

/// Which shape the points of a `PolyBegin`/`PolyStepSegment` run belong to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PolyTarget {
    Line,
    Polygon,
    Cutout,
}

/// Whether to report the pads the parser drops.
///
/// The variable is read once per parse: a million-pad file would otherwise pay a
/// million environment lookups for a diagnostic nobody asked for.
const DEBUG_PADS: &str = "ETCHARION_DEBUG_IPC";

struct State {
    scale: i64,
    /// Units each open dictionary declared, so they are restored on its end.
    units_stack: Vec<Option<i64>>,
    layers: BTreeMap<String, (LayerKind, LayerSide)>,
    primitives: BTreeMap<String, ApertureShape>,
    line_widths: BTreeMap<String, Nm>,
    board: Board,
    stats: IpcStats,
    layer: Option<Layer>,
    primitive_id: Option<String>,
    pad_primitive: Option<String>,
    pad_location: Option<Point>,
    /// Whether a pad element is open, so `<Xform>` turns the pad, not a part.
    in_pad: bool,
    /// The rotation a pad's `<Xform>` asked for, in degrees.
    pad_rotation: Option<f64>,
    /// `layerRef` of the pad being read, for pads outside a layer feature.
    pad_layer: Option<String>,
    /// Pads read outside a `LayerFeature`, waiting to be merged by layer name.
    loose: BTreeMap<String, Layer>,
    line_width: Option<Nm>,
    line_ref: Option<String>,
    pending_width: Option<Nm>,
    polygon: Vec<Point>,
    cutout: Vec<Point>,
    polyline: Vec<Point>,
    /// Where `PolyBegin` and `PolyStepSegment` add their points.
    poly_target: PolyTarget,
    /// The contour being read, whose polygons keep the cutouts that open them.
    contour: Vec<(Vec<Point>, Vec<Vec<Point>>)>,
    in_contour: bool,
    /// Whether the outline being read describes a pad, not copper.
    in_standard: bool,
    /// The outline of the `<EntryStandard>` being read.
    entry_rings: Vec<Vec<Point>>,
    line_start: Option<Point>,
    line_end: Option<Point>,
    /// The arc being read: start, end, centre and direction.
    arc: Option<(Point, Point, Point, bool)>,
    component: Option<Component>,
    pin: Option<ComponentPin>,
    /// Net name of every open `Set` or `PadStack`, innermost last.
    net_stack: Vec<Option<String>>,
    /// Objects that were named twice by contradictory scopes.
    net_conflicts: usize,
    /// Distinct names attached to copper, for the reader's count.
    named_nets: BTreeSet<String>,
    /// Nets of loose pads, by layer name and object index, applied after merge.
    pending_nets: BTreeMap<String, Vec<(usize, String)>>,
    /// Set from [`DEBUG_PADS`] when the parse starts.
    debug_pads: bool,
}

impl State {
    fn new() -> Self {
        Self {
            scale: NM_PER_MM,
            units_stack: Vec::new(),
            layers: BTreeMap::new(),
            primitives: BTreeMap::new(),
            line_widths: BTreeMap::new(),
            board: Board::new(),
            stats: IpcStats::default(),
            layer: Default::default(),
            primitive_id: Default::default(),
            pad_primitive: Default::default(),
            pad_location: Default::default(),
            in_pad: false,
            pad_rotation: None,
            pad_layer: Default::default(),
            loose: BTreeMap::new(),
            line_width: Default::default(),
            line_ref: Default::default(),
            pending_width: Default::default(),
            polygon: Vec::new(),
            cutout: Vec::new(),
            polyline: Vec::new(),
            poly_target: PolyTarget::Line,
            contour: Vec::new(),
            in_contour: false,
            in_standard: false,
            entry_rings: Vec::new(),
            line_start: Default::default(),
            line_end: Default::default(),
            arc: None,
            component: Default::default(),
            pin: Default::default(),
            net_stack: Vec::new(),
            net_conflicts: 0,
            named_nets: BTreeSet::new(),
            pending_nets: BTreeMap::new(),
            debug_pads: false,
        }
    }

    #[expect(
        unused_variables,
        reason = "the whole state is destructured to keep the handler close to the flat parser"
    )]
    fn start(&mut self, start: &BytesStart<'_>) {
        let name = local(start);
        if self.start_net_scope(name, start)
            || self.start_shape(name, start)
            || self.start_standard(name, start)
        {
            return;
        }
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
            pad_layer,
            in_pad,
            pad_rotation,
            line_width,
            line_ref,
            pending_width,
            line_start,
            line_end,
            arc,
            component,
            pin,
            ..
        } = self;

        match name {
            "CadHeader" => *scale = units_scale(start, *scale),
            // A dictionary may state units of its own; they govern the sizes
            // inside it and nothing after it.
            "DictionaryStandard" | "DictionaryLineDesc" => {
                let declared = attr(start, "units").map(|_| units_scale(start, *scale));
                self.units_stack.push(declared.map(|_| *scale));
                if let Some(declared) = declared {
                    *scale = declared;
                }
            }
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
            "EntryLineDesc" => *line_ref = attr(start, "id"),
            "Line" => {
                *line_start = point_named(start, "startX", "startY", *scale);
                *line_end = point_named(start, "endX", "endY", *scale);
                *pending_width = None;
            }
            "Arc" => {
                *arc = arc_spec(start, *scale);
                *pending_width = None;
            }
            // IPC-2581B names a pad inside a layer feature `LayerPad`; an
            // older revision uses `Pad`. Both carry a primitive reference and a
            // location, so they are read the same way.
            "Pad" | "LayerPad" => {
                *pad_primitive = None;
                *pad_location = None;
                *pad_layer = attr(start, "layerRef");
                *in_pad = true;
                *pad_rotation = None;
            }
            _ => {}
        }
    }

    /// Opens a net scope: a `<Set net="...">` around layer features, or a
    /// `<PadStack net="...">` around a component's pads.
    ///
    /// Returns true when the element opened one.
    fn start_net_scope(&mut self, name: &str, element: &BytesStart<'_>) -> bool {
        if !matches!(name, "Set" | "PadStack") {
            return false;
        }
        let net = net_name(&attr(element, "net").unwrap_or_default());
        // A nested scope that contradicts an outer one names the same copper
        // twice. That is a data problem, counted once rather than believed.
        if let Some(outer) = self.net_stack.iter().rev().find_map(Option::as_deref)
            && let Some(inner) = net.as_deref()
            && inner != outer
        {
            self.net_conflicts += 1;
        }
        self.net_stack.push(net);
        true
    }

    /// The net of the innermost scope that names one.
    fn current_net(&self) -> Option<String> {
        self.net_stack.iter().rev().find_map(Clone::clone)
    }

    /// Gives the object just added on the open layer its scope's net.
    fn name_last_object(&mut self, index: usize) {
        let Some(name) = self.current_net() else {
            return;
        };
        let Some(layer) = self.layer.as_mut() else {
            return;
        };
        assign_net(layer, index, &name);
        self.named_nets.insert(name);
    }

    /// A standard primitive may be described by its outline rather than by a
    /// `<Circle>` or a `<RectCenter>`; its points then arrive as a contour.
    ///
    /// Returns true when the element opened such a primitive.
    fn start_standard(&mut self, name: &str, element: &BytesStart<'_>) -> bool {
        if name != "EntryStandard" {
            return false;
        }
        self.primitive_id = attr(element, "id");
        self.entry_rings.clear();
        self.in_standard = true;
        true
    }

    /// Shape runs: a polygon, the cutouts that open it, and a polyline all
    /// carry their points in `PolyBegin` and `PolyStepSegment`, so one place
    /// decides which list a point joins.
    ///
    /// Returns true when the element was a shape start and needs no further
    /// reading.
    fn start_shape(&mut self, name: &str, element: &BytesStart<'_>) -> bool {
        match name {
            "Polygon" => {
                self.polygon.clear();
                self.poly_target = PolyTarget::Polygon;
            }
            "Cutout" => {
                self.cutout.clear();
                self.poly_target = PolyTarget::Cutout;
            }
            "Polyline" => {
                self.polyline.clear();
                self.poly_target = PolyTarget::Line;
            }
            "Contour" => {
                self.in_contour = true;
                self.contour.clear();
            }
            "PolyBegin" => {
                if let Some(point) = point_named(element, "x", "y", self.scale) {
                    match self.poly_target {
                        PolyTarget::Polygon => self.polygon.push(point),
                        PolyTarget::Cutout => self.cutout.push(point),
                        PolyTarget::Line => self.polyline.push(point),
                    }
                }
            }
            _ => return false,
        }
        true
    }

    fn empty(&mut self, empty: &BytesStart<'_>) {
        match local(empty) {
            "Layer" => self.empty_layer(empty),
            "Circle" | "RectCenter" | "RectRound" | "Oval" => self.empty_primitive(empty),
            "LineDesc" => self.empty_line_desc(empty),
            "Location" => self.empty_location(empty),
            "PolyBegin" | "PolyStepSegment" => self.empty_point(empty),
            "PolyStepCurve" => self.empty_curve(empty),
            "StandardPrimitiveRef" => self.pad_primitive = attr(empty, "id"),
            "LineDescRef" => self.empty_line_ref(empty),
            "Xform" => self.empty_rotation(empty),
            "Hole" => self.empty_hole(empty),
            "StackupLayer" => self.stats.stackup_entries += 1,
            // A self-closing `<Arc/>` carries everything in its attributes, so
            // it is read the same way and drawn at once.
            "Arc" => {
                self.arc = arc_spec(empty, self.scale);
                self.end_arc();
            }
            _ => {}
        }
    }

    /// A drill feature: its own disc on the drill layer, which is what makes a
    /// hole visible in the copper above it.
    fn empty_hole(&mut self, empty: &BytesStart<'_>) {
        let Some(layer) = self.layer.as_mut() else {
            return;
        };
        let diameter = length_attr(empty, "diameter", self.scale);
        let Some(point) = point_named(empty, "x", "y", self.scale) else {
            return;
        };
        let code = aperture_for(&mut layer.apertures, &ApertureShape::Circle { diameter });
        layer.add_object_with_polarity(ObjectKind::Flash, code, Nm::ZERO, &[point], &[], false);
    }

    fn empty_layer(&mut self, empty: &BytesStart<'_>) {
        let layer_name = attr(empty, "name").unwrap_or_default();
        let function = attr(empty, "layerFunction").unwrap_or_default();
        // The declared function is the file's own statement, and it separates
        // the drill data from a *drawing* of it: Altium writes
        // `Drill Guide` with `DRILL` and `Drill Drawing` with `DOCUMENT`, and
        // reading both by name put a 6 630-object legend on the drill layer and
        // counted it as holes. The name is only a fallback for a layer that
        // declares nothing.
        let kind = if function.is_empty() {
            if layer_name.to_ascii_lowercase().contains("drill") {
                crate::LayerKind::Drill
            } else {
                crate::LayerKind::Other
            }
        } else {
            layer_kind(&function)
        };
        let side = layer_side(&attr(empty, "side").unwrap_or_default());
        self.layers.insert(layer_name, (kind, side));
    }

    /// The four standard primitives: one id, one shape, one insert.
    fn empty_primitive(&mut self, empty: &BytesStart<'_>) {
        let id = self.primitive_id.clone().unwrap_or_default();
        let shape = match local(empty) {
            "Circle" => ApertureShape::Circle {
                diameter: length_attr(empty, "diameter", self.scale),
            },
            "RectCenter" => rectangle_aperture(empty, self.scale),
            "RectRound" => ApertureShape::RoundedRectangle {
                width: length_attr(empty, "width", self.scale),
                height: length_attr(empty, "height", self.scale),
                radius: length_attr(empty, "radius", self.scale),
                rotation: Deg::ZERO,
            },
            _ => ApertureShape::Obround {
                width: length_attr(empty, "width", self.scale),
                height: length_attr(empty, "height", self.scale),
                rotation: Deg::ZERO,
            },
        };
        self.primitives.insert(id, shape);
    }

    fn empty_line_desc(&mut self, empty: &BytesStart<'_>) {
        let width = length_attr(empty, "lineWidth", self.scale);
        self.line_width = Some(width);
        // A descriptor inside an entry belongs to the dictionary and is looked
        // up by reference; one inside a `<Line>` describes that line. Reading
        // both as dictionary entries left every trace at the fallback width.
        if let Some(id) = self.line_ref.clone() {
            self.line_widths.insert(id, width);
        } else {
            self.pending_width = Some(width);
        }
    }

    fn empty_location(&mut self, empty: &BytesStart<'_>) {
        let Some(point) = point_named(empty, "x", "y", self.scale) else {
            return;
        };
        // A pad's own location comes first: inside a component, the pin and the
        // component also carry locations, and letting them win put every pad of
        // a part on the part's origin.
        if self.in_pad {
            self.pad_location = Some(point);
            return;
        }
        if let Some(pin) = self.pin.as_mut() {
            pin.position = point;
        } else if let Some(component) = self.component.as_mut() {
            component.position = point;
        } else {
            self.pad_location = Some(point);
        }
    }

    fn empty_point(&mut self, empty: &BytesStart<'_>) {
        let Some(point) = point_named(empty, "x", "y", self.scale) else {
            return;
        };
        match self.poly_target {
            PolyTarget::Polygon => self.polygon.push(point),
            PolyTarget::Cutout => self.cutout.push(point),
            PolyTarget::Line => self.polyline.push(point),
        }
    }

    /// A curved step of a contour: an arc from the last point to this one.
    fn empty_curve(&mut self, empty: &BytesStart<'_>) {
        let Some(to) = point_named(empty, "x", "y", self.scale) else {
            return;
        };
        let Some(centre) = point_named(empty, "centerX", "centerY", self.scale) else {
            return;
        };
        let clockwise = attr(empty, "clockwise").as_deref() == Some("true");
        let target = match self.poly_target {
            PolyTarget::Polygon => &mut self.polygon,
            PolyTarget::Cutout => &mut self.cutout,
            PolyTarget::Line => &mut self.polyline,
        };
        let Some(from) = target.last().copied() else {
            return;
        };
        let points = etcharion_model::arc_geometry::sample(centre, from, to, clockwise);
        target.extend(points.into_iter().skip(1));
    }

    fn empty_line_ref(&mut self, empty: &BytesStart<'_>) {
        let width = attr(empty, "id").and_then(|id| self.line_widths.get(&id).copied());
        if let Some(width) = width {
            self.pending_width = Some(width);
        }
    }

    fn empty_rotation(&mut self, empty: &BytesStart<'_>) {
        // Inside a pad, `<Xform>` turns the pad itself; elsewhere it is the
        // component's own orientation.
        if self.in_pad {
            self.pad_rotation = attr(empty, "rotation").and_then(|value| value.parse().ok());
            return;
        }
        if let Some(component) = self.component.as_mut() {
            component.rotation = Deg::new(
                attr(empty, "rotation")
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0.0),
            );
        }
    }

    fn end(&mut self, end: &BytesEnd<'_>) {
        match local_bytes(end.name().into_inner()) {
            "EntryLineDesc" => self.end_line_desc(),
            "Pad" | "LayerPad" => {
                self.in_pad = false;
                self.end_pad();
            }
            "Set" | "PadStack" => {
                self.net_stack.pop();
            }
            "Polygon" => self.end_polygon(),
            "Cutout" => self.end_cutout(),
            "Contour" => self.end_contour(),
            "EntryStandard" => self.end_standard(),
            "Polyline" => self.end_polyline(),
            "Line" => self.end_line(),
            "Arc" => self.end_arc(),
            "DictionaryStandard" | "DictionaryLineDesc" => {
                if let Some(Some(previous)) = self.units_stack.pop() {
                    self.scale = previous;
                }
            }
            "Pin" => self.end_pin(),
            "Component" => self.end_component(),
            "LayerFeature" => self.end_layer(),
            _ => {}
        }
    }

    fn end_line_desc(&mut self) {
        if let (Some(id), Some(width)) = (self.line_ref.take(), self.line_width.take()) {
            self.line_widths.insert(id, width);
        }
    }

    fn end_pad(&mut self) {
        let debug = self.debug_pads;
        let primitive = self.pad_primitive.take();
        let location = self.pad_location.take();
        let net = self.current_net();
        let (Some(id), Some(point)) = (primitive.clone(), location) else {
            if debug {
                eprintln!("ipc pad: primitive={primitive:?} location missing");
            }
            return;
        };
        let rotation = self.pad_rotation.take().unwrap_or(0.0);

        let Some(shape) = self
            .primitives
            .get(&id)
            .map(|shape| turned(shape.clone(), rotation))
        else {
            if debug {
                eprintln!("ipc pad: primitive {id} not in the dictionary");
            }
            return;
        };
        // A pad stack describes a component's pads per layer, outside any
        // `LayerFeature`; its `layerRef` names the layer it belongs to. Those
        // pads are collected by layer name and merged into the layer features at
        // the end, because a layer's artwork and its pads arrive separately.
        let Some(layer) = self.layer.as_mut() else {
            let Some(reference) = self.pad_layer.clone() else {
                if debug {
                    eprintln!("ipc pad: no layer and no layerRef");
                }
                return;
            };
            let (kind, side) = self
                .layers
                .get(&reference)
                .copied()
                .unwrap_or((LayerKind::Other, LayerSide::None));
            let layer = self
                .loose
                .entry(reference.clone())
                .or_insert_with(|| Layer::new(reference.clone(), kind, side));
            let code = aperture_for(&mut layer.apertures, &shape);
            let index = layer.objects.len();
            layer.add_object_with_polarity(ObjectKind::Flash, code, Nm::ZERO, &[point], &[], false);
            self.stats.pads += 1;
            if let Some(net) = net {
                self.pending_nets
                    .entry(reference)
                    .or_default()
                    .push((index, net));
            }
            return;
        };
        if debug && self.stats.pads < 3 {
            eprintln!("ipc pad: {} at {:?}", id, point);
        }
        let code = aperture_for(&mut layer.apertures, &shape);
        let index = layer.objects.len();
        layer.add_object_with_polarity(ObjectKind::Flash, code, Nm::ZERO, &[point], &[], false);
        self.stats.pads += 1;
        if let Some(net) = net {
            assign_net(layer, index, &net);
            self.named_nets.insert(net);
        }
    }

    fn end_polygon(&mut self) {
        if self.polygon.len() < 3 {
            self.polygon.clear();
            return;
        }
        // Inside a contour a polygon waits for its cutouts: a pour with no
        // clearance swallows every pad above it, so the openings are what makes
        // the copper read as copper.
        let points = std::mem::take(&mut self.polygon);
        if self.in_contour {
            self.contour.push((points, Vec::new()));
            return;
        }
        self.emit_region(&points, &[]);
    }

    fn end_cutout(&mut self) {
        if self.cutout.len() >= 3 && self.in_contour {
            let points = std::mem::take(&mut self.cutout);
            if let Some(last) = self.contour.last_mut() {
                last.1.push(points);
            }
        }
        self.cutout.clear();
    }

    fn end_contour(&mut self) {
        self.in_contour = false;
        let contour = std::mem::take(&mut self.contour);
        // Inside a dictionary entry the polygon is the pad's own shape, not
        // copper; its cutouts are the drill, which the pads repeat as `<Hole>`.
        if self.in_standard {
            self.entry_rings
                .extend(contour.into_iter().map(|(points, _)| points));
            return;
        }
        for (points, cutouts) in contour {
            let rings = cutouts.iter().map(Vec::as_slice).collect::<Vec<_>>();
            self.emit_region(&points, &rings);
        }
    }

    /// Turns the outline collected inside an `<EntryStandard>` into a pad shape.
    fn end_standard(&mut self) {
        self.in_standard = false;
        let rings = std::mem::take(&mut self.entry_rings);
        let Some(points) = rings.into_iter().max_by_key(|ring| ring_area(ring)) else {
            return;
        };
        if points.len() < 3 {
            return;
        }
        if let Some(id) = self.primitive_id.clone() {
            self.primitives
                .insert(id, ApertureShape::Outline { points });
        }
    }

    /// Adds a filled region, with the cutouts that open it as its rings.
    fn emit_region(&mut self, points: &[Point], rings: &[&[Point]]) {
        let Some(layer) = self.layer.as_mut() else {
            return;
        };
        let index = layer.objects.len();
        layer.add_object_with_polarity(ObjectKind::Region, 0, Nm::ZERO, points, rings, false);
        self.stats.regions += 1;
        self.name_last_object(index);
    }

    fn end_polyline(&mut self) {
        if self.polyline.len() >= 2
            && let Some(layer) = self.layer.as_mut()
        {
            let width = self.pending_width.unwrap_or(Nm::new(100_000));
            let index = layer.objects.len();
            layer.add_object_with_polarity(ObjectKind::Trace, 0, width, &self.polyline, &[], false);
            self.stats.traces += 1;
            self.name_last_object(index);
        }
        self.polyline.clear();
    }

    fn end_line(&mut self) {
        let (Some(start), Some(end)) = (self.line_start.take(), self.line_end.take()) else {
            return;
        };
        let Some(layer) = self.layer.as_mut() else {
            return;
        };
        let width = self.pending_width.unwrap_or(Nm::new(100_000));
        let index = layer.objects.len();
        layer.add_object_with_polarity(ObjectKind::Trace, 0, width, &[start, end], &[], false);
        self.stats.traces += 1;
        self.name_last_object(index);
    }

    fn end_arc(&mut self) {
        let Some((from, to, centre, clockwise)) = self.arc.take() else {
            return;
        };
        let Some(layer) = self.layer.as_mut() else {
            return;
        };
        let width = self.pending_width.unwrap_or(Nm::new(100_000));
        let points = etcharion_model::arc_geometry::sample(centre, from, to, clockwise);
        if points.len() < 2 {
            return;
        }
        let index = layer.objects.len();
        layer.add_object_with_polarity(ObjectKind::Arc, 0, width, &points, &[], false);
        self.stats.traces += 1;
        self.name_last_object(index);
    }

    fn end_pin(&mut self) {
        if let Some(component) = self.component.as_mut()
            && let Some(pin) = self.pin.take()
        {
            component.pins.push(pin);
            self.stats.component_pins += 1;
        }
    }

    fn end_component(&mut self) {
        if let Some(component) = self.component.take() {
            self.stats.components += 1;
            self.board.components.push(component);
        }
    }

    fn end_layer(&mut self) {
        if let Some(layer) = self.layer.take()
            && !layer.is_empty()
        {
            self.stats.layers += 1;
            self.board.push(layer);
        }
    }

    fn finish(self) -> Parsed {
        let Self {
            mut board,
            loose,
            pending_nets,
            mut named_nets,
            net_conflicts,
            mut stats,
            ..
        } = self;
        for (name, mut loose) in loose {
            let nets = pending_nets.get(&name).cloned().unwrap_or_default();
            if let Some(existing) = board.layers.iter_mut().find(|layer| layer.name == name) {
                let base = existing.objects.len();
                merge_pads(existing, &mut loose);
                existing.absorb(loose);
                for (index, net) in &nets {
                    assign_net(existing, base + index, net);
                    named_nets.insert(net.clone());
                }
            } else {
                for (index, net) in &nets {
                    assign_net(&mut loose, *index, net);
                    named_nets.insert(net.clone());
                }
                board.push(loose);
            }
        }
        board
            .components
            .sort_by(|left, right| left.reference.cmp(&right.reference));
        stats.nets = named_nets.len();
        stats.net_conflicts = net_conflicts;
        Parsed { board, stats }
    }
}

/// Parses a document from memory.
pub fn parse(text: &str) -> Result<Parsed, IpcError> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut state = State::new();
    state.debug_pads = std::env::var_os(DEBUG_PADS).is_some();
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

/// A net name worth attaching; the placeholder names are not.
fn net_name(text: &str) -> Option<String> {
    let name = text.trim();
    (!name.is_empty() && name != "$NONE$" && !name.eq_ignore_ascii_case("no net"))
        .then(|| name.to_owned())
}

/// Gives one object the net its scope stated.
fn assign_net(layer: &mut Layer, object: usize, name: &str) {
    let attributes = BTreeMap::from([(".N".to_owned(), name.to_owned())]);
    let index = layer.intern_attributes(&attributes);
    layer.assign_attributes(object, index);
}

/// The code of an aperture with this shape, adding one only when it is new.
///
/// A pad stack names one primitive per pad; without this lookup a board with
/// ten thousand pads of the same size allocated ten thousand identical entries.
fn aperture_for(apertures: &mut BTreeMap<u32, Aperture>, shape: &ApertureShape) -> u32 {
    if let Some((&code, _)) = apertures
        .iter()
        .find(|(_, aperture)| &aperture.shape == shape)
    {
        return code;
    }
    etcharion_model::alloc_aperture(apertures, shape.clone())
}

/// Moves the pads read outside a layer feature into the layer itself.
///
/// Their aperture codes start at ten in their own part of the file, so they are
/// renumbered onto the layer's codes. Keeping them as they are makes two
/// different apertures claim one code, and `or_insert` then leaves every pad
/// wearing its neighbour's shape: circles drawn as bar-shaped pads and vias as
/// diamonds.
fn merge_pads(layer: &mut Layer, loose: &mut Layer) {
    let mut next = layer.apertures.keys().next_back().copied().unwrap_or(9) + 1;
    let mut moved: BTreeMap<u32, u32> = BTreeMap::new();
    for object in &mut loose.objects {
        let old = object.aperture;
        let Some(aperture) = loose.apertures.get(&old) else {
            continue;
        };
        let shape = aperture.shape.clone();
        let code = *moved.entry(old).or_insert_with(|| {
            let code = next;
            next += 1;
            code
        });
        layer.apertures.insert(code, Aperture { code, shape });
        object.aperture = code;
    }
}

/// Reads an arc's ends, centre and direction from its own attributes.
fn arc_spec(element: &BytesStart<'_>, scale: i64) -> Option<(Point, Point, Point, bool)> {
    let point = |x: &str, y: &str| point_named(element, x, y, scale);
    point("startX", "startY")
        .zip(point("endX", "endY"))
        .zip(point("centerX", "centerY"))
        .map(|((from, to), centre)| {
            let clockwise = attr(element, "clockwise").as_deref() == Some("true");
            (from, to, centre, clockwise)
        })
}

/// Turns a point about the flash origin by an exact angle.
fn turn_point(point: Point, degrees: f64) -> Point {
    let radians = degrees.to_radians();
    let (sin, cos) = (radians.sin(), radians.cos());
    let x = point.x.get() as f64;
    let y = point.y.get() as f64;
    Point::new(
        Nm::new((x * cos - y * sin).round() as i64),
        Nm::new((x * sin + y * cos).round() as i64),
    )
}

/// Twice the unsigned area of a ring, for keeping the outer one.
///
/// `i128` because a millimetre is a million nanometres and a product of two
/// coordinates overflows a 64-bit integer on a board wider than 3 m.
fn ring_area(ring: &[Point]) -> i128 {
    let mut sum = 0i128;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        sum += i128::from(a.x.get()) * i128::from(b.y.get())
            - i128::from(b.x.get()) * i128::from(a.y.get());
    }
    sum.abs()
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

/// The same shape with its rotation set; a circle looks the same turned.
fn turned(shape: ApertureShape, degrees: f64) -> ApertureShape {
    if degrees == 0.0 {
        return shape;
    }
    let rotation = etcharion_model::Deg::new(degrees);
    match shape {
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            ..
        } => ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        },
        ApertureShape::Obround { width, height, .. } => ApertureShape::Obround {
            width,
            height,
            rotation,
        },
        ApertureShape::Rectangle {
            width,
            height,
            corner,
            mirror,
            corner_size,
            ..
        } => ApertureShape::Rectangle {
            width,
            height,
            rotation,
            corner,
            mirror,
            corner_size,
        },
        // An outline has no rotation field, so the turn is baked into it.
        ApertureShape::Outline { points } => ApertureShape::Outline {
            points: points
                .into_iter()
                .map(|point| turn_point(point, degrees))
                .collect(),
        },
        other => other,
    }
}
