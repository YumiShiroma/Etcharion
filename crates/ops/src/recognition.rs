//! Recognising standard aperture shapes inside custom and macro outlines.
//!
//! A board imported from Gerber may carry its pads as macro apertures or plain
//! outlines. The editor can only offer a standard shape if it can tell which
//! one the outline is, at which angle, and how far off it is: that is what this
//! module does. Recognition never touches the source file — it proposes a
//! replacement, and the caller applies it as one undoable command.

use etcharion_model::{Aperture, ApertureShape, Board, CornerStyle, Deg, Mirror, Nm, Point};

use crate::edit::{Commit as EditCommit, EditError, History, LayerEdit};

/// The default tolerance, in nanometres: the reference program's 2 µm.
pub const TOLERANCE_NM: i64 = 2_000;

/// A standard shape that reproduces a scanned outline.
#[derive(Clone, Debug, PartialEq)]
pub struct Recognition {
    /// The shape to store in place of the outline.
    pub shape: ApertureShape,
    /// How much of the tolerance the fit used, 1.0 meaning exact.
    pub confidence: f32,
}

/// One aperture the scan would replace.
#[derive(Clone, Debug, PartialEq)]
pub struct RecognisedAperture {
    /// Layer the D-code belongs to.
    pub layer: usize,
    /// D-code on that layer.
    pub code: u32,
    /// The shape found in the imported file.
    pub before: ApertureShape,
    /// The shape that replaces it.
    pub after: ApertureShape,
    /// Fit quality, 0..1.
    pub confidence: f32,
    /// Flashes that use the code.
    pub flashes: usize,
}

/// Recognises one shape, or says the outline is not a standard one.
///
/// The outline is the aperture's own geometry, so the caller passes the shape
/// rather than the ring: a sampled circle and a sampled 64-gon are the same pad
/// to the eye, and the sampled outline decides which is which here.
#[must_use]
pub fn recognise(shape: &ApertureShape, tolerance_nm: i64) -> Option<Recognition> {
    let tolerance = f64::from(tolerance_nm.max(0) as i32);
    let rings = shape.outline()?;
    match rings.len() {
        // One ring: the shape itself.
        1 => fit_ring(&rings[0], tolerance)
            .map(|(shape, confidence)| Recognition { shape, confidence }),
        // Two rings: a pad with a hole. Only a ring of paste is a standard
        // shape, so both rings have to be circles and concentric — that is a
        // donut, and it is what the annular pads in a macro usually are.
        2 => fit_donut(&rings[0], &rings[1], tolerance),
        // A macro that draws several pieces is not one standard pad, and
        // replacing it with one would lose the pieces.
        _ => None,
    }
}

/// A pad with a hole, when both rings are circles about the flash origin.
fn fit_donut(outer: &[Point], inner: &[Point], tolerance: f64) -> Option<Recognition> {
    let (ApertureShape::Circle { diameter: width }, outer_confidence) = fit_ring(outer, tolerance)?
    else {
        return None;
    };
    let (ApertureShape::Circle { diameter: hole }, inner_confidence) = fit_ring(inner, tolerance)?
    else {
        return None;
    };
    let thickness = width.get() - hole.get();
    if thickness <= 0 {
        return None;
    }
    Some(Recognition {
        shape: ApertureShape::Donut {
            width,
            height: width,
            thickness: Nm::new(thickness / 2),
            rotation: Deg::ZERO,
        },
        confidence: outer_confidence.min(inner_confidence),
    })
}

/// Fits one closed ring against the standard shapes.
fn fit_ring(ring: &[Point], tolerance: f64) -> Option<(ApertureShape, f32)> {
    if ring.len() < 3 {
        return None;
    }
    let points = ring
        .iter()
        .map(|point| (point.x.get() as f64, point.y.get() as f64))
        .collect::<Vec<_>>();
    let hull = convex_hull(&points);
    if hull.len() < 3 {
        return None;
    }
    // A standard aperture is drawn around the flash origin; an outline that
    // sits elsewhere would move the copper if it were replaced by one.
    let centre = centroid(&hull);
    if distance(centre, (0.0, 0.0)) > tolerance.max(1.0) {
        return None;
    }

    for candidate in candidates(&hull) {
        let Some(outline) = candidate.outline() else {
            continue;
        };
        let Some(candidate_ring) = outline.first() else {
            continue;
        };
        let fits = deviation(ring, candidate_ring);
        if fits <= tolerance {
            let confidence = (1.0 - fits / tolerance.max(1.0)).clamp(0.0, 1.0) as f32;
            return Some((candidate, confidence));
        }
    }
    None
}

