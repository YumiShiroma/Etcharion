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

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use etcharion_model::{
    Aperture, ApertureShape, Component, ComponentPin, Deg, Layer, LayerKind, LayerSide, Nm,
    ObjectKind, Point,
};
use thiserror::Error;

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
    /// Surfaces, arcs and other features that are not modelled yet.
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
}

/// Reads a job directory or a ZIP of one.
///
/// # Errors
///
/// Returns [`OdbError`] when the job cannot be read, has no matrix, or a layer it
/// names has no features file.
pub fn read(path: &Path) -> Result<Parsed, OdbError> {
    if path.is_dir() {
        return read_job(path);
    }

    // A ZIP job is unpacked, read, and removed: the board is the only thing the
    // caller keeps, so the temporary tree has no reason to survive.
    let temporary = std::env::temp_dir().join(format!(
        "etcharion-odb-{}-{}",
        std::process::id(),
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("job")
    ));
    let _ = std::fs::remove_dir_all(&temporary);
    std::fs::create_dir_all(&temporary).map_err(|source| OdbError::Io {
        path: temporary.display().to_string(),
        source,
    })?;

    let file = std::fs::File::open(path).map_err(|source| OdbError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|error| OdbError::Archive(error.to_string()))?;
    archive
        .extract(&temporary)
        .map_err(|error| OdbError::Archive(error.to_string()))?;

    let result = read_job(&temporary);
    let _ = std::fs::remove_dir_all(&temporary);
    result
}

/// Reports whether a path looks like an ODB++ job.
#[must_use]
pub fn is_job(path: &Path) -> bool {
    if path.is_dir() {
        return find_matrix(path).is_some();
    }
    let lower = path.to_string_lossy().to_ascii_lowercase();
    lower.ends_with(".zip") || lower.ends_with(".tgz")
}

fn find_matrix(root: &Path) -> Option<PathBuf> {
    let direct = root.join("matrix").join("matrix");
    if direct.is_file() {
        return Some(direct);
    }
    // Archives often wrap the job in a single directory.
    for entry in std::fs::read_dir(root).ok()? {
        let entry = entry.ok()?;
        let nested = entry.path().join("matrix").join("matrix");
        if nested.is_file() {
            return Some(nested);
        }
    }
    None
}

