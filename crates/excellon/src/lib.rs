//! Excellon drill and mill parsing.
//!
//! A drill file becomes a [`Layer`] of kind `Drill`: one circle aperture per
//! tool, one flash per hit, one capsule per slot. That is enough for the viewer
//! and for a DFM that measures holes; the richer drill model (plating, tool
//! tables, mill paths) arrives with the project format.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod writer;

pub use writer::excellon_text;

use std::collections::BTreeMap;

use etcharion_model::{
    Aperture, ApertureShape, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
};
use thiserror::Error;

/// Nanometres in one millimetre.
const NM_PER_MM: i64 = 1_000_000;
/// Nanometres in one inch.
const NM_PER_INCH: i64 = 25_400_000;

/// Counters for one parsed drill file.
#[derive(Clone, Copy, Debug, Default)]
pub struct DrillStats {
    /// Drill hits.
    pub hits: usize,
    /// Slots and milled segments.
    pub slots: usize,
    /// Tool definitions.
    pub tools: usize,
}

/// A parsed drill layer.
#[derive(Debug)]
pub struct Parsed {
    /// The layer, with one circle aperture per tool.
    pub layer: Layer,
    /// Counters.
    pub stats: DrillStats,
}

/// A failure while reading a drill file.
#[derive(Debug, Error)]
pub enum ExcellonError {
    /// The input had no bytes.
    #[error("`{0}` is empty")]
    Empty(String),
    /// No units were declared before the first coordinate.
    #[error("`{0}` declares no units before its first coordinate")]
    NoUnits(String),
}

/// Reports whether a file name looks like an Excellon drill or mill file.
///
/// Milling shares the dialect: the same header, tools and coordinates, with
/// `G00`/`M15`/`G01`/`M16` routing the tool instead of stabbing it.
#[must_use]
pub fn is_excellon(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    match lower.rsplit_once('.').map(|(_, extension)| extension) {
        Some("drl" | "xln" | "nc" | "ncd" | "tap" | "drd" | "mill" | "rout") => true,
        _ => (lower.contains("drill") || lower.contains("mill")) && !lower.ends_with(".gbr"),
    }
}

