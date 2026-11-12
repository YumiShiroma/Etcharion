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
    Aperture, ApertureShape, DrillKind, DrillTool, HoleKind, Layer, LayerKind, LayerSide, Nm,
    ObjectKind, Plating, Point,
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
        width: None,
        trailing: false,
        declared: false,
    };

    let mut tools: BTreeMap<u32, Nm> = BTreeMap::new();
    let mut tool_info: BTreeMap<u32, DrillTool> = BTreeMap::new();
    let file_kind = file_drill_kind(name);
    let mut pending_tool = DrillTool {
        kind: file_kind,
        ..DrillTool::default()
    };
    let mut default_plating = Plating::Unknown;
    let mut lines = text.lines();
    parse_header(
        &mut lines,
        &mut header,
        &mut tools,
        &mut tool_info,
        &mut pending_tool,
        &mut default_plating,
    );

    let mut current_tool = 0u32;
    let mut last = Point::new(Nm::ZERO, Nm::ZERO); // one axis may be repeated
    let mut routing = false;
    let mut route_from: Option<Point> = None;
    let mut layer = Layer::new(name, LayerKind::Drill, LayerSide::None);
    let mut stats = DrillStats::default();
    let mut tool_diameter = Nm::ZERO;

    for raw in lines {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') {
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

        if routing_line(
            line,
            &mut routing,
            &mut route_from,
            current_tool,
            tool_diameter,
            &mut layer,
            &mut stats,
            &header,
        ) {
            continue;
        }

        if repeat_line(
            line,
            current_tool,
            tool_diameter,
            last,
            &mut layer,
            &mut stats,
        ) {
            continue;
        }

        let Some((first, second)) = split_slot(line) else {
            let Some(point) = parse_xy(line, &header, last) else {
                continue;
            };
            last = point;
            if !header.declared {
                return Err(ExcellonError::NoUnits(name.to_owned()));
            }
            if current_tool != 0 && tool_diameter != Nm::ZERO {
                push_hit(&mut layer, current_tool, tool_diameter, point, &mut stats);
                route_from = Some(point);
            }
            continue;
        };

        // `X..Y..G85X..Y..` is a slot from the first point to the second.
        if let Some(end) = slot_line(
            first,
            second,
            &header,
            last,
            current_tool,
            tool_diameter,
            &mut layer,
            &mut stats,
        ) {
            last = end;
        }
    }

    stats.tools = layer.apertures.len();
    finish_tools(&mut layer, tool_info, default_plating, file_kind);
    Ok(Parsed { layer, stats })
}

/// Handles one routed-slot line; true when the line was consumed.
///
/// `G00` positions the tool, `M15` lowers it, `G01` drags it and `M16` lifts
/// it. Ignoring the routing state would turn one slot into a hit at each end.
#[allow(clippy::too_many_arguments)]
fn routing_line(
    line: &str,
    routing: &mut bool,
    route_from: &mut Option<Point>,
    current_tool: u32,
    tool_diameter: Nm,
    layer: &mut Layer,
    stats: &mut DrillStats,
    header: &Header,
) -> bool {
    if line.starts_with("M15") {
        // The tool is already at the start of the slot: `G00` moved it there
        // before the tool went down, so the position is kept.
        *routing = true;
        return true;
    }
    if line.starts_with("M16") {
        *routing = false;
        *route_from = None;
        return true;
    }
    if line.starts_with("G00") {
        // A rapid move: it changes where the tool is, not what it cuts.
        *route_from = parse_xy(
            line,
            header,
            route_from.unwrap_or(Point::new(Nm::ZERO, Nm::ZERO)),
        );
        return true;
    }
    if *routing && (line.starts_with("G02") || line.starts_with("G03")) {
        // A routed arc: the tool stays down and follows a circle whose centre
        // is `I`/`J` away from where the arc starts. `G02` turns clockwise.
        let Some(point) = parse_xy(
            line,
            header,
            route_from.unwrap_or(Point::new(Nm::ZERO, Nm::ZERO)),
        ) else {
            return true;
        };
        let Some(start) = *route_from else {
            *route_from = Some(point);
            return true;
        };
        if current_tool == 0 || tool_diameter == Nm::ZERO {
            *route_from = Some(point);
            return true;
        }
        let offset = |letter: char| {
            line.find(letter)
                .and_then(|at| coordinate(coordinate_field(&line[at + 1..]), header))
        };
        let centre = Point::new(
            Nm::new(start.x.get() + offset('I').unwrap_or(Nm::ZERO).get()),
            Nm::new(start.y.get() + offset('J').unwrap_or(Nm::ZERO).get()),
        );
        let points =
            etcharion_model::arc_geometry::sample(centre, start, point, line.starts_with("G02"));
        for pair in points.windows(2) {
            push_slot(layer, current_tool, tool_diameter, pair[0], pair[1], stats);
        }
        *route_from = Some(point);
        return true;
    }
    if *routing && line.starts_with("G01") {
        let Some(point) = parse_xy(
            line,
            header,
            route_from.unwrap_or(Point::new(Nm::ZERO, Nm::ZERO)),
        ) else {
            return true;
        };
        if current_tool == 0 || tool_diameter == Nm::ZERO {
            return true;
        }
        let start = route_from.unwrap_or(point);
        push_slot(layer, current_tool, tool_diameter, start, point, stats);
        *route_from = Some(point);
        return true;
    }
    false
}

