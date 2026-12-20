//! ODB++ reading.
//!
//! A job is a directory — or a ZIP of one — containing `matrix/matrix`, a
//! per-step `layers/<name>/features` tree and a `netlists` tree. This reader
//! takes the board layers from the matrix, the board outline from the step
//! `profile` when the matrix names no outline layer, the pads and lines from
//! their features files, and placed components with their pins and nets from
//! the `comp_+_top` and `comp_+_bot` component files. Surfaces become filled
//! regions, arcs become stroked arcs, and their openings and centres survive.
//!
//! The matrix is authoritative for layer order and type; file names are whatever
//! the exporter felt like. That is why a layer is looked up by the matrix name,
//! lowercased, and never by scanning the directory.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod archive;
mod font;
mod paths;
mod symbols;

use archive::find_matrix;
pub use archive::{is_job, read};
use paths::{matrix_component, under_root};

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use etcharion_model::{
    Component, ComponentPin, Deg, GraphicObject, Layer, LayerKind, LayerSide, Nm, Point,
};
use thiserror::Error;

mod features;
mod profile;
mod writer;

pub use writer::write;

const NM_PER_MM: i64 = 1_000_000;
const NM_PER_INCH: i64 = 25_400_000;

/// Nanometres per file unit when a file carries no `UNITS=` directive.
///
/// ODB++ defaults to imperial units when the directive is absent; Altium's
/// inch export writes inch coordinates, mil symbols and no `UNITS=` line at
/// all, so reading it as millimetres made the whole board 25.4 times too small.
pub(crate) const DEFAULT_UNITS: i64 = NM_PER_INCH;

/// Nanometres per file unit for one `UNITS=` directive value.
pub(crate) fn unit_scale(units: &str) -> i64 {
    if units.trim().to_ascii_uppercase().starts_with("INCH") {
        NM_PER_INCH
    } else {
        NM_PER_MM
    }
}

/// What the reader saw, including what it skipped.
#[derive(Clone, Copy, Debug, Default)]
pub struct OdbStats {
    /// Layers loaded: the matrix layers plus the step profile when used.
    pub layers: usize,
    /// Pads.
    pub pads: usize,
    /// Lines.
    pub lines: usize,
    /// Surfaces turned into regions.
    pub surfaces: usize,
    /// Features the reader does not model.
    pub skipped_features: usize,
    /// Symbols that could not be turned into an aperture.
    pub unknown_symbols: usize,
    /// Placed components.
    pub components: usize,
    /// Component pins, including unconnected ones.
    pub component_pins: usize,
    /// Distinct net names the job stated for its copper.
    pub nets: usize,
    /// Features the job named with two different nets, left unattributed.
    pub net_conflicts: usize,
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
    /// A name in the matrix resolves to a path outside the job root.
    #[error("matrix name `{0}` resolves outside the job root")]
    Escape(String),
}

/// A layer as the matrix describes it.
#[derive(Clone, Debug)]
struct MatrixLayer {
    name: String,
    kind: LayerKind,
    side: LayerSide,
    polarity: etcharion_model::Polarity,
    /// The matrix type word, kept because `POWER_GROUND` says "plane" and the
    /// name does not.
    type_name: String,
}

