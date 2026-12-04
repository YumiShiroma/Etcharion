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

/// How an oval hole is written.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Slots {
    /// A routed path: rapid to the start, lower the tool, draw, lift it.
    #[default]
    Routed,
    /// One `G85` line from the first point to the second, for a straight slot.
    G85,
}

/// The integer and decimal digits of a fixed field.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Field {
    /// Follow the units: 3:3 in millimetres, 2:4 in inches.
    #[default]
    Auto,
    /// Two integer digits and four decimals.
    TwoFour,
    /// Three integer digits and three decimals.
    ThreeThree,
}

/// How one Excellon file is written.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Format {
    /// `METRIC` or `INCH`.
    pub units: Units,
    /// A decimal point or a fixed two-part field.
    pub zeros: Zeros,
    /// A routed path or a `G85` line.
    pub slots: Slots,
    /// The digits of a coordinate, unless the units decide.
    pub field: Field,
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
        match self.field {
            Field::TwoFour => 4,
            Field::ThreeThree => 3,
            Field::Auto => match self.units {
                Units::Millimetres => 3,
                Units::Mils => 4,
            },
        }
    }

    /// Digits before the point in a fixed field: 3.3 mm or 2.4 in.
    fn integer_digits(self) -> usize {
        match self.field {
            Field::TwoFour => 2,
            Field::ThreeThree => 3,
            Field::Auto => match self.units {
                Units::Millimetres => 3,
                Units::Mils => 2,
            },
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
            push_object(&mut text, layer, &layer.objects[*index], format);
        }

        for index in routes.get(&tool).into_iter().flatten() {
            let object = &layer.objects[*index];
            if layer.object_points(object).len() < 2 {
                continue;
            }
            push_object(&mut text, layer, object, format);
        }
    }

    text.push_str("M30\n");
    text
}

/// Renders several drill layers as one document with plating sections.
///
/// The tools of every layer share one table, grouped by plating; `;TYPE=PLATED`
/// and `;TYPE=NON_PLATED` sit above their groups in the header, which is where
/// the reader takes the hint from. Tools without a plating hint come first so
/// that a missing marker cannot inherit the previous section's type.
#[must_use]
pub fn excellon_text_merged(layers: &[&Layer], format: Format) -> String {
    let mut keys = std::collections::BTreeSet::new();
    let mut info_of: BTreeMap<ToolKey, DrillTool> = BTreeMap::new();
    for layer in layers {
        for (code, aperture) in &layer.apertures {
            if let ApertureShape::Circle { diameter } = aperture.shape {
                let info = layer.drill_tools.get(code).copied().unwrap_or_default();
                let key = ToolKey::new(diameter.get(), info);
                keys.insert(key);
                info_of.entry(key).or_insert(info);
            }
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

    // Unknown first, so a group without a marker keeps its own type.
    let mut ordered = Vec::new();
    for plating in [0u8, 1, 2] {
        ordered.extend(keys.iter().filter(|key| key.plating == plating).copied());
    }
    let mut number = BTreeMap::new();
    let mut section = None;
    for (index, key) in ordered.iter().enumerate() {
        let tool = index as u32 + 1;
        number.insert(*key, tool);
        if section != Some(key.plating) {
            section = Some(key.plating);
            match key.plating {
                1 => text.push_str(";TYPE=PLATED\n"),
                2 => text.push_str(";TYPE=NON_PLATED\n"),
                _ => {}
            }
        }
        if let Some(info) = info_of.get(key) {
            let hint = tool_comment(info);
            if !hint.is_empty() {
                text.push_str(&format!("; #@! TA.AperFunction,{hint}\n"));
            }
        }
        let _ = writeln!(text, "T{tool}C{}", length(key.diameter, format));
    }
    text.push_str("%\nG05\n");

    for key in &ordered {
        let tool = number[key];
        let _ = writeln!(text, "T{tool}");
        for layer in layers {
            for object in &layer.objects {
                let Some(aperture) = layer.apertures.get(&object.aperture) else {
                    continue;
                };
                let ApertureShape::Circle { diameter } = aperture.shape else {
                    continue;
                };
                let info = layer
                    .drill_tools
                    .get(&object.aperture)
                    .copied()
                    .unwrap_or_default();
                if ToolKey::new(diameter.get(), info) != *key {
                    continue;
                }
                push_object(&mut text, layer, object, format);
            }
        }
    }

    text.push_str("M30\n");
    text
}

/// One object's body command, for the merged writer.
fn push_object(
    text: &mut String,
    layer: &Layer,
    object: &etcharion_model::GraphicObject,
    format: Format,
) {
    let points = layer.object_points(object);
    if points.is_empty() {
        return;
    }
    match object.kind {
        ObjectKind::Flash => {
            push_pair(text, points[0], format);
            text.push('\n');
        }
        ObjectKind::Trace if format.slots == Slots::G85 && points.len() == 2 => {
            push_pair(text, points[0], format);
            text.push_str("G85");
            push_pair(text, points[1], format);
            text.push('\n');
        }
        ObjectKind::Arc => match object.arc {
            Some(spec) => write_arc_route(text, points, spec, format),
            None => write_route(text, points, false, format),
        },
        ObjectKind::Polygon => write_route(text, points, true, format),
        ObjectKind::Region => {
            write_route(text, points, true, format);
            for hole in layer.object_holes(object) {
                if hole.len() >= 3 {
                    write_route(text, hole, true, format);
                }
            }
        }
        _ => write_route(text, points, false, format),
    }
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
#[path = "writer_tests.rs"]
mod tests;