/// A slot from one point to another; the end point is the new position.
#[allow(clippy::too_many_arguments)]
fn slot_line(
    first: &str,
    second: &str,
    header: &Header,
    last: Point,
    tool: u32,
    diameter: Nm,
    layer: &mut Layer,
    stats: &mut DrillStats,
) -> Option<Point> {
    let start = parse_xy(first, header, last)?;
    let end = parse_xy(second, header, start)?;
    if tool != 0 && diameter != Nm::ZERO {
        push_slot(layer, tool, diameter, start, end, stats);
    }
    Some(end)
}

/// `R#` repeats the last hit, which is how a file writes a row of evenly spaced
/// holes without stating each one.
fn repeat_line(
    line: &str,
    tool: u32,
    diameter: Nm,
    at: Point,
    layer: &mut Layer,
    stats: &mut DrillStats,
) -> bool {
    let Some(count) = line.strip_prefix('R').filter(|rest| {
        !rest.is_empty() && rest.chars().all(|character| character.is_ascii_digit())
    }) else {
        return false;
    };
    // A stray number must not fill memory.
    let count = count.parse::<usize>().unwrap_or(2).min(1024);
    if tool != 0 && diameter != Nm::ZERO {
        for _ in 0..count {
            push_hit(layer, tool, diameter, at, stats);
        }
    }
    true
}

/// Reads the header lines up to the `%`/`M95` terminator.
fn parse_header(
    lines: &mut std::str::Lines<'_>,
    header: &mut Header,
    tools: &mut BTreeMap<u32, Nm>,
    tool_info: &mut BTreeMap<u32, DrillTool>,
    pending: &mut DrillTool,
    default_plating: &mut Plating,
) {
    for raw in lines.by_ref() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(comment) = line.strip_prefix(';') {
            file_attribute(comment, default_plating);
            tool_attribute(comment, pending);
            header_comment(comment, header);
            section_plating(comment, default_plating);
            continue;
        }
        if header_line(line, tools, tool_info, pending, *default_plating, header) {
            return;
        }
    }
}

/// Copies the tool metadata onto the layer and fills the tools the file did
/// not annotate with the file-wide plating hint.
fn finish_tools(
    layer: &mut Layer,
    tool_info: BTreeMap<u32, DrillTool>,
    default_plating: Plating,
    file_kind: DrillKind,
) {
    layer.drill_tools = tool_info;
    for code in layer.apertures.keys().copied().collect::<Vec<_>>() {
        layer.drill_tools.entry(code).or_insert(DrillTool {
            plating: default_plating,
            kind: file_kind,
            hole: HoleKind::Unknown,
        });
    }
}

/// Unit declaration and zero-suppression state read from the header.
struct Header {
    scale: i64,
    decimals: u32,
    /// Total integer digits from `;FILE_FORMAT=a:b`, when the file states it.
    width: Option<u32>,
    /// `LZ`: leading zeros are written, so the missing ones are trailing.
    trailing: bool,
    declared: bool,
}