/// Reads the matrix, the layers it names and the optional components.
///
/// A matrix name is file data: it selects a directory under the job, it does
/// not get to leave it. The names are checked first, then every resolved path
/// is compared with the canonical root so a symlink is caught too.
pub(crate) fn read_job(root: &Path) -> Result<Parsed, OdbError> {
    let matrix = find_matrix(root).ok_or(OdbError::NoMatrix)?;
    let job_root = matrix
        .parent()
        .and_then(Path::parent)
        .ok_or(OdbError::NoMatrix)?;
    let text = std::fs::read(&matrix)
        .map(|bytes| decode_text(&bytes))
        .map_err(|source| OdbError::Io {
            path: matrix.display().to_string(),
            source,
        })?;

    let (step, layers) = parse_matrix(&text);
    let job_root = job_root.canonicalize().map_err(|source| OdbError::Io {
        path: job_root.display().to_string(),
        source,
    })?;
    matrix_component(&step)?;
    let step_root = under_root(
        &job_root,
        job_root.join("steps").join(step.to_lowercase()),
        &step,
    )?;

    let stroke_font = read_font(&job_root);
    let eda = parse_eda_nets(&step_root.join("eda/data"));
    let mut board = etcharion_model::Board::new();
    let mut stats = OdbStats::default();
    let user_symbols = read_user_symbols(&job_root);
    read_layers(
        &job_root,
        &step_root,
        layers,
        Text {
            font: stroke_font.as_ref(),
            user: &user_symbols,
        },
        &eda,
        &mut board,
        &mut stats,
    )?;
    stats.net_conflicts = eda.conflicts.len();
    read_components(&job_root, &step_root, &mut board, &mut stats)?;

    // The matrix says `SIGNAL` for a plane layer and the name says nothing, so
    // a copper layer with no side that follows a top is a mid-stack layer, not
    // a second top. Named planes keep the plane type the matrix gave them.
    classify_mid_stack(&mut board);
    etcharion_model::order_for_render(&mut board);

    Ok(Parsed { board, stats })
}

/// What a layer needs to read text and user-defined symbols.
struct Text<'a> {
    /// The job's stroke font, when it has one.
    font: Option<&'a font::Font>,
    /// Symbols the job defines in `symbols/`, by the name the records use.
    user: &'a std::collections::BTreeMap<String, etcharion_model::ApertureShape>,
}

/// The symbols the job defines itself, by the folder name the records use.
fn read_user_symbols(
    job_root: &Path,
) -> std::collections::BTreeMap<String, etcharion_model::ApertureShape> {
    let mut symbols = std::collections::BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(job_root.join("symbols")) else {
        return symbols;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(text) = read_text(&entry.path().join("features")) else {
            continue;
        };
        if let Some(shape) = symbols::parse_user_symbol(&text) {
            symbols.insert(format!("uds_{name}"), shape);
        }
    }
    symbols
}

/// The job's stroke font draws any text feature; a job without one falls back
/// to the model's font.
fn read_font(job_root: &Path) -> Option<font::Font> {
    let stroke_font =
        read_text(&job_root.join("fonts/standard")).map(|text| font::parse_font(&text));
    if std::env::var_os("ETCHARION_DEBUG_ODB").is_some() {
        eprintln!(
            "odb font: {} glyphs",
            stroke_font.as_ref().map_or(0, font::Font::count)
        );
    }
    stroke_font
}

/// Reads every layer the matrix lists into the board.
fn read_layers(
    job_root: &Path,
    step_root: &Path,
    layers: Vec<MatrixLayer>,
    layer_text: Text<'_>,
    eda: &EdaNets,
    board: &mut etcharion_model::Board,
    stats: &mut OdbStats,
) -> Result<(), OdbError> {
    // `MatrixLayer` keeps the coarse kind, but `Layer::new` promotes a
    // border-named layer such as `EDGE.CUTS` to Outline as well, so both forms
    // count as an outline the matrix already supplies.
    let has_outline = layers.iter().any(|entry| {
        entry.kind == LayerKind::Outline
            || etcharion_model::LayerType::looks_like_border(&entry.name)
    });
    let mut named: BTreeSet<String> = BTreeSet::new();
    for entry in layers {
        matrix_component(&entry.name)?;
        let features = under_root(
            job_root,
            step_root
                .join("layers")
                .join(entry.name.to_lowercase())
                .join("features"),
            &entry.name,
        )?;
        let text = std::fs::read(&features)
            .ok()
            .map(|bytes| decode_text(&bytes));
        // A missing file is an empty layer, not a hole in the stack: dropping
        // it would silently renumber every layer after it. A file that exists
        // but cannot be read is still an error.
        if text.is_none() && features.exists() {
            return Err(OdbError::NoFeatures(entry.name));
        }

        let mut layer = Layer::new(&entry.name, entry.kind, entry.side);
        // A power or ground plane is a copper layer drawn as a plane; the name
        // alone ("GND", "PWR") never says so.
        if matches!(entry.type_name.as_str(), "POWER_GROUND" | "POWER" | "PLANE") {
            layer.ty = etcharion_model::LayerType::NegativePlane;
        }
        layer.polarity = entry.polarity;
        if let Some(text) = &text {
            let read = features::read_features(text, &mut layer, layer_text.font, layer_text.user);
            stats.pads += read.stats.pads;
            stats.lines += read.stats.lines;
            stats.surfaces += read.stats.surfaces;
            stats.skipped_features += read.stats.skipped;
            stats.unknown_symbols += read.stats.unknown;
            if let Some(index) = eda.layer_index(&entry.name) {
                for (ordinal, object) in &read.features {
                    let Some(name) = eda.names.get(&(index, *ordinal as usize)) else {
                        continue;
                    };
                    assign_net(&mut layer, *object, name);
                    named.insert(name.clone());
                }
            }
        }

        // Every layer the matrix lists is part of the stack, even when it
        // carries no features: the reference program shows such a layer with
        // `Contains Data` cleared, and dropping it makes the stack disagree
        // with the job.
        stats.layers += 1;
        board.push(layer);
    }
    profile::read_profile(job_root, step_root, has_outline, &layer_text, board, stats)?;
    stats.nets = named.len();
    Ok(())
}