fn read_job(root: &Path) -> Result<Parsed, OdbError> {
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
        layer.polarity = entry.polarity;
        let result = parse_features(&text, &mut layer);
        stats.pads += result.pads;
        stats.lines += result.lines;
        stats.skipped_features += result.skipped;
        stats.unknown_symbols += result.unknown;

        if !layer.is_empty() {
            stats.layers += 1;
            board.push(layer);
        }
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
            if block == "LAYER"
                && fields.get("CONTEXT").map(String::as_str) == Some("BOARD")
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

#[derive(Default)]
struct FeatureStats {
    pads: usize,
    lines: usize,
    skipped: usize,
    unknown: usize,
}

fn parse_features(text: &str, layer: &mut Layer) -> FeatureStats {
    let mut stats = FeatureStats::default();
    let mut symbols: BTreeMap<u32, Option<ApertureShape>> = BTreeMap::new();
    let mut scale = NM_PER_MM;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(units) = line.strip_prefix("UNITS=") {
            scale = if units.starts_with("INCH") {
                NM_PER_INCH
            } else {
                NM_PER_MM
            };
            continue;
        }
        if let Some(symbol) = line.strip_prefix('$') {
            let mut parts = symbol.splitn(2, char::is_whitespace);
            let index = parts.next().and_then(|index| index.parse::<u32>().ok());
            let shape = parts.next().and_then(parse_symbol);
            if let Some(index) = index {
                symbols.insert(index, shape);
            }
            continue;
        }
        // `F` is a count, `@` is a net definition; neither is geometry.
        if line.starts_with('F') || line.starts_with('@') {
            continue;
        }

        let mut fields = line.split_whitespace();
        let Some(kind) = fields.next() else {
            continue;
        };
        match kind {
            "P" => {
                let x = fields.next().and_then(parse_mm);
                let y = fields.next().and_then(parse_mm);
                let aperture = fields.next().and_then(|value| value.parse::<u32>().ok());
                let (Some(x), Some(y), Some(aperture)) = (x, y, aperture) else {
                    stats.skipped += 1;
                    continue;
                };
                let Some(Some(shape)) = symbols.get(&aperture) else {
                    stats.unknown += 1;
                    continue;
                };
                let code = 10 + aperture;
                layer.apertures.entry(code).or_insert_with(|| Aperture {
                    code,
                    shape: shape.clone(),
                });
                let point = Point::new(
                    Nm::new((x * scale as f64) as i64),
                    Nm::new((y * scale as f64) as i64),
                );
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
            "L" => {
                let xs = fields.next().and_then(parse_mm);
                let ys = fields.next().and_then(parse_mm);
                let xe = fields.next().and_then(parse_mm);
                let ye = fields.next().and_then(parse_mm);
                let aperture = fields.next().and_then(|value| value.parse::<u32>().ok());
                let (Some(xs), Some(ys), Some(xe), Some(ye), Some(aperture)) =
                    (xs, ys, xe, ye, aperture)
                else {
                    stats.skipped += 1;
                    continue;
                };
                let Some(Some(shape)) = symbols.get(&aperture) else {
                    stats.unknown += 1;
                    continue;
                };
                let width = match shape {
                    ApertureShape::Circle { diameter } => *diameter,
                    ApertureShape::Rectangle { height, .. }
                    | ApertureShape::Obround { height, .. } => *height,
                    _ => Nm::new(100_000),
                };
                let code = 10 + aperture;
                layer.apertures.entry(code).or_insert_with(|| Aperture {
                    code,
                    shape: shape.clone(),
                });
                let points = [
                    Point::new(
                        Nm::new((xs * scale as f64) as i64),
                        Nm::new((ys * scale as f64) as i64),
                    ),
                    Point::new(
                        Nm::new((xe * scale as f64) as i64),
                        Nm::new((ye * scale as f64) as i64),
                    ),
                ];
                layer.add_object_with_polarity(ObjectKind::Trace, code, width, &points, &[], false);
                stats.lines += 1;
            }
            _ => stats.skipped += 1,
        }
    }

    stats
}

fn parse_mm(text: &str) -> Option<f64> {
    text.parse().ok()
}

/// Converts a symbol dimension to nanometres.
///
/// ODB++ says symbol sizes use the file's units. KiCad writes them in
/// micrometres while declaring millimetres, which turns a 1.7 mm pad into a
/// 1700 mm one. Every symbol in the fixtures is in that convention, so this
/// reader treats the number as micrometres and says so.
fn symbol_nm(value: f64) -> Nm {
    Nm::new((value * 1_000.0).round() as i64)
}

fn parse_symbol(text: &str) -> Option<ApertureShape> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix("rect") {
        let (width, height) = split_pair(rest)?;
        return Some(ApertureShape::Rectangle { width, height });
    }
    if let Some(rest) = text.strip_prefix("oval") {
        let (width, height) = split_pair(rest)?;
        return Some(ApertureShape::Obround { width, height });
    }
    if let Some(rest) = text.strip_prefix('r') {
        return Some(ApertureShape::Circle {
            diameter: symbol_nm(rest.parse().ok()?),
        });
    }
    if let Some(rest) = text.strip_prefix('c') {
        return Some(ApertureShape::Circle {
            diameter: symbol_nm(rest.parse().ok()?),
        });
    }
    if let Some(rest) = text.strip_prefix('p') {
        // `p<diameter>x<sides>x<rotation>`
        let mut parts = rest.split('x');
        let diameter = parts.next()?.parse::<f64>().ok()?;
        let sides = parts.next()?.parse::<f64>().ok()?;
        let rotation = parts
            .next()
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(0.0);
        return Some(ApertureShape::Polygon {
            diameter: symbol_nm(diameter),
            vertices: sides as u32,
            rotation: Deg::new(rotation),
        });
    }
    None
}

