//! DXF geometry import.
//!
//! The reader accepts the geometry a CAM drawing needs: `LINE`, `CIRCLE`,
//! `ARC`, `LWPOLYLINE`, the R12 `POLYLINE`/`VERTEX`/`SEQEND` sequence and
//! `SOLID`. Text, dimensions and inserts are skipped and counted. A file is
//! untrusted input: its size, entity count and point count are bounded before
//! the model is built, and a non-finite or unrepresentable coordinate skips
//! the malformed entity instead of saturating or panicking.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use etcharion_model::{Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};
use std::collections::BTreeMap;

/// Largest DXF file the reader accepts, in bytes.
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;
/// Largest number of top-level entities the reader processes.
pub const MAX_ENTITIES: usize = 1_000_000;
/// Largest number of vertices the reader turns into model points.
pub const MAX_POINTS: usize = 4_000_000;

/// Counters from one DXF read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DxfStats {
    /// Entities that produced a model object.
    pub entities: usize,
    /// Unsupported or malformed entities that were skipped.
    pub skipped: usize,
    /// Model points stored by the accepted entities.
    pub points: usize,
}

impl DxfStats {
    /// Add one accepted geometry entity and its points.
    fn accept(&mut self, points: usize) {
        self.entities += 1;
        self.points += points;
    }

    /// Add one skipped or unsupported entity.
    fn skip(&mut self) {
        self.skipped += 1;
    }
}

/// Why a DXF drawing was refused.
#[derive(Debug, thiserror::Error)]
pub enum DxfError {
    /// The input has no DXF pairs at all.
    #[error("the DXF is empty")]
    Empty,
    /// A pair starts with a line that is not a decimal group code.
    #[error("`{0}` is not a DXF group code")]
    GroupCode(String),
    /// A group code is not followed by a value line.
    #[error("DXF group code `{0}` has no value")]
    Unpaired(String),
    /// No accepted entity and therefore no layer reached the board.
    #[error("the DXF has no entities")]
    NoEntities,
    /// The file is above [`MAX_BYTES`].
    #[error("DXF is {bytes} bytes; the limit is {max} bytes")]
    TooLarge {
        /// Size reported for the file.
        bytes: u64,
        /// The cap in [`MAX_BYTES`].
        max: u64,
    },
    /// The drawing has more top-level entities than [`MAX_ENTITIES`].
    #[error("DXF has more than {max} entities")]
    TooManyEntities {
        /// The entity cap.
        max: usize,
    },
    /// The drawing would store more vertices than [`MAX_POINTS`].
    #[error("DXF has more than {max} points")]
    TooManyPoints {
        /// The point cap.
        max: usize,
    },
}

/// Refuse a file larger than [`MAX_BYTES`] before it is read into memory.
///
/// # Errors
///
/// Returns [`DxfError::TooLarge`] with the reported size and the cap.
pub fn check_size(bytes: u64) -> Result<(), DxfError> {
    if bytes > MAX_BYTES {
        return Err(DxfError::TooLarge {
            bytes,
            max: MAX_BYTES,
        });
    }
    Ok(())
}

/// A DXF group code and its trimmed value.
#[derive(Clone, Copy, Debug)]
struct Pair<'a> {
    code: i32,
    value: &'a str,
}

/// Reads a DXF string into a board, ignoring the statistics.
///
/// # Errors
///
/// Returns a [`DxfError`] when the pair stream is malformed, the input is over
/// a limit, or no entity reaches the board.
pub fn read_dxf(text: &str) -> Result<Board, DxfError> {
    read_dxf_with_stats(text).map(|(board, _)| board)
}

/// Reads a DXF string into a board and its parse statistics.
///
/// # Errors
///
/// Returns a [`DxfError`] when the pair stream is malformed, the input is over
/// a limit, or no entity reaches the board.
pub fn read_dxf_with_stats(text: &str) -> Result<(Board, DxfStats), DxfError> {
    let pairs = pairs(text)?;
    let unit = units(&pairs);
    let mut layers: BTreeMap<String, Layer> = BTreeMap::new();
    let mut stats = DxfStats::default();
    let mut index = 0;
    while index < pairs.len() {
        let (kind, fields, next) = entity_at(&pairs, index);
        index = next;
        if kind == "SECTION" {
            continue;
        }
        if kind == "ENDSEC" || kind == "EOF" {
            continue;
        }
        if kind == "POLYLINE" {
            let (closed, layer_name, points, next) =
                polyline(&pairs, &fields, index, unit, &mut stats)?;
            index = next;
            add_polyline(&mut layers, &mut stats, &layer_name, closed, points)?;
            continue;
        }
        add_one(&mut layers, &mut stats, kind, &fields, unit)?;
    }
    if layers.is_empty() {
        return Err(DxfError::NoEntities);
    }
    let mut board = Board::new();
    for (_, layer) in layers {
        board.push(layer);
    }
    Ok((board, stats))
}

