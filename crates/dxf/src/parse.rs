//! Reading DXF pairs into blocks and shapes.

use std::collections::BTreeMap;

use crate::{DxfError, DxfStats, MAX_ENTITIES};

/// A DXF group code and its value.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pair<'a> {
    pub(crate) code: i32,
    pub(crate) value: &'a str,
}

/// An affine transform in drawing millimetres.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Xf {
    pub(crate) a: f64,
    pub(crate) b: f64,
    pub(crate) c: f64,
    pub(crate) d: f64,
    pub(crate) tx: f64,
    pub(crate) ty: f64,
}

impl Xf {
    /// The identity transform.
    pub(crate) const fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: 0.0,
            ty: 0.0,
        }
    }

    /// A translation.
    pub(crate) fn translate(x: f64, y: f64) -> Self {
        Self {
            tx: x,
            ty: y,
            ..Self::identity()
        }
    }

    /// The product `self * other`: `other` is applied first.
    pub(crate) fn mul(self, other: Self) -> Self {
        Self {
            a: self.a * other.a + self.b * other.c,
            b: self.a * other.b + self.b * other.d,
            c: self.c * other.a + self.d * other.c,
            d: self.c * other.b + self.d * other.d,
            tx: self.a * other.tx + self.b * other.ty + self.tx,
            ty: self.c * other.tx + self.d * other.ty + self.ty,
        }
    }

    /// Applies the transform to one point.
    pub(crate) fn apply(self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.b * y + self.tx,
            self.c * x + self.d * y + self.ty,
        )
    }

    /// The factor a stroke width scales by.
    pub(crate) fn scale(self) -> f64 {
        let sx = (self.a * self.a + self.c * self.c).sqrt();
        let sy = (self.b * self.b + self.d * self.d).sqrt();
        sx.max(sy)
    }
}

/// One block definition.
#[derive(Clone, Debug)]
pub(crate) struct Block {
    pub(crate) base: (f64, f64),
    pub(crate) shapes: Vec<Shape>,
}

/// Geometry before it is placed on a board layer.
#[derive(Clone, Debug)]
pub(crate) enum Shape {
    /// A stroked path; closed with no width is a filled region.
    Stroke {
        layer: String,
        width: f64,
        closed: bool,
        points: Vec<(f64, f64)>,
    },
    /// A filled polygon.
    Fill {
        layer: String,
        points: Vec<(f64, f64)>,
    },
    /// A block reference.
    Insert {
        layer: String,
        name: String,
        x: f64,
        y: f64,
        rotation: f64,
        sx: f64,
        sy: f64,
    },
}

impl Shape {
    pub(crate) fn layer(&self) -> &str {
        match self {
            Self::Stroke { layer, .. } | Self::Fill { layer, .. } | Self::Insert { layer, .. } => {
                layer
            }
        }
    }
}

/// Everything read from one DXF text.
pub(crate) struct Drawing {
    pub(crate) shapes: Vec<Shape>,
    pub(crate) blocks: BTreeMap<String, Block>,
    pub(crate) layer_colours: BTreeMap<String, i32>,
    pub(crate) stats: DxfStats,
}

/// Which section of the drawing is being read.
#[derive(Copy, Clone, PartialEq, Eq)]
enum Section {
    Outside,
    Blocks,
    Entities,
}

/// A polyline vertex in drawing units.
#[derive(Clone, Copy)]
struct Vertex {
    x: f64,
    y: f64,
    bulge: f64,
    start_width: f64,
    end_width: f64,
}