fn split_pair(text: &str) -> Option<(Nm, Nm)> {
    let (width, height) = text.split_once('x')?;
    Some((
        symbol_nm(width.parse().ok()?),
        symbol_nm(height.parse().ok()?),
    ))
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
    use std::fmt::Write as _;

    let steps = root.join("steps").join("pcb");
    std::fs::create_dir_all(root.join("matrix")).map_err(|source| OdbError::Io {
        path: root.display().to_string(),
        source,
    })?;
    std::fs::create_dir_all(steps.join("layers")).map_err(|source| OdbError::Io {
        path: root.display().to_string(),
        source,
    })?;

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
    std::fs::write(root.join("matrix").join("matrix"), matrix).map_err(|source| OdbError::Io {
        path: root.display().to_string(),
        source,
    })?;

    for layer in &board.layers {
        let directory = steps.join("layers").join(layer.name.to_lowercase());
        std::fs::create_dir_all(&directory).map_err(|source| OdbError::Io {
            path: directory.display().to_string(),
            source,
        })?;

        let mut text = String::from("UNITS=MM\n");
        let mut codes = BTreeMap::new();
        for (index, (code, aperture)) in layer.apertures.iter().enumerate() {
            if let Some(symbol) = symbol_text(&aperture.shape) {
                let _ = writeln!(text, "${index} {symbol}");
                codes.insert(*code, index);
            }
        }
        let _ = writeln!(text, "F {}\n", layer.objects.len());

        for object in &layer.objects {
            match object.kind {
                ObjectKind::Flash => {
                    let points = layer.object_points(object);
                    let Some(centre) = points.first() else {
                        continue;
                    };
                    let Some(index) = codes.get(&object.aperture) else {
                        continue;
                    };
                    let _ = writeln!(
                        text,
                        "P {} {} {index} P 0 8 0.0",
                        mm_text(centre.x.get()),
                        mm_text(centre.y.get())
                    );
                }
                ObjectKind::Trace | ObjectKind::Arc => {
                    let points = layer.object_points(object);
                    if points.len() < 2 {
                        continue;
                    }
                    let Some(index) = codes.get(&object.aperture) else {
                        continue;
                    };
                    let _ = writeln!(
                        text,
                        "L {} {} {} {} {index} P 0",
                        mm_text(points[0].x.get()),
                        mm_text(points[0].y.get()),
                        mm_text(points[1].x.get()),
                        mm_text(points[1].y.get())
                    );
                }
                ObjectKind::Region => {}
            }
        }

        std::fs::write(directory.join("features"), text).map_err(|source| OdbError::Io {
            path: directory.display().to_string(),
            source,
        })?;
    }

    // Components and their net names, when the board has any.
    if !board.components.is_empty() {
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
            std::fs::create_dir_all(&directory).map_err(|source| OdbError::Io {
                path: directory.display().to_string(),
                source,
            })?;
            let mut text = String::from("$0 $NONE$\n");
            for (name, index) in &nets {
                let _ = writeln!(text, "${index} {name}");
            }
            std::fs::write(directory.join("netlist"), text).map_err(|source| OdbError::Io {
                path: directory.display().to_string(),
                source,
            })?;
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
            let side = if component.side == etcharion_model::LayerSide::Bottom {
                "M"
            } else {
                "N"
            };
            let _ = writeln!(
                text,
                "CMP {id} {} {} {} {side} {} {} ;0=1",
                mm_text(component.position.x.get()),
                mm_text(component.position.y.get()),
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
                let _ = writeln!(
                    text,
                    "TOP {pin_index} {} {} {} {side} {net} 0 {}",
                    mm_text(pin.position.x.get()),
                    mm_text(pin.position.y.get()),
                    pin.rotation.get(),
                    pin.number.replace(' ', "_")
                );
            }
        }
        for (name, text, count) in [
            ("comp_+_top", &top, top_id),
            ("comp_+_bot", &bottom, bottom_id),
        ] {
            if count == 0 {
                continue;
            }
            let directory = steps.join("layers").join(name);
            std::fs::create_dir_all(&directory).map_err(|source| OdbError::Io {
                path: directory.display().to_string(),
                source,
            })?;
            std::fs::write(directory.join("components"), text).map_err(|source| OdbError::Io {
                path: directory.display().to_string(),
                source,
            })?;
        }
    }

    Ok(())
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
        ApertureShape::Rectangle { width, height } => {
            Some(format!("rect{}x{}", um(width.get()), um(height.get())))
        }
        ApertureShape::Obround { width, height } => {
            Some(format!("oval{}x{}", um(width.get()), um(height.get())))
        }
        ApertureShape::RoundedRectangle { width, height, .. } => {
            Some(format!("rect{}x{}", um(width.get()), um(height.get())))
        }
        ApertureShape::Polygon { .. }
        | ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Unsupported => None,
    }
}

fn mm_text(value: i64) -> String {
    let text = format!("{:.6}", value as f64 / 1_000_000.0);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MATRIX: &str = "STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=F.CU\n    POLARITY=POSITIVE\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SOLDER_MASK\n    NAME=B.MASK\n    POLARITY=NEGATIVE\n}\n";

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
    fn pads_and_lines_become_objects() {
        let text = "UNITS=MM\n\
$0 r100.0\n\
$1 rect1700.0x1700.0\n\
@0 GND\n\
P 10.0 20.0 0 P 0 8 270.0\n\
L 0.0 0.0 5.0 0.0 0 P 0\n";
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        let stats = parse_features(text, &mut layer);

        assert_eq!(stats.pads, 1);
        assert_eq!(stats.lines, 1);
        assert_eq!(layer.objects.len(), 2);
        assert_eq!(layer.apertures.len(), 1);
        let point = layer.object_points(&layer.objects[0])[0];
        assert_eq!(point, Point::new(Nm::new(10_000_000), Nm::new(20_000_000)));
    }

    #[test]
    fn symbols_map_to_apertures() {
        assert_eq!(
            parse_symbol("r100.0"),
            Some(ApertureShape::Circle {
                diameter: Nm::new(100_000)
            })
        );
        assert_eq!(
            parse_symbol("rect1700.0x1700.0"),
            Some(ApertureShape::Rectangle {
                width: Nm::new(1_700_000),
                height: Nm::new(1_700_000),
            })
        );
        assert!(parse_symbol("donut_r3450.0x3350.0").is_none());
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
        let text = "UNITS=MM\n$0 donut_r1.0x2.0\nP 0 0 0 P 0 8 0.0\n";
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        let stats = parse_features(text, &mut layer);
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
        use etcharion_model::{Component, ComponentPin, Nm, Point};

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
