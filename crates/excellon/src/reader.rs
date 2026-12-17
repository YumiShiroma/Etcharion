//! The header and the coordinate fields of an Excellon reader.
//!
//! Two things in the format need their own rules: the header, which declares
//! units, tool diameters, plating and zero suppression, and the coordinate
//! field, which is written in a unit and a width the header just set. Keeping
//! them here leaves `parse` as the state machine over hits, slots and routes.

use std::collections::BTreeMap;

use etcharion_model::{DrillKind, DrillTool, HoleKind, Layer, Nm, Plating, Point};

use super::{MAX_FORMAT_DIGITS, NM_PER_INCH, NM_PER_MM};

/// Reads the header lines up to the `%`/`M95` terminator.
pub(super) fn parse_header(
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
pub(super) fn finish_tools(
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
pub(super) struct Header {
    pub(super) scale: i64,
    pub(super) decimals: u32,
    /// Total integer digits from `;FILE_FORMAT=a:b`, when the file states it.
    pub(super) width: Option<u32>,
    /// `LZ`: leading zeros are written, so the missing ones are trailing.
    pub(super) trailing: bool,
    pub(super) declared: bool,
    /// A `;FILE_FORMAT=` the reader refuses, kept so `parse` can name it.
    pub(super) invalid: Option<String>,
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
            // The Excellon default is 3.3 without a FILE_FORMAT comment.
            header.decimals = 3;
            header.width = Some(6);
        }
        header.trailing = suppression_suffix(line, "LZ");
        header.declared = true;
        return false;
    }
    if line.starts_with("INCH") || line.starts_with("M72") {
        header.scale = NM_PER_INCH;
        if header.width.is_none() {
            // The Excellon default is 2.4 without a FILE_FORMAT comment.
            header.decimals = 4;
            header.width = Some(6);
        }
        header.trailing = suppression_suffix(line, "LZ");
        header.declared = true;
        return false;
    }
    if let Some(rest) = line.strip_prefix('T')
        && let Some((code, body)) = split_tool(rest, header.scale)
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
pub(super) fn file_drill_kind(name: &str) -> DrillKind {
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
    let (Ok(integer), Ok(decimal)) = (integer.trim().parse::<u32>(), decimal.trim().parse::<u32>())
    else {
        return;
    };
    // A width is read as a string length and an exponent before it becomes
    // nanometres; nine digits a side is already past any drill file and keeps
    // both bounded. A field above it is refused by `parse`, not truncated.
    if integer > MAX_FORMAT_DIGITS || decimal > MAX_FORMAT_DIGITS {
        header.invalid = Some(format!("{integer}:{decimal}"));
        return;
    }
    if let Some(width) = integer.checked_add(decimal) {
        header.width = Some(width);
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
pub(super) fn unit_change(line: &str, header: &mut Header) {
    if line.starts_with("M71") {
        header.scale = NM_PER_MM;
        header.decimals = 3;
        header.width.get_or_insert(6);
        header.declared = true;
    } else if line.starts_with("M72") {
        header.scale = NM_PER_INCH;
        header.decimals = 4;
        header.width.get_or_insert(6);
        header.declared = true;
    }
}

/// Splits `1C0.300` into a tool code and its diameter in the file's units.
fn split_tool(rest: &str, scale: i64) -> Option<(u32, Nm)> {
    // Altium writes `T1F00S00C0.300`: feed, speed and diameter in one line.
    // The code is the leading number and the diameter follows the first `C`
    // after it, so `F00S00` cannot be mistaken for the code. The diameter is
    // in the header's units: an `INCH` file states `C0.0118` for a 0.3 mm drill.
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
    let nanometres = (diameter * scale as f64).round();
    if !nanometres.is_finite() {
        return None;
    }
    Some((code, Nm::new(nanometres as i64)))
}

/// Splits a slot line into its two coordinate pairs.
pub(super) fn split_slot(line: &str) -> Option<(&str, &str)> {
    let (first, second) = line.split_once("G85")?;
    if first.is_empty() || second.is_empty() {
        return None;
    }
    Some((first, second))
}

pub(super) fn parse_xy(text: &str, header: &Header, previous: Point) -> Option<Point> {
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
pub(super) fn coordinate_field(text: &str) -> &str {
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

pub(super) fn coordinate(raw: &str, header: &Header) -> Option<Nm> {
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
    let denominator = 10i128.checked_pow(decimals)?;
    let numerator = value.checked_mul(i128::from(scale))?;
    let rounded = if numerator >= 0 {
        (numerator + denominator / 2) / denominator
    } else {
        (numerator - denominator / 2) / denominator
    };
    i64::try_from(rounded).ok().map(Nm::new)
}
