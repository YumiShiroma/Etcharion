//! IPC-2581 parser state machine.

use super::*;
use quick_xml::events::BytesEnd;
use std::collections::BTreeSet;

mod shapes;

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
    /// The location stated by a `<Features>` block, for an inline shape.
    feature_location: Option<Point>,
    /// Whether an `<EntryUser>` definition is open.
    in_user: bool,
    /// Whether the legacy step-level `<Profile>` is open.
    in_profile: bool,
    /// Polygons collected from `<Step><Profile>`.
    profile_regions: Vec<Vec<Point>>,
    /// Identifier of the `<EntryUser>` being read.
    user_id: Option<String>,
    /// Shape under construction inside `<EntryUser>`.
    user_shape: Option<ApertureShape>,
    /// Whether the user shape is a hollow stroke.
    user_hollow: bool,
    /// Stroke width of a hollow user shape.
    user_stroke: Option<Nm>,
    /// Shape written inline in a `<Pad>` instead of a dictionary reference.
    pad_shape: Option<ApertureShape>,
    /// Component reference and pin number from a pad's `<PinRef>`.
    pad_pin: Option<(String, String)>,
    /// One pin per distinct component reference and number, in first-seen order.
    pending_pins: BTreeMap<String, Vec<ComponentPin>>,
    /// Component/pin pairs already added to `pending_pins`.
    pins_seen: BTreeSet<(String, String)>,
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
            feature_location: None,
            in_user: false,
            in_profile: false,
            profile_regions: Vec::new(),
            user_id: None,
            user_shape: None,
            user_hollow: false,
            user_stroke: None,
            pad_shape: None,
            pad_pin: None,
            pending_pins: BTreeMap::new(),
            pins_seen: BTreeSet::new(),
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
        if name == "Profile" {
            self.in_profile = true;
            self.profile_regions.clear();
            return;
        }
        if self.start_net_scope(name, start)
            || self.start_shape(name, start)
            || self.start_standard(name, start)
            || self.start_user(name, start)
            || self.start_component(name, start)
        {
            return;
        }
        if name == "Features" {
            self.feature_location = None;
            return;
        }
        if matches!(name, "Circle" | "RectCenter" | "RectRound" | "Oval") {
            self.shape_element(name, start);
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
            pad_shape,
            pad_pin,
            in_pad,
            pad_rotation,
            line_width,
            line_ref,
            pending_width,
            line_start,
            line_end,
            arc,
            ..
        } = self;

        match name {
            "CadHeader" => *scale = units_scale(start, *scale),
            // A dictionary may state units of its own; they govern the sizes
            // inside it and nothing after it.
            "DictionaryStandard" | "DictionaryLineDesc" | "DictionaryUser" => {
                let declared = attr(start, "units").map(|_| units_scale(start, *scale));
                self.units_stack.push(declared.map(|_| *scale));
                if let Some(declared) = declared {
                    *scale = declared;
                }
            }
            "Layer" => {
                let layer_name = attr(start, "name").unwrap_or_default();
                let kind = layer_kind(
                    &layer_name,
                    &attr(start, "layerFunction").unwrap_or_default(),
                );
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
                *pad_shape = None;
                *pad_pin = None;
                *pad_layer = attr(start, "layerRef");
                *in_pad = true;
                *pad_rotation = None;
            }
            _ => {}
        }
    }

    /// Opens a placed component, its Pin child or its Xform rotation.
    fn start_component(&mut self, name: &str, element: &BytesStart<'_>) -> bool {
        match name {
            "Component" => {
                let reference = attr(element, "refDes").unwrap_or_default();
                let part = attr(element, "part").unwrap_or_default();
                let footprint = attr(element, "footprint")
                    .or_else(|| attr(element, "package"))
                    .unwrap_or_else(|| part.clone());
                let side = attr(element, "layerRef")
                    .and_then(|reference| self.layers.get(&reference).map(|(_, side)| *side))
                    .unwrap_or(LayerSide::Top);
                self.component = Some(Component::new(
                    reference,
                    part,
                    footprint,
                    side,
                    Point::ORIGIN,
                    Deg::ZERO,
                ));
            }
            "Pin" => {
                if self.component.is_some() {
                    let number = attr(element, "number")
                        .or_else(|| attr(element, "name"))
                        .unwrap_or_default();
                    let mut created = ComponentPin::new(number, Point::ORIGIN);
                    created.net = attr(element, "net");
                    self.pin = Some(created);
                }
            }
            "Xform" => {
                if let Some(component) = self.component.as_mut() {
                    component.rotation = Deg::new(
                        attr(element, "rotation")
                            .and_then(|value| value.parse().ok())
                            .unwrap_or(0.0),
                    );
                }
            }
            _ => return false,
        }
        true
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

    fn empty(&mut self, empty: &BytesStart<'_>) {
        let name = local(empty);
        match name {
            "CadHeader" => self.scale = units_scale(empty, self.scale),
            "Layer" => self.empty_layer(empty),
            "Circle" | "RectCenter" | "RectRound" | "Oval" => {
                self.shape_element(name, empty);
            }
            "FillDesc" => self.empty_fill_desc(empty),
            "LineDesc" => {
                if !self.empty_user_line_desc(empty) {
                    self.empty_line_desc(empty);
                }
            }
            "Location" => self.empty_location(empty),
            "PolyBegin" | "PolyStepSegment" => self.empty_point(empty),
            "PolyStepCurve" => self.empty_curve(empty),
            "StandardPrimitiveRef" => self.pad_primitive = attr(empty, "id"),
            "UserPrimitiveRef" => self.empty_user_ref(empty),
            "PinRef" => {
                if self.in_pad
                    && let (Some(component), Some(pin)) =
                        (attr(empty, "componentRef"), attr(empty, "pin"))
                {
                    self.pad_pin = Some((component, pin));
                }
            }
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
            layer_kind(&layer_name, &function)
        };
        let side = layer_side(&attr(empty, "side").unwrap_or_default());
        self.layers.insert(layer_name, (kind, side));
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
            self.feature_location = Some(point);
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
            "Profile" => self.in_profile = false,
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
            "EntryUser" => self.end_user(),
            "Polyline" => self.end_polyline(),
            "Line" => self.end_line(),
            "Arc" => self.end_arc(),
            "DictionaryStandard" | "DictionaryLineDesc" | "DictionaryUser" => {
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
        let inline = self.pad_shape.take();
        let location = self.pad_location.take();
        let pin = self.pad_pin.take();
        let net = self.current_net();
        let Some(point) = location else {
            if debug {
                eprintln!("ipc pad: location missing");
            }
            return;
        };
        let rotation = self.pad_rotation.take().unwrap_or(0.0);
        let base = if let Some(shape) = inline {
            shape
        } else {
            let Some(id) = primitive else {
                if debug {
                    eprintln!("ipc pad: no primitive or inline shape");
                }
                return;
            };
            let Some(shape) = self.primitives.get(&id) else {
                if debug {
                    eprintln!("ipc pad: primitive {id} not in the dictionary");
                }
                return;
            };
            shape.clone()
        };
        let shape = base.rotated_by(rotation);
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
            if let Some(net) = &net {
                self.pending_nets
                    .entry(reference)
                    .or_default()
                    .push((index, net.clone()));
            }
            self.record_pin(pin, point, net);
            return;
        };
        let code = aperture_for(&mut layer.apertures, &shape);
        let index = layer.objects.len();
        layer.add_object_with_polarity(ObjectKind::Flash, code, Nm::ZERO, &[point], &[], false);
        self.stats.pads += 1;
        if let Some(net) = &net {
            assign_net(layer, index, net);
            self.named_nets.insert(net.clone());
        }
        self.record_pin(pin, point, net);
    }

    fn record_pin(&mut self, pin: Option<(String, String)>, point: Point, net: Option<String>) {
        let Some((component, number)) = pin else {
            return;
        };
        if !self.pins_seen.insert((component.clone(), number.clone())) {
            if net.is_some()
                && let Some(existing) = self
                    .pending_pins
                    .get_mut(&component)
                    .and_then(|pins| pins.iter_mut().find(|pin| pin.number == number))
                && existing.net.is_none()
            {
                existing.net = net;
            }
            return;
        }
        let mut pin = ComponentPin::new(number, point);
        pin.net = net;
        self.pending_pins.entry(component).or_default().push(pin);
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
            pending_pins,
            mut named_nets,
            net_conflicts,
            profile_regions,
            mut stats,
            ..
        } = self;
        let mut pins = pending_pins;
        for component in &mut board.components {
            if let Some(found) = pins.remove(&component.reference) {
                component.pins = found;
            }
        }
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
        stats.component_pins = stats.component_pins.max(
            board
                .components
                .iter()
                .map(|component| component.pins.len())
                .sum(),
        );
        // An older export carries the board outline as a step `<Profile>`
        // rather than as a `BOARD_OUTLINE` layer feature. Prefer the layer
        // when both are present, and synthesize one otherwise.
        if !profile_regions.is_empty()
            && !board
                .layers
                .iter()
                .any(|layer| layer.kind() == LayerKind::Outline)
        {
            let mut outline = Layer::new("Profile", LayerKind::Outline, LayerSide::None);
            for points in profile_regions {
                if points.len() >= 3 {
                    outline.add_object_with_polarity(
                        ObjectKind::Region,
                        0,
                        Nm::ZERO,
                        &points,
                        &[],
                        false,
                    );
                }
            }
            if !outline.is_empty() {
                stats.layers += 1;
                board.push(outline);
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