/// One object's net, as the file named it.
fn assign_net(layer: &mut Layer, object: usize, name: &str) {
    let attributes = BTreeMap::from([(".N".to_owned(), name.to_owned())]);
    let index = layer.intern_attributes(&attributes);
    layer.assign_attributes(object, index);
}

/// Nets the job's `eda/data` states per feature ordinal.
struct EdaNets {
    /// Layer names in the order the file numbers them.
    layers: Vec<String>,
    /// Feature ordinal to net name, keyed by layer index and ordinal.
    names: BTreeMap<(usize, usize), String>,
    /// Features named by two different nets; neither name can be trusted.
    conflicts: BTreeSet<(usize, usize)>,
}

impl EdaNets {
    /// The index `eda/data` gives a layer, matched by its matrix name.
    fn layer_index(&self, name: &str) -> Option<usize> {
        self.layers
            .iter()
            .position(|layer| layer.eq_ignore_ascii_case(name))
    }
}

/// Reads the optional `eda/data` netlist.
///
/// The file names a net with `NET`, then lists the features it owns as
/// `FID C <layer> <ordinal>`. An ordinal is the feature's position in that
/// layer's features file, counted from zero, which is why the feature reader
/// keeps the mapping. A feature that appears under two nets is a conflict: it
/// is left unattributed and counted once rather than guessed.
fn parse_eda_nets(path: &Path) -> EdaNets {
    let mut result = EdaNets {
        layers: Vec::new(),
        names: BTreeMap::new(),
        conflicts: BTreeSet::new(),
    };
    let Some(text) = read_text(path) else {
        return result;
    };
    let mut current: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("LYR ") {
            result.layers = rest.split_whitespace().map(str::to_owned).collect();
        } else if let Some(rest) = line.strip_prefix("NET ") {
            current = net_name(rest);
        } else if let Some(rest) = line.strip_prefix("FID ") {
            let mut fields = rest.split_whitespace();
            let (Some("C"), Some(layer), Some(ordinal)) = (
                fields.next(),
                fields.next().and_then(|value| value.parse::<usize>().ok()),
                fields.next().and_then(|value| value.parse::<usize>().ok()),
            ) else {
                continue;
            };
            let Some(name) = current.as_ref() else {
                continue;
            };
            match result.names.get(&(layer, ordinal)) {
                Some(known) if known != name => {
                    result.conflicts.insert((layer, ordinal));
                }
                Some(_) => {}
                None => {
                    result.names.insert((layer, ordinal), name.clone());
                }
            }
        }
    }
    for conflict in &result.conflicts {
        result.names.remove(conflict);
    }
    result
}

