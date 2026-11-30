//! The board's own contour for the Stackup preview.
//!
//! The plate is the outline layer's real ring — every sampled point, in file
//! order — not a convex hull and not its bounding box. A ring inside the largest
//! one is a cutout, and so is a region's stored hole, so an internal route slot
//! becomes a hole in every plate that uses this contour. The contour is sampled
//! to [`MAX_OUTLINE_POINTS`] and the cutout list to [`MAX_CUTOUTS`].
//!
//! A board with no outline layer falls back to the drawing bounds rectangle,
//! which is the one case where the diagram invents a rectangle.

use etcharion_model::{Board, LayerKind, ObjectKind, Point};

use super::{MAX_CUTOUTS, MAX_OUTLINE_POINTS, sampled, signed_area};

/// The plate in board coordinates, relative to its own lower-left corner.
pub(super) struct Plate {
    /// The outer contour, in millimetres.
    pub(super) outer: Vec<[f64; 2]>,
    /// Internal cutouts, each a closed ring in millimetres.
    pub(super) holes: Vec<Vec<[f64; 2]>>,
    /// Lower-left corner of the outer contour, in millimetres.
    pub(super) origin: [f64; 2],
}

/// Builds the plate from the outline layers, or from `fallback` when none has
/// three points.
pub(super) fn plate(board: &Board, fallback: [f64; 2], bounds: [f32; 4]) -> Plate {
    let mut rings = Vec::new();
    let mut region_holes = Vec::new();
    for layer in board
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Outline)
    {
        collect_rings(layer, &mut rings, &mut region_holes);
    }

    let Some(outer_index) = rings
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| signed_area(a).abs().total_cmp(&signed_area(b).abs()))
        .map(|(index, _)| index)
    else {
        return from_bounds(fallback, bounds);
    };
    let mut outer = rings[outer_index].clone();
    if outer.len() < 3 || signed_area(&outer).abs() < 1e-9 {
        return from_bounds(fallback, bounds);
    }

    if signed_area(&outer) < 0.0 {
        outer.reverse();
    }
    outer = sampled(&outer, MAX_OUTLINE_POINTS);
    let mut holes: Vec<Vec<[f64; 2]>> = rings
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != outer_index)
        .map(|(_, ring)| ring)
        .filter(|ring| ring.len() >= 3 && inside(&outer, ring[0]))
        .chain(
            region_holes
                .iter()
                .filter(|ring| ring.len() >= 3 && inside(&outer, ring[0])),
        )
        .take(MAX_CUTOUTS)
        .map(|ring| sampled(ring, MAX_OUTLINE_POINTS))
        .collect();
    for hole in &mut holes {
        if signed_area(hole).signum() == signed_area(&outer).signum() {
            hole.reverse();
        }
    }

    let origin = outer.iter().fold([f64::INFINITY; 2], |min, point| {
        [min[0].min(point[0]), min[1].min(point[1])]
    });
    for point in &mut outer {
        point[0] -= origin[0];
        point[1] -= origin[1];
    }
    for hole in &mut holes {
        for point in hole {
            point[0] -= origin[0];
            point[1] -= origin[1];
        }
    }
    Plate {
        outer,
        holes,
        origin,
    }
}

/// Reads every outline object as a ring and its stored holes as cutouts.
fn collect_rings(
    layer: &etcharion_model::Layer,
    rings: &mut Vec<Vec<[f64; 2]>>,
    holes: &mut Vec<Vec<[f64; 2]>>,
) {
    for object in &layer.objects {
        // A flash has no contour of its own beyond an aperture sitting on one
        // point; an outline flash is not a board edge.
        if object.kind == ObjectKind::Flash {
            continue;
        }
        let points = layer.object_points(object);
        if points.len() < 3 {
            continue;
        }
        let mut ring: Vec<[f64; 2]> = points.iter().copied().map(mm).collect();
        if ring.len() > 1 && ring.first() == ring.last() {
            ring.pop();
        }
        if ring.len() >= 3 {
            rings.push(ring);
        }
        for hole in layer.object_holes(object) {
            let hole: Vec<[f64; 2]> = hole.iter().copied().map(mm).collect();
            if hole.len() >= 3 {
                holes.push(hole);
            }
        }
    }
}

/// The bounding rectangle a board without an outline gets.
fn from_bounds(size: [f64; 2], bounds: [f32; 4]) -> Plate {
    let [width, height] = size;
    Plate {
        outer: vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]],
        holes: Vec::new(),
        origin: [bounds[0] as f64, bounds[1] as f64],
    }
}

/// One point in millimetres.
fn mm(point: Point) -> [f64; 2] {
    [
        point.x.get() as f64 / 1_000_000.0,
        point.y.get() as f64 / 1_000_000.0,
    ]
}

/// Ray-casts a point against a ring.
pub(super) fn inside(ring: &[[f64; 2]], point: [f64; 2]) -> bool {
    let mut inside = false;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        if (a[1] > point[1]) != (b[1] > point[1])
            && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}