/// Every aperture a scan over `layers` would replace.
///
/// An aperture is reported once per layer even when several flashes use it: the
/// definition is what changes, and the count is there for the summary line.
#[must_use]
pub fn scan(board: &Board, layers: &[usize], tolerance_nm: i64) -> Vec<RecognisedAperture> {
    let mut found = Vec::new();
    for &index in layers {
        let Some(layer) = board.layers.get(index) else {
            continue;
        };
        for (code, aperture) in &layer.apertures {
            let Some(recognition) = recognise(&aperture.shape, tolerance_nm) else {
                continue;
            };
            // A shape that already is standard is not a finding.
            if recognition.shape == aperture.shape {
                continue;
            }
            let flashes = layer
                .objects
                .iter()
                .filter(|object| object.aperture == *code)
                .count();
            found.push(RecognisedAperture {
                layer: index,
                code: *code,
                before: aperture.shape.clone(),
                after: recognition.shape,
                confidence: recognition.confidence,
                flashes,
            });
        }
    }
    found
}

/// Replaces every scanned aperture, as one undoable step.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when a finding names a layer the board lost.
pub fn apply(
    board: &mut Board,
    history: &mut History,
    found: &[RecognisedAperture],
) -> Result<usize, EditError> {
    if found.is_empty() {
        return Ok(0);
    }
    // One snapshot per layer, taken before any aperture changes. Every layer is
    // resolved first: a finding that names a layer the board lost must refuse
    // the whole scan instead of leaving the earlier layers rewritten with no
    // history step. The layer is then changed where it lives; the history keeps
    // one copy of the result, so each touched layer is copied twice rather than
    // three times.
    let mut edits: Vec<LayerEdit> = Vec::new();
    for finding in found {
        if edits.iter().any(|edit| edit.index == finding.layer) {
            continue;
        }
        let layer = board
            .layers
            .get(finding.layer)
            .ok_or(EditError::NoLayer(finding.layer))?;
        edits.push(LayerEdit {
            index: finding.layer,
            before: Some(layer.clone()),
            after: None,
        });
    }
    for finding in found {
        if let Some(layer) = board.layers.get_mut(finding.layer) {
            layer.apertures.insert(
                finding.code,
                Aperture {
                    code: finding.code,
                    shape: finding.after.clone(),
                },
            );
        }
    }
    for edit in &mut edits {
        edit.after = board.layers.get(edit.index).cloned();
    }
    history.push(EditCommit::layers("recognise apertures", edits));
    Ok(found.len())
}

/// The layers a scan should look at: one layer, or every layer in the board.
#[must_use]
pub fn all_layers(board: &Board) -> Vec<usize> {
    (0..board.layers.len()).collect()
}

/// The standard shapes that could explain a hull, most specific first.
fn candidates(hull: &[(f64, f64)]) -> Vec<ApertureShape> {
    let mut shapes = Vec::new();
    let centre = centroid(hull);

    if let Some(circle) = fit_circle(hull, centre) {
        shapes.push(circle);
    }

    if let Some((width, height, angle, rect_centre)) = min_area_rect(hull) {
        shapes.push(ApertureShape::Rectangle {
            width: Nm::new(width.round() as i64),
            height: Nm::new(height.round() as i64),
            rotation: Deg::new(angle),
            corner: CornerStyle::Square,
            mirror: Mirror::None,
            corner_size: Nm::ZERO,
        });
        if let Some(radius) = corner_radius(hull, width, height, angle, rect_centre) {
            let shortest = width.min(height) / 2.0;
            let radius_nm = Nm::new(radius.round() as i64);
            if radius > 0.0 && (radius - shortest).abs() <= 1.0 {
                shapes.push(ApertureShape::Obround {
                    width: Nm::new(width.round() as i64),
                    height: Nm::new(height.round() as i64),
                    rotation: Deg::new(angle),
                });
            } else if radius > 0.0 {
                shapes.push(ApertureShape::RoundedRectangle {
                    width: Nm::new(width.round() as i64),
                    height: Nm::new(height.round() as i64),
                    radius: radius_nm,
                    rotation: Deg::new(angle),
                });
            }
        }
    }

    if let Some(polygon) = fit_polygon(hull, centre) {
        shapes.push(polygon);
    }

    shapes
}