/// Parses one Excellon file into a drill layer.
///
/// # Errors
///
/// Returns [`ExcellonError::Empty`] for an empty input and
/// [`ExcellonError::NoUnits`] when a coordinate appears before any unit
/// declaration.
pub fn parse(name: &str, bytes: &[u8]) -> Result<Parsed, ExcellonError> {
    if bytes.is_empty() {
        return Err(ExcellonError::Empty(name.to_owned()));
    }

    let text = String::from_utf8_lossy(bytes);
    let mut header = Header {
        scale: NM_PER_MM,
        decimals: 3,
        declared: false,
    };

    let mut tools: BTreeMap<u32, Nm> = BTreeMap::new();
    let mut current_tool = 0u32;
    let mut routing = false;
    let mut route_from: Option<Point> = None;
    let mut layer = Layer::new(name, LayerKind::Drill, LayerSide::None);
    let mut stats = DrillStats::default();
    let mut in_header = true;
    let mut tool_diameter = Nm::ZERO;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }

        if in_header {
            if header_line(line, &mut tools, &mut header) {
                in_header = false;
            }
            continue;
        }

        if line.starts_with('M') && !line.starts_with("M15") && !line.starts_with("M16") {
            if line.starts_with("M30") || line.starts_with("M00") {
                break;
            }
            unit_change(line, &mut header);
            continue;
        }

        if let Some(rest) = line.strip_prefix('T') {
            if let Ok(code) = rest.trim().parse::<u32>() {
                current_tool = code;
                tool_diameter = tools.get(&code).copied().unwrap_or(Nm::ZERO);
            }
            continue;
        }

        // Routed slots: `G00` positions the tool, `M15` lowers it, `G01` drags
        // it, `M16` lifts it. Ignoring the routing state turns one slot into a
        // hit at each end, which is what this parser did before.
        if line.starts_with("M15") {
            // The tool is already at the start of the slot: `G00` moved it there
            // before the tool went down, so the position is kept.
            routing = true;
            continue;
        }
        if line.starts_with("M16") {
            routing = false;
            route_from = None;
            continue;
        }
        if line.starts_with("G00") {
            // A rapid move: it changes where the tool is, not what it cuts.
            route_from = parse_xy(line, header.scale, header.decimals);
            continue;
        }
        if routing && line.starts_with("G01") {
            let Some(point) = parse_xy(line, header.scale, header.decimals) else {
                continue;
            };
            if current_tool == 0 || tool_diameter == Nm::ZERO {
                continue;
            }
            let start = route_from.unwrap_or(point);
            push_slot(
                &mut layer,
                current_tool,
                tool_diameter,
                start,
                point,
                &mut stats,
            );
            route_from = Some(point);
            continue;
        }

        let Some((first, second)) = split_slot(line) else {
            // A plain coordinate line.
            let Some(point) = parse_xy(line, header.scale, header.decimals) else {
                continue;
            };
            if !header.declared {
                return Err(ExcellonError::NoUnits(name.to_owned()));
            }
            if current_tool == 0 || tool_diameter == Nm::ZERO {
                continue;
            }
            push_hit(&mut layer, current_tool, tool_diameter, point, &mut stats);
            route_from = Some(point);
            continue;
        };

        // `X..Y..G85X..Y..` is a slot from the first point to the second.
        let Some(start) = parse_xy(first, header.scale, header.decimals) else {
            continue;
        };
        let Some(end) = parse_xy(second, header.scale, header.decimals) else {
            continue;
        };
        if current_tool == 0 || tool_diameter == Nm::ZERO {
            continue;
        }
        push_slot(
            &mut layer,
            current_tool,
            tool_diameter,
            start,
            end,
            &mut stats,
        );
    }

    stats.tools = layer.apertures.len();
    Ok(Parsed { layer, stats })
}

/// Unit declaration and zero-suppression state read from the header.
struct Header {
    scale: i64,
    decimals: u32,
    declared: bool,
}

/// Reads one header line; returns true when the header ended.
fn header_line(line: &str, tools: &mut BTreeMap<u32, Nm>, header: &mut Header) -> bool {
    if line == "%" || line.starts_with("M95") {
        return true;
    }
    if line.starts_with("METRIC") || line.starts_with("M71") {
        header.scale = NM_PER_MM;
        header.decimals = 3;
        header.declared = true;
        return false;
    }
    if line.starts_with("INCH") || line.starts_with("M72") {
        header.scale = NM_PER_INCH;
        header.decimals = 4;
        header.declared = true;
        return false;
    }
    if let Some(rest) = line.strip_prefix('T')
        && let Some((code, body)) = split_tool(rest)
    {
        tools.insert(code, body);
    }
    false
}

/// Applies an in-body unit change (`M71` metric, `M72` inch).
fn unit_change(line: &str, header: &mut Header) {
    if line.starts_with("M71") {
        header.scale = NM_PER_MM;
        header.decimals = 3;
        header.declared = true;
    } else if line.starts_with("M72") {
        header.scale = NM_PER_INCH;
        header.decimals = 4;
        header.declared = true;
    }
}

/// Registers the tool's aperture and adds one hit.
fn push_hit(layer: &mut Layer, tool: u32, diameter: Nm, point: Point, stats: &mut DrillStats) {
    layer.apertures.entry(tool).or_insert(Aperture {
        code: tool,
        shape: ApertureShape::Circle { diameter },
    });
    layer.add_object_with_polarity(ObjectKind::Flash, tool, Nm::ZERO, &[point], &[], false);
    stats.hits += 1;
}