/// Parses one DXF text into top-level shapes and block definitions.
pub(crate) fn parse(text: &str) -> Result<Drawing, DxfError> {
    let pairs = pairs(text)?;
    let unit = units(&pairs);
    let layer_colours = crate::layer::table_colours(&pairs);
    let mut stats = DxfStats::default();
    let mut blocks = BTreeMap::new();
    let mut shapes = Vec::new();
    let mut section = Section::Outside;
    let mut block: Option<(String, (f64, f64), Vec<Shape>)> = None;
    let mut index = 0;
    let mut source = 0usize;
    while index < pairs.len() {
        if pairs[index].code != 0 {
            index += 1;
            continue;
        }
        let kind = pairs[index].value;
        match kind {
            "SECTION" => {
                let (name, next) = section_name(&pairs, index + 1);
                section = match name {
                    Some("BLOCKS") => Section::Blocks,
                    Some("ENTITIES") => Section::Entities,
                    _ => Section::Outside,
                };
                index = next;
            }
            "ENDSEC" => {
                if let Some((name, base, entities)) = block.take()
                    && !name.is_empty()
                {
                    blocks.insert(
                        name,
                        Block {
                            base,
                            shapes: entities,
                        },
                    );
                }
                section = Section::Outside;
                index += 1;
            }
            "EOF" => break,
            "BLOCK" if section == Section::Blocks => {
                let end = entity_end(&pairs, index);
                let fields = &pairs[index + 1..end];
                let name = field(fields, 2).unwrap_or("").trim().to_owned();
                let base = (
                    number(fields, 10).unwrap_or(0.0),
                    number(fields, 20).unwrap_or(0.0),
                );
                block = Some((name, base, Vec::new()));
                index = end;
            }
            "ENDBLK" if section == Section::Blocks => {
                let end = entity_end(&pairs, index);
                if let Some((name, base, entities)) = block.take()
                    && !name.is_empty()
                {
                    blocks.insert(
                        name,
                        Block {
                            base,
                            shapes: entities,
                        },
                    );
                }
                index = end;
            }
            _ => match section {
                Section::Entities => {
                    let (shape, next) = parse_one(&pairs, index, unit, &mut stats, &mut source)?;
                    if let Some(shape) = shape {
                        shapes.push(shape);
                    } else {
                        stats.skip();
                    }
                    index = next;
                }
                Section::Blocks => {
                    if let Some((_, _, entities)) = block.as_mut() {
                        let (shape, next) =
                            parse_one(&pairs, index, unit, &mut stats, &mut source)?;
                        if let Some(shape) = shape {
                            entities.push(shape);
                        } else {
                            stats.skip();
                        }
                        index = next;
                    } else {
                        index = entity_end(&pairs, index);
                    }
                }
                Section::Outside => index += 1,
            },
        }
    }
    if let Some((name, base, entities)) = block.take()
        && !name.is_empty()
    {
        blocks.insert(
            name,
            Block {
                base,
                shapes: entities,
            },
        );
    }
    Ok(Drawing {
        shapes,
        blocks,
        layer_colours,
        stats,
    })
}

/// The section name after a `SECTION` record.
fn section_name<'a>(pairs: &[Pair<'a>], mut index: usize) -> (Option<&'a str>, usize) {
    let mut name = None;
    while index < pairs.len() && pairs[index].code != 0 {
        if pairs[index].code == 2 && name.is_none() {
            name = Some(pairs[index].value);
        }
        index += 1;
    }
    (name, index)
}

/// Parses one entity, consuming a R12 polyline's vertices as well.
fn parse_one(
    pairs: &[Pair<'_>],
    start: usize,
    unit: f64,
    stats: &mut DxfStats,
    source: &mut usize,
) -> Result<(Option<Shape>, usize), DxfError> {
    bump(source)?;
    let kind = pairs[start].value;
    let end = entity_end(pairs, start);
    let fields = &pairs[start + 1..end];
    if kind == "POLYLINE" {
        return parse_polyline(pairs, start, end, fields, unit, stats, source);
    }
    let shape = parse_entity(kind, fields, unit);
    if shape.is_some() {
        let _ = stats;
    }
    Ok((shape, end))
}

/// Account for one source record against the entity cap.
fn bump(source: &mut usize) -> Result<(), DxfError> {
    if *source >= MAX_ENTITIES {
        return Err(DxfError::TooManyEntities { max: MAX_ENTITIES });
    }
    *source += 1;
    Ok(())
}

/// The next code-0 record at or after `start + 1`.
fn entity_end(pairs: &[Pair<'_>], start: usize) -> usize {
    let mut index = start + 1;
    while index < pairs.len() && pairs[index].code != 0 {
        index += 1;
    }
    index
}

/// Reads every pair of the text in one pass.
fn pairs<'a>(text: &'a str) -> Result<Vec<Pair<'a>>, DxfError> {
    let mut lines = text.lines();
    let mut pairs = Vec::new();
    while let Some(code_line) = lines.next() {
        let code_line = code_line.trim();
        let code = code_line
            .parse::<i32>()
            .map_err(|_| DxfError::GroupCode(code_line.to_owned()))?;
        let Some(value) = lines.next() else {
            return Err(DxfError::Unpaired(code_line.to_owned()));
        };
        pairs.push(Pair {
            code,
            value: value.trim_end_matches('\r'),
        });
    }
    if pairs.is_empty() {
        return Err(DxfError::Empty);
    }
    Ok(pairs)
}

