//! Clipping the V-cut seams to the board material.
//!
//! A scribe is generated edge to edge, but a top-edge notch or an internal
//! cutout leaves air on one side. The source outline is read as its segment
//! soup, because a Gerber edge is often a run of two-point strokes rather than
//! one closed ring, and a span is kept only when a probe just inside the score
//! on both sides is material.

use super::*;

/// One seam in panel nanometres.
pub(super) type Seam = ((i64, i64), (i64, i64));

/// One point in the float space the parity walk uses.
type Pair = (f64, f64);

/// One outline edge, already placed in panel coordinates.
type Edge = (Pair, Pair);

/// Cuts every scribe line where one side of it is not board material.
///
/// A full-width score is right for a rectangular cell, but a top-edge notch or
/// an internal cutout leaves air on one side. Such a span is not scored: the
/// line is split at the source outline and only the parts with material on both
/// sides are kept. The source is the copies already placed in the panel; the
/// boxed inner border is not material, because it may cross the very air the
/// cutout leaves.
pub(super) fn clip(
    panel: &Board,
    geometry: &Geometry,
    spec: &PanelSpec,
    lines: Vec<Seam>,
) -> Vec<Seam> {
    let outline = source_outline_segments(panel);
    if outline.is_empty() {
        return lines;
    }
    // Just inside the material on each side of the score.
    let probe = 10_000.0;
    let mut out = Vec::new();
    for seam in lines {
        let ((x0, y0), (x1, y1)) = seam;
        let line = ((x0 as f64, y0 as f64), (x1 as f64, y1 as f64));
        let ((ax, ay), (bx, by)) = line;
        let (dx, dy) = (bx - ax, by - ay);
        let length = dx.hypot(dy);
        if length < 1.0 {
            continue;
        }
        let mut cuts = vec![0.0, 1.0];
        for edge in &outline {
            if let Some(t) = line_crossing(line, *edge)
                && t > 1e-9
                && t < 1.0 - 1e-9
            {
                cuts.push(t);
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|left, right| (*left - *right).abs() < 1e-9);
        let (nx, ny) = (-dy / length, dx / length);
        let mut kept: Option<(f64, f64)> = None;
        for pair in cuts.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            if to - from < 1e-9 {
                continue;
            }
            let middle = (from + to) / 2.0;
            let (mx, my) = (ax + dx * middle, ay + dy * middle);
            let before = material_at(spec, geometry, &outline, (mx + nx * probe, my + ny * probe));
            let after = material_at(spec, geometry, &outline, (mx - nx * probe, my - ny * probe));
            if before && after {
                if let Some((_, end)) = &mut kept
                    && (*end - from).abs() < 1e-9
                {
                    *end = to;
                    continue;
                }
                if let Some((start, end)) = kept.take() {
                    push_seam(&mut out, line, start, end);
                }
                kept = Some((from, to));
            } else if let Some((start, end)) = kept.take() {
                push_seam(&mut out, line, start, end);
            }
        }
        if let Some((start, end)) = kept {
            push_seam(&mut out, line, start, end);
        }
    }
    out
}

fn push_seam(out: &mut Vec<Seam>, line: Edge, from: f64, to: f64) {
    let ((ax, ay), (bx, by)) = line;
    let (dx, dy) = (bx - ax, by - ay);
    let point = |t: f64| ((ax + dx * t).round() as i64, (ay + dy * t).round() as i64);
    let (start, end) = (point(from), point(to));
    if start == end {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.1 == start
    {
        last.1 = end;
        return;
    }
    out.push((start, end));
}

/// The source outline edges, already placed in panel coordinates.
fn source_outline_segments(panel: &Board) -> Vec<Edge> {
    let mut edges = Vec::new();
    for layer in &panel.layers {
        if layer.kind() != LayerKind::Outline
            || matches!(layer.name.as_str(), "Panel_Outline" | "Panel_Inner_Border")
        {
            continue;
        }
        for object in &layer.objects {
            let points = layer.object_points(object);
            if object.kind == ObjectKind::Region {
                push_edges(&mut edges, points, true);
                for hole in layer.object_holes(object) {
                    push_edges(&mut edges, hole, true);
                }
            } else {
                push_edges(&mut edges, points, false);
            }
        }
    }
    edges
}

fn push_edges(edges: &mut Vec<Edge>, points: &[Point], close: bool) {
    if points.len() < 2 {
        return;
    }
    let at = |point: Point| (point.x.get() as f64, point.y.get() as f64);
    for pair in points.windows(2) {
        edges.push((at(pair[0]), at(pair[1])));
    }
    if close && points.len() >= 3 && points.first() != points.last() {
        edges.push((at(points[points.len() - 1]), at(points[0])));
    }
}

/// Whether a point lies in panel material: inside a cell's source outline, or
/// in the rail/gap area outside every cell.
fn material_at(spec: &PanelSpec, geometry: &Geometry, outline: &[Edge], point: Pair) -> bool {
    if inside_cell(spec, geometry, point) {
        inside_outline(outline, point)
    } else {
        let (x, y) = point;
        (0.0..=geometry.panel_w as f64).contains(&x) && (0.0..=geometry.panel_h as f64).contains(&y)
    }
}

fn inside_cell(spec: &PanelSpec, geometry: &Geometry, point: Pair) -> bool {
    let (x, y) = point;
    let across = geometry.cell_w + geometry.gap;
    let down = geometry.cell_h + geometry.gap;
    for column in 0..i64::from(spec.columns) {
        let origin = geometry.field_x as f64 + column as f64 * across as f64;
        if x < origin || x > origin + geometry.cell_w as f64 {
            continue;
        }
        for row in 0..i64::from(spec.rows) {
            let bottom = geometry.field_y as f64 + row as f64 * down as f64;
            if y >= bottom && y <= bottom + geometry.cell_h as f64 {
                return true;
            }
        }
    }
    false
}

/// Even-odd parity over every outline edge: a closed contour is material, a
/// hole inside it is air again, and a notch needs no separate record.
fn inside_outline(outline: &[Edge], point: Pair) -> bool {
    let (x, y) = point;
    let mut crossings = 0;
    for ((ax, ay), (bx, by)) in outline {
        if (ay > &y) != (by > &y) {
            let at = ax + (y - ay) * (bx - ax) / (by - ay);
            if x < at {
                crossings += 1;
            }
        }
    }
    crossings % 2 == 1
}

/// The parameter along a line where a segment crosses it.
fn line_crossing(line: Edge, edge: Edge) -> Option<f64> {
    let ((ax, ay), (bx, by)) = line;
    let ((cx, cy), (dx, dy)) = edge;
    let rx = bx - ax;
    let ry = by - ay;
    let sx = dx - cx;
    let sy = dy - cy;
    let denominator = rx * sy - ry * sx;
    if denominator.abs() < 1e-9 {
        return None;
    }
    let qx = cx - ax;
    let qy = cy - ay;
    let t = (qx * sy - qy * sx) / denominator;
    let u = (qx * ry - qy * rx) / denominator;
    if !(0.0..=1.0).contains(&t) || !(0.0..=1.0).contains(&u) {
        return None;
    }
    Some(t)
}
