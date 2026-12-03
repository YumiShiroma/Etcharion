//! Writing a board as an ODB++ job directory.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use etcharion_model::{ApertureShape, Deg, Nm, ObjectKind, Point, Ring};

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

    let mut net_features: Vec<(usize, Vec<(usize, String)>)> = Vec::new();
    for (index, layer) in board.layers.iter().enumerate() {
        let directory = steps.join("layers").join(layer.name.to_lowercase());
        std::fs::create_dir_all(&directory).map_err(|source| io(&directory, source))?;
        let (text, nets) = features_text(layer);
        std::fs::write(directory.join("features"), text)
            .map_err(|source| io(&directory, source))?;
        if !nets.is_empty() {
            net_features.push((index, nets));
        }
    }
    write_eda_nets(&steps, board, &net_features)?;

    if !board.components.is_empty() {
        write_components(&steps, board)?;
    }

    Ok(())
}

/// The `steps/<step>/eda/data` net table: a layer order, then each net and the
/// features it owns.
///
/// A feature is named by its ordinal in the layer's features file, which is the
/// order the writer emitted the `P`, `L`, `A` and `S` records in. The reader
/// turns each `FID C` back into the object's `.N` attribute, so this is what
/// keeps a net name across an ODB++ round trip.
fn write_eda_nets(
    steps: &Path,
    board: &etcharion_model::Board,
    net_features: &[(usize, Vec<(usize, String)>)],
) -> Result<(), OdbError> {
    if net_features.is_empty() {
        return Ok(());
    }
    let mut by_net: BTreeMap<&str, Vec<(usize, usize)>> = BTreeMap::new();
    for (layer, features) in net_features {
        for (ordinal, name) in features {
            by_net
                .entry(name.as_str())
                .or_default()
                .push((*layer, *ordinal));
        }
    }
    let directory = steps.join("eda");
    std::fs::create_dir_all(&directory).map_err(|source| io(&directory, source))?;
    let mut text = String::from("LYR ");
    for (index, layer) in board.layers.iter().enumerate() {
        if index > 0 {
            text.push(' ');
        }
        text.push_str(&layer.name);
    }
    text.push('\n');
    for (name, features) in by_net {
        let _ = writeln!(text, "NET {name}");
        for (layer, ordinal) in features {
            let _ = writeln!(text, "FID C {layer} {ordinal}");
        }
    }
    std::fs::write(directory.join("data"), text).map_err(|source| io(&directory, source))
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

/// The `features` file of one layer, count included, plus the net of each
/// feature it wrote by that feature's ordinal.
///
/// Every flash with geometry is written: a shape the format names as a symbol
/// becomes one pad, and every other shape becomes one closed contour per ring.
/// Traces and arcs without a hint are written as their stroked edges, polygons
/// and regions as surfaces with their holes. The header counts the features the
/// body actually holds. Only an object with no writable geometry is left out,
/// and the file says how many when it happens.
fn features_text(layer: &etcharion_model::Layer) -> (String, Vec<(usize, String)>) {
    let mut codes = BTreeMap::new();
    let mut symbols = String::new();
    for (index, (code, aperture)) in layer.apertures.iter().enumerate() {
        if let Some(symbol) = symbol_text(&aperture.shape) {
            let _ = writeln!(symbols, "${index} {symbol}");
            codes.insert(*code, index);
        }
    }
    let mut line_symbols = LineSymbols::new(&codes, &mut symbols, layer.apertures.len());
    let mut body = String::new();
    let mut features = 0usize;
    let mut skipped = 0usize;
    let mut nets = Vec::new();
    for object in &layer.objects {
        let first = features;
        let written = match object.kind {
            ObjectKind::Flash => write_flash_feature(&mut body, layer, object, &codes),
            ObjectKind::Trace => write_trace_feature(&mut body, layer, object, &mut line_symbols),
            ObjectKind::Arc => write_arc_feature(&mut body, layer, object, &mut line_symbols),
            ObjectKind::Polygon => write_polygon_feature(&mut body, layer, object),
            ObjectKind::Region => write_region_feature(&mut body, layer, object),
        };
        if written == 0 {
            skipped += 1;
        } else if let Some(name) = layer
            .object_attributes(object)
            .and_then(|attributes| attributes.get(".N"))
        {
            nets.extend((first..first + written).map(|ordinal| (ordinal, name.clone())));
        }
        features += written;
    }
    let mut text = String::from("UNITS=MM\n");
    text.push_str(&symbols);
    let _ = writeln!(text, "F {features}\n");
    if skipped > 0 {
        let _ = writeln!(text, "# {skipped} object(s) skipped: no writable geometry");
    }
    text.push_str(&body);
    (text, nets)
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

/// The symbols a line feature can name.
///
/// A line takes its width from its symbol, so a trace whose aperture has no
/// symbol, or whose width is zero, gets a synthetic round symbol of its own.
/// Without that, the first kind was dropped and the second came back as wide as
/// its aperture.
struct LineSymbols<'a> {
    codes: &'a BTreeMap<u32, usize>,
    extra: BTreeMap<i64, usize>,
    text: &'a mut String,
    next: usize,
}

impl<'a> LineSymbols<'a> {
    fn new(codes: &'a BTreeMap<u32, usize>, text: &'a mut String, next: usize) -> Self {
        Self {
            codes,
            extra: BTreeMap::new(),
            text,
            next,
        }
    }

    fn index(&mut self, aperture: u32, width: Nm) -> usize {
        if width.get() != 0
            && let Some(index) = self.codes.get(&aperture)
        {
            return *index;
        }
        let diameter = width.get().max(0);
        if let Some(index) = self.extra.get(&diameter) {
            return *index;
        }
        let index = self.next;
        self.next += 1;
        let _ = writeln!(self.text, "${index} r{:.1}", diameter as f64 / 1_000.0);
        self.extra.insert(diameter, index);
        index
    }
}

/// Writes a trace as one line per segment; returns the features written.
fn write_trace_feature(
    text: &mut String,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    symbols: &mut LineSymbols<'_>,
) -> usize {
    let points = layer.object_points(object);
    if points.len() < 2 {
        return 0;
    }
    let index = symbols.index(object.aperture, object.width);
    write_polyline(text, points, index, object.clear)
}

/// Writes every segment of a polyline; the reader models each as a trace.
fn write_polyline(text: &mut String, points: &[Point], index: usize, clear: bool) -> usize {
    for pair in points.windows(2) {
        push_line_feature(text, pair[0], pair[1], index, clear);
    }
    points.len() - 1
}

/// Writes one line feature between two points.
fn push_line_feature(text: &mut String, from: Point, to: Point, index: usize, clear: bool) {
    text.push_str("L ");
    push_mm_text(text, from.x.get());
    text.push(' ');
    push_mm_text(text, from.y.get());
    text.push(' ');
    push_mm_text(text, to.x.get());
    text.push(' ');
    push_mm_text(text, to.y.get());
    let _ = writeln!(text, " {index} {} 0", polarity(clear));
}

/// Writes a closed polygon as one surface, which the reader reopens as a region.
///
/// Stroking its edges kept the copper but lost the type: a reopened polygon was
/// a chain of traces, and no consumer could tell it had been one shape. ODB++
/// has no stroked-polygon primitive, so the ring becomes a closed surface - the
/// primitive the reader already turns back into a `Region`.
fn write_polygon_feature(
    text: &mut String,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
) -> usize {
    let points = layer.object_points(object);
    if points.len() < 3 {
        return 0;
    }
    push_surface(text, object.clear, points, &[]);
    1
}

/// How far a sampled point may sit from the circle and still be that circle.
const ARC_TOLERANCE_NM: f64 = 1_000.0;

/// The hint, when it still describes the points it claims.
///
/// A hint left behind by an edit describes points that moved. The samples are
/// the truth, so a stale hint is written as the polyline it is.
fn arc_hint(
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
) -> Option<etcharion_model::ArcSpec> {
    let spec = object.arc?;
    let points = layer.object_points(object);
    let (first, last) = (points.first()?, points.last()?);
    let radius = distance(spec.centre, *first);
    if radius < 1.0 {
        return None;
    }
    let fits = |point: Point| (distance(spec.centre, point) - radius).abs() <= ARC_TOLERANCE_NM;
    (fits(*last) && points.iter().all(|point| fits(*point))).then_some(spec)
}

fn distance(from: Point, to: Point) -> f64 {
    let dx = (from.x.get() - to.x.get()) as f64;
    let dy = (from.y.get() - to.y.get()) as f64;
    dx.hypot(dy)
}

/// Writes an arc with its hint as one `A` record, or its samples as a polyline.
///
/// The reader samples `A` counter-clockwise, so a clockwise arc is written with
/// its ends swapped: the same circle, walked the way the reader walks it.
fn write_arc_feature(
    text: &mut String,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    symbols: &mut LineSymbols<'_>,
) -> usize {
    let points = layer.object_points(object);
    if points.len() < 2 {
        return 0;
    }
    let index = symbols.index(object.aperture, object.width);
    let Some(spec) = arc_hint(layer, object) else {
        return write_polyline(text, points, index, object.clear);
    };
    let first = points[0];
    let last = points[points.len() - 1];
    let (from, to) = if spec.clockwise {
        (last, first)
    } else {
        (first, last)
    };
    push_arc_feature(text, from, to, spec.centre, index, object.clear);
    1
}

/// Writes one arc feature: two ends, then the centre.
fn push_arc_feature(
    text: &mut String,
    from: Point,
    to: Point,
    centre: Point,
    index: usize,
    clear: bool,
) {
    text.push_str("A ");
    for point in [from, to, centre] {
        push_mm_text(text, point.x.get());
        text.push(' ');
        push_mm_text(text, point.y.get());
        text.push(' ');
    }
    let _ = writeln!(text, "{index} {} 0", polarity(clear));
}

/// The polarity word the reader turns back into `clear`.
fn polarity(clear: bool) -> &'static str {
    if clear { "N" } else { "P" }
}

