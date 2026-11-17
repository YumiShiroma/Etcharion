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
/// Every flash with geometry is written: a shape the format names as a symbol
/// becomes one pad, and every other shape becomes one closed contour per ring.
/// The header counts the features the body actually holds, contours included.
/// `Unsupported` carries no geometry, so its flash is the only thing left out;
/// the file says how many when it happens.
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
    let mut unsupported = 0usize;
    for object in &layer.objects {
        let written = match object.kind {
            ObjectKind::Flash => {
                let count = write_flash_feature(&mut body, layer, object, &codes);
                if count == 0 {
                    unsupported += 1;
                }
                count
            }
            ObjectKind::Trace | ObjectKind::Arc => {
                write_trace_feature(&mut body, layer, object, &codes)
            }
            ObjectKind::Polygon => write_polygon_feature(&mut body, layer, object, &codes),
            ObjectKind::Region => write_region_feature(&mut body, layer, object),
        };
        features += written;
    }
    let mut text = String::from("UNITS=MM\n");
    text.push_str(&symbols);
    let _ = writeln!(text, "F {features}\n");
    if unsupported > 0 {
        let _ = writeln!(
            text,
            "# {unsupported} flash(es) skipped: the aperture has no geometry"
        );
    }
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

/// Writes a trace as one line feature; returns the features written.
fn write_trace_feature(
    text: &mut String,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    codes: &BTreeMap<u32, usize>,
) -> usize {
    let points = layer.object_points(object);
    if points.len() < 2 {
        return 0;
    }
    let Some(index) = codes.get(&object.aperture) else {
        return 0;
    };
    push_line_feature(text, points[0], points[1], *index);
    1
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
) -> usize {
    let points = layer.object_points(object);
    if points.len() < 3 {
        return 0;
    }
    let Some(index) = codes.get(&object.aperture) else {
        return 0;
    };
    for pair in points.windows(2) {
        push_line_feature(text, pair[0], pair[1], *index);
    }
    let last = points[points.len() - 1];
    push_line_feature(text, last, points[0], *index);
    points.len()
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
        let _ = writeln!(text, " {index} P 0 8 0.0");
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

/// Writes a region as one surface: the body first, each hole as its own island.
///
/// `Surface::consume` takes the first contour as the body and every later one
/// as a hole, which is exactly how the model stores a region. A clear region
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

/// One `S` block: polarity, contour count, then every contour and `SE`.
fn push_surface(text: &mut String, clear: bool, body: &[Point], holes: &[&[Point]]) {
    text.push_str(if clear { "S N " } else { "S P " });
    let _ = writeln!(text, "{}", 1 + holes.len());
    push_contour(text, body);
    for hole in holes {
        push_contour(text, hole);
    }
    text.push_str("SE\n");
}

/// One closed contour; its first point carries the island marker the reader
/// accepts and ignores.
fn push_contour(text: &mut String, ring: &[Point]) {
    for (index, point) in ring.iter().enumerate() {
        text.push_str(if index == 0 { "OB " } else { "OS " });
        push_mm_text(text, point.x.get());
        text.push(' ');
        push_mm_text(text, point.y.get());
        if index == 0 {
            text.push_str(" I\n");
        } else {
            text.push('\n');
        }
    }
    text.push_str("OE\n");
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
mod tests {
    use super::*;
    use crate::read;
    use etcharion_model::{
        Aperture, Board, CornerStyle, Deg, HomePlateVariant, Layer, LayerKind, LayerSide,
        MacroShape, Mirror,
    };

    /// The flash every shape test uses; away from the origin so a missing
    /// offset cannot hide behind zero.
    fn flash() -> Point {
        Point::new(Nm::new(3_000_000), Nm::new(-2_000_000))
    }

    fn unique_root() -> std::path::PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("etcharion-odb-shapes-{}-{id}", std::process::id()))
    }

    struct RoundTrip {
        text: String,
        layer: Layer,
    }

    /// Writes one flash on one layer and reads the job back.
    fn round_trip(shape: &ApertureShape) -> RoundTrip {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: shape.clone(),
            },
        );
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[flash()], &[]);
        round_trip_layer(layer)
    }

    fn round_trip_layer(layer: Layer) -> RoundTrip {
        let text = features_text(&layer);
        let mut board = Board::new();
        board.push(layer);
        let root = unique_root();
        write(&board, &root).unwrap();
        let parsed = read(&root).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        RoundTrip {
            text,
            layer: parsed.board.layers.into_iter().next().unwrap(),
        }
    }

    fn header_count(text: &str) -> usize {
        text.lines()
            .find_map(|line| line.strip_prefix("F "))
            .and_then(|value| value.trim().parse().ok())
            .unwrap()
    }

    fn body_count(text: &str) -> usize {
        text.lines()
            .filter(|line| {
                line.starts_with("P ") || line.starts_with("L ") || line.starts_with("S ")
            })
            .count()
    }

    type Box2 = (i64, i64, i64, i64);

    fn grow(bounds: &mut Box2, x: i64, y: i64) {
        bounds.0 = bounds.0.min(x);
        bounds.1 = bounds.1.min(y);
        bounds.2 = bounds.2.max(x);
        bounds.3 = bounds.3.max(y);
    }

    fn outline_box(shape: &ApertureShape, centre: Point) -> Box2 {
        let mut bounds = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
        for point in shape.outline().unwrap().iter().flatten() {
            grow(
                &mut bounds,
                centre.x.get() + point.x.get(),
                centre.y.get() + point.y.get(),
            );
        }
        bounds
    }

    fn layer_box(layer: &Layer) -> Option<Box2> {
        let mut bounds = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
        let mut any = false;
        for object in &layer.objects {
            let Some(bbox) = layer.object_bounds_geometry(object) else {
                continue;
            };
            grow(&mut bounds, bbox.min().x.get(), bbox.min().y.get());
            grow(&mut bounds, bbox.max().x.get(), bbox.max().y.get());
            any = true;
        }
        any.then_some(bounds)
    }

    /// Writes, reads back and checks every promise the export makes.
    fn assert_survives(name: &str, shape: &ApertureShape, symbol: bool) {
        let trip = round_trip(shape);
        let expected = if symbol {
            1
        } else {
            shape.outline().unwrap().len()
        };
        assert_eq!(
            header_count(&trip.text),
            body_count(&trip.text),
            "{name}: the count does not match the body\n{}",
            trip.text
        );
        assert_eq!(
            header_count(&trip.text),
            expected,
            "{name}: unexpected feature count\n{}",
            trip.text
        );
        assert_eq!(
            trip.layer.objects.len(),
            expected,
            "{name}: lost geometry\n{}",
            trip.text
        );
        assert!(
            !trip.layer.objects.is_empty(),
            "{name}: nothing was written"
        );
        assert_eq!(
            trip.layer.apertures.contains_key(&10),
            symbol,
            "{name}: the shape {} a symbol",
            if symbol { "lost" } else { "gained" }
        );

        let expected = outline_box(shape, flash());
        let actual = layer_box(&trip.layer).unwrap();
        for (axis, want, got) in [
            ("min x", expected.0, actual.0),
            ("min y", expected.1, actual.1),
            ("max x", expected.2, actual.2),
            ("max y", expected.3, actual.3),
        ] {
            assert!(
                (want - got).abs() <= 1_000,
                "{name}: {axis} is {got}, expected {want}\n{}",
                trip.text
            );
        }
    }

    fn polygon(diameter: i64, vertices: u32) -> ApertureShape {
        ApertureShape::Polygon {
            diameter: Nm::new(diameter),
            vertices,
            rotation: Deg::ZERO,
        }
    }

    #[test]
    fn every_symbol_shape_reads_back_with_its_bounds() {
        let cases = [
            (
                "circle",
                ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            ),
            (
                "square-cornered rectangle",
                ApertureShape::Rectangle {
                    width: Nm::new(1_700_000),
                    height: Nm::new(900_000),
                    rotation: Deg::ZERO,
                    corner: CornerStyle::Square,
                    mirror: Mirror::None,
                    corner_size: Nm::ZERO,
                },
            ),
            (
                "rounded rectangle",
                ApertureShape::RoundedRectangle {
                    width: Nm::new(1_200_000),
                    height: Nm::new(660_000),
                    radius: Nm::new(165_000),
                    rotation: Deg::ZERO,
                },
            ),
            (
                "obround",
                ApertureShape::Obround {
                    width: Nm::new(1_200_000),
                    height: Nm::new(800_000),
                    rotation: Deg::ZERO,
                },
            ),
            ("octagon", polygon(1_600_000, 8)),
            (
                "donut",
                ApertureShape::Donut {
                    width: Nm::new(2_000_000),
                    height: Nm::new(2_000_000),
                    thickness: Nm::new(400_000),
                    rotation: Deg::ZERO,
                },
            ),
            (
                "thermal",
                ApertureShape::Thermal {
                    outer: Nm::new(2_000_000),
                    inner: Nm::new(1_200_000),
                    spokes: 4,
                    spoke_angle: Deg::new(45.0),
                    gap: Nm::new(300_000),
                    rotation: Deg::ZERO,
                },
            ),
        ];
        for (name, shape) in cases {
            assert_survives(name, &shape, true);
        }
    }

    #[test]
    fn every_contour_shape_reads_back_with_its_bounds() {
        let cases = [
            (
                "rotated rectangle",
                ApertureShape::Rectangle {
                    width: Nm::new(1_700_000),
                    height: Nm::new(900_000),
                    rotation: Deg::new(30.0),
                    corner: CornerStyle::Square,
                    mirror: Mirror::None,
                    corner_size: Nm::ZERO,
                },
            ),
            ("triangle", polygon(1_500_000, 3)),
            ("hexagon", polygon(1_500_000, 6)),
            (
                "D-pack",
                ApertureShape::DPack {
                    width: Nm::new(500_000),
                    height: Nm::new(400_000),
                    gap_x: Nm::new(200_000),
                    gap_y: Nm::new(200_000),
                    columns: 3,
                    rows: 2,
                    rotation: Deg::ZERO,
                },
            ),
            (
                "home plate",
                ApertureShape::HomePlate {
                    width: Nm::new(2_000_000),
                    height: Nm::new(1_000_000),
                    cut: Nm::new(300_000),
                    rotation: Deg::ZERO,
                    variant: HomePlateVariant::Plain,
                },
            ),
            (
                "outline",
                ApertureShape::Outline {
                    points: vec![
                        Point::new(Nm::new(0), Nm::new(0)),
                        Point::new(Nm::new(1_000_000), Nm::new(0)),
                        Point::new(Nm::new(1_000_000), Nm::new(500_000)),
                        Point::new(Nm::new(0), Nm::new(500_000)),
                    ],
                },
            ),
            (
                "macro",
                ApertureShape::Macro {
                    shapes: vec![
                        MacroShape::Circle {
                            centre: Point::new(Nm::new(2_000_000), Nm::ZERO),
                            diameter: Nm::new(1_000_000),
                        },
                        MacroShape::Rectangle {
                            centre: Point::new(Nm::ZERO, Nm::new(1_000_000)),
                            width: Nm::new(1_000_000),
                            height: Nm::new(500_000),
                            rotation: Deg::new(20.0),
                        },
                    ],
                },
            ),
        ];
        for (name, shape) in cases {
            assert_survives(name, &shape, false);
        }
    }

    #[test]
    fn a_rounded_rectangle_keeps_its_radius() {
        let shape = ApertureShape::RoundedRectangle {
            width: Nm::new(1_200_000),
            height: Nm::new(660_000),
            radius: Nm::new(165_000),
            rotation: Deg::ZERO,
        };
        let trip = round_trip(&shape);
        match &trip.layer.apertures[&10].shape {
            ApertureShape::RoundedRectangle { radius, .. } => {
                assert_eq!(*radius, Nm::new(165_000), "{}", trip.text);
            }
            other => panic!("the radius became {other:?}\n{}", trip.text),
        }
    }

    #[test]
    fn an_unsupported_flash_is_reported_and_not_written() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Unsupported,
            },
        );
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[flash()], &[]);
        let text = features_text(&layer);
        assert_eq!(header_count(&text), 0, "{text}");
        assert!(text.contains("1 flash(es) skipped"), "{text}");
        assert_eq!(body_count(&text), 0, "{text}");
    }

    #[test]
    fn a_region_keeps_its_hole_and_its_polarity() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        let body = [
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(4_000_000), Nm::new(0)),
            Point::new(Nm::new(4_000_000), Nm::new(4_000_000)),
            Point::new(Nm::new(0), Nm::new(4_000_000)),
        ];
        let hole = [
            Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
            Point::new(Nm::new(3_000_000), Nm::new(1_000_000)),
            Point::new(Nm::new(3_000_000), Nm::new(3_000_000)),
            Point::new(Nm::new(1_000_000), Nm::new(3_000_000)),
        ];
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &body, &[&hole]);
        layer.add_object_with_polarity(ObjectKind::Region, 0, Nm::ZERO, &body, &[&hole], true);
        let trip = round_trip_layer(layer);
        assert_eq!(header_count(&trip.text), 2, "{}", trip.text);
        assert_eq!(body_count(&trip.text), 2, "{}", trip.text);
        assert_eq!(trip.layer.objects.len(), 2, "{}", trip.text);
        assert!(
            trip.layer
                .objects
                .iter()
                .all(|object| object.kind == ObjectKind::Region)
        );
        assert_eq!(
            trip.layer
                .objects
                .iter()
                .filter(|object| object.clear)
                .count(),
            1,
            "{}",
            trip.text
        );
        for object in &trip.layer.objects {
            assert_eq!(trip.layer.object_holes(object).count(), 1);
            assert_eq!(
                trip.layer.object_holes(object).next().unwrap().len(),
                hole.len()
            );
        }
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
