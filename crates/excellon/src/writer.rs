//! Decimal Excellon writing.
//!
//! Only round hits and routed slots are emitted, and tool numbers are
//! canonicalised by diameter and by the attributes that change what the tool is
//! — plating, hole class and drill kind — so reopening a written file does not
//! depend on the exporter-local numbering and two tools that share a size are
//! not silently merged. The layout matches the reference writer.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use etcharion_model::{ApertureShape, DrillTool, HoleKind, Layer, ObjectKind, Plating};

/// Units of a written Excellon file.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Units {
    /// Millimetres: a `METRIC` header and three decimals.
    #[default]
    Millimetres,
    /// Mils, written as an inch file: an `INCH` header and four decimals, so
    /// the last digit is 0.1 mil. The geometry is never rounded to a mil.
    Mils,
}

/// How a coordinate is written.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Zeros {
    /// A decimal point, as every file this writer produced before the option.
    #[default]
    Decimal,
    /// `LZ`: leading zeros are kept and trailing zeros are dropped.
    Leading,
    /// `TZ`: trailing zeros are kept and leading zeros are dropped.
    Trailing,
}

/// How one Excellon file is written.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Format {
    /// `METRIC` or `INCH`.
    pub units: Units,
    /// A decimal point or a fixed two-part field.
    pub zeros: Zeros,
}

impl Units {
    fn name(self) -> &'static str {
        match self {
            Self::Millimetres => "METRIC",
            Self::Mils => "INCH",
        }
    }
}

impl Format {
    /// Digits after the decimal point: 0.001 mm or 0.0001 in (0.1 mil).
    fn decimals(self) -> usize {
        match self.units {
            Units::Millimetres => 3,
            Units::Mils => 4,
        }
    }

    /// Digits before the point in a fixed field: 3.3 mm or 2.4 in.
    fn integer_digits(self) -> usize {
        match self.units {
            Units::Millimetres => 3,
            Units::Mils => 2,
        }
    }

    /// Nanometres in one unit of the file.
    fn per_unit(self) -> f64 {
        match self.units {
            Units::Millimetres => 1_000_000.0,
            Units::Mils => 25_400_000.0,
        }
    }
}

/// One decimal length, used for tool diameters and a decimal coordinate.
fn length(nm: i64, format: Format) -> String {
    format!("{:.*}", format.decimals(), nm as f64 / format.per_unit())
}

/// One coordinate in the format's own notation.
///
/// A fixed field is a whole number of 10^-decimals units, zero-padded to the
/// stated width and then suppressed on the end the header names. The reader
/// pads the same end back, so a written file reopens on the same point.
fn field(nm: i64, format: Format) -> String {
    if format.zeros == Zeros::Decimal {
        return length(nm, format);
    }
    let decimals = format.decimals();
    let scale = 10f64.powi(decimals as i32);
    let scaled = (nm as f64 / format.per_unit() * scale).round() as i64;
    let magnitude = scaled.unsigned_abs();
    let divisor = 10u64.pow(decimals as u32);
    let (integer, fraction) = (magnitude / divisor, magnitude % divisor);
    let mut digits = match format.zeros {
        Zeros::Leading => format!(
            "{integer:0width$}{fraction:0decimals$}",
            width = format.integer_digits()
        ),
        _ => format!("{integer}{fraction:0decimals$}"),
    };
    match format.zeros {
        Zeros::Leading => {
            // The integer part keeps its width; only the fraction's trailing
            // zeros go, which is what `LZ` tells a reader to put back.
            while digits.len() > format.integer_digits() && digits.ends_with('0') {
                digits.pop();
            }
        }
        Zeros::Trailing => {
            let trimmed = digits.trim_start_matches('0');
            digits = if trimmed.is_empty() {
                "0".to_owned()
            } else {
                trimmed.to_owned()
            };
        }
        Zeros::Decimal => {}
    }
    if scaled < 0 {
        format!("-{digits}")
    } else {
        digits
    }
}

/// Writes a coordinate pair straight into the document.
///
/// A hole is three numbers, and a drill file is mostly holes: formatting each
/// coordinate into a `String` and copying it gave every one of them an
/// allocation of its own.
fn push_pair(text: &mut String, point: etcharion_model::Point, format: Format) {
    let _ = write!(
        text,
        "X{}Y{}",
        field(point.x.get(), format),
        field(point.y.get(), format)
    );
}

