//! Turning drawn polygons into pads.
//!
//! A filled region is graphics: it carries no D-code, so it cannot be a pad until
//! an aperture exists for it. This module builds that aperture from the region's
//! own outline and swaps the region for a flash of it.

use super::*;
use etcharion_model::{ApertureShape, CornerStyle, Deg};

/// Coordinates closer than this are treated as the same point.
const POINT_TOL_NM: i64 = 100;
/// Rectangle sides closer than this are the same aperture.
const RECT_SIDE_TOL_NM: i64 = 200;
/// Rectangle angles closer than this (degrees) are the same aperture.
const RECT_ANGLE_TOL_DEG: f64 = 0.05;

/// The quarter turns a rotation asks for, when it is a multiple of 90°.
pub(super) fn quarter_turns(degrees: f64) -> Option<i32> {
    let turns = (degrees / 90.0).round();
    if turns.is_finite() && (degrees - turns * 90.0).abs() <= 1e-9 {
        Some(turns as i32)
    } else {
        None
    }
}

/// Rotates one flash's aperture on the working table, returning its new code.
pub(super) fn turn_aperture(
    apertures: &mut BTreeMap<u32, Aperture>,
    code: u32,
    quarter: i32,
) -> Option<u32> {
    let original = apertures.get(&code)?.shape.clone();
    let turned = original.rotated(quarter);
    if turned == original {
        return Some(code);
    }
    if let Some(existing) = apertures.values().find(|aperture| aperture.shape == turned) {
        return Some(existing.code);
    }
    Some(etcharion_model::alloc_aperture(apertures, turned))
}

/// Mirrors one flash's aperture on the working table, returning its new code.
pub(super) fn mirror_aperture(
    apertures: &mut BTreeMap<u32, Aperture>,
    code: u32,
    axis: Mirror,
) -> Option<u32> {
    let original = apertures.get(&code)?.shape.clone();
    let mirrored = original.mirrored(axis);
    if mirrored == original {
        return Some(code);
    }
    if let Some(existing) = apertures
        .values()
        .find(|aperture| aperture.shape == mirrored)
    {
        return Some(existing.code);
    }
    Some(etcharion_model::alloc_aperture(apertures, mirrored))
}

/// Removes closing and consecutive repeated vertices from a ring.
fn clean_ring(points: &[Point]) -> Vec<Point> {
    let mut ring: Vec<Point> = Vec::with_capacity(points.len());
    for point in points {
        if ring
            .last()
            .is_none_or(|last| !near(*last, *point, POINT_TOL_NM))
        {
            ring.push(*point);
        }
    }
    while ring.len() > 1 && near(ring[0], ring[ring.len() - 1], POINT_TOL_NM) {
        ring.pop();
    }
    ring
}

/// Whether two points agree within `tolerance` nanometres on both axes.
fn near(a: Point, b: Point, tolerance: i64) -> bool {
    (a.x.get() - b.x.get()).abs() <= tolerance && (a.y.get() - b.y.get()).abs() <= tolerance
}

/// A rectangle whose sides follow its rotated axes.
struct RectFit {
    width: Nm,
    height: Nm,
    rotation: Deg,
}