/// A net name worth attaching; the placeholder names are not.
fn net_name(text: &str) -> Option<String> {
    let name = text.trim();
    (!name.is_empty() && name != "$NONE$" && !name.eq_ignore_ascii_case("no net"))
        .then(|| name.to_owned())
}

/// Reads the optional netlist and component files.
fn read_components(
    job_root: &Path,
    step_root: &Path,
    board: &mut etcharion_model::Board,
    stats: &mut OdbStats,
) -> Result<(), OdbError> {
    let netlist_path = under_root(
        job_root,
        step_root.join("netlists/cadnet/netlist"),
        "netlists/cadnet/netlist",
    )?;
    let netlist = parse_netlist(&netlist_path);
    for (directory, fallback) in [
        ("comp_+_top", LayerSide::Top),
        ("comp_+_bot", LayerSide::Bottom),
    ] {
        let path = under_root(
            job_root,
            step_root.join("layers").join(directory).join("components"),
            directory,
        )?;
        if let Some(text) = read_text(&path) {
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
    attach_pad_boxes(board);
    Ok(())
}

/// Marks a copper layer that follows a top and names no side as a mid layer.
fn classify_mid_stack(board: &mut etcharion_model::Board) {
    let mut seen_top = false;
    for layer in &mut board.layers {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        if layer.ty == etcharion_model::LayerType::Top {
            if layer.side == LayerSide::None && seen_top {
                layer.ty = etcharion_model::LayerType::Internal;
            } else {
                seen_top = true;
            }
        }
    }
}

/// Reads `$<id> <name>` net definitions.
fn parse_netlist(path: &Path) -> BTreeMap<usize, String> {
    let Some(text) = read_text(path) else {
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

/// Reads a job text file in whatever encoding the exporter wrote.
fn read_text(path: &Path) -> Option<String> {
    std::fs::read(path).ok().map(|bytes| decode_text(&bytes))
}

/// Decodes file bytes using BOM, valid UTF-8, UTF-16 or encoding detection.
///
/// ODB++ is nominally UTF-8, but exporters write the local Windows, DOS,
/// ISO-8859, Macintosh or Asian code page. Invalid UTF-8 used to fail the whole
/// read silently and drop every component or net in the file. `chardetng` plus
/// `encoding_rs` cover the legacy encodings (Windows-1251/1252/1253 and the
/// rest, KOI8, IBM866, GBK/GB18030, Big5, EUC-JP, Shift_JIS, EUC-KR and
/// ISO-8859-*), and explicit BOM/heuristic paths cover UTF-8, UTF-16 and
/// UTF-32.
fn decode_text(bytes: &[u8]) -> String {
    if let Some(text) = decode_utf32(bytes) {
        return text;
    }
    if let Some((encoding, bom_len)) = encoding_rs::Encoding::for_bom(bytes) {
        let (text, _, _) = encoding.decode(&bytes[bom_len..]);
        return text.into_owned();
    }
    if let Some(encoding) = utf16_guess(bytes) {
        let (text, _, _) = encoding.decode(bytes);
        return text.into_owned();
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    let mut detector = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Allow);
    detector.feed(bytes, true);
    let encoding = detector.guess(None, chardetng::Utf8Detection::Deny);
    let (text, _, _) = encoding.decode(bytes);
    text.into_owned()
}

/// Decodes UTF-32 with a byte-order mark, a code page the WHATWG set omits.
fn decode_utf32(bytes: &[u8]) -> Option<String> {
    let (little, body) = if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE, 0x00, 0x00]) {
        (true, rest)
    } else {
        let rest = bytes.strip_prefix(&[0x00, 0x00, 0xFE, 0xFF])?;
        (false, rest)
    };
    let text = body
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| {
            let code = if little {
                u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
            } else {
                u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
            };
            char::from_u32(code).unwrap_or('\u{FFFD}')
        })
        .collect();
    Some(text)
}

/// Recognises BOM-less UTF-16 from the alternating zero bytes of its ASCII.
fn utf16_guess(bytes: &[u8]) -> Option<&'static encoding_rs::Encoding> {
    if bytes.len() < 4 || !bytes.len().is_multiple_of(2) {
        return None;
    }
    let pairs = bytes.len() / 2;
    let even_zero = bytes.iter().step_by(2).filter(|&&byte| byte == 0).count();
    let odd_zero = bytes
        .iter()
        .skip(1)
        .step_by(2)
        .filter(|&&byte| byte == 0)
        .count();
    if odd_zero * 4 >= pairs * 3 && even_zero * 8 <= pairs {
        Some(encoding_rs::UTF_16LE)
    } else if even_zero * 4 >= pairs * 3 && odd_zero * 8 <= pairs {
        Some(encoding_rs::UTF_16BE)
    } else {
        None
    }
}