/// Reads one header line; returns true when the header ended.
fn header_line(
    line: &str,
    tools: &mut BTreeMap<u32, Nm>,
    tool_info: &mut BTreeMap<u32, DrillTool>,
    pending: &mut DrillTool,
    default_plating: Plating,
    header: &mut Header,
) -> bool {
    if line == "%" || line.starts_with("M95") {
        return true;
    }
    if line.starts_with("METRIC") || line.starts_with("M71") {
        header.scale = NM_PER_MM;
        if header.width.is_none() {
            header.decimals = 3;
        }
        header.trailing = suppression_suffix(line, "LZ");
        header.declared = true;
        return false;
    }
    if line.starts_with("INCH") || line.starts_with("M72") {
        header.scale = NM_PER_INCH;
        if header.width.is_none() {
            header.decimals = 4;
        }
        header.trailing = suppression_suffix(line, "LZ");
        header.declared = true;
        return false;
    }
    if let Some(rest) = line.strip_prefix('T')
        && let Some((code, body)) = split_tool(rest)
    {
        tools.insert(code, body);
        let kind = pending.kind;
        let mut info = *pending;
        if info.plating == Plating::Unknown {
            info.plating = default_plating;
        }
        tool_info.insert(code, info);
        *pending = DrillTool {
            kind,
            ..DrillTool::default()
        };
    }
    false
}

/// Whether the file is a routed mill rather than a drill file.
fn file_drill_kind(name: &str) -> DrillKind {
    let lower = name.to_ascii_lowercase();
    // The path may contain a folder called `mill`; only the file itself says
    // what the tool does.
    let file = lower.rsplit(['/', '\\']).next().unwrap_or(&lower);
    let extension = file.rsplit_once('.').map_or("", |(_, extension)| extension);
    if matches!(extension, "mill" | "rout") || file.contains("mill") || file.contains("rout") {
        DrillKind::Mill
    } else {
        DrillKind::Drill
    }
}

/// Reads `;FILE_FORMAT=4:3`: integer digits and decimals.
fn header_comment(comment: &str, header: &mut Header) {
    let Some(rest) = comment.trim().strip_prefix("FILE_FORMAT=") else {
        return;
    };
    let Some((integer, decimal)) = rest.split_once(':') else {
        return;
    };
    if let (Ok(integer), Ok(decimal)) =
        (integer.trim().parse::<u32>(), decimal.trim().parse::<u32>())
    {
        header.width = Some(integer + decimal);
        header.decimals = decimal;
    }
}

/// Whether the unit line carries the given zero-suppression suffix.
fn suppression_suffix(line: &str, code: &str) -> bool {
    line.split(',')
        .skip(1)
        .any(|part| part.trim().eq_ignore_ascii_case(code))
}

/// Reads `;TYPE=PLATED` / `;TYPE=NON_PLATED`, which Altium writes per section.
fn section_plating(comment: &str, default: &mut Plating) {
    let upper = comment.to_ascii_uppercase();
    let Some(kind) = upper.split_once("TYPE=").map(|(_, rest)| rest.trim()) else {
        return;
    };
    if kind.starts_with("NON_PLATED") || kind.starts_with("NPTH") {
        *default = Plating::NonPlated;
    } else if kind.starts_with("PLATED") || kind.starts_with("PTH") {
        *default = Plating::Plated;
    }
}

/// Whether bytes look like an Excellon file by their header.
#[must_use]
pub fn looks_like_excellon(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    head.lines()
        .take(20)
        .any(|line| line.trim() == "M48" || line.trim().starts_with("M95"))
}

/// Reads `TF.FileFunction` for a file-wide plating hint.
fn file_attribute(comment: &str, default: &mut Plating) {
    if !comment.contains("TF.FileFunction") {
        return;
    }
    if comment.contains("MixedPlating") {
        *default = Plating::Unknown;
    } else if comment.contains("NonPlated") || comment.contains("NPTH") {
        *default = Plating::NonPlated;
    } else if comment.contains("Plated") || comment.contains("PTH") {
        *default = Plating::Plated;
    }
}