/// The circle through every point, when they all sit on one.
fn fit_circle(hull: &[(f64, f64)], centre: (f64, f64)) -> Option<ApertureShape> {
    let radii = hull
        .iter()
        .map(|point| distance(*point, centre))
        .collect::<Vec<_>>();
    let mean = radii.iter().sum::<f64>() / radii.len() as f64;
    if mean <= 0.0 {
        return None;
    }
    let spread = radii
        .iter()
        .map(|radius| (radius - mean).abs())
        .fold(0.0, f64::max);
    // A polygon's vertices also sit on a circle; the deviation check in
    // `recognise` compares the edges as well, so this only has to reject hulls
    // that are clearly not round.
    if spread > mean * 0.05 && spread > 2_000.0 {
        return None;
    }
    Some(ApertureShape::Circle {
        diameter: Nm::new((mean * 2.0).round() as i64),
    })
}

/// The regular polygon the hull already is, vertex count included.
fn fit_polygon(hull: &[(f64, f64)], centre: (f64, f64)) -> Option<ApertureShape> {
    let vertices = hull.len();
    if !(3..=16).contains(&vertices) {
        return None;
    }
    let radii = hull
        .iter()
        .map(|point| distance(*point, centre))
        .collect::<Vec<_>>();
    let mean = radii.iter().sum::<f64>() / radii.len() as f64;
    let spread = radii
        .iter()
        .map(|radius| (radius - mean).abs())
        .fold(0.0, f64::max);
    if mean <= 0.0 || spread > mean * 0.02 {
        return None;
    }
    // The sampler puts the first vertex at `rotation`, so any vertex angle
    // names the shape; the polygon repeats every 360/n degrees.
    let first = hull[0];
    let angle = (first.1 - centre.1)
        .atan2(first.0 - centre.0)
        .to_degrees()
        .rem_euclid(360.0);
    Some(ApertureShape::Polygon {
        diameter: Nm::new((mean * 2.0).round() as i64),
        vertices: vertices as u32,
        rotation: Deg::new(angle),
    })
}

/// The smallest rectangle around the hull, by rotating calipers.
fn min_area_rect(hull: &[(f64, f64)]) -> Option<(f64, f64, f64, (f64, f64))> {
    if hull.len() < 3 {
        return None;
    }
    let mut best: Option<(f64, f64, f64, (f64, f64))> = None;
    for index in 0..hull.len() {
        let a = hull[index];
        let b = hull[(index + 1) % hull.len()];
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        if length <= 0.0 {
            continue;
        }
        let (ux, uy) = (dx / length, dy / length);
        let (vx, vy) = (-uy, ux);
        let (mut min_u, mut max_u) = (f64::MAX, f64::MIN);
        let (mut min_v, mut max_v) = (f64::MAX, f64::MIN);
        for point in hull {
            let u = point.0 * ux + point.1 * uy;
            let v = point.0 * vx + point.1 * vy;
            min_u = min_u.min(u);
            max_u = max_u.max(u);
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
        let width = max_u - min_u;
        let height = max_v - min_v;
        let area = width * height;
        if best.is_none_or(|(bw, bh, ..)| area < bw * bh) {
            let mid_u = (min_u + max_u) / 2.0;
            let mid_v = (min_v + max_v) / 2.0;
            let centre = (mid_u * ux + mid_v * vx, mid_u * uy + mid_v * vy);
            // The angle is kept in [0, 90) because a rectangle repeats every
            // quarter turn; when that turn was odd the width and height swap
            // axes with it, or the shape comes out turned against itself.
            let raw = uy.atan2(ux).to_degrees();
            let (width, height) = if (raw / 90.0).floor() as i64 % 2 == 0 {
                (width, height)
            } else {
                (height, width)
            };
            best = Some((width, height, raw.rem_euclid(90.0), centre));
        }
    }
    best
}

/// Corner radius of the outline, measured across the rectangle's diagonal.
///
/// For a rounded corner the nearest outline point sits `r(√2 − 1)` inside the
/// corner, which inverts to the radius directly.
fn corner_radius(
    hull: &[(f64, f64)],
    width: f64,
    height: f64,
    angle: f64,
    centre: (f64, f64),
) -> Option<f64> {
    let (sin, cos) = angle.to_radians().sin_cos();
    let (hw, hh) = (width / 2.0, height / 2.0);
    let mut radii = Vec::new();
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = (
            centre.0 + sx * hw * cos - sy * hh * sin,
            centre.1 + sx * hw * sin + sy * hh * cos,
        );
        let nearest = hull
            .iter()
            .map(|point| distance(*point, corner))
            .fold(f64::MAX, f64::min);
        radii.push(nearest / (std::f64::consts::SQRT_2 - 1.0));
    }
    let radius = radii.iter().sum::<f64>() / radii.len() as f64;
    if radius.is_finite() && radius >= 0.0 {
        Some(radius)
    } else {
        None
    }
}