/// One `components`/`TOP` point in the units the file declared.
fn unit_point(x: &str, y: &str, scale: i64) -> Point {
    let nm = |value: &str| Nm::new((value.parse::<f64>().unwrap_or(0.0) * scale as f64) as i64);
    Point::new(nm(x), nm(y))
}

/// A box in nanometres, `min_x, min_y, max_x, max_y`.
type PadBox = (i64, i64, i64, i64);

/// The largest side an object may have and still be taken for a pad.
///
/// A pour or a plane spans the board, tens of millimetres across; a surface pad
/// is a few. Without the cap a plane around the part becomes its outline.
const MAX_PAD_SIDE: i64 = 10 * NM_PER_MM;

/// Grows `target` to cover `pad`.
fn cover(target: &mut Option<PadBox>, pad: PadBox) {
    *target = Some(match *target {
        Some(known) => (
            known.0.min(pad.0),
            known.1.min(pad.1),
            known.2.max(pad.2),
            known.3.max(pad.3),
        ),
        None => pad,
    });
}

/// A filled copper object as a pad candidate, when it is small enough to be one.
///
/// A stroke's box is the path of a line, not a pad: a lead line that ends on a
/// pin gave a 3.7 mm sliver, the very frame this function exists to replace.
/// Only filled copper - a surface or a closed ring - can be a pad, and a box
/// wider than [`MAX_PAD_SIDE`] is a pour or a plane.
fn pad_candidate(layer: &Layer, object: &GraphicObject) -> Option<PadBox> {
    if object.clear
        || matches!(
            object.kind,
            etcharion_model::ObjectKind::Trace | etcharion_model::ObjectKind::Arc
        )
    {
        return None;
    }
    let bounds = layer.object_bounds(object)?;
    if bounds.width().get() > MAX_PAD_SIDE || bounds.height().get() > MAX_PAD_SIDE {
        return None;
    }
    Some((
        bounds.min().x.get(),
        bounds.min().y.get(),
        bounds.max().x.get(),
        bounds.max().y.get(),
    ))
}

/// The distance at which a pin still counts as sitting at the centre of its pad.
///
/// A feature coordinate is truncated as it is read while a pin's is rounded, so
/// the two can differ by a nanometre; pads are hundreds of micrometres apart at
/// the closest, so a micrometre never reaches a neighbour.
const PIN_TO_PAD_SLOP: i64 = 1_000;

/// Flashes by the micrometre bucket of their centre.
type PadIndex = BTreeMap<(i64, i64), Vec<(Point, PadBox)>>;

/// The bucket a coordinate is filed under, rounded towards minus infinity.
fn pad_key(x: i64, y: i64) -> (i64, i64) {
    (x.div_euclid(1_000), y.div_euclid(1_000))
}

