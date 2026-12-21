//! Turning parsed DXF shapes into board layers and model objects.

use std::collections::{BTreeMap, HashMap, HashSet};

use etcharion_model::{Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};

use crate::parse::{Block, Drawing, Shape, Xf};
use crate::{DxfError, DxfStats, ensure_entity_budget, ensure_point_budget};

/// Geometry after block expansion, in drawing millimetres.
enum Resolved {
    Stroke {
        points: Vec<(f64, f64)>,
        width: f64,
        closed: bool,
    },
    Fill {
        points: Vec<(f64, f64)>,
    },
}

/// Builds the board from a parsed drawing.
pub(crate) fn build(drawing: Drawing) -> Result<(Board, DxfStats), DxfError> {
    let Drawing {
        shapes,
        blocks,
        mut stats,
    } = drawing;
    let mut layers: BTreeMap<String, Vec<Resolved>> = BTreeMap::new();
    for shape in &shapes {
        add_shape(
            &blocks,
            &mut layers,
            &mut stats,
            shape,
            Xf::identity(),
            None,
            0,
        )?;
    }
    let mut board = Board::new();
    for (name, resolved) in layers {
        let (kind, side) = classify_layer(&name);
        let mut layer = Layer::new(&name, kind, side);
        emit_layer(&mut layer, kind, &resolved, &mut stats)?;
        if !layer.is_empty() {
            board.push(layer);
        }
    }
    if board.layers.is_empty() {
        return Err(DxfError::NoEntities);
    }
    Ok((board, stats))
}

/// Expands one shape into layer geometry, recursively for block references.
fn add_shape(
    blocks: &BTreeMap<String, Block>,
    layers: &mut BTreeMap<String, Vec<Resolved>>,
    stats: &mut DxfStats,
    shape: &Shape,
    transform: Xf,
    inherited: Option<&str>,
    depth: usize,
) -> Result<(), DxfError> {
    let layer = layer_name(shape.layer(), inherited);
    match shape {
        Shape::Stroke {
            width,
            closed,
            points,
            ..
        } => {
            let moved = transform_points(points, transform);
            if moved.len() >= 2 {
                layers.entry(layer).or_default().push(Resolved::Stroke {
                    points: moved,
                    width: (width * transform.scale()).max(0.0),
                    closed: *closed,
                });
            } else {
                stats.skip();
            }
        }
        Shape::Fill { points, .. } => {
            let moved = transform_points(points, transform);
            if moved.len() >= 3 {
                layers
                    .entry(layer)
                    .or_default()
                    .push(Resolved::Fill { points: moved });
            } else {
                stats.skip();
            }
        }
        Shape::Insert {
            name,
            x,
            y,
            rotation,
            sx,
            sy,
            ..
        } => {
            if depth >= 8 {
                stats.skip();
                return Ok(());
            }
            let Some(block) = blocks.get(name) else {
                stats.skip();
                return Ok(());
            };
            let insertion = insert_transform(*x, *y, *rotation, *sx, *sy);
            let placement = transform
                .mul(insertion)
                .mul(Xf::translate(-block.base.0, -block.base.1));
            for child in &block.shapes {
                add_shape(
                    blocks,
                    layers,
                    stats,
                    child,
                    placement,
                    Some(&layer),
                    depth + 1,
                )?;
            }
        }
    }
    Ok(())
}

/// The layer an entity lands on, inheriting a block insert's layer from `0`.
fn layer_name(own: &str, inherited: Option<&str>) -> String {
    let own = own.trim();
    if (own.is_empty() || own == "0")
        && let Some(parent) = inherited
    {
        parent.to_owned()
    } else {
        own.to_owned()
    }
}

/// The matrix of one block insertion: scale, rotate, then translate.
fn insert_transform(x: f64, y: f64, rotation: f64, sx: f64, sy: f64) -> Xf {
    let angle = rotation.to_radians();
    let (sin, cos) = angle.sin_cos();
    Xf {
        a: cos * sx,
        b: -sin * sy,
        c: sin * sx,
        d: cos * sy,
        tx: x,
        ty: y,
    }
}

/// Moves a polyline through one transform.
fn transform_points(points: &[(f64, f64)], transform: Xf) -> Vec<(f64, f64)> {
    points
        .iter()
        .map(|&(x, y)| transform.apply(x, y))
        .filter(|&(x, y)| x.is_finite() && y.is_finite())
        .collect()
}