/// Registers the tool's aperture and adds one slot.
fn push_slot(
    layer: &mut Layer,
    tool: u32,
    diameter: Nm,
    start: Point,
    end: Point,
    stats: &mut DrillStats,
) {
    layer.apertures.entry(tool).or_insert(Aperture {
        code: tool,
        shape: ApertureShape::Circle { diameter },
    });
    layer.add_object_with_polarity(ObjectKind::Trace, tool, diameter, &[start, end], &[], false);
    stats.slots += 1;
}

/// Splits `1C0.300` into a tool code and its diameter.
fn split_tool(rest: &str) -> Option<(u32, Nm)> {
    let (code, body) = rest.split_once('C')?;
    let code = code.trim().parse().ok()?;
    let diameter = body
        .split(['F', 'S', 'H'])
        .next()?
        .trim()
        .parse::<f64>()
        .ok()?;
    Some((code, mm_to_nm(diameter)))
}

/// Splits a slot line into its two coordinate pairs.
fn split_slot(line: &str) -> Option<(&str, &str)> {
    let (first, second) = line.split_once("G85")?;
    if first.is_empty() || second.is_empty() {
        return None;
    }
    Some((first, second))
}

fn parse_xy(text: &str, scale: i64, decimals: u32) -> Option<Point> {
    // X and Y are read where they appear, not as the range between them: a
    // file that writes `Y..X..` made `&text[x..y]` a backwards slice and
    // panicked. The field ends at the first byte that cannot belong to a
    // number, which also handles `X1.0Y2.0G85`.
    let x_at = text.find('X')?;
    let y_at = text.find('Y')?;
    let x_raw = coordinate_field(&text[x_at + 1..]);
    let y_raw = coordinate_field(&text[y_at + 1..]);

    Some(Point::new(
        coordinate(x_raw, scale, decimals)?,
        coordinate(y_raw, scale, decimals)?,
    ))
}

/// The number at the start of `text`, or an empty slice.
fn coordinate_field(text: &str) -> &str {
    let end = text
        .find(|character: char| {
            !(character.is_ascii_digit()
                || character == '.'
                || character == '-'
                || character == '+')
        })
        .unwrap_or(text.len());
    &text[..end]
}

fn coordinate(raw: &str, scale: i64, decimals: u32) -> Option<Nm> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.contains('.') {
        let value: f64 = raw.parse().ok()?;
        let scaled = value * scale as f64;
        return Some(Nm::new(if scaled >= 0.0 {
            (scaled + 0.5) as i64
        } else {
            (scaled - 0.5) as i64
        }));
    }

    // Integer coordinates are zero-suppressed against the declared format.
    let negative = raw.starts_with('-');
    let digits = raw.trim_start_matches(['-', '+']);
    let value: i128 = digits.parse().ok()?;
    let value = if negative { -value } else { value };
    let denominator = 10i128.pow(decimals);
    let numerator = value * i128::from(scale);
    let rounded = if numerator >= 0 {
        (numerator + denominator / 2) / denominator
    } else {
        (numerator - denominator / 2) / denominator
    };
    i64::try_from(rounded).ok().map(Nm::new)
}