/// What makes two drill tools different: the size and everything that changes
/// the `TA.AperFunction` hint. Two tools that differ in any field stay apart.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ToolKey {
    diameter: i64,
    plating: u8,
    hole: u8,
    kind: u8,
}

impl ToolKey {
    fn new(diameter: i64, info: DrillTool) -> Self {
        Self {
            diameter,
            plating: match info.plating {
                Plating::Unknown => 0,
                Plating::Plated => 1,
                Plating::NonPlated => 2,
            },
            hole: match info.hole {
                HoleKind::Unknown => 0,
                HoleKind::Via => 1,
                HoleKind::Component => 2,
                HoleKind::Through => 3,
            },
            kind: match info.kind {
                etcharion_model::DrillKind::Drill => 0,
                etcharion_model::DrillKind::Mill => 1,
            },
        }
    }
}

/// Renders a drill layer as an Excellon document in the default format.
///
/// The defaults — millimetres, decimal coordinates, `METRIC,TZ` — are the bytes
/// this writer produced before the options existed.
///
/// Returns an empty string when the layer holds no drill geometry.
#[must_use]
pub fn excellon_text(layer: &Layer) -> String {
    excellon_text_with(layer, Format::default())
}

/// Renders a drill layer with the units and zero suppression the operator chose.
///
/// Returns an empty string when the layer holds no drill geometry.
#[must_use]
pub fn excellon_text_with(layer: &Layer, format: Format) -> String {
    // Only circle apertures become tools; anything else is not drill data.
    // Codes that agree on size, plating, hole class and kind share one tool.
    let mut codes: BTreeMap<ToolKey, Vec<u32>> = BTreeMap::new();
    for (code, aperture) in &layer.apertures {
        if let ApertureShape::Circle { diameter } = aperture.shape {
            let info = layer.drill_tools.get(code).copied().unwrap_or_default();
            codes
                .entry(ToolKey::new(diameter.get(), info))
                .or_default()
                .push(*code);
        }
    }

    let mut tool_of: BTreeMap<u32, u32> = BTreeMap::new();
    for (index, members) in codes.values().enumerate() {
        for code in members {
            tool_of.insert(*code, index as u32 + 1);
        }
    }

    let mut text = String::from("M48\n");
    if format.zeros != Zeros::Decimal {
        let _ = writeln!(
            text,
            ";FILE_FORMAT={}:{}",
            format.integer_digits(),
            format.decimals()
        );
    }
    let suppression = match format.zeros {
        Zeros::Leading => ",LZ",
        Zeros::Decimal | Zeros::Trailing => ",TZ",
    };
    let _ = writeln!(text, "{}{suppression}\nG90", format.units.name());
    for (index, (key, members)) in codes.iter().enumerate() {
        // Keep the plating hint next to the tool: an Excellon header may mix
        // plated and non-plated tools, and a project reopen must not lose it.
        if let Some(code) = members.first()
            && let Some(info) = layer.drill_tools.get(code)
        {
            let hint = tool_comment(info);
            if !hint.is_empty() {
                text.push_str(&format!("; #@! TA.AperFunction,{hint}\n"));
            }
        }
        text.push_str(&format!(
            "T{}C{}\n",
            index + 1,
            length(key.diameter, format)
        ));
    }
    text.push_str("%\nG05\n");

    // Bucketed in one pass, not scanned once per tool: a drill file of a
    // hundred thousand holes spent its time walking the whole layer again for
    // every tool in turn.
    let mut flashes: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut routes: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (index, object) in layer.objects.iter().enumerate() {
        let Some(tool) = tool_of.get(&object.aperture).copied() else {
            continue;
        };
        let bucket = match object.kind {
            ObjectKind::Flash => &mut flashes,
            // A routed arc, a stroked polygon or a milled region is a tool
            // path like a trace; leaving them in the `_` arm deleted them from
            // a saved drill layer without a word.
            ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon | ObjectKind::Region => {
                &mut routes
            }
        };
        bucket.entry(tool).or_default().push(index);
    }

    for tool in 1..=codes.len() as u32 {
        text.push_str(&format!("T{tool}\n"));

        for index in flashes.get(&tool).into_iter().flatten() {
            let object = &layer.objects[*index];
            if let Some(point) = layer.object_points(object).first() {
                push_pair(&mut text, *point, format);
                text.push('\n');
            }
        }

        for index in routes.get(&tool).into_iter().flatten() {
            let object = &layer.objects[*index];
            let points = layer.object_points(object);
            if points.len() < 2 {
                continue;
            }
            match object.kind {
                ObjectKind::Arc => match object.arc {
                    Some(spec) => write_arc_route(&mut text, points, spec, format),
                    None => write_route(&mut text, points, false, format),
                },
                ObjectKind::Polygon => write_route(&mut text, points, true, format),
                ObjectKind::Region => {
                    write_route(&mut text, points, true, format);
                    // A cut-out is a second closed tool path, not a hole in the
                    // stroke: the rout follows it and lifts between contours.
                    for hole in layer.object_holes(object) {
                        if hole.len() >= 3 {
                            write_route(&mut text, hole, true, format);
                        }
                    }
                }
                _ => write_route(&mut text, points, false, format),
            }
        }
    }

    text.push_str("M30\n");
    text
}

