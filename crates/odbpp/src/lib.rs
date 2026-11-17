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

mod archive;
mod font;
mod symbols;

use archive::find_matrix;
pub use archive::{is_job, read};

use std::collections::BTreeMap;
use std::path::Path;

use etcharion_model::{
    Component, ComponentPin, Deg, GraphicObject, Layer, LayerKind, LayerSide, Nm, Point,
};
use thiserror::Error;

mod features;
mod writer;

pub use writer::write;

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
    /// Surfaces turned into regions.
    pub surfaces: usize,
    /// Arcs and other features that are not modelled yet.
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
    /// The matrix type word, kept because `POWER_GROUND` says "plane" and the
    /// name does not.
    type_name: String,
}

pub(crate) fn read_job(root: &Path) -> Result<Parsed, OdbError> {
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

    // The job's stroke font draws any text feature; a job without one falls
    // back to the model's font.
    let font = std::fs::read_to_string(job_root.join("fonts/standard"))
        .ok()
        .map(|text| font::parse_font(&text));
    if std::env::var_os("ETCHARION_DEBUG_ODB").is_some() {
        eprintln!(
            "odb font: {} glyphs",
            font.as_ref().map_or(0, font::Font::count)
        );
    }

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
        // A power or ground plane is a copper layer drawn as a plane; the name
        // alone ("GND", "PWR") never says so.
        if matches!(entry.type_name.as_str(), "POWER_GROUND" | "POWER" | "PLANE") {
            layer.ty = etcharion_model::LayerType::NegativePlane;
        }
        layer.polarity = entry.polarity;
        let result = features::parse_features_with_font(&text, &mut layer, font.as_ref());
        stats.pads += result.pads;
        stats.lines += result.lines;
        stats.surfaces += result.surfaces;
        stats.skipped_features += result.skipped;
        stats.unknown_symbols += result.unknown;

        // Every layer the matrix lists is part of the stack, even when it
        // carries no features: the reference program shows such a layer with
        // `Contains Data` cleared, and dropping it makes the stack disagree
        // with the job.
        stats.layers += 1;
        board.push(layer);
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
    attach_pad_boxes(&mut board);

    // The matrix says `SIGNAL` for a plane layer and the name says nothing, so
    // a copper layer with no side that follows a top is a mid-stack layer, not
    // a second top. Named planes keep the plane type the matrix gave them.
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

    etcharion_model::order_for_render(&mut board);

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
    Nm::from_mm(value.parse::<f64>().unwrap_or(0.0)).get()
}