/// Grows `target` to cover every pad centred on `position`.
///
/// A pad belongs to the pin it is centred on whatever its size, and no
/// neighbour can take it: in a real job a 0.45 mm pad a fraction of a
/// millimetre away overlapped a pin and, being the smaller box around that
/// point, won the frame - one pad and the gap instead of both pads.
///
/// The buckets of the nine cells around the pin are read because the centre and
/// the pin can fall either side of a bucket edge.
fn centred_pads(target: &mut Option<PadBox>, pads: &PadIndex, position: Point) -> bool {
    let (key_x, key_y) = pad_key(position.x.get(), position.y.get());
    let mut found = false;
    for dx in -1..=1 {
        for dy in -1..=1 {
            let Some(entries) = pads.get(&(key_x + dx, key_y + dy)) else {
                continue;
            };
            for (centre, pad) in entries {
                if (centre.x.get() - position.x.get()).abs() > PIN_TO_PAD_SLOP
                    || (centre.y.get() - position.y.get()).abs() > PIN_TO_PAD_SLOP
                {
                    continue;
                }
                cover(target, *pad);
                found = true;
            }
        }
    }
    found
}

/// Returns the smallest candidate whose box contains the pin.
///
/// The smallest one wins because a pad inside a pour is two boxes around the
/// same point, and the pad is the useful answer.
fn smallest_pad(candidates: &[PadBox], position: Point) -> Option<PadBox> {
    let mut best: Option<(i128, PadBox)> = None;
    for pad in candidates {
        if position.x.get() < pad.0
            || position.x.get() > pad.2
            || position.y.get() < pad.1
            || position.y.get() > pad.3
        {
            continue;
        }
        let area = i128::from(pad.2 - pad.0) * i128::from(pad.3 - pad.1);
        if best.is_none_or(|(known, _)| area < known) {
            best = Some((area, *pad));
        }
    }
    best.map(|(_, pad)| pad)
}

/// Stores each component's pad box as its `outline` property.
///
/// ODB++ states a pin by its position, and a pin sits exactly at the centre of
/// its pad, so the pads of a part are the flashes at its pin positions. The
/// viewer draws a part's frame from this box; without it the frame was the box
/// of the pin points plus a fixed margin - a sliver through the middle of a
/// two-pad resistor, a rectangle around the pin field of a quad flat pack, and
/// a different shape on every footprint.
///
/// A pad is not always a flash. A surface pad is read as a region, and a
/// feature coordinate is truncated while a pin's is rounded, so a flash can sit
/// a nanometre from its pin - one micrometre bucket away. Those pins fall back
/// to the smallest small copper object whose box contains them, so the frame is
/// a box around the pads instead of a strip between them. The property is the
/// one a part created in the editor already carries: `min_x,min_y,max_x,max_y`
/// in nanometres.
fn attach_pad_boxes(board: &mut etcharion_model::Board) {
    // A pin and a pad can differ by a rounding step in the exporter, so a pad is
    // filed under the micrometre bucket of its centre and the buckets around a
    // pin are read.
    let mut pads: PadIndex = BTreeMap::new();
    // Every small copper object, for the pins that find no pad at their centre.
    // Built in the same pass, and only walked by those pins: a board with a
    // million objects and a handful of unmatched pins must not cost a scan per
    // pin.
    let mut candidates: Vec<PadBox> = Vec::new();
    for layer in &board.layers {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        for object in &layer.objects {
            if object.kind != etcharion_model::ObjectKind::Flash {
                if let Some(pad) = pad_candidate(layer, object) {
                    candidates.push(pad);
                }
                continue;
            }
            let (Some(centre), Some(bounds)) = (
                layer.object_points(object).first().copied(),
                layer.object_bounds_geometry(object),
            ) else {
                continue;
            };
            let box_ = (
                bounds.min().x.get(),
                bounds.min().y.get(),
                bounds.max().x.get(),
                bounds.max().y.get(),
            );
            // A flash is a pad by definition, so it is a candidate for a pin the
            // flash missed: a feature coordinate is truncated as it is read and
            // a pin's is rounded, so `184.2499998` in the file and its pin at
            // `184.250000` sit in neighbouring micrometre buckets.
            candidates.push(box_);
            pads.entry(pad_key(centre.x.get(), centre.y.get()))
                .or_default()
                .push((centre, box_));
        }
    }
    if pads.is_empty() && candidates.is_empty() {
        return;
    }
    for component in &mut board.components {
        let mut box_: Option<PadBox> = None;
        for pin in &component.pins {
            // The pad centred on the pin owns it; only a pin with no pad at its
            // centre falls back to a neighbour that happens to contain it.
            if centred_pads(&mut box_, &pads, pin.position) {
                continue;
            }
            if let Some(pad) = smallest_pad(&candidates, pin.position) {
                cover(&mut box_, pad);
            }
        }
        if let Some((min_x, min_y, max_x, max_y)) = box_ {
            component.properties.insert(
                "outline".to_owned(),
                format!("{min_x},{min_y},{max_x},{max_y}"),
            );
        }
    }
}