/// One routed path: rapid to the start, lower the tool, draw, lift it.
fn write_route(text: &mut String, points: &[etcharion_model::Point], closed: bool, format: Format) {
    let Some(first) = points.first() else {
        return;
    };
    text.push_str("G00");
    push_pair(text, *first, format);
    text.push_str("\nM15\n");
    for point in &points[1..] {
        text.push_str("G01");
        push_pair(text, *point, format);
        text.push('\n');
    }
    if closed && points.len() > 2 && points.last() != Some(first) {
        text.push_str("G01");
        push_pair(text, *first, format);
        text.push('\n');
    }
    text.push_str("M16\n");
}

/// One routed arc: the reader samples `G02`/`G03` from the centre offset.
fn write_arc_route(
    text: &mut String,
    points: &[etcharion_model::Point],
    spec: etcharion_model::ArcSpec,
    format: Format,
) {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return;
    };
    text.push_str("G00");
    push_pair(text, *first, format);
    text.push_str("\nM15\n");
    text.push_str(if spec.clockwise { "G02" } else { "G03" });
    push_pair(text, *last, format);
    let _ = write!(
        text,
        "I{}J{}\nM16\n",
        field(spec.centre.x.get() - first.x.get(), format),
        field(spec.centre.y.get() - first.y.get(), format)
    );
}