fn point(x: &str, y: &str) -> Point {
    Point::new(Nm::new(mm_to_nm(x)), Nm::new(mm_to_nm(y)))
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
    let kind = match type_name {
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
#[cfg(test)]
mod tests {
    use super::*;

    const MATRIX: &str = "STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=F.CU\n    POLARITY=POSITIVE\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SOLDER_MASK\n    NAME=B.MASK\n    POLARITY=NEGATIVE\n}\n";

    /// A board whose only copper is one region centred on a part's only pin.
    fn board_around_region(width: i64, height: i64) -> etcharion_model::Board {
        use etcharion_model::{Board, ObjectKind};

        let centre = Point::new(Nm::new(10_000_000), Nm::new(500_000));
        let left = centre.x.get() - width / 2;
        let top = centre.y.get() - height / 2;
        let ring = [
            Point::new(Nm::new(left), Nm::new(top)),
            Point::new(Nm::new(left + width), Nm::new(top)),
            Point::new(Nm::new(left + width), Nm::new(top + height)),
            Point::new(Nm::new(left), Nm::new(top + height)),
        ];
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &ring, &[]);

        let mut board = Board::new();
        board.push(layer);
        let mut part = Component::new("L1", "", "", LayerSide::Top, centre, Deg::ZERO);
        part.pins.push(ComponentPin::new("1", centre));
        board.components.push(part);
        board
    }

    /// A board whose only copper is one rectangular flash per `(x, y, w, h)`.
    fn board_with_flashes(pads: &[(i64, i64, i64, i64)]) -> etcharion_model::Board {
        use etcharion_model::{Aperture, ApertureShape, Board, CornerStyle, Mirror, ObjectKind};

        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        let mut code = 0u32;
        for (x, y, width, height) in pads {
            code += 1;
            layer.apertures.insert(
                code,
                Aperture {
                    code,
                    shape: ApertureShape::Rectangle {
                        width: Nm::new(*width),
                        height: Nm::new(*height),
                        rotation: Deg::ZERO,
                        corner: CornerStyle::Square,
                        mirror: Mirror::None,
                        corner_size: Nm::ZERO,
                    },
                },
            );
            layer.add_object(
                ObjectKind::Flash,
                code,
                Nm::ZERO,
                &[Point::new(Nm::new(*x), Nm::new(*y))],
                &[],
            );
        }
        let mut board = Board::new();
        board.push(layer);
        board
    }

    /// A part with one pin at `(x, y)`.
    fn part_with_pin(reference: &str, x: i64, y: i64) -> Component {
        let position = Point::new(Nm::new(x), Nm::new(y));
        let mut part = Component::new(reference, "", "", LayerSide::Top, position, Deg::ZERO);
        part.pins.push(ComponentPin::new("1", position));
        part
    }

    #[test]
    fn a_part_outline_is_the_box_of_its_pads() {
        // A pin is a point at the centre of its pad; the frame drawn from the
        // points alone was a sliver through a two-pad part.
        use etcharion_model::{Aperture, ApertureShape, Board, CornerStyle, Mirror, ObjectKind};

        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Rectangle {
                    width: Nm::new(2_000_000),
                    height: Nm::new(1_000_000),
                    rotation: Deg::ZERO,
                    corner: CornerStyle::Square,
                    mirror: Mirror::None,
                    corner_size: Nm::ZERO,
                },
            },
        );
        for y in [1_000_000, 3_000_000] {
            layer.add_object(
                ObjectKind::Flash,
                10,
                Nm::ZERO,
                &[Point::new(Nm::new(10_000_000), Nm::new(y))],
                &[],
            );
        }
        let mut board = Board::new();
        board.push(layer);
        let mut part = Component::new(
            "R1",
            "",
            "",
            LayerSide::Top,
            Point::new(Nm::new(10_000_000), Nm::new(1_000_000)),
            Deg::ZERO,
        );
        for y in [1_000_000, 3_000_000] {
            part.pins.push(ComponentPin::new(
                "1",
                Point::new(Nm::new(10_000_000), Nm::new(y)),
            ));
        }
        board.components.push(part);

        attach_pad_boxes(&mut board);
        assert_eq!(
            board.components[0].properties["outline"],
            "9000000,500000,11000000,3500000"
        );
    }

    #[test]
    fn a_pad_half_a_millimetre_from_the_pin_never_joins_the_outline() {
        // A 0.45 mm hole pad sits a fraction of a millimetre from a real pin;
        // only the pad centred on the pin may frame the part.
        let mut board = board_with_flashes(&[
            (10_000_000, 10_000_000, 1_270_000, 1_800_000),
            (10_500_000, 10_000_000, 450_000, 450_000),
        ]);
        board
            .components
            .push(part_with_pin("J1", 10_000_000, 10_000_000));
        attach_pad_boxes(&mut board);
        assert_eq!(
            board.components[0].properties["outline"],
            "9365000,9100000,10635000,10900000"
        );
    }

    #[test]
    fn the_pad_centred_on_the_pin_beats_a_smaller_pad_that_contains_it() {
        // 6C2, 8C2 and 4H1 of a real job: the flash sat one nanometre from its
        // pin, in the next micrometre bucket, so the lookup missed it and a
        // 0.45 mm neighbour that contained the pin won - one pad and the gap.
        let mut board = board_with_flashes(&[
            (9_999_999, 9_999_999, 1_270_000, 1_800_000),
            (10_200_000, 10_000_000, 450_000, 450_000),
        ]);
        board
            .components
            .push(part_with_pin("R6", 10_000_000, 10_000_000));
        attach_pad_boxes(&mut board);
        assert_eq!(
            board.components[0].properties["outline"],
            "9364999,9099999,10634999,10899999"
        );
    }

    #[test]
    fn a_surface_pad_becomes_the_outline_of_a_part_with_no_flash() {
        // An inductor's pads are surfaces, so the reader makes regions and no
        // flash sits at the pin; the frame was then the pin box plus a margin.
        let mut board = board_around_region(2_000_000, 1_000_000);
        attach_pad_boxes(&mut board);
        assert_eq!(
            board.components[0].properties["outline"],
            "9000000,0,11000000,1000000"
        );
    }

    #[test]
    fn a_pour_is_too_large_to_be_a_pad() {
        // Thirty millimetres across is a plane, not a pad; taking it would give
        // the part the outline of the copper it sits in.
        let mut board = board_around_region(30_000_000, 30_000_000);
        attach_pad_boxes(&mut board);
        assert!(!board.components[0].properties.contains_key("outline"));
    }

    #[test]
    fn a_bottom_component_file_puts_its_parts_on_the_bottom() {
        // The record's fifth field is the mirror flag, not the side; the CAD
        // export writes `180 N` for a bottom part, and reading the side from it
        // put all 147 bottom parts of a real job on the top.
        let text = "UNITS=MM\n\
CMP 25 150.37500024 180.49999968 180 N DD5 empty_part_name\n";
        let nets = std::collections::BTreeMap::new();
        let components = parse_components(text, LayerSide::Bottom, &nets);
        assert_eq!(components.len(), 1);
        assert_eq!(components[0].side, LayerSide::Bottom);
        assert_eq!(components[0].reference, "DD5");
    }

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
    fn a_surface_becomes_a_region_and_its_islands_become_holes() {
        let text = "UNITS=MM\n\
S P 0\n\
OB 0.0 0.0 I\n\
OS 1.0 0.0\n\
OS 1.0 1.0\n\
OS 0.0 1.0\n\
OE\n\
OB 0.2 0.2 I\n\
OS 0.4 0.2\n\
OS 0.4 0.4\n\
OS 0.2 0.4\n\
OE\n\
SE\n";
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        let stats = features::parse_features_with_font(text, &mut layer, None);

        assert_eq!(stats.surfaces, 1);
        assert_eq!(layer.objects.len(), 1);
        let object = &layer.objects[0];
        assert_eq!(object.kind, etcharion_model::ObjectKind::Region);
        assert_eq!(layer.object_points(object).len(), 4);
        assert_eq!(layer.object_holes(object).count(), 1, "the second island");
    }

    #[test]
    fn an_inch_surface_keeps_the_file_units() {
        // The pour reader had its own millimetre factor while every other
        // feature read `UNITS=`; an inch job came out 25.4 times too small.
        let text = "UNITS=INCH\n\
S P 0\n\
OB 0.0 0.0 I\n\
OS 0.1 0.0\n\
OS 0.1 0.1\n\
OS 0.0 0.1\n\
OE\n\
SE\n";
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        let stats = features::parse_features_with_font(text, &mut layer, None);
        assert_eq!(stats.surfaces, 1);
        let object = &layer.objects[0];
        let points = layer.object_points(object);
        // 0.1 inch is 2.54 mm, i.e. 2 540 000 nanometres.
        assert_eq!(points[1].x.get(), 2_540_000);
        assert_eq!(points[2].x.get(), 2_540_000);
        assert_eq!(points[2].y.get(), 2_540_000);
    }

    #[test]
    fn a_miscellaneous_layer_belongs_to_the_job() {
        let text = "STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=MISC\n    TYPE=DOCUMENT\n    NAME=EDGE.CUTS\n    POLARITY=POSITIVE\n}\n";
        let (_, layers) = parse_matrix(text);
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].name, "EDGE.CUTS");
        assert_eq!(layers[0].kind, LayerKind::Mechanical);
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
        let stats = features::parse_features_with_font(text, &mut layer, None);

        assert_eq!(stats.pads, 1);
        assert_eq!(stats.lines, 1);
        assert_eq!(layer.objects.len(), 2);
        assert_eq!(layer.apertures.len(), 1);
        let point = layer.object_points(&layer.objects[0])[0];
        assert_eq!(point, Point::new(Nm::new(10_000_000), Nm::new(20_000_000)));
    }

    #[test]
    fn unknown_symbols_are_counted_not_guessed() {
        let text = "UNITS=MM\n$0 trap900.0x500.0x100.0\nP 0 0 0 P 0 8 0.0\n";
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        let stats = features::parse_features_with_font(text, &mut layer, None);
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
}