/// Emits one layer's resolved shapes in order, joining copper outlines.
fn emit_layer(
    layer: &mut Layer,
    kind: LayerKind,
    resolved: &[Resolved],
    stats: &mut DxfStats,
) -> Result<(), DxfError> {
    let (cycles, consumed) = if kind == LayerKind::Copper {
        line_cycles(resolved)
    } else {
        (HashMap::new(), HashSet::new())
    };
    for (index, shape) in resolved.iter().enumerate() {
        if consumed.contains(&index) && !cycles.contains_key(&index) {
            continue;
        }
        if let Some(points) = cycles.get(&index) {
            let points = to_nm_points(points);
            if let Some(points) = points {
                emit_object(layer, ObjectKind::Region, Nm::ZERO, &points, stats)?;
            }
            continue;
        }
        match shape {
            Resolved::Stroke {
                points,
                width,
                closed,
            } => {
                let Some(points) = to_nm_points(points) else {
                    stats.skip();
                    continue;
                };
                if points.len() < 2 {
                    stats.skip();
                    continue;
                }
                let Some(width) = to_nm(*width) else {
                    stats.skip();
                    continue;
                };
                if *closed && points.len() >= 3 {
                    let kind = if width.get() > 0 {
                        ObjectKind::Polygon
                    } else {
                        ObjectKind::Region
                    };
                    emit_object(layer, kind, width, &points, stats)?;
                } else {
                    emit_object(layer, ObjectKind::Trace, width, &points, stats)?;
                }
            }
            Resolved::Fill { points } => {
                let Some(points) = to_nm_points(points) else {
                    stats.skip();
                    continue;
                };
                if points.len() < 3 {
                    stats.skip();
                    continue;
                }
                emit_object(layer, ObjectKind::Region, Nm::ZERO, &points, stats)?;
            }
        }
    }
    Ok(())
}

/// Adds one model object after checking both budgets.
fn emit_object(
    layer: &mut Layer,
    kind: ObjectKind,
    width: Nm,
    points: &[Point],
    stats: &mut DxfStats,
) -> Result<(), DxfError> {
    ensure_entity_budget(stats)?;
    ensure_point_budget(stats, points.len())?;
    layer.add_object(kind, 0, width, points, &[]);
    stats.accept(points.len());
    Ok(())
}

/// Converts a list of millimetre points to integer nanometres.
fn to_nm_points(points: &[(f64, f64)]) -> Option<Vec<Point>> {
    points
        .iter()
        .map(|&(x, y)| Some(Point::new(to_nm(x)?, to_nm(y)?)))
        .collect()
}

/// Converts one millimetre length, refusing values outside `Nm`.
fn to_nm(value: f64) -> Option<Nm> {
    let scaled = (value * 1_000_000.0).round();
    const MIN: f64 = -9_223_372_036_854_775_808.0;
    const MAX: f64 = 9_223_372_036_854_775_808.0;
    if !scaled.is_finite() || !(MIN..MAX).contains(&scaled) {
        return None;
    }
    Some(Nm::new(scaled as i64))
}

/// An integer endpoint key for joining line segments, to 0.1 micrometres.
type Key = (i64, i64);

/// Closed loops keyed by the index of their first stroke.
type Loops = HashMap<usize, Vec<(f64, f64)>>;

/// One deduplicated zero-width line segment.
struct Segment {
    index: usize,
    a: Key,
    b: Key,
    pa: (f64, f64),
    pb: (f64, f64),
}