/// Parses one pair stream in a single pass over the text.
fn pairs<'a>(text: &'a str) -> Result<Vec<Pair<'a>>, DxfError> {
    let mut lines = text.lines().map(str::trim);
    let mut pairs = Vec::new();
    while let Some(code_line) = lines.next() {
        let code = code_line
            .parse::<i32>()
            .map_err(|_| DxfError::GroupCode(code_line.to_owned()))?;
        let Some(value) = lines.next() else {
            return Err(DxfError::Unpaired(code_line.to_owned()));
        };
        pairs.push(Pair { code, value });
    }
    if pairs.is_empty() {
        return Err(DxfError::Empty);
    }
    Ok(pairs)
}

/// One `0`-headed entity and the fields up to the next `0` code.
fn entity_at<'a>(pairs: &[Pair<'a>], start: usize) -> (&'a str, Vec<Pair<'a>>, usize) {
    let kind = pairs[start].value;
    let mut fields = Vec::new();
    let mut cursor = start + 1;
    while cursor < pairs.len() && pairs[cursor].code != 0 {
        fields.push(pairs[cursor]);
        cursor += 1;
    }
    (kind, fields, cursor)
}

/// Reads a R12 `POLYLINE` followed by `VERTEX` records and `SEQEND`.
fn polyline<'a>(
    pairs: &[Pair<'a>],
    fields: &[Pair<'a>],
    mut index: usize,
    unit: f64,
    stats: &mut DxfStats,
) -> Result<(bool, String, Vec<Point>, usize), DxfError> {
    ensure_entity_budget(stats)?;
    let closed = field(fields, 70)
        .and_then(|value| value.parse::<i32>().ok())
        .is_some_and(|flags| flags & 1 == 1);
    let layer_name = field(fields, 8).unwrap_or("0").to_owned();
    let mut points = Vec::new();
    let mut valid = true;
    while index < pairs.len() && pairs[index].code == 0 && pairs[index].value == "VERTEX" {
        let (_, vertex_fields, next) = entity_at(pairs, index);
        index = next;
        if let Some(point) = point(&vertex_fields, 10, 20, unit) {
            points.push(point);
        } else {
            valid = false;
        }
    }
    if index < pairs.len() && pairs[index].code == 0 && pairs[index].value == "SEQEND" {
        let (_, _, next) = entity_at(pairs, index);
        index = next;
    }
    if valid && points.len() >= 2 {
        ensure_point_budget(stats, points.len())?;
        Ok((closed, layer_name, points, index))
    } else {
        stats.skip();
        Ok((closed, layer_name, Vec::new(), index))
    }
}

/// Adds the parsed polyline when it has geometry.
fn add_polyline(
    layers: &mut BTreeMap<String, Layer>,
    stats: &mut DxfStats,
    layer_name: &str,
    closed: bool,
    points: Vec<Point>,
) -> Result<(), DxfError> {
    if points.len() < 2 {
        return Ok(());
    }
    let kind = if closed && points.len() >= 3 {
        ObjectKind::Region
    } else {
        ObjectKind::Trace
    };
    layer_for(layers, layer_name).add_object(kind, 0, Nm::ZERO, &points, &[]);
    stats.accept(points.len());
    Ok(())
}

/// Reads one top-level geometry entity and adds it to its layer.
fn add_one(
    layers: &mut BTreeMap<String, Layer>,
    stats: &mut DxfStats,
    kind: &str,
    fields: &[Pair<'_>],
    unit: f64,
) -> Result<(), DxfError> {
    ensure_entity_budget(stats)?;
    let Some((object_kind, points)) = geometry(kind, fields, unit) else {
        stats.skip();
        return Ok(());
    };
    ensure_point_budget(stats, points.len())?;
    let layer_name = field(fields, 8).unwrap_or("0");
    layer_for(layers, layer_name).add_object(object_kind, 0, Nm::ZERO, &points, &[]);
    stats.accept(points.len());
    Ok(())
}

/// One entity's object kind and points, or `None` when it is malformed or not
/// geometry this reader models.
fn geometry(kind: &str, fields: &[Pair<'_>], unit: f64) -> Option<(ObjectKind, Vec<Point>)> {
    match kind {
        "LINE" => {
            let start = point(fields, 10, 20, unit)?;
            let end = point(fields, 11, 21, unit)?;
            Some((ObjectKind::Trace, vec![start, end]))
        }
        "CIRCLE" => {
            let centre = point(fields, 10, 20, unit)?;
            let radius = positive(fields, 40)?;
            let ring = ring(centre, radius, 32, 0.0, std::f64::consts::TAU, unit)?;
            Some((ObjectKind::Region, ring))
        }
        "ARC" => {
            let centre = point(fields, 10, 20, unit)?;
            let radius = positive(fields, 40)?;
            let start = finite(fields, 50)?.rem_euclid(360.0);
            let end = finite(fields, 51)?.rem_euclid(360.0);
            let sweep = (end - start).rem_euclid(360.0).to_radians();
            let points = ring(centre, radius, 32, start.to_radians(), sweep, unit)?;
            Some((ObjectKind::Trace, points))
        }
        "LWPOLYLINE" => {
            let points = vertices(fields, unit)?;
            if points.len() < 2 {
                return None;
            }
            let closed = field(fields, 70)
                .and_then(|value| value.parse::<i32>().ok())
                .is_some_and(|flags| flags & 1 == 1);
            let kind = if closed && points.len() >= 3 {
                ObjectKind::Region
            } else {
                ObjectKind::Trace
            };
            Some((kind, points))
        }
        "SOLID" => {
            let first = point(fields, 10, 20, unit)?;
            let second = point(fields, 11, 21, unit)?;
            let third = if field(fields, 12).is_some() && field(fields, 22).is_some() {
                point(fields, 12, 22, unit)?
            } else {
                first
            };
            let fourth = if field(fields, 13).is_some() && field(fields, 23).is_some() {
                point(fields, 13, 23, unit)?
            } else {
                second
            };
            Some((ObjectKind::Region, vec![first, second, third, fourth]))
        }
        _ => None,
    }
}

/// Samples a circle or arc ring from an explicit centre and radius.
fn ring(
    centre: Point,
    radius: f64,
    steps: usize,
    start_rad: f64,
    sweep_rad: f64,
    unit: f64,
) -> Option<Vec<Point>> {
    let radius_mm = radius * unit;
    if !radius_mm.is_finite() {
        return None;
    }
    let centre_x_mm = centre.x.to_mm();
    let centre_y_mm = centre.y.to_mm();
    let full = sweep_rad >= std::f64::consts::TAU;
    let count = if full { steps } else { steps + 1 };
    let divisor = steps as f64;
    let mut points = Vec::with_capacity(count);
    for step in 0..count {
        let angle = start_rad + sweep_rad * step as f64 / divisor;
        let x_mm = centre_x_mm + radius_mm * angle.cos();
        let y_mm = centre_y_mm + radius_mm * angle.sin();
        points.push(Point::new(
            millimetres_to_nm(x_mm)?,
            millimetres_to_nm(y_mm)?,
        ));
    }
    Some(points)
}

/// Reads one `10`/`20`-style coordinate pair.
fn point(fields: &[Pair<'_>], x_code: i32, y_code: i32, unit: f64) -> Option<Point> {
    let x = finite(fields, x_code)?;
    let y = finite(fields, y_code)?;
    nm(x, y, unit)
}

/// Reads every repeated `10`/`20` pair of a lightweight polyline.
fn vertices(fields: &[Pair<'_>], unit: f64) -> Option<Vec<Point>> {
    let mut points = Vec::new();
    let mut x: Option<f64> = None;
    for pair in fields {
        match pair.code {
            10 => {
                let value = pair.value.parse::<f64>().ok()?;
                if !value.is_finite() {
                    return None;
                }
                x = Some(value);
            }
            20 => {
                let x = x.take()?;
                let y = pair.value.parse::<f64>().ok()?;
                if !y.is_finite() {
                    return None;
                }
                points.push(nm(x, y, unit)?);
            }
            _ => {}
        }
    }
    Some(points)
}

/// One finite floating-point field.
fn finite(fields: &[Pair<'_>], code: i32) -> Option<f64> {
    field(fields, code)?
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

/// One strictly positive finite float field.
fn positive(fields: &[Pair<'_>], code: i32) -> Option<f64> {
    finite(fields, code).filter(|value| *value > 0.0)
}

/// Millimetres per drawing unit from `$INSUNITS`.
fn units(pairs: &[Pair<'_>]) -> f64 {
    for (index, pair) in pairs.iter().enumerate() {
        if pair.code == 9
            && pair.value == "$INSUNITS"
            && let Some(units) = pairs.get(index + 1).filter(|pair| pair.code == 70)
        {
            return match units.value.parse::<i32>().unwrap_or(0) {
                1 => 25.4,
                9 => 0.0254,
                2 => 304.8,
                4 => 1.0,
                5 => 10.0,
                6 => 1_000.0,
                _ => 1.0,
            };
        }
    }
    1.0
}

/// First field with the requested group code.
fn field<'a>(fields: &[Pair<'a>], code: i32) -> Option<&'a str> {
    fields
        .iter()
        .find(|pair| pair.code == code)
        .map(|pair| pair.value)
}

/// Converts drawing millimetres to one integer-nanometre coordinate.
fn millimetres_to_nm(value_mm: f64) -> Option<Nm> {
    let scaled = (value_mm * 1_000_000.0).round();
    // `i64::MIN` is exactly representable as f64; the positive bound is kept
    // below 2^63 so the cast cannot saturate.
    const MIN_F: f64 = -9_223_372_036_854_775_808.0;
    const MAX_EXCLUSIVE_F: f64 = 9_223_372_036_854_775_808.0;
    if !scaled.is_finite() || !(MIN_F..MAX_EXCLUSIVE_F).contains(&scaled) {
        return None;
    }
    Some(Nm::new(scaled as i64))
}

/// Converts a drawing coordinate pair with its unit scale.
fn nm(x: f64, y: f64, unit: f64) -> Option<Point> {
    let x_mm = x * unit;
    let y_mm = y * unit;
    if !x_mm.is_finite() || !y_mm.is_finite() {
        return None;
    }
    Some(Point::new(
        millimetres_to_nm(x_mm)?,
        millimetres_to_nm(y_mm)?,
    ))
}

/// Layer table entry for a DXF layer name.
fn layer_for<'a>(layers: &'a mut BTreeMap<String, Layer>, name: &str) -> &'a mut Layer {
    layers
        .entry(name.to_owned())
        .or_insert_with(|| Layer::new(name, LayerKind::Other, LayerSide::None))
}

/// Refuses a file whose processed entity count reached the cap.
fn ensure_entity_budget(stats: &DxfStats) -> Result<(), DxfError> {
    if stats.entities.saturating_add(stats.skipped) >= MAX_ENTITIES {
        return Err(DxfError::TooManyEntities { max: MAX_ENTITIES });
    }
    Ok(())
}

/// Refuses an entity that would take the stored point count over the cap.
fn ensure_point_budget(stats: &DxfStats, add: usize) -> Result<(), DxfError> {
    if add > MAX_POINTS.saturating_sub(stats.points) {
        return Err(DxfError::TooManyPoints { max: MAX_POINTS });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::Nm;

    const SAMPLE: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
0\nLINE\n8\nTop\n10\n0.0\n20\n0.0\n11\n5.0\n21\n0.0\n\
0\nCIRCLE\n8\nTop\n10\n2.0\n20\n3.0\n40\n0.5\n\
0\nLWPOLYLINE\n8\nTop\n70\n1\n10\n0.0\n20\n0.0\n10\n1.0\n20\n0.0\n10\n1.0\n20\n1.0\n\
0\nARC\n8\nBottom\n10\n0.0\n20\n0.0\n40\n2.0\n50\n0.0\n51\n90.0\n\
0\nTEXT\n8\nTop\n10\n0.0\n20\n0.0\n1\nhello\n\
0\nENDSEC\n0\nEOF\n";

    #[test]
    fn reads_lines_circles_polylines_and_arcs_and_counts_skipped() {
        let (board, stats) = read_dxf_with_stats(SAMPLE).unwrap();
        assert_eq!(board.layers.len(), 2, "Top and Bottom");
        let top = board
            .layers
            .iter()
            .find(|layer| layer.name == "Top")
            .unwrap();
        assert_eq!(top.len(), 3, "line, circle, closed polyline; text skipped");
        assert_eq!(top.objects[0].kind, ObjectKind::Trace);
        assert_eq!(top.objects[1].kind, ObjectKind::Region, "circle filled");
        assert_eq!(top.objects[2].kind, ObjectKind::Region, "closed polyline");
        assert_eq!(stats.entities, 4);
        assert_eq!(stats.skipped, 1);
        assert_eq!(stats.points, 2 + 32 + 3 + 33);
        let start = top.object_points(&top.objects[0])[0];
        assert_eq!(start, Point::new(Nm::ZERO, Nm::ZERO));
        let end = top.object_points(&top.objects[0])[1];
        assert_eq!(end, Point::new(Nm::new(5_000_000), Nm::ZERO));
    }

    #[test]
    fn the_insunits_scale_the_coordinates() {
        let inches = SAMPLE.replace("70\n4\n", "70\n1\n");
        let (board, _) = read_dxf_with_stats(&inches).unwrap();
        let top = board
            .layers
            .iter()
            .find(|layer| layer.name == "Top")
            .unwrap();
        let end = top.object_points(&top.objects[0])[1];
        assert_eq!(end, Point::new(Nm::new(127_000_000), Nm::ZERO), "5 inches");
    }

    #[test]
    fn reads_the_r12_polyline_vertex_sequence() {
        let source = "0\nSECTION\n2\nENTITIES\n\
0\nPOLYLINE\n8\nTop\n66\n1\n70\n1\n\
0\nVERTEX\n8\nTop\n10\n0.0\n20\n0.0\n\
0\nVERTEX\n8\nTop\n10\n2.0\n20\n0.0\n\
0\nVERTEX\n8\nTop\n10\n2.0\n20\n1.0\n\
0\nSEQEND\n8\nTop\n0\nENDSEC\n0\nEOF\n";
        let (board, stats) = read_dxf_with_stats(source).unwrap();
        let layer = &board.layers[0];
        assert_eq!(stats.entities, 1);
        assert_eq!(stats.skipped, 0);
        assert_eq!(layer.len(), 1);
        assert_eq!(layer.objects[0].kind, ObjectKind::Region);
        assert_eq!(layer.object_points(&layer.objects[0]).len(), 3);
    }

    #[test]
    fn non_finite_and_overflowing_numbers_skip_their_entity() {
        let source = "0\nSECTION\n2\nENTITIES\n\
0\nLINE\n8\nTop\n10\nNaN\n20\n0.0\n11\n5.0\n21\n0.0\n\
0\nCIRCLE\n8\nTop\n10\n0.0\n20\n0.0\n40\ninf\n\
0\nLINE\n8\nTop\n10\n0.0\n20\n0.0\n11\n1e308\n21\n0.0\n\
0\nLINE\n8\nTop\n10\n0.0\n20\n0.0\n11\n1.0\n21\n1.0\n\
0\nLWPOLYLINE\n8\nTop\n70\n0\n10\n0.0\n20\n0.0\n10\nNaN\n20\n1.0\n\
0\nENDSEC\n0\nEOF\n";
        let (board, stats) = read_dxf_with_stats(source).unwrap();
        assert_eq!(stats.entities, 1);
        assert_eq!(stats.skipped, 4);
        assert_eq!(board.layers[0].len(), 1);
        let end = board.layers[0].object_points(&board.layers[0].objects[0])[1];
        assert_eq!(end, Point::new(Nm::new(1_000_000), Nm::new(1_000_000)));
    }

    #[test]
    fn an_unpaired_group_code_is_an_error() {
        let error = read_dxf("0\nSECTION\n2\nENTITIES\n0\n").unwrap_err();
        assert!(matches!(error, DxfError::Unpaired(_)), "{error}");
    }

    #[test]
    fn empty_and_entityless_inputs_are_errors() {
        assert!(matches!(read_dxf(""), Err(DxfError::Empty)));
        assert!(matches!(
            read_dxf("0\nSECTION\n2\nHEADER\n0\nENDSEC\n0\nEOF\n"),
            Err(DxfError::NoEntities)
        ));
    }

    #[test]
    fn the_size_and_budget_limits_refuse_before_allocating() {
        assert!(check_size(MAX_BYTES).is_ok());
        assert!(matches!(
            check_size(MAX_BYTES + 1),
            Err(DxfError::TooLarge { .. })
        ));
        let stats = DxfStats {
            entities: MAX_ENTITIES,
            skipped: 0,
            points: 0,
        };
        assert!(matches!(
            ensure_entity_budget(&stats),
            Err(DxfError::TooManyEntities { .. })
        ));
        let stats = DxfStats {
            entities: 0,
            skipped: 0,
            points: MAX_POINTS,
        };
        assert!(matches!(
            ensure_point_budget(&stats, 1),
            Err(DxfError::TooManyPoints { .. })
        ));
    }
}