/// Recognises a four-cornered region as a rectangle, rotation included.
///
/// The sides are measured in the rectangle's own frame, so a rotated pad is a
/// standard `Rectangle` aperture with its width, height and angle instead of an
/// anonymous outline. A square's angle is reduced modulo 90° because its four
/// sides are interchangeable.
fn rectangle_of(points: &[Point]) -> Option<RectFit> {
    if points.len() != 4 {
        return None;
    }
    let edges: Vec<(f64, f64)> = (0..4)
        .map(|index| {
            let from = points[index];
            let to = points[(index + 1) % 4];
            (
                (to.x.get() - from.x.get()) as f64,
                (to.y.get() - from.y.get()) as f64,
            )
        })
        .collect();
    let lengths: Vec<f64> = edges.iter().map(|(dx, dy)| dx.hypot(*dy)).collect();
    if lengths.iter().any(|length| *length <= 1.0) {
        return None;
    }
    let side_tol = 4.0 * POINT_TOL_NM as f64;
    if (lengths[0] - lengths[2]).abs() > side_tol || (lengths[1] - lengths[3]).abs() > side_tol {
        return None;
    }
    // Adjacent sides must be perpendicular within the rounding of the file.
    for index in 0..4 {
        let (ax, ay) = edges[index];
        let (bx, by) = edges[(index + 1) % 4];
        let dot = (ax * bx + ay * by).abs();
        if dot > 0.003 * lengths[index] * lengths[(index + 1) % 4] {
            return None;
        }
    }
    let square = (lengths[0] - lengths[1]).abs() <= side_tol;
    let (dx, dy) = if square || lengths[0] >= lengths[1] {
        (edges[0].0 - edges[2].0, edges[0].1 - edges[2].1)
    } else {
        (edges[1].0 - edges[3].0, edges[1].1 - edges[3].1)
    };
    let norm = dx.hypot(dy);
    if norm <= 0.0 {
        return None;
    }
    let (ux, uy) = (dx / norm, dy / norm);
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for point in points {
        let x = point.x.get() as f64 * ux + point.y.get() as f64 * uy;
        let y = -point.x.get() as f64 * uy + point.y.get() as f64 * ux;
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let width = ((max_x - min_x).round() as i64).max(1);
    let height = ((max_y - min_y).round() as i64).max(1);
    let mut rotation = dy.atan2(dx).to_degrees().rem_euclid(180.0);
    if square {
        rotation = rotation.rem_euclid(90.0);
    }
    Some(RectFit {
        width: Nm::new(width),
        height: Nm::new(height),
        rotation: Deg::new(rotation),
    })
}

/// Whether two outlines are the same cyclic polygon within the point tolerance.
fn outlines_match(a: &[Point], b: &[Point]) -> bool {
    let a = clean_ring(a);
    let b = clean_ring(b);
    if a.len() != b.len() || a.len() < 3 {
        return false;
    }
    let cyclic = |b: &[Point]| {
        (0..a.len()).any(|shift| {
            a.iter()
                .enumerate()
                .all(|(index, point)| near(*point, b[(index + shift) % b.len()], POINT_TOL_NM))
        })
    };
    if cyclic(&b) {
        return true;
    }
    let mut reversed = b;
    reversed.reverse();
    cyclic(&reversed)
}

/// Whether an existing aperture is the same rectangle within size/angle noise.
fn rectangles_match(existing: &ApertureShape, wanted: &ApertureShape) -> bool {
    let (
        ApertureShape::Rectangle {
            width: ew,
            height: eh,
            rotation: er,
            corner: ec,
            mirror: em,
            corner_size: es,
        },
        ApertureShape::Rectangle {
            width: ww,
            height: wh,
            rotation: wr,
            corner: wc,
            mirror: wm,
            corner_size: ws,
        },
    ) = (existing, wanted)
    else {
        return false;
    };
    if ec != wc || em != wm || es != ws {
        return false;
    }
    if (ew.get() - ww.get()).abs() > RECT_SIDE_TOL_NM
        || (eh.get() - wh.get()).abs() > RECT_SIDE_TOL_NM
    {
        return false;
    }
    let diff = (er.get() - wr.get()).rem_euclid(180.0);
    diff.min(180.0 - diff) <= RECT_ANGLE_TOL_DEG
}

/// The D-code whose aperture already has this shape, exactly or within noise.
fn matching_aperture(apertures: &BTreeMap<u32, Aperture>, shape: &ApertureShape) -> Option<u32> {
    if let Some(found) = apertures.values().find(|aperture| &aperture.shape == shape) {
        return Some(found.code);
    }
    apertures
        .values()
        .find(|aperture| match (shape, &aperture.shape) {
            (ApertureShape::Rectangle { .. }, existing) => rectangles_match(existing, shape),
            (ApertureShape::Obround { .. }, existing) => obrounds_match(existing, shape),
            (ApertureShape::Outline { points }, ApertureShape::Outline { points: existing }) => {
                outlines_match(existing, points)
            }
            _ => false,
        })
        .map(|aperture| aperture.code)
}

/// Converts a straight trace drawn with a round aperture into a flash shape.
///
/// The rendered stroke is a capsule: two round ends joined by the stroke width,
/// so a pad drawn as a vertical draw with a circular D-code is an obround pad,
/// not a circle at the midpoint. A zero-length trace is the circle it already
/// renders as.
fn capsule_of_trace(
    layer: &Layer,
    object: &GraphicObject,
    points: &[Point],
) -> Option<ApertureShape> {
    if object.kind != ObjectKind::Trace || points.len() != 2 {
        return None;
    }
    let ApertureShape::Circle { diameter } = &layer.apertures.get(&object.aperture)?.shape else {
        return None;
    };
    let stroke = if object.width.get() > 0 {
        object.width
    } else {
        *diameter
    };
    if stroke.get() <= 0 {
        return None;
    }
    let dx = (points[1].x.get() - points[0].x.get()) as f64;
    let dy = (points[1].y.get() - points[0].y.get()) as f64;
    let length = dx.hypot(dy);
    if length <= POINT_TOL_NM as f64 {
        return Some(ApertureShape::Circle {
            diameter: Nm::new(stroke.get()),
        });
    }
    let total = length.round() as i64 + stroke.get();
    let rotation = dy.atan2(dx).to_degrees().rem_euclid(180.0);
    Some(ApertureShape::Obround {
        width: Nm::new(total),
        height: Nm::new(stroke.get()),
        rotation: Deg::new(rotation),
    })
}

/// Whether two obround apertures agree within size and angle tolerance.
fn obrounds_match(existing: &ApertureShape, wanted: &ApertureShape) -> bool {
    let (
        ApertureShape::Obround {
            width: ew,
            height: eh,
            rotation: er,
        },
        ApertureShape::Obround {
            width: ww,
            height: wh,
            rotation: wr,
        },
    ) = (existing, wanted)
    else {
        return false;
    };
    if (ew.get() - ww.get()).abs() > RECT_SIDE_TOL_NM
        || (eh.get() - wh.get()).abs() > RECT_SIDE_TOL_NM
    {
        return false;
    }
    let diff = (er.get() - wr.get()).rem_euclid(180.0);
    diff.min(180.0 - diff) <= RECT_ANGLE_TOL_DEG
}

/// Turns drawn polygons into flashes of an aperture built from their shape.
///
/// The objects that need this are graphics: a filled region carries no D-code,
/// so it cannot be a pad until an aperture exists for it. A four-cornered
/// rectangle becomes a standard `Rectangle` with its width, height and rotation;
/// any other region becomes an `Outline` relative to its centre. A straight
/// round-capped trace becomes an `Obround` of the stroke width and full
/// capsule length. Identical shapes share one aperture even when their vertex
/// order, starting corner or rounding differs slightly.
///
/// The change is one commit. Undo restores the regions; the aperture the command
/// created stays in the layer's table, unused and harmless, because the commit
/// records objects rather than the D-code table.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] or [`EditError::NoObject`] when a target is
/// missing.
pub fn draw_to_flash(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    objects: &[usize],
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    let mut changes = Vec::new();
    let mut apertures = layer.apertures.clone();
    for &index in objects {
        let (_, before) = capture_in(board, layer_index, index)?;
        // A region gets an aperture built from its shape. A line that already
        // carries one — a draw command with a round tool — becomes a flash of
        // that same aperture; a line without one has nothing to flash with.
        let is_region = before.object.kind == ObjectKind::Region;
        if !is_region && before.object.aperture == 0 {
            continue;
        }
        let ring = if is_region {
            clean_ring(&before.points)
        } else {
            before.points.clone()
        };
        if ring.is_empty() || (is_region && ring.len() < 3) {
            continue;
        }
        let extent = Extent::of(&ring);
        let centre = Point::new(
            Nm::new(extent.min_x + (extent.max_x - extent.min_x) / 2),
            Nm::new(extent.min_y + (extent.max_y - extent.min_y) / 2),
        );
        let code = if is_region {
            let shape = if let Some(rect) = rectangle_of(&ring) {
                ApertureShape::Rectangle {
                    width: rect.width,
                    height: rect.height,
                    rotation: rect.rotation,
                    corner: CornerStyle::Square,
                    mirror: Mirror::None,
                    corner_size: Nm::ZERO,
                }
            } else {
                let outline = ring
                    .iter()
                    .map(|point| {
                        Point::new(
                            Nm::new(point.x.get() - centre.x.get()),
                            Nm::new(point.y.get() - centre.y.get()),
                        )
                    })
                    .collect::<Vec<_>>();
                ApertureShape::Outline { points: outline }
            };
            match matching_aperture(&apertures, &shape) {
                Some(code) => code,
                None => etcharion_model::alloc_aperture(&mut apertures, shape),
            }
        } else if let Some(shape) = capsule_of_trace(layer, &before.object, &ring) {
            match matching_aperture(&apertures, &shape) {
                Some(code) => code,
                None => etcharion_model::alloc_aperture(&mut apertures, shape),
            }
        } else {
            before.object.aperture
        };
        let after = Snapshot {
            object: GraphicObject {
                kind: ObjectKind::Flash,
                aperture: code,
                width: Nm::ZERO,
                clear: before.object.clear,
                ..before.object
            },
            points: vec![centre],
            holes: Vec::new(),
        };
        changes.push(Change {
            layer: layer_index,
            object: index,
            before,
            after,
        });
    }

    let layer = &mut board.layers[layer_index];
    layer.apertures = apertures;
    for change in &changes {
        change.after.restore(layer, change.object);
    }
    let count = changes.len();
    history.push(Commit {
        label: "draw to flash".to_owned(),
        changes,
        ..Commit::default()
    });
    Ok(count)
}

/// Places one flash of a D-code that is already defined on the layer.
///
/// The pad is appended and the commit records only that object and the layer's
/// previous length, so placing a pad on a million-object layer copies nothing.
/// Returns the new object's index.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing and
/// [`EditError::NoAperture`] when the D-code is not defined on it.
pub fn place_flash(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    code: u32,
    at: Point,
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    if !layer.apertures.contains_key(&code) {
        return Err(EditError::NoAperture {
            layer: layer_index,
            code,
        });
    }
    let base_len = layer.objects.len();
    let layer = &mut board.layers[layer_index];
    let object = layer.add_object(ObjectKind::Flash, code, Nm::ZERO, &[at], &[]);
    let index = layer.objects.len() - 1;
    history.push(Commit {
        label: "add flash".to_owned(),
        base_len: vec![(layer_index, base_len)],
        added: vec![Added {
            layer: layer_index,
            object,
            points: vec![at],
            holes: Vec::new(),
        }],
        ..Commit::default()
    });
    Ok(index)
}