/// Joins zero-width line segments on copper into filled closed loops.
///
/// Altium's DXF export draws polygon pours as many zero-width `LINE` entities,
/// often repeating each edge. Deduplicating the edges and walking the cycles
/// turns each outline back into the filled region it stands for. Any component
/// that is not a simple cycle stays a set of separate traces.
fn line_cycles(resolved: &[Resolved]) -> (Loops, HashSet<usize>) {
    let mut segments = Vec::new();
    let mut seen = HashSet::new();
    let mut consumed = HashSet::new();
    for (index, shape) in resolved.iter().enumerate() {
        let Resolved::Stroke {
            points,
            width,
            closed,
        } = shape
        else {
            continue;
        };
        if *closed || *width > 0.0 || points.len() != 2 {
            continue;
        }
        let a = quantize(points[0]);
        let b = quantize(points[1]);
        if a == b {
            continue;
        }
        let pair = if a <= b { (a, b) } else { (b, a) };
        if !seen.insert(pair) {
            consumed.insert(index);
            continue;
        }
        segments.push(Segment {
            index,
            a,
            b,
            pa: points[0],
            pb: points[1],
        });
    }
    let mut adjacency: HashMap<Key, Vec<usize>> = HashMap::new();
    for (edge, segment) in segments.iter().enumerate() {
        adjacency.entry(segment.a).or_default().push(edge);
        adjacency.entry(segment.b).or_default().push(edge);
    }
    let mut visited = vec![false; segments.len()];
    let mut cycles = HashMap::new();
    for start in 0..segments.len() {
        if visited[start] {
            continue;
        }
        let mut component = Vec::new();
        let mut stack = vec![start];
        visited[start] = true;
        while let Some(edge) = stack.pop() {
            component.push(edge);
            for node in [segments[edge].a, segments[edge].b] {
                for &neighbour in &adjacency[&node] {
                    if !visited[neighbour] {
                        visited[neighbour] = true;
                        stack.push(neighbour);
                    }
                }
            }
        }
        if component.len() < 3
            || component.iter().any(|&edge| {
                adjacency[&segments[edge].a].len() != 2 || adjacency[&segments[edge].b].len() != 2
            })
        {
            continue;
        }
        let first = component[0];
        let mut node = segments[first].a;
        let mut previous = None;
        let mut points = Vec::with_capacity(component.len());
        for _ in 0..component.len() {
            let Some(&edge) = adjacency[&node]
                .iter()
                .find(|&&edge| Some(edge) != previous)
            else {
                break;
            };
            let segment = &segments[edge];
            let (at, next) = if segment.a == node {
                (segment.pa, segment.b)
            } else {
                (segment.pb, segment.a)
            };
            points.push(at);
            previous = Some(edge);
            node = next;
        }
        if points.len() < 3 || node != segments[first].a {
            continue;
        }
        let representative = component
            .iter()
            .map(|&edge| segments[edge].index)
            .min()
            .unwrap_or(0);
        for edge in &component {
            consumed.insert(segments[*edge].index);
        }
        cycles.insert(representative, points);
    }
    (cycles, consumed)
}

/// Quantizes a point to a 100 nm grid for endpoint matching.
fn quantize(point: (f64, f64)) -> Key {
    (
        (point.0 * 10_000.0).round() as i64,
        (point.1 * 10_000.0).round() as i64,
    )
}

/// The coarse bucket and side a DXF layer name stands for.
fn classify_layer(name: &str) -> (LayerKind, LayerSide) {
    let lower = name.to_ascii_lowercase();
    let top = lower.contains("top")
        || lower.contains("f_cu")
        || lower.contains("f.cu")
        || lower.ends_with(".gtl");
    let bottom = lower.contains("bottom")
        || lower.contains("bot")
        || lower.contains("b_cu")
        || lower.contains("b.cu")
        || lower.ends_with(".gbl");
    let side = if bottom {
        LayerSide::Bottom
    } else if top {
        LayerSide::Top
    } else {
        LayerSide::None
    };
    if lower.contains("keep-out")
        || lower.contains("keepout")
        || lower.contains("outline")
        || lower.contains("profile")
        || lower.contains("edge_cuts")
        || lower.contains("edge.cuts")
    {
        return (LayerKind::Outline, LayerSide::None);
    }
    if lower.contains("overlay")
        || lower.contains("silkscreen")
        || lower.contains("silk")
        || lower.contains("legend")
        || lower.contains("refdes")
    {
        return (LayerKind::Silkscreen, side);
    }
    if lower.contains("paste") {
        return (LayerKind::Paste, side);
    }
    if lower.contains("solder") || lower.contains("mask") {
        return (LayerKind::SolderMask, side);
    }
    if lower.contains("hole") {
        return (LayerKind::Other, LayerSide::None);
    }
    if lower.contains("drill") {
        return (LayerKind::Drill, LayerSide::None);
    }
    if lower.contains("mechanical") || lower.contains("dimension") {
        return (LayerKind::Mechanical, side);
    }
    let copper = lower.contains("copper")
        || lower.contains("layer")
        || lower.contains("signal")
        || lower.contains("sig")
        || lower.contains("gnd")
        || lower.contains("pwr")
        || lower.contains("power")
        || lower.contains("poly")
        || lower.contains("core")
        || lower == "top"
        || lower == "bottom";
    if copper {
        let side = if side == LayerSide::None {
            LayerSide::Inner
        } else {
            side
        };
        return (LayerKind::Copper, side);
    }
    (LayerKind::Other, LayerSide::None)
}