/// Writes one flash: a pad when the shape has a symbol, otherwise contours.
///
/// Returns the number of features written, which is zero only when the shape
/// carries no geometry at all - `Unsupported`, or a missing aperture.
fn write_flash_feature(
    text: &mut String,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    codes: &BTreeMap<u32, usize>,
) -> usize {
    let Some(centre) = layer.object_points(object).first().copied() else {
        return 0;
    };
    if let Some(index) = codes.get(&object.aperture) {
        text.push_str("P ");
        push_mm_text(text, centre.x.get());
        text.push(' ');
        push_mm_text(text, centre.y.get());
        let _ = writeln!(text, " {index} {} 0 8 0.0", polarity(object.clear));
        return 1;
    }
    let Some(aperture) = layer.apertures.get(&object.aperture) else {
        return 0;
    };
    let Some(rings) = aperture.shape.outline() else {
        return 0;
    };
    write_contours(text, centre, &rings, object.clear)
}

/// Writes one closed surface per ring, all at the flash position.
///
/// A shape whose outline is several rings - a donut's band, a thermal's spokes,
/// a D-pack's pads, a macro's primitives - becomes several surfaces. ODB++
/// has no single primitive for that copper, and the reader turns each surface
/// into one region, which is the same area.
fn write_contours(text: &mut String, centre: Point, rings: &[Ring], clear: bool) -> usize {
    let mut written = 0;
    for ring in rings {
        if ring.len() < 3 {
            continue;
        }
        let offset = ring
            .iter()
            .map(|point| Point::new(centre.x + point.x, centre.y + point.y))
            .collect::<Vec<_>>();
        push_surface(text, clear, &offset, &[]);
        written += 1;
    }
    written
}

