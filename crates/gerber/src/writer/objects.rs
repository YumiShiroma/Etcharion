//! Object emitters: one function per object kind and the region contours.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use etcharion_model::{GraphicObject, Layer, Point};

use super::attributes::{object_attributes, reset_attributes};
use super::format::{Precision, distance, offset, write_xy};

pub(super) fn write_flash(
    object: &GraphicObject,
    code: u32,
    layer: &Layer,
    precision: Precision,
) -> String {
    let Some(first) = layer.object_points(object).first() else {
        return String::new();
    };
    let mut text = object_attributes(object, layer);
    let _ = writeln!(text, "D{code}*");
    write_xy(&mut text, *first, precision);
    text.push_str("D03*\n");
    text.push_str(reset_attributes(object, layer));
    text
}

pub(super) fn write_trace(
    object: &GraphicObject,
    code: u32,
    layer: &Layer,
    precision: Precision,
) -> String {
    let points = layer.object_points(object);
    if points.len() < 2 {
        return String::new();
    }
    let mut text = object_attributes(object, layer);
    let _ = writeln!(text, "D{code}*");
    write_xy(&mut text, points[0], precision);
    text.push_str("D02*\n");
    for point in &points[1..] {
        write_xy(&mut text, *point, precision);
        text.push_str("D01*\n");
    }
    text.push_str(reset_attributes(object, layer));
    text
}

/// How far a sampled point may sit from the circle and still be that circle.
///
/// A micrometre is below any fabrication tolerance and above the rounding the
/// sampler does, so an honest arc passes and a hint left behind by an edit that
/// moved a point does not.
const ARC_TOLERANCE_NM: f64 = 1_000.0;

/// The hint, when it still describes the points it claims.
///
/// This is the only place that decides whether an object is exported as an arc.
/// It fails towards chords: a stale hint costs a polyline, never a shape the
/// rest of the program does not believe in.
pub(super) fn arc_hint(object: &GraphicObject, layer: &Layer) -> Option<etcharion_model::ArcSpec> {
    let spec = object.arc?;
    let points = layer.object_points(object);
    let (first, last) = (points.first()?, points.last()?);
    let radius = distance(spec.centre, *first);
    if radius < 1.0 {
        return None;
    }
    let fits = |point: Point| (distance(spec.centre, point) - radius).abs() <= ARC_TOLERANCE_NM;
    if !fits(*last) || !points.iter().all(|point| fits(*point)) {
        return None;
    }
    Some(spec)
}

/// One arc as a single `G02`/`G03` draw.
///
/// The mode is set before the draw and reset to linear after it, because `G01`
/// is what the rest of the file assumes.
pub(super) fn write_arc(
    object: &GraphicObject,
    code: u32,
    layer: &Layer,
    spec: etcharion_model::ArcSpec,
    precision: Precision,
) -> String {
    let points = layer.object_points(object);
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return String::new();
    };
    let mut text = object_attributes(object, layer);
    let _ = writeln!(text, "D{code}*");
    write_xy(&mut text, *first, precision);
    text.push_str("D02*\n");
    text.push_str(if spec.clockwise { "G02*\n" } else { "G03*\n" });
    write_xy(&mut text, *last, precision);
    let (i, j) = offset(*first, spec.centre, precision);
    let _ = writeln!(text, "I{i}J{j}D01*");
    text.push_str("G01*\n");
    text.push_str(reset_attributes(object, layer));
    text
}

/// A closed stroked polygon: the same draw as a trace, with the ring closed.
///
/// A contour edge that kept its arc hint goes out as `G02`/`G03`, so a tab's
/// waist and fillets are arcs rather than the facets they were sampled into.
/// Every other edge, the closing one included, stays a `D01` line.
pub(super) fn write_polygon(
    object: &GraphicObject,
    index: usize,
    code: u32,
    layer: &Layer,
    precision: Precision,
) -> String {
    let points = layer.object_points(object);
    if points.len() < 3 {
        return String::new();
    }
    let mut text = object_attributes(object, layer);
    let _ = writeln!(text, "D{code}*");
    write_xy(&mut text, points[0], precision);
    text.push_str("D02*\n");
    text.push_str(&closed_edges(points, layer.region_arcs(index), precision));
    text.push_str(reset_attributes(object, layer));
    text
}