/// Millimetres per drawing unit from the header.
fn units(pairs: &[Pair<'_>]) -> f64 {
    let mut measurement = None;
    let mut insunits = None;
    let mut limmax = None;
    let mut extmin = None;
    let mut extmax = None;
    for (index, pair) in pairs.iter().enumerate() {
        if pair.code != 9 {
            continue;
        }
        match pair.value.trim() {
            "$MEASUREMENT" => {
                measurement = next_int(pairs, index);
            }
            "$INSUNITS" => {
                insunits = next_int(pairs, index);
            }
            "$LIMMAX" => {
                limmax = next_xy(pairs, index);
            }
            "$EXTMIN" => {
                extmin = next_xy(pairs, index);
            }
            "$EXTMAX" => {
                extmax = next_xy(pairs, index);
            }
            _ => {}
        }
    }
    // Altium writes `$INSUNITS=1` in metric drawings too; a metric
    // `$MEASUREMENT` states the authored unit correctly and takes precedence.
    if measurement == Some(1) {
        return 1.0;
    }
    if let Some(value) = insunits
        && value != 0
    {
        return match value {
            1 => 25.4,
            2 => 304.8,
            3 => 1_609_344.0,
            4 => 1.0,
            5 => 10.0,
            6 => 1_000.0,
            7 => 1_000_000.0,
            8 => 0.000_025_4,
            9 => 0.0254,
            10 => 914.4,
            11 => 1e-7,
            12 => 1e-6,
            13 => 0.001,
            14 => 100.0,
            15 => 10_000.0,
            16 => 100_000.0,
            _ => 1.0,
        };
    }
    // R12/R13/R14 exports may carry no `$INSUNITS`, and old exporters also
    // write `$MEASUREMENT=0` on millimetre drawings. Their drawing limits or
    // extents are in the authored unit; a horizontal or vertical span under
    // 50 units is an inch drawing, while a larger one stays in millimetres.
    if let Some((x, y)) = limmax {
        let extent = x.abs().max(y.abs());
        if extent > 0.0 {
            return if extent <= 50.0 { 25.4 } else { 1.0 };
        }
    }
    if let (Some(min), Some(max)) = (extmin, extmax) {
        let extent = (max.0 - min.0).abs().max((max.1 - min.1).abs());
        if extent > 0.0 {
            return if extent <= 50.0 { 25.4 } else { 1.0 };
        }
    }
    if measurement == Some(0) {
        return 25.4;
    }
    1.0
}

/// The integer value following a header variable.
fn next_int(pairs: &[Pair<'_>], index: usize) -> Option<i32> {
    pairs
        .get(index + 1)
        .filter(|pair| pair.code == 70)
        .and_then(|pair| pair.value.trim().parse().ok())
}

/// The `10`/`20` pair following a header variable.
fn next_xy(pairs: &[Pair<'_>], index: usize) -> Option<(f64, f64)> {
    let mut x = None;
    let mut y = None;
    for pair in pairs.iter().skip(index + 1).take(6) {
        if pair.code == 9 {
            break;
        }
        if pair.code == 10 {
            x = pair
                .value
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite());
        } else if pair.code == 20 {
            y = pair
                .value
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite());
        }
    }
    x.zip(y)
}

/// First value with one group code.
pub(crate) fn field<'a>(fields: &[Pair<'a>], code: i32) -> Option<&'a str> {
    fields
        .iter()
        .find(|pair| pair.code == code)
        .map(|pair| pair.value)
}

/// First finite float with one group code.
fn number(fields: &[Pair<'_>], code: i32) -> Option<f64> {
    field(fields, code)
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite())
}

