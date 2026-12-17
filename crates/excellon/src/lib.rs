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

mod reader;

pub use writer::{
    Field, Format, Slots, Units, Zeros, excellon_text, excellon_text_merged, excellon_text_with,
};

use std::collections::BTreeMap;

use etcharion_model::{
    Aperture, ApertureShape, DrillTool, Layer, LayerKind, LayerSide, Nm, ObjectKind, Plating, Point,
};
use reader::{
    Header, coordinate, coordinate_field, file_drill_kind, finish_tools, parse_header, parse_xy,
    split_slot, unit_change,
};
use thiserror::Error;

/// Nanometres in one millimetre.
const NM_PER_MM: i64 = 1_000_000;
/// Nanometres in one inch.
const NM_PER_INCH: i64 = 25_400_000;

/// Most digits each side of a declared `;FILE_FORMAT=` may have.
const MAX_FORMAT_DIGITS: u32 = 9;

/// Most hits one `R#` repeat line may add.
///
/// A drill file writes a row of evenly spaced holes this way; a hundred is a
/// long row and a thousand is already beyond anything a real export states.
pub(crate) const MAX_REPEAT_HITS: u64 = 1_024;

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
    /// The `;FILE_FORMAT=` field names a coordinate width this reader refuses.
    #[error("`{file}` declares the coordinate format `{format}`; each side is at most 9 digits")]
    Format {
        /// File that declared it.
        file: String,
        /// The field as the file wrote it.
        format: String,
    },
    /// A repeat line asks for more hits than the reader accepts.
    #[error("`{file}` asks for {value} repeat hits; the limit is {max}")]
    Limit {
        /// File that asked.
        file: String,
        /// The count the file states.
        value: u64,
        /// Largest accepted count.
        max: u64,
    },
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
    let mut tools: BTreeMap<u32, Nm> = BTreeMap::new();
    let mut tool_info: BTreeMap<u32, DrillTool> = BTreeMap::new();
    let file_kind = file_drill_kind(name);
    let mut pending_tool = DrillTool {
        kind: file_kind,
        ..DrillTool::default()
    };
    let mut default_plating = Plating::Unknown;
    let mut lines = text.lines();
    let mut header = read_header(
        name,
        &mut lines,
        &mut tools,
        &mut tool_info,
        &mut pending_tool,
        &mut default_plating,
    )?;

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
            name,
            line,
            current_tool,
            tool_diameter,
            last,
            &mut layer,
            &mut stats,
        )? {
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

/// Reads the header and refuses a coordinate format above the digit limit.
fn read_header<'a>(
    name: &str,
    lines: &mut std::str::Lines<'a>,
    tools: &mut BTreeMap<u32, Nm>,
    tool_info: &mut BTreeMap<u32, DrillTool>,
    pending: &mut DrillTool,
    default_plating: &mut Plating,
) -> Result<Header, ExcellonError> {
    let mut header = Header {
        scale: NM_PER_MM,
        decimals: 3,
        width: None,
        trailing: false,
        declared: false,
        invalid: None,
    };
    parse_header(
        lines,
        &mut header,
        tools,
        tool_info,
        pending,
        default_plating,
    );
    if let Some(format) = header.invalid.take() {
        return Err(ExcellonError::Format {
            file: name.to_owned(),
            format,
        });
    }
    Ok(header)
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
            Nm::new(
                start
                    .x
                    .get()
                    .saturating_add(offset('I').unwrap_or(Nm::ZERO).get()),
            ),
            Nm::new(
                start
                    .y
                    .get()
                    .saturating_add(offset('J').unwrap_or(Nm::ZERO).get()),
            ),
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
    file: &str,
    line: &str,
    tool: u32,
    diameter: Nm,
    at: Point,
    layer: &mut Layer,
    stats: &mut DrillStats,
) -> Result<bool, ExcellonError> {
    let Some(count) = line.strip_prefix('R').filter(|rest| {
        !rest.is_empty() && rest.chars().all(|character| character.is_ascii_digit())
    }) else {
        return Ok(false);
    };
    // A stray number must not fill memory, and a repeat above the declared
    // maximum is refused rather than quietly clamped.
    let count = count.parse::<u128>().unwrap_or(u128::MAX);
    if count > u128::from(MAX_REPEAT_HITS) {
        return Err(ExcellonError::Limit {
            file: file.to_owned(),
            value: u64::try_from(count).unwrap_or(u64::MAX),
            max: MAX_REPEAT_HITS,
        });
    }
    let count = count as usize;
    if tool != 0 && diameter != Nm::ZERO {
        for _ in 0..count {
            push_hit(layer, tool, diameter, at, stats);
        }
    }
    Ok(true)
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

/// Whether bytes look like an Excellon file by their header.
#[must_use]
pub fn looks_like_excellon(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    head.lines()
        .take(20)
        .any(|line| line.trim() == "M48" || line.trim().starts_with("M95"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{DrillKind, HoleKind};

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
    fn a_repeat_above_the_limit_is_an_error_not_a_clamp() {
        let text = "M48\nMETRIC,TZ\nT1C0.500\n%\nT1\nX1.0Y1.0\nR4294967296\nM30\n";
        let error = parse("repeat.drl", text.as_bytes()).expect_err("refused");
        assert!(
            matches!(error, ExcellonError::Limit { value, max, .. } if value == 4_294_967_296 && max == MAX_REPEAT_HITS),
            "{error}"
        );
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
        let parsed = parse("board-A.TXT", text.as_bytes()).expect("parsed");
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
    fn a_coordinate_format_above_the_digit_limit_is_an_error() {
        // Found by the panic sweep: `1:99` reached `10i128.pow(99)` and the
        // addition of a second huge field overflowed a debug build.
        for format in ["1:99", "4294967295:4294967295", "4000000000:3"] {
            let text = format!("M48\n;FILE_FORMAT={format}\nMETRIC\nT1C1.000\n%\nT1\nX1Y1\nM30\n");
            let error = parse("format.drl", text.as_bytes()).expect_err("refused");
            assert!(
                matches!(error, ExcellonError::Format { .. }),
                "{format}: {error}"
            );
        }
    }

    #[test]
    fn a_coordinate_too_wide_for_the_arithmetic_is_skipped_not_a_panic() {
        // A 39-digit integer still parses as `i128`; multiplying it by the
        // nanometre scale overflowed. The axis is dropped, the file is read.
        let text = "M48\nMETRIC,TZ\nT1C1.000\n%\nT1\n\
X170141183460469231731687303715884105727Y1\nM30\n";
        let parsed = parse("wide.drl", text.as_bytes()).expect("parsed");
        assert_eq!(parsed.stats.hits, 1);
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(point.x, Nm::ZERO, "the unrepresentable axis is the origin");
    }

    #[test]
    fn a_routed_arc_at_the_coordinate_limits_does_not_panic() {
        // The centre is the start plus the I/J offset; both at i64::MAX
        // overflowed when added.
        let text = "M48\nMETRIC,TZ\nT1C0.500\n%\nT1\n\
G00X9223372036854.775807Y0\nM15\nG03X0Y0I-9223372036854.775807J0\nM16\nM30\n";
        let parsed = parse("limit-arc.drl", text.as_bytes()).expect("parsed");
        assert!(parsed.stats.slots > 0);
    }

    #[test]
    fn adversarial_files_return_a_result_and_never_panic() {
        // The fixtures the security queue names, with the reader that owns
        // them: an empty file, a header cut before its terminator, coordinates
        // before any unit declaration, and a coordinate at `i64::MIN`.
        assert!(matches!(
            parse("empty.drl", b""),
            Err(ExcellonError::Empty(_))
        ));

        let truncated = b"M48\nMETRIC\nT1C0.5\n";
        let parsed = parse("truncated.drl", truncated).expect("parsed");
        assert_eq!(parsed.stats.hits, 0, "no body after a cut header");

        // A coordinate with no `METRIC`/`INCH` line is refused by name.
        let unitless = b"M48\n%\nT1\nX1.0Y2.0\nM30\n";
        assert!(matches!(
            parse("wrong-units.drl", unitless),
            Err(ExcellonError::NoUnits(_))
        ));

        // `i64::MIN` is representable and must survive the route and the hit.
        let minimum = "M48\nMETRIC,TZ\nT1C0.500\n%\nT1\n\
X-9223372036854.775808Y0\nM30\n";
        let parsed = parse("minimum.drl", minimum.as_bytes()).expect("parsed");
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(point.x.get(), i64::MIN);
    }

    #[test]
    fn drill_names_are_recognised() {
        assert!(is_excellon("board.drl"));
        assert!(is_excellon("board-PTH.xln"));
        assert!(is_excellon("board-drill.txt"));
        assert!(!is_excellon("board.gbr"));
    }
    #[test]
    fn inch_tool_diameters_follow_the_inch_header() {
        // The Altium-style header states the dimensions in inches: a 0.0118
        // inch tool is 0.29972 mm, not 0.0118 mm.
        let text = "M48\n\
;FILE_FORMAT=2:4\n\
INCH,LZ\n\
T1F00S00C0.0118\n\
T2F00S00C0.1339\n\
%\n\
T01\n\
X00807Y002067\n\
T02\n\
X003936Y003937\n\
M30\n";
        let parsed = parse("board.drp", text.as_bytes()).expect("parsed");
        let diameter = |code: u32| match &parsed.layer.apertures[&code].shape {
            ApertureShape::Circle { diameter } => diameter.get(),
            other => panic!("not a circle: {other:?}"),
        };
        assert_eq!(diameter(1), 299_720);
        assert_eq!(diameter(2), 3_401_060);
        let first = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!((first.x.get(), first.y.get()), (20_497_800, 5_250_180));
    }
    #[test]
    fn a_metric_file_without_a_format_pads_its_suppressed_zeros() {
        // CAM350 writes METRIC,LZ without a FILE_FORMAT line. The Excellon
        // default is 3.3: `Y00286` is 2.860 mm and `X09229` is 92.290 mm.
        let text = "M48\n\
METRIC,LZ\n\
VER,1\n\
FMAT,2\n\
T01C0.3F042B423S6H2000\n\
%\n\
T01\n\
X013295Y00286\n\
X09229Y0912\n\
M30\n";
        let parsed = parse("layer_8.drl", text.as_bytes()).expect("parsed");
        let hits = parsed
            .layer
            .objects
            .iter()
            .map(|object| parsed.layer.object_points(object)[0])
            .collect::<Vec<_>>();
        assert_eq!((hits[0].x.get(), hits[0].y.get()), (13_295_000, 2_860_000));
        assert_eq!((hits[1].x.get(), hits[1].y.get()), (92_290_000, 91_200_000));
    }
}