/// Walks a closed ring once, writing each edge as its arc or its line.
///
/// The last edge wraps to the first point, so it is emitted explicitly; an
/// arc that wraps has `to == 0`. The walk visits at most one edge per point,
/// which keeps a stale hint from looping.
fn closed_edges(
    points: &[Point],
    arcs: &[etcharion_model::ArcEdge],
    precision: Precision,
) -> String {
    let by_edge = arcs
        .iter()
        .map(|arc| (arc.edge as usize, arc))
        .collect::<BTreeMap<_, _>>();
    let mut text = String::new();
    let mut index = 0;
    for _ in 0..points.len() {
        let next = (index + 1) % points.len();
        if let Some(arc) = by_edge.get(&index).copied()
            && let Some(to) = arc_fits_closed(points, arc)
        {
            text.push_str(if arc.spec.clockwise {
                "G02*\n"
            } else {
                "G03*\n"
            });
            write_xy(&mut text, points[to], precision);
            let (i, j) = offset(points[index], arc.spec.centre, precision);
            let _ = writeln!(text, "I{i}J{j}D01*");
            text.push_str("G01*\n");
            index = to;
        } else {
            write_xy(&mut text, points[next], precision);
            text.push_str("D01*\n");
            index = next;
        }
        if index == 0 {
            break;
        }
    }
    text
}

/// The arc's last point in a closed ring, when its samples still fit.
///
/// Unlike the region helper, `to == 0` is the edge that closes the ring.
fn arc_fits_closed(points: &[Point], arc: &etcharion_model::ArcEdge) -> Option<usize> {
    let from = arc.edge as usize;
    let to = arc.to as usize;
    if from >= points.len() || to >= points.len() || to == from {
        return None;
    }
    let radius = distance(arc.spec.centre, points[from]);
    if radius < 1.0 {
        return None;
    }
    let fits =
        |point: &Point| (distance(arc.spec.centre, *point) - radius).abs() <= ARC_TOLERANCE_NM;
    let on_circle = if to > from {
        points[from..=to].iter().all(fits)
    } else {
        points[from..].iter().chain(points[..=to].iter()).all(fits)
    };
    on_circle.then_some(to)
}

fn contour(points: &[Point], precision: Precision) -> String {
    contour_with(points, &[], precision)
}

/// A region contour, with the arcs its edges came from.
///
/// An edge whose hint still fits the samples between its ends goes out as a
/// `G02`/`G03`; every other edge is the polyline it is. The check is the same
/// one a trace gets, so an edit that moved the points turns the arc back into
/// samples instead of writing a wrong circle.
fn contour_with(
    points: &[Point],
    arcs: &[etcharion_model::ArcEdge],
    precision: Precision,
) -> String {
    if points.len() < 3 {
        return String::new();
    }
    // One lookup table for the contour: the scan below visits every point, and
    // searching the whole arc list per point made a long region quadratic.
    let by_edge = arcs
        .iter()
        .map(|arc| (arc.edge as usize, arc))
        .collect::<BTreeMap<_, _>>();
    let mut text = String::from("G36*\n");
    write_xy(&mut text, points[0], precision);
    text.push_str("D02*\n");
    let mut index = 0;
    while index + 1 < points.len() {
        let next = index + 1;
        if let Some(arc) = by_edge.get(&index).copied()
            && let Some(fits) = arc_fits(points, arc)
        {
            text.push_str(if arc.spec.clockwise {
                "G02*\n"
            } else {
                "G03*\n"
            });
            write_xy(&mut text, points[fits], precision);
            let (i, j) = offset(points[index], arc.spec.centre, precision);
            let _ = writeln!(text, "I{i}J{j}D01*");
            // The arc is modal: the edge after it is a line again.
            text.push_str("G01*\n");
            index = fits;
            continue;
        }
        write_xy(&mut text, points[next], precision);
        text.push_str("D01*\n");
        index = next;
    }
    text.push_str("G37*\n");
    text
}

/// The arc's last point, when every sample between the ends is still on its
/// circle.
///
/// A hint left behind by an edit describes points that moved: the samples are
/// the truth, so a hint that no longer fits is written as the polyline it is.
fn arc_fits(points: &[Point], arc: &etcharion_model::ArcEdge) -> Option<usize> {
    let from = arc.edge as usize;
    let to = arc.to as usize;
    if to <= from || to >= points.len() {
        return None;
    }
    let radius = distance(arc.spec.centre, points[from]);
    if radius < 1.0 {
        return None;
    }
    let fits =
        |point: &Point| (distance(arc.spec.centre, *point) - radius).abs() <= ARC_TOLERANCE_NM;
    points[from..=to].iter().all(fits).then_some(to)
}

pub(super) fn write_region(
    object: &GraphicObject,
    index: usize,
    clear: bool,
    layer: &Layer,
    precision: Precision,
) -> String {
    let points = layer.object_points(object);
    if points.len() < 3 {
        return String::new();
    }
    let mut text = object_attributes(object, layer);
    text.push_str(&contour_with(points, layer.region_arcs(index), precision));
    let holes = layer.object_holes(object).collect::<Vec<_>>();
    if !holes.is_empty() {
        let hole_polarity = if clear { "LPD" } else { "LPC" };
        let restore = if clear { "LPC" } else { "LPD" };
        let _ = writeln!(text, "%{hole_polarity}*%");
        for hole in holes {
            text.push_str(&contour(hole, precision));
        }
        let _ = writeln!(text, "%{restore}*%");
    }
    text.push_str(reset_attributes(object, layer));
    text
}