/// Writes a region as one surface: one outer island, then each hole as an
/// inner boundary.
///
/// `Surface::consume` reads `OB`/`OS`/`OE` as outer islands and `IB`/`IS`/`IE`
/// as holes, which is exactly how the model stores a region. A clear region
/// says `N`, the polarity the reader turns back into `clear`.
fn write_region_feature(
    text: &mut String,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
) -> usize {
    let body = layer.object_points(object);
    if body.len() < 3 {
        return 0;
    }
    let holes = layer
        .object_holes(object)
        .filter(|hole| hole.len() >= 3)
        .collect::<Vec<_>>();
    push_surface(text, object.clear, body, &holes);
    1
}

/// One `S` block: polarity, island count, then every contour and `SE`.
fn push_surface(text: &mut String, clear: bool, body: &[Point], holes: &[&[Point]]) {
    text.push_str(if clear { "S N " } else { "S P " });
    text.push_str("1\n");
    push_contour(text, body, false);
    for hole in holes {
        push_contour(text, hole, true);
    }
    text.push_str("SE\n");
}

/// One closed contour; an outer's first point carries the island marker the
/// reader accepts and ignores, an inner starts with `IB`.
fn push_contour(text: &mut String, ring: &[Point], inner: bool) {
    let (start, segment, end) = if inner {
        ("IB ", "IS ", "IE\n")
    } else {
        ("OB ", "OS ", "OE\n")
    };
    for (index, point) in ring.iter().enumerate() {
        text.push_str(if index == 0 { start } else { segment });
        push_mm_text(text, point.x.get());
        text.push(' ');
        push_mm_text(text, point.y.get());
        if index == 0 && !inner {
            text.push_str(" I\n");
        } else {
            text.push('\n');
        }
    }
    text.push_str(end);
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
        // The format has no `OTHER` type. Writing a distinct word here keeps
        // the kind across our own round trip; a foreign reader sees a
        // documentation layer, which is the same bucket `DOCUMENT` means.
        LayerKind::Other => "OTHER",
    }
}