/// Reads `TA.AperFunction`: plating and the hole class of the next tool.
fn tool_attribute(comment: &str, tool: &mut DrillTool) {
    if !comment.contains("TA.AperFunction") {
        return;
    }
    for token in comment.split(',') {
        match token.trim() {
            "Plated" => tool.plating = Plating::Plated,
            "NonPlated" => tool.plating = Plating::NonPlated,
            "PTH" if tool.plating == Plating::Unknown => tool.plating = Plating::Plated,
            "NPTH" if tool.plating == Plating::Unknown => tool.plating = Plating::NonPlated,
            "ViaDrill" => tool.hole = HoleKind::Via,
            "ComponentDrill" => tool.hole = HoleKind::Component,
            "ThroughDrill" => tool.hole = HoleKind::Through,
            _ => {}
        }
    }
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
    // Altium writes `T1F00S00C0.300`: feed, speed and diameter in one line.
    // The code is the leading number and the diameter follows the first `C`
    // after it, so `F00S00` cannot be mistaken for the code.
    let rest = rest.trim();
    let code_end = rest.find(|character: char| !character.is_ascii_digit())?;
    let code = rest[..code_end].parse().ok()?;
    let body = rest[code_end..].split_once('C')?.1;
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

fn parse_xy(text: &str, header: &Header, previous: Point) -> Option<Point> {
    // X and Y are read where they appear, not as the range between them: a
    // file that writes `Y..X..` made `&text[x..y]` a backwards slice and
    // panicked. The field ends at the first byte that cannot belong to a
    // number, which also handles `X1.0Y2.0G85`.
    let x_at = text.find('X');
    let y_at = text.find('Y');
    if x_at.is_none() && y_at.is_none() {
        return None;
    }
    let x = x_at.and_then(|at| coordinate(coordinate_field(&text[at + 1..]), header));
    let y = y_at.and_then(|at| coordinate(coordinate_field(&text[at + 1..]), header));
    Some(Point::new(x.unwrap_or(previous.x), y.unwrap_or(previous.y)))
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

fn coordinate(raw: &str, header: &Header) -> Option<Nm> {
    let (scale, decimals) = (header.scale, header.decimals);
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

    // Integer coordinates are zero-suppressed against the declared format: the
    // file states the total width, and `LZ`/`TZ` says which end lost the zeros.
    let negative = raw.starts_with('-');
    let digits = raw.trim_start_matches(['-', '+']);
    let mut padded = digits.to_owned();
    if let Some(width) = header.width {
        let width = width as usize;
        if padded.len() < width {
            let zeros = "0".repeat(width - padded.len());
            if header.trailing {
                padded.push_str(&zeros);
            } else {
                padded.insert_str(0, &zeros);
            }
        }
    }
    let value: i128 = padded.parse().ok()?;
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
    fn a_routed_arc_is_stroked_as_a_curve() {
        // The tool goes down at (1,0), follows a quarter circle to (0,1) and
        // lifts: the slot is the curve, not the straight chord.
        let text = "M48\nMETRIC,TZ\nT1C0.500\n%\nT1\n\
G00X1.0Y0.0\nM15\nG03X0.0Y1.0I-1000J0\nM16\nM30\n";
        let parsed = parse("arc.drl", text.as_bytes()).expect("parsed");
        assert!(parsed.stats.slots > 4, "{} slots", parsed.stats.slots);
        let object = &parsed.layer.objects[0];
        let points = parsed.layer.object_points(object);
        assert_eq!(points[0], Point::new(Nm::new(1_000_000), Nm::ZERO));
        let last = parsed.layer.objects.last().map(|object| {
            parsed
                .layer
                .object_points(object)
                .last()
                .copied()
                .unwrap_or(Point::ORIGIN)
        });
        let last = last.unwrap();
        assert!(last.x.get().abs() <= 1000 && (last.y.get() - 1_000_000).abs() <= 1000);
    }

    #[test]
    fn a_repeat_line_adds_the_last_hit_again() {
        let text = "M48\nMETRIC,TZ\nT1C0.500\n%\nT1\nX1.0Y1.0\nR2\nM30\n";
        let parsed = parse("repeat.drl", text.as_bytes()).expect("parsed");
        // The hit itself and two repeats.
        assert_eq!(parsed.stats.hits, 3);
        let points = parsed
            .layer
            .objects
            .iter()
            .map(|object| parsed.layer.object_points(object)[0])
            .collect::<Vec<_>>();
        assert!(points.windows(2).all(|pair| pair[0] == pair[1]));
    }

    #[test]
    fn plating_and_hole_class_come_from_the_tool_attributes() {
        let text = "M48\nMETRIC\n\
; #@! TA.AperFunction,Plated,PTH,ViaDrill\n\
T1C0.400\n\
; #@! TA.AperFunction,NonPlated,NPTH,ComponentDrill\n\
T2C3.200\n\
%\n\
T1\nX1.0Y1.0\nT2\nX10.0Y1.0\nM30\n";
        let parsed = parse("mixed.drl", text.as_bytes()).unwrap();
        let via = parsed.layer.drill_tools.get(&1).copied().unwrap();
        assert_eq!(via.plating, Plating::Plated);
        assert_eq!(via.kind, DrillKind::Drill);
        assert_eq!(via.hole, HoleKind::Via);
        let mounting = parsed.layer.drill_tools.get(&2).copied().unwrap();
        assert_eq!(mounting.plating, Plating::NonPlated);
        assert_eq!(mounting.hole, HoleKind::Component);
    }

    #[test]
    fn a_file_level_plating_hint_fills_the_tools_without_one() {
        let text = "M48\nMETRIC\n\
; #@! TF.FileFunction,NonPlated,1,2,NPTH\n\
T1C3.200\n\
%\n\
T1\nX1.0Y1.0\nM30\n";
        let parsed = parse("holes.drl", text.as_bytes()).unwrap();
        let tool = parsed.layer.drill_tools.get(&1).copied().unwrap();
        assert_eq!(tool.plating, Plating::NonPlated);
    }

    #[test]
    fn a_mill_folder_does_not_turn_a_drill_file_into_a_mill() {
        let text = "M48\nMETRIC\nT1C0.800\n%\nT1\nX1.0Y1.0\nM30\n";
        let parsed = parse("/tmp/mill/board.drl", text.as_bytes()).unwrap();
        let tool = parsed.layer.drill_tools.get(&1).copied().unwrap();
        assert_eq!(tool.kind, DrillKind::Drill);
    }

    #[test]
    fn a_rout_file_marks_its_tools_as_mills() {
        let text = "M48\nMETRIC\nT1C0.800\n%\nT1\nX1.0Y1.0\nM30\n";
        let parsed = parse("outline.rout", text.as_bytes()).unwrap();
        let tool = parsed.layer.drill_tools.get(&1).copied().unwrap();
        assert_eq!(tool.kind, DrillKind::Mill);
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
    fn a_line_with_one_axis_keeps_the_previous_value() {
        // Excellon repeats only the axis that changes; dropping those lines lost
        // 174 of the 686 hits in the Altium fixture.
        let text = "M48\nMETRIC,LZ\nT1C1.000\n%\nT1\nX1.0Y2.0\nX3.0\nY4.0\nM30\n";
        let parsed = parse("modal.txt", text.as_bytes()).expect("parsed");
        assert_eq!(parsed.stats.hits, 3);
        let hits = parsed
            .layer
            .objects
            .iter()
            .map(|object| parsed.layer.object_points(object)[0])
            .collect::<Vec<_>>();
        assert_eq!((hits[1].x.get(), hits[1].y.get()), (3_000_000, 2_000_000));
        assert_eq!((hits[2].x.get(), hits[2].y.get()), (3_000_000, 4_000_000));
    }

    #[test]
    fn an_altium_file_reads_its_compact_coordinates_and_plating() {
        // The shape of Altium's NC Drill output: a stated number format, `LZ`
        // suppression, feed/speed on the tool line, and plating per section.
        let text = "M48\n\
;FILE_FORMAT=4:3\n\
METRIC,LZ\n\
;TYPE=PLATED\n\
T1F00S00C0.300\n\
;TYPE=NON_PLATED\n\
T6F00S00C3.200\n\
%\n\
T01\n\
X006738Y003119\n\
T06\n\
X0079185Y011113\n\
M30\n";
        let parsed = parse("sample.TXT", text.as_bytes()).expect("parsed");
        assert_eq!(parsed.stats.hits, 2);
        let plated = parsed.layer.drill_tools.get(&1).expect("tool 1");
        assert_eq!(plated.plating, Plating::Plated);
        assert_eq!(plated.kind, DrillKind::Drill);
        let non_plated = parsed.layer.drill_tools.get(&6).expect("tool 6");
        assert_eq!(non_plated.plating, Plating::NonPlated);
        let hits = parsed
            .layer
            .objects
            .iter()
            .map(|object| parsed.layer.object_points(object)[0])
            .collect::<Vec<_>>();
        assert_eq!(
            hits[0].x.get(),
            67_380_000,
            "4.3 with trailing zeros removed"
        );
        assert_eq!(hits[0].y.get(), 31_190_000);
        assert_eq!(hits[1].x.get(), 79_185_000);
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