/// First integer with one group code.
fn integer(fields: &[Pair<'_>], code: i32) -> Option<i32> {
    field(fields, code).and_then(|value| value.trim().parse::<i32>().ok())
}

/// A point from two group codes, in millimetres.
fn point(fields: &[Pair<'_>], x_code: i32, y_code: i32, unit: f64) -> Option<(f64, f64)> {
    Some((
        number(fields, x_code)? * unit,
        number(fields, y_code)? * unit,
    ))
}

/// Parses one non-polyline entity.
fn parse_entity(kind: &str, fields: &[Pair<'_>], unit: f64) -> Option<Shape> {
    let layer = field(fields, 8).unwrap_or("0").trim().to_owned();
    match kind {
        "LINE" => {
            let start = point(fields, 10, 20, unit)?;
            let end = point(fields, 11, 21, unit)?;
            Some(Shape::Stroke {
                layer,
                width: 0.0,
                closed: false,
                points: vec![start, end],
            })
        }
        "CIRCLE" => {
            let centre = point(fields, 10, 20, unit)?;
            let radius = number(fields, 40)?;
            if radius <= 0.0 {
                return None;
            }
            let points = ring(centre, radius, 32, 0.0, std::f64::consts::TAU, true);
            Some(Shape::Stroke {
                layer,
                width: 0.0,
                closed: true,
                points,
            })
        }
        "ARC" => {
            let centre = point(fields, 10, 20, unit)?;
            let radius = number(fields, 40)?;
            if radius <= 0.0 {
                return None;
            }
            let start = number(fields, 50)?.rem_euclid(360.0);
            let end = number(fields, 51)?.rem_euclid(360.0);
            let sweep = (end - start).rem_euclid(360.0).to_radians();
            let points = ring(centre, radius, 32, start.to_radians(), sweep, false);
            Some(Shape::Stroke {
                layer,
                width: 0.0,
                closed: false,
                points,
            })
        }
        "LWPOLYLINE" => parse_lwpolyline(layer, fields, unit),
        "SOLID" => {
            let first = point(fields, 10, 20, unit)?;
            let second = point(fields, 11, 21, unit)?;
            let third = point(fields, 12, 22, unit)?;
            let fourth = point(fields, 13, 23, unit).unwrap_or(third);
            Some(Shape::Fill {
                layer,
                points: vec![first, second, fourth, third],
            })
        }
        "HATCH" => parse_hatch(layer, fields, unit),
        "INSERT" => parse_insert(layer, fields, unit),
        _ => None,
    }
}

/// Reads a lightweight polyline, including its widths and bulges.
fn parse_lwpolyline(layer: String, fields: &[Pair<'_>], unit: f64) -> Option<Shape> {
    let closed = integer(fields, 70).is_some_and(|flags| flags & 1 == 1);
    let constant = number(fields, 43).unwrap_or(0.0).max(0.0);
    let mut vertices: Vec<Vertex> = Vec::new();
    for pair in fields {
        match pair.code {
            10 => {
                let x = pair.value.trim().parse::<f64>().ok()?;
                if !x.is_finite() {
                    return None;
                }
                vertices.push(Vertex {
                    x,
                    y: f64::NAN,
                    bulge: 0.0,
                    start_width: 0.0,
                    end_width: 0.0,
                });
            }
            20 => {
                let y = pair.value.trim().parse::<f64>().ok()?;
                if !y.is_finite() {
                    return None;
                }
                vertices.last_mut()?.y = y;
            }
            40 => {
                let width = pair.value.trim().parse::<f64>().ok()?;
                if width.is_finite()
                    && let Some(vertex) = vertices.last_mut()
                {
                    vertex.start_width = width.max(0.0);
                }
            }
            41 => {
                let width = pair.value.trim().parse::<f64>().ok()?;
                if width.is_finite()
                    && let Some(vertex) = vertices.last_mut()
                {
                    vertex.end_width = width.max(0.0);
                }
            }
            42 => {
                let bulge = pair.value.trim().parse::<f64>().ok()?;
                if bulge.is_finite()
                    && let Some(vertex) = vertices.last_mut()
                {
                    vertex.bulge = bulge;
                }
            }
            _ => {}
        }
    }
    if vertices.iter().any(|vertex| !vertex.y.is_finite()) {
        return None;
    }
    let vertex_width = vertices
        .iter()
        .map(|vertex| vertex.start_width.max(vertex.end_width))
        .fold(0.0, f64::max);
    let width = if constant > 0.0 {
        constant
    } else {
        vertex_width
    };
    polyline_shape(layer, closed, width, &vertices, unit)
}

/// Reads an R12 polyline and its following vertices.
fn parse_polyline(
    pairs: &[Pair<'_>],
    start: usize,
    end: usize,
    fields: &[Pair<'_>],
    unit: f64,
    stats: &mut DxfStats,
    source: &mut usize,
) -> Result<(Option<Shape>, usize), DxfError> {
    let _ = (start, stats);
    let layer = field(fields, 8).unwrap_or("0").trim().to_owned();
    let flags = integer(fields, 70).unwrap_or(0);
    let closed = flags & 1 == 1;
    // 3D polylines, polygon meshes and polyface meshes are not 2D artwork:
    // their face records carry indices and zero coordinates, so treating
    // every vertex as a point would draw lines to the drawing origin.
    let mesh = flags & (8 | 16 | 64) != 0;
    let mut width = number(fields, 40)
        .unwrap_or(0.0)
        .max(number(fields, 41).unwrap_or(0.0))
        .max(0.0);
    let mut vertices: Vec<Vertex> = Vec::new();
    let mut index = end;
    while index < pairs.len() && pairs[index].code == 0 && pairs[index].value == "VERTEX" {
        bump(source)?;
        let vertex_end = entity_end(pairs, index);
        let vertex_fields = &pairs[index + 1..vertex_end];
        if !mesh && let (Some(x), Some(y)) = (number(vertex_fields, 10), number(vertex_fields, 20))
        {
            let start_width = number(vertex_fields, 40).unwrap_or(0.0).max(0.0);
            let end_width = number(vertex_fields, 41).unwrap_or(0.0).max(0.0);
            width = width.max(start_width).max(end_width);
            vertices.push(Vertex {
                x,
                y,
                bulge: number(vertex_fields, 42).unwrap_or(0.0),
                start_width,
                end_width,
            });
        }
        index = vertex_end;
    }
    if index < pairs.len() && pairs[index].code == 0 && pairs[index].value == "SEQEND" {
        index = entity_end(pairs, index);
    }
    if mesh {
        return Ok((None, index));
    }
    Ok((polyline_shape(layer, closed, width, &vertices, unit), index))
}

/// Samples a vertex list and its bulges into a stroked shape.
fn polyline_shape(
    layer: String,
    closed: bool,
    width: f64,
    vertices: &[Vertex],
    unit: f64,
) -> Option<Shape> {
    if vertices.len() < 2 || !width.is_finite() {
        return None;
    }
    let raw = sample_vertices(vertices, closed);
    if raw.len() < 2 {
        return None;
    }
    let points = raw.into_iter().map(|(x, y)| (x * unit, y * unit)).collect();
    Some(Shape::Stroke {
        layer,
        width: width * unit,
        closed,
        points,
    })
}

/// The arc samples of a polyline between its vertices.
fn sample_vertices(vertices: &[Vertex], closed: bool) -> Vec<(f64, f64)> {
    let mut out = vec![(vertices[0].x, vertices[0].y)];
    let count = if closed {
        vertices.len()
    } else {
        vertices.len() - 1
    };
    for index in 0..count {
        let from = vertices[index];
        let to = vertices[(index + 1) % vertices.len()];
        let skip_target = closed && index + 1 == count;
        sample_segment(
            &mut out,
            (from.x, from.y),
            (to.x, to.y),
            from.bulge,
            skip_target,
        );
    }
    out
}

/// Appends one straight or bulged segment to a sampled polyline.
fn sample_segment(
    out: &mut Vec<(f64, f64)>,
    from: (f64, f64),
    to: (f64, f64),
    bulge: f64,
    skip_target: bool,
) {
    if bulge.abs() < 1e-12 {
        if !skip_target {
            out.push(to);
        }
        return;
    }
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let chord = dx.hypot(dy);
    if chord < 1e-12 {
        if !skip_target {
            out.push(to);
        }
        return;
    }
    let offset = chord * (1.0 - bulge * bulge) / (4.0 * bulge);
    let centre = (
        (from.0 + to.0) / 2.0 - dy / chord * offset,
        (from.1 + to.1) / 2.0 + dx / chord * offset,
    );
    let radius = chord * (1.0 + bulge * bulge) / (4.0 * bulge.abs());
    let start = (from.1 - centre.1).atan2(from.0 - centre.0);
    let end = (to.1 - centre.1).atan2(to.0 - centre.0);
    let sweep = if bulge > 0.0 {
        let angle = (end - start).rem_euclid(std::f64::consts::TAU);
        if angle == 0.0 {
            std::f64::consts::TAU
        } else {
            angle
        }
    } else {
        let angle = (start - end).rem_euclid(std::f64::consts::TAU);
        -(if angle == 0.0 {
            std::f64::consts::TAU
        } else {
            angle
        })
    };
    let steps = ((sweep.abs() / std::f64::consts::TAU * 32.0).ceil() as usize).max(4);
    for step in 1..=steps {
        if skip_target && step == steps {
            continue;
        }
        let angle = start + sweep * step as f64 / steps as f64;
        out.push((
            centre.0 + radius * angle.cos(),
            centre.1 + radius * angle.sin(),
        ));
    }
}

/// A circle or arc's sampled points.
fn ring(
    centre: (f64, f64),
    radius: f64,
    steps: usize,
    start: f64,
    sweep: f64,
    full: bool,
) -> Vec<(f64, f64)> {
    let count = if full { steps } else { steps + 1 };
    (0..count)
        .map(|step| {
            let angle = start + sweep * step as f64 / steps as f64;
            (
                centre.0 + radius * angle.cos(),
                centre.1 + radius * angle.sin(),
            )
        })
        .collect()
}

/// Reads a solid single-loop hatch boundary into one filled polygon.
fn parse_hatch(layer: String, fields: &[Pair<'_>], unit: f64) -> Option<Shape> {
    if integer(fields, 91).unwrap_or(1) != 1 {
        return None;
    }
    let start = fields.iter().position(|pair| pair.code == 92)?;
    let flags = fields[start].value.trim().parse::<i32>().ok()?;
    let points = if flags & 2 != 0 {
        hatch_polyline(fields, start + 1)?
    } else {
        hatch_edges(fields, start + 1)?
    };
    let mut points: Vec<(f64, f64)> = points
        .into_iter()
        .map(|(x, y)| (x * unit, y * unit))
        .collect();
    trim_closed(&mut points);
    if points.len() < 3 {
        return None;
    }
    Some(Shape::Fill { layer, points })
}

/// Reads a hatch polyline boundary path, including its bulges.
fn hatch_polyline(fields: &[Pair<'_>], start: usize) -> Option<Vec<(f64, f64)>> {
    let count_index = fields[start..].iter().position(|pair| pair.code == 93)? + start;
    let count = fields[count_index].value.trim().parse::<usize>().ok()?;
    if count < 2 {
        return None;
    }
    let closed = integer(&fields[start..count_index], 73).unwrap_or(1) != 0;
    let mut vertices = Vec::with_capacity(count);
    let mut index = count_index + 1;
    while index < fields.len() && vertices.len() < count {
        let pair = fields[index];
        index += 1;
        if pair.code != 10 {
            if matches!(pair.code, 92 | 97) {
                return None;
            }
            continue;
        }
        let x = finite_number(pair)?;
        let mut y = None;
        let mut bulge = 0.0;
        while index < fields.len() && matches!(fields[index].code, 20 | 42) {
            match fields[index].code {
                20 => y = Some(finite_number(fields[index])?),
                42 => bulge = finite_number(fields[index])?,
                _ => {}
            }
            index += 1;
        }
        vertices.push(Vertex {
            x,
            y: y?,
            bulge,
            start_width: 0.0,
            end_width: 0.0,
        });
    }
    if vertices.len() != count {
        return None;
    }
    Some(sample_vertices(&vertices, closed))
}

/// Reads a hatch boundary path made of line and circular-arc edges.
fn hatch_edges(fields: &[Pair<'_>], start: usize) -> Option<Vec<(f64, f64)>> {
    let count_index = fields[start..].iter().position(|pair| pair.code == 93)? + start;
    let count = fields[count_index].value.trim().parse::<usize>().ok()?;
    if count == 0 {
        return None;
    }
    let mut points = Vec::new();
    let mut index = count_index + 1;
    for _ in 0..count {
        while index < fields.len() && fields[index].code != 72 {
            if fields[index].code >= 90 {
                return None;
            }
            index += 1;
        }
        let edge_type = fields.get(index)?.value.trim().parse::<i32>().ok()?;
        let edge_start = index + 1;
        let edge_end = fields[edge_start..]
            .iter()
            .position(|pair| matches!(pair.code, 72 | 92 | 97))
            .map_or(fields.len(), |offset| edge_start + offset);
        let edge = &fields[edge_start..edge_end];
        match edge_type {
            1 => hatch_line(edge, &mut points)?,
            2 => hatch_arc(edge, &mut points)?,
            _ => return None,
        }
        index = edge_end;
    }
    Some(points)
}

/// Appends one straight hatch edge.
fn hatch_line(edge: &[Pair<'_>], points: &mut Vec<(f64, f64)>) -> Option<()> {
    let from = point(edge, 10, 20, 1.0)?;
    let to = point(edge, 11, 21, 1.0)?;
    append_point(points, from);
    append_point(points, to);
    Some(())
}

/// Appends one circular-arc hatch edge sampled into line segments.
fn hatch_arc(edge: &[Pair<'_>], points: &mut Vec<(f64, f64)>) -> Option<()> {
    let centre = point(edge, 10, 20, 1.0)?;
    let radius = number(edge, 40)?;
    if radius <= 0.0 {
        return None;
    }
    let start = number(edge, 50)?.to_radians();
    let end = number(edge, 51)?.to_radians();
    let ccw = integer(edge, 73).unwrap_or(1) != 0;
    let raw = end - start;
    let sweep = if ccw {
        raw.rem_euclid(std::f64::consts::TAU)
    } else {
        -((-raw).rem_euclid(std::f64::consts::TAU))
    };
    let steps = ((sweep.abs() / std::f64::consts::TAU * 32.0).ceil() as usize).max(4);
    for step in 0..=steps {
        let angle = start + sweep * step as f64 / steps as f64;
        append_point(
            points,
            (
                centre.0 + radius * angle.cos(),
                centre.1 + radius * angle.sin(),
            ),
        );
    }
    Some(())
}

/// Parses a finite coordinate value.
fn finite_number(pair: Pair<'_>) -> Option<f64> {
    pair.value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

/// Appends a point unless it repeats the last one.
fn append_point(points: &mut Vec<(f64, f64)>, point: (f64, f64)) {
    if let Some(&last) = points.last()
        && (last.0 - point.0).abs() < 1e-9
        && (last.1 - point.1).abs() < 1e-9
    {
        return;
    }
    points.push(point);
}

/// Drops the repeated closing point of a filled ring.
fn trim_closed(points: &mut Vec<(f64, f64)>) {
    if points.len() > 1
        && let (Some(&first), Some(&last)) = (points.first(), points.last())
        && (first.0 - last.0).abs() < 1e-6
        && (first.1 - last.1).abs() < 1e-6
    {
        points.pop();
    }
}

/// Reads a block reference.
fn parse_insert(layer: String, fields: &[Pair<'_>], unit: f64) -> Option<Shape> {
    let name = field(fields, 2)?.trim().to_owned();
    if name.is_empty() {
        return None;
    }
    let (x, y) = point(fields, 10, 20, unit)?;
    let rotation = number(fields, 50).unwrap_or(0.0);
    let sx = number(fields, 41).unwrap_or(1.0);
    let sy = number(fields, 42).unwrap_or(1.0);
    if sx == 0.0 || sy == 0.0 {
        return None;
    }
    Some(Shape::Insert {
        layer,
        name,
        x,
        y,
        rotation,
        sx,
        sy,
    })
}