/// The symbol for a shape the format and the reader name identically.
///
/// A symbol is written only when it restores the same geometry: the reader's
/// symbols are unrotated, so a rotated shape becomes a contour rather than a
/// silently straightened pad. A corner style or a radius is never dropped to
/// make a symbol fit. Everything else returns `None` and is written as a
/// contour by [`write_flash_feature`].
fn symbol_text(shape: &ApertureShape) -> Option<String> {
    let um = |value: i64| format!("{:.1}", value as f64 / 1_000.0);
    let unrotated = |rotation: &Deg| rotation.get() == 0.0;
    match shape {
        ApertureShape::Circle { diameter } => Some(format!("r{}", um(diameter.get()))),
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            corner: etcharion_model::CornerStyle::Square,
            ..
        } if unrotated(rotation) => Some(format!("rect{}x{}", um(width.get()), um(height.get()))),
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } if unrotated(rotation) => Some(format!(
            "rect{}x{}xr{}",
            um(width.get()),
            um(height.get()),
            um(radius.get())
        )),
        ApertureShape::Obround {
            width,
            height,
            rotation,
        } if unrotated(rotation) => Some(format!("oval{}x{}", um(width.get()), um(height.get()))),
        ApertureShape::Polygon {
            diameter,
            vertices: 8,
            rotation,
        } if unrotated(rotation) => {
            Some(format!("oct{}x{}", um(diameter.get()), um(diameter.get())))
        }
        ApertureShape::Donut {
            width,
            height,
            thickness,
            rotation,
        } if unrotated(rotation) && width == height => {
            let inner = width.get() - 2 * thickness.get();
            (thickness.get() > 0 && inner > 0)
                .then(|| format!("donut_r{}x{}", um(width.get()), um(inner)))
        }
        ApertureShape::Thermal {
            outer,
            inner,
            spokes: 4,
            spoke_angle,
            gap,
            rotation,
        } if unrotated(rotation) && outer > inner => {
            let half = (spoke_angle.get() / 2.0).to_radians().sin();
            let spoke = (outer.get() as f64 * half).round() as i64;
            (spoke > 0).then(|| {
                format!(
                    "th{}x{}x{}x{}",
                    um(outer.get()),
                    um(inner.get()),
                    um(gap.get()),
                    um(spoke)
                )
            })
        }
        _ => None,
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
mod tests;