/// The largest distance between two closed outlines, both ways.
///
/// Vertices alone would call a hexagon a circle: its vertices sit on the
/// circumcircle. Edge midpoints catch the sagitta, so the comparison covers the
/// edge a sampler never stores as a point.
fn deviation(a: &[Point], b: &[Point]) -> f64 {
    let ring_a = sampled(a);
    let ring_b = sampled(b);
    let mut worst: f64 = 0.0;
    for point in &ring_a {
        worst = worst.max(distance_to_ring(*point, &ring_b));
    }
    for point in &ring_b {
        worst = worst.max(distance_to_ring(*point, &ring_a));
    }
    worst
}

/// A ring plus the midpoint of every edge.
fn sampled(ring: &[Point]) -> Vec<(f64, f64)> {
    let mut out = Vec::with_capacity(ring.len() * 2);
    for (index, point) in ring.iter().enumerate() {
        out.push((point.x.get() as f64, point.y.get() as f64));
        let next = ring[(index + 1) % ring.len()];
        out.push((
            (point.x.get() as f64 + next.x.get() as f64) / 2.0,
            (point.y.get() as f64 + next.y.get() as f64) / 2.0,
        ));
    }
    out
}

/// Distance from a point to the nearest edge of a closed ring.
fn distance_to_ring(point: (f64, f64), ring: &[(f64, f64)]) -> f64 {
    let mut best = f64::MAX;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        best = best.min(distance_to_segment(point, a, b));
    }
    best
}

fn distance_to_segment(point: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    if length <= 0.0 {
        return distance(point, a);
    }
    let t = (((point.0 - a.0) * dx + (point.1 - a.1) * dy) / length).clamp(0.0, 1.0);
    distance(point, (a.0 + t * dx, a.1 + t * dy))
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn centroid(points: &[(f64, f64)]) -> (f64, f64) {
    let count = points.len() as f64;
    let sum = points
        .iter()
        .fold((0.0, 0.0), |(x, y), point| (x + point.0, y + point.1));
    (sum.0 / count, sum.1 / count)
}

/// Andrew's monotone chain, counter-clockwise, no repeated endpoint.
fn convex_hull(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut lower = Vec::new();
    for point in &sorted {
        while lower.len() >= 2
            && cross(lower[lower.len() - 2], lower[lower.len() - 1], *point) <= 0.0
        {
            lower.pop();
        }
        lower.push(*point);
    }
    let mut upper = Vec::new();
    for point in sorted.iter().rev() {
        while upper.len() >= 2
            && cross(upper[upper.len() - 2], upper[upper.len() - 1], *point) <= 0.0
        {
            upper.pop();
        }
        upper.push(*point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

#[cfg(test)]
mod tests;