fn mm_to_nm(mm: f64) -> Nm {
    let scaled = mm * NM_PER_MM as f64;
    Nm::new(if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "M48\n\
; comment\n\
FMAT,2\n\
METRIC\n\
T1C0.800\n\
T2C3.200\n\
%\n\
G90\n\
G05\n\
T1\n\
X10.0Y5.0\n\
X12.5Y5.0\n\
T2\n\
X20.0Y20.0\n\
X21.0Y20.0G85X23.0Y20.0\n\
M30\n";

    #[test]
    fn coordinates_may_be_written_y_first() {
        // Found by `cargo fuzz run excellon`: the old reader sliced from X to
        // Y, which panics when Y comes first.
        let text = "M48\nMETRIC,TZ\nT1C1.000\n%\nT1\nY1.0X2.0\nM30\n";
        let parsed = parse("y-first.drl", text.as_bytes()).expect("parsed");
        assert_eq!(parsed.stats.hits, 1);
        let points = parsed.layer.object_points(&parsed.layer.objects[0]);
        assert_eq!(
            points[0],
            Point::new(Nm::new(2_000_000), Nm::new(1_000_000))
        );
    }

    #[test]
    fn a_mill_file_is_excellon_too() {
        assert!(is_excellon("board.mill"));
        assert!(is_excellon("board.rout"));
        assert!(is_excellon("outline-mill.txt"));
        assert!(!is_excellon("board.gbr"));
    }

    #[test]
    fn hits_and_slots_are_parsed() {
        let parsed = parse("board.drl", SAMPLE.as_bytes()).unwrap();
        assert_eq!(parsed.stats.hits, 3);
        assert_eq!(parsed.stats.slots, 1);
        assert_eq!(parsed.stats.tools, 2);
        assert_eq!(parsed.layer.kind(), LayerKind::Drill);
        assert_eq!(parsed.layer.len(), 4);
    }

    #[test]
    fn tool_diameters_become_circle_apertures() {
        let parsed = parse("board.drl", SAMPLE.as_bytes()).unwrap();
        let aperture = parsed.layer.apertures.get(&1).unwrap();
        match aperture.shape {
            ApertureShape::Circle { diameter } => assert_eq!(diameter.get(), 800_000),
            ref other => panic!("expected a circle, got {other:?}"),
        }
    }

    #[test]
    fn a_routed_slot_is_one_object_not_two_hits() {
        // G00 positions, M15 lowers, G01 drags, M16 lifts: one capsule.
        let text = "M48\nMETRIC,TZ\nT1C1.000\n%\nT1\nG00X10.0Y10.0\nM15\nG01X15.0Y10.0\nM16\nM30\n";
        let parsed = parse("slot", text.as_bytes()).expect("parsed");
        assert_eq!(parsed.stats.slots, 1);
        assert_eq!(parsed.stats.hits, 0);
        assert_eq!(parsed.layer.objects.len(), 1);
        let object = &parsed.layer.objects[0];
        assert_eq!(object.kind, ObjectKind::Trace);
        assert_eq!(object.width.get(), 1_000_000);
        let points = parsed.layer.object_points(object);
        assert_eq!(points.len(), 2);
        assert_eq!(points[1].x.get() - points[0].x.get(), 5_000_000);
    }

    #[test]
    fn slots_use_the_tool_as_stroke_width() {
        let parsed = parse("board.drl", SAMPLE.as_bytes()).unwrap();
        let slot = parsed
            .layer
            .objects
            .iter()
            .find(|object| object.kind == ObjectKind::Trace)
            .unwrap();
        assert_eq!(slot.width.get(), 3_200_000);
        assert_eq!(parsed.layer.object_points(slot).len(), 2);
    }

    #[test]
    fn integer_coordinates_respect_the_declared_format() {
        let sample = "M48\nMETRIC\nT1C0.5\n%\nT1\nX1000Y2500\nM30\n";
        let parsed = parse("b.drl", sample.as_bytes()).unwrap();
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(point.x.get(), 1_000_000);
        assert_eq!(point.y.get(), 2_500_000);
    }

    #[test]
    fn without_units_a_coordinate_is_an_error() {
        let sample = "M48\nT1C0.5\n%\nT1\nX1.0Y2.0\n";
        assert!(matches!(
            parse("b.drl", sample.as_bytes()),
            Err(ExcellonError::NoUnits(_))
        ));
    }

    #[test]
    fn drill_names_are_recognised() {
        assert!(is_excellon("board.drl"));
        assert!(is_excellon("board-PTH.xln"));
        assert!(is_excellon("board-drill.txt"));
        assert!(!is_excellon("board.gbr"));
    }
}