/// The `TA.AperFunction` hint for one tool, empty when nothing is known.
fn tool_comment(tool: &DrillTool) -> String {
    let mut parts = Vec::new();
    match tool.plating {
        Plating::Plated => {
            parts.push("Plated");
            parts.push("PTH");
        }
        Plating::NonPlated => {
            parts.push("NonPlated");
            parts.push("NPTH");
        }
        Plating::Unknown => {}
    }
    match tool.hole {
        HoleKind::Via => parts.push("ViaDrill"),
        HoleKind::Component => parts.push("ComponentDrill"),
        HoleKind::Through => parts.push("ThroughDrill"),
        HoleKind::Unknown => {}
    }
    parts.join(",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{
        Aperture, DrillKind, DrillTool, HoleKind, LayerKind, LayerSide, Nm, Plating, Point,
    };
    use proptest::prelude::*;

    fn drill_layer() -> Layer {
        let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(800_000),
                },
            },
        );
        layer.apertures.insert(
            2,
            Aperture {
                code: 2,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(3_200_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(Nm::new(10_000_000), Nm::new(20_000_000))],
            &[],
        );
        layer.add_object(
            ObjectKind::Flash,
            2,
            Nm::ZERO,
            &[Point::new(Nm::new(0), Nm::new(0))],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            2,
            Nm::new(3_200_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(5_000_000), Nm::new(0)),
            ],
            &[],
        );
        layer
    }

    #[test]
    fn a_routed_slot_keeps_every_segment() {
        let mut layer = drill_layer();
        layer.add_object(
            ObjectKind::Trace,
            2,
            Nm::new(3_200_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(5_000_000), Nm::new(0)),
                Point::new(Nm::new(5_000_000), Nm::new(5_000_000)),
            ],
            &[],
        );
        let text = excellon_text(&layer);
        assert_eq!(text.matches("G01").count(), 3, "{text}");
        assert!(text.contains("X5.000Y5.000"), "{text}");
    }

    #[test]
    fn a_routed_arc_survives_a_round_trip() {
        let mut layer = drill_layer();
        // A quarter circle about the origin from (1, 0) to (0, 1).
        let start = Point::new(Nm::new(1_000_000), Nm::new(0));
        let end = Point::new(Nm::new(0), Nm::new(1_000_000));
        let through = Point::new(Nm::new(707_107), Nm::new(707_107));
        let (samples, spec) = etcharion_model::arc_geometry::through(start, end, through)
            .expect("a real quarter circle");
        layer.add_object(ObjectKind::Arc, 2, Nm::new(3_200_000), &samples, &[]);
        let index = layer.objects.len() - 1;
        layer.set_arc(index, Some(spec));

        let text = excellon_text(&layer);
        assert!(
            text.contains("G03"),
            "the arc is routed, not dropped:\n{text}"
        );
        let parsed = crate::parse("arc.drl", text.as_bytes()).expect("the written arc parses");
        assert!(parsed.stats.slots > 4, "the arc is sampled into slots");
        let points = parsed
            .layer
            .objects
            .iter()
            .flat_map(|object| parsed.layer.object_points(object))
            .copied()
            .collect::<Vec<_>>();
        assert!(
            points.iter().any(|point| {
                (point.x.get() - 1_000_000).abs() <= 1_000 && point.y.get().abs() <= 1_000
            }),
            "the arc start is missing"
        );
        assert!(
            points.iter().any(|point| {
                point.x.get().abs() <= 1_000 && (point.y.get() - 1_000_000).abs() <= 1_000
            }),
            "the arc end is missing"
        );
    }

    #[test]
    fn a_milled_region_survives_a_round_trip() {
        let mut layer = drill_layer();
        let square = [
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(5_000_000), Nm::new(0)),
            Point::new(Nm::new(5_000_000), Nm::new(5_000_000)),
            Point::new(Nm::new(0), Nm::new(5_000_000)),
        ];
        layer.add_object(ObjectKind::Region, 2, Nm::new(3_200_000), &square, &[]);

        let text = excellon_text(&layer);
        let parsed = crate::parse("region.drl", text.as_bytes()).expect("the routed region parses");
        assert!(parsed.stats.slots >= 4, "the outline is four routed sides");
        let points = parsed
            .layer
            .objects
            .iter()
            .flat_map(|object| parsed.layer.object_points(object))
            .copied()
            .collect::<Vec<_>>();
        for corner in square {
            assert!(
                points.iter().any(|point| {
                    (point.x.get() - corner.x.get()).abs() <= 1_000
                        && (point.y.get() - corner.y.get()).abs() <= 1_000
                }),
                "{corner:?} is missing from the routed outline"
            );
        }
    }

    #[test]
    fn plating_survives_a_round_trip() {
        let mut layer = drill_layer();
        layer.drill_tools.insert(
            1,
            DrillTool {
                plating: Plating::Plated,
                kind: DrillKind::Drill,
                hole: HoleKind::Via,
            },
        );
        layer.drill_tools.insert(
            2,
            DrillTool {
                plating: Plating::NonPlated,
                kind: DrillKind::Drill,
                hole: HoleKind::Component,
            },
        );
        let text = excellon_text(&layer);
        assert!(text.contains("TA.AperFunction,Plated,PTH,ViaDrill"));
        assert!(text.contains("TA.AperFunction,NonPlated,NPTH,ComponentDrill"));
        let parsed = crate::parse("drill", text.as_bytes()).expect("round trip");
        let via = parsed
            .layer
            .drill_tools
            .values()
            .find(|tool| tool.hole == HoleKind::Via)
            .expect("via tool");
        assert_eq!(via.plating, Plating::Plated);
        let mounting = parsed
            .layer
            .drill_tools
            .values()
            .find(|tool| tool.hole == HoleKind::Component)
            .expect("component tool");
        assert_eq!(mounting.plating, Plating::NonPlated);
    }

    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(32))]

        #[test]
        fn a_written_drill_file_round_trips(
            hits in proptest::collection::vec(
                (0u8..2, -20_000i64..20_000, -20_000i64..20_000),
                1..30,
            ),
            slot in (-20_000i64..20_000, -20_000i64..20_000, -20_000i64..20_000, -20_000i64..20_000),
        ) {
            let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
            for (code, diameter) in [(1u32, 800_000i64), (2, 1_600_000)] {
                layer.apertures.insert(
                    code,
                    Aperture {
                        code,
                        shape: ApertureShape::Circle {
                            diameter: Nm::new(diameter),
                        },
                    },
                );
            }
            for (tool, x, y) in &hits {
                let point = Point::new(Nm::new(x * 1_000), Nm::new(y * 1_000));
                layer.add_object(
                    ObjectKind::Flash,
                    u32::from(*tool) + 1,
                    Nm::ZERO,
                    &[point],
                    &[],
                );
            }
            let start = Point::new(Nm::new(slot.0 * 1_000), Nm::new(slot.1 * 1_000));
            let end = Point::new(Nm::new(slot.2 * 1_000), Nm::new(slot.3 * 1_000));
            layer.add_object(ObjectKind::Trace, 2, Nm::new(1_600_000), &[start, end], &[]);

            let mut used = std::collections::BTreeSet::new();
            for (tool, _, _) in &hits {
                used.insert(u32::from(*tool) + 1);
            }
            used.insert(2);

            let text = excellon_text(&layer);
            let parsed = crate::parse("drill.drl", text.as_bytes()).expect("writer output parses");
            prop_assert_eq!(parsed.stats.tools, used.len());
            prop_assert_eq!(parsed.stats.hits, hits.len());
            prop_assert_eq!(parsed.stats.slots, 1);
        }
    }

    #[test]
    fn a_coordinate_that_needs_rounding_reads_back_at_three_decimals() {
        let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        // The property below feeds multiples of 1 000 nm, which never exercise
        // the three-decimal rounding. These nanometres do.
        let at = Point::new(Nm::new(1_234_567), Nm::new(-2_345_678));
        layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[at], &[]);

        let text = excellon_text(&layer);
        assert!(text.contains("X1.235Y-2.346"), "{text}");
        let parsed = crate::parse("rounding.drl", text.as_bytes()).expect("the file parses");
        let read_back = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(
            read_back,
            Point::new(Nm::new(1_235_000), Nm::new(-2_346_000))
        );
    }

    #[test]
    fn tools_are_numbered_by_diameter() {
        let text = excellon_text(&drill_layer());
        assert!(text.starts_with("M48\nMETRIC,TZ\nG90\nT1C0.800\nT2C3.200\n%\nG05\n"));
        assert!(text.ends_with("M30\n"));
    }

    #[test]
    fn hits_and_slots_are_grouped_by_tool() {
        let text = excellon_text(&drill_layer());
        assert!(text.contains("T1\nX10.000Y20.000\n"));
        assert!(text.contains("T2\nX0.000Y0.000\nG00X0.000Y0.000\nM15\nG01X5.000Y0.000\nM16\n"));
    }

    #[test]
    fn same_size_tools_keep_their_plating() {
        let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        for (code, x) in [(1u32, 1_000_000i64), (2, 5_000_000)] {
            layer.apertures.insert(
                code,
                Aperture {
                    code,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(1_000_000),
                    },
                },
            );
            layer.add_object(
                ObjectKind::Flash,
                code,
                Nm::ZERO,
                &[Point::new(Nm::new(x), Nm::new(0))],
                &[],
            );
        }
        layer.drill_tools.insert(
            1,
            DrillTool {
                plating: Plating::Plated,
                kind: DrillKind::Drill,
                hole: HoleKind::Via,
            },
        );
        layer.drill_tools.insert(
            2,
            DrillTool {
                plating: Plating::NonPlated,
                kind: DrillKind::Drill,
                hole: HoleKind::Component,
            },
        );

        let text = excellon_text(&layer);
        // One size, two tools: the attributes are what keeps them apart.
        assert_eq!(text.matches("C1.000\n").count(), 2, "{text}");
        assert!(text.contains("TA.AperFunction,Plated,PTH,ViaDrill"));
        assert!(text.contains("TA.AperFunction,NonPlated,NPTH,ComponentDrill"));

        let parsed = crate::parse("drill", text.as_bytes()).expect("round trip");
        assert_eq!(parsed.stats.tools, 2);
        assert_eq!(parsed.stats.hits, 2);
        assert_eq!(
            parsed
                .layer
                .drill_tools
                .values()
                .filter(|tool| tool.plating == Plating::Plated)
                .count(),
            1
        );
        assert_eq!(
            parsed
                .layer
                .drill_tools
                .values()
                .filter(|tool| tool.plating == Plating::NonPlated)
                .count(),
            1
        );
    }

    #[test]
    fn every_unit_and_zero_format_reads_back_at_its_own_precision() {
        let layer = drill_layer();
        let formats = [
            (Format::default(), "METRIC,TZ", 1_000),
            (
                Format {
                    units: Units::Mils,
                    zeros: Zeros::Decimal,
                },
                "INCH,TZ",
                3_000,
            ),
            (
                Format {
                    units: Units::Millimetres,
                    zeros: Zeros::Leading,
                },
                "METRIC,LZ",
                1_000,
            ),
            (
                Format {
                    units: Units::Millimetres,
                    zeros: Zeros::Trailing,
                },
                "METRIC,TZ",
                1_000,
            ),
            (
                Format {
                    units: Units::Mils,
                    zeros: Zeros::Leading,
                },
                "INCH,LZ",
                3_000,
            ),
            (
                Format {
                    units: Units::Mils,
                    zeros: Zeros::Trailing,
                },
                "INCH,TZ",
                3_000,
            ),
        ];
        for (format, units, tolerance) in formats {
            let text = excellon_text_with(&layer, format);
            assert!(text.contains(units), "{units}:\n{text}");
            if format.zeros != Zeros::Decimal {
                assert!(text.contains(";FILE_FORMAT="), "{text}");
            }
            let parsed = crate::parse("format.drl", text.as_bytes()).expect("the file parses");
            let mut hits = parsed
                .layer
                .objects
                .iter()
                .filter(|object| object.kind == ObjectKind::Flash)
                .map(|object| parsed.layer.object_points(object)[0])
                .collect::<Vec<_>>();
            hits.sort_by_key(|point| (point.x.get(), point.y.get()));
            assert_eq!(hits.len(), 2, "{text}");
            assert!((hits[0].x.get()).abs() <= tolerance, "{text}");
            assert!((hits[0].y.get()).abs() <= tolerance, "{text}");
            assert!((hits[1].x.get() - 10_000_000).abs() <= tolerance, "{text}");
            assert!((hits[1].y.get() - 20_000_000).abs() <= tolerance, "{text}");
        }
    }

    #[test]
    fn mils_are_an_inch_file_with_a_tenth_of_a_mil_in_the_last_digit() {
        let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(800_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(Nm::new(10_000_000), Nm::new(20_000_000))],
            &[],
        );
        let text = excellon_text_with(
            &layer,
            Format {
                units: Units::Mils,
                zeros: Zeros::Decimal,
            },
        );
        assert!(text.contains("INCH,TZ"), "{text}");
        assert!(text.contains("C0.0315"), "the tool is in inches:\n{text}");
        assert!(text.contains("X0.3937Y0.7874"), "{text}");
    }

    #[test]
    fn a_fixed_field_drops_the_zeros_the_header_names() {
        let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(800_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(Nm::new(10_500_000), Nm::new(500_000))],
            &[],
        );
        let leading = excellon_text_with(
            &layer,
            Format {
                units: Units::Millimetres,
                zeros: Zeros::Leading,
            },
        );
        // 10.500 keeps its integer width and loses the fraction's zeros.
        assert!(leading.contains("X0105Y0005"), "{leading}");
        let trailing = excellon_text_with(
            &layer,
            Format {
                units: Units::Millimetres,
                zeros: Zeros::Trailing,
            },
        );
        // 10.500 keeps the fraction and drops the integer's leading zeros.
        assert!(trailing.contains("X10500Y500"), "{trailing}");
    }

    #[test]
    fn an_empty_layer_still_produces_a_valid_file() {
        let layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        let text = excellon_text(&layer);
        assert_eq!(text, "M48\nMETRIC,TZ\nG90\n%\nG05\nM30\n");
    }
}