/// Parses one `components` file.
fn parse_components(
    text: &str,
    fallback_side: LayerSide,
    nets: &BTreeMap<usize, String>,
) -> Vec<Component> {
    let mut result = Vec::new();
    let mut current: Option<Component> = None;
    let mut scale = DEFAULT_UNITS;

    for line in text.lines() {
        let line = line.trim();
        if let Some(units) = line.strip_prefix("UNITS=") {
            scale = unit_scale(units);
            continue;
        }
        if let Some(rest) = line.strip_prefix("CMP ") {
            if let Some(component) = current.take() {
                result.push(component);
            }
            let fields = rest.split_whitespace().collect::<Vec<_>>();
            if fields.len() < 7 {
                continue;
            }
            // The file decides the side: `comp_+_bot` holds the bottom ones.
            // The field in the record is the mirror flag, and a bottom part is
            // not mirrored in it — the exporter writes rotation 180 and `N` -
            // so reading the side from there made every part on the bottom a
            // part on top, and the window had no "Bottom parts" row at all.
            let side = fallback_side;
            current = Some(Component::new(
                fields[5],
                "",
                fields[6],
                side,
                unit_point(fields[1], fields[2], scale),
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
            let mut pin = ComponentPin::new(fields[7], unit_point(fields[1], fields[2], scale));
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
            // `BOARD` is the copper and mask stack, `MISC` the documentation and
            // mechanical layers. Both belong to the job: dropping MISC layers is
            // how a stack came out with half of its layers missing.
            if block == "LAYER"
                && matches!(
                    fields.get("CONTEXT").map(String::as_str),
                    Some("BOARD" | "MISC")
                )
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
                    type_name: type_name.clone(),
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
    let lower = name.to_ascii_lowercase();
    // Altium writes the board shape on a DOCUMENT layer named
    // `keep-out_layer__board`. It is the cut outline, not a mechanical note, and
    // the panel and every rule that reads a border need it typed as one.
    let kind = if lower.contains("keep-out") && lower.ends_with("__board") {
        LayerKind::Outline
    } else {
        match type_name {
            "SIGNAL" | "POWER_GROUND" | "MIXED" => LayerKind::Copper,
            "SOLDER_MASK" => LayerKind::SolderMask,
            "SILK_SCREEN" => LayerKind::Silkscreen,
            "SOLDER_PASTE" => LayerKind::Paste,
            "DRILL" => LayerKind::Drill,
            "ROUT" => LayerKind::Outline,
            "COMPONENT" | "DOCUMENT" => LayerKind::Mechanical,
            // `OTHER` is the writer's word for a layer that is not fabrication
            // data; any type this reader does not know lands in the same bucket.
            _ => LayerKind::Other,
        }
    };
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

#[cfg(test)]
mod tests;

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
    fn a_component_without_units_defaults_to_inches() {
        let text = "CMP 0 1.0 2.0 90.0 N R1 R0402 ;0=1\nTOP 0 1.0 2.0 90.0 N 1 0 1\n";
        let components = parse_components(text, LayerSide::Top, &BTreeMap::new());
        assert_eq!(components.len(), 1);
        let component = &components[0];
        // 1 inch = 25.4 mm and 2 inches = 50.8 mm.
        assert_eq!(component.position.x.get(), 25_400_000);
        assert_eq!(component.position.y.get(), 50_800_000);
        assert_eq!(component.pins[0].position, component.position);
    }
}
