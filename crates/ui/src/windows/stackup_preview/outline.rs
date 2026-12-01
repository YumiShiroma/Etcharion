//! The board's own contours for the Stackup preview.
//!
//! A document can hold one board or an array of them. Every top-level ring on
//! the outline layers is a body: four cell rings on a 2×2 panel become four
//! plates, not one panel-sized plate with three rings treated as cutouts. A ring
//! strictly inside a body is that body's cutout, and so is a region's stored
//! hole, so an internal route slot stays a hole in the plate that owns it.
//!
//! The panel generator's own frame layers (`Panel_Outline`, `Panel_Inner_Border`)
//! are not bodies: they describe the frame around the instances, and the canvas
//! shows them as edges rather than as boards. When no layer carries an instance
//! ring the frame rings are used, so a panel saved without its source edges still
//! draws something.
//!
//! Each contour is sampled to [`MAX_OUTLINE_POINTS`], the cutout list to
//! [`MAX_CUTOUTS`] and the body list to [`MAX_PLATES`]. A board with no outline
//! layer falls back to the drawing bounds rectangle, which is the one case where
//! the diagram invents a rectangle.

use etcharion_model::{Board, LayerKind, ObjectKind, Point};

use super::{MAX_CUTOUTS, MAX_OUTLINE_POINTS, MAX_PLATES, sampled, signed_area};

/// One body in board coordinates, in millimetres.
pub(super) struct Plate {
    /// The outer contour, counter-clockwise.
    pub(super) outer: Vec<[f64; 2]>,
    /// Internal cutouts, each a closed clockwise ring.
    pub(super) holes: Vec<Vec<[f64; 2]>>,
}

/// One outline ring and whether it lives on a panel generator frame layer.
struct Ring {
    frame: bool,
    points: Vec<[f64; 2]>,
}

/// Builds one plate per board body from the outline layers, or a single
/// fallback rectangle when no layer has three points.
pub(super) fn plates(board: &Board, fallback: [f64; 2], bounds: [f32; 4]) -> Vec<Plate> {
    let mut rings = Vec::new();
    let mut region_holes = Vec::new();
    for layer in board
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Outline)
    {
        collect_rings(layer, &mut rings, &mut region_holes);
    }
    if rings.is_empty() {
        return vec![from_bounds(fallback, bounds)];
    }

    let instances: Vec<Vec<[f64; 2]>> = rings
        .iter()
        .filter(|ring| !ring.frame)
        .map(|ring| ring.points.clone())
        .collect();
    let chosen = if instances.is_empty() {
        rings.iter().map(|ring| ring.points.clone()).collect()
    } else {
        instances
    };

    let mut order: Vec<usize> = (0..chosen.len()).collect();
    order.sort_by(|a, b| {
        signed_area(&chosen[*b])
            .abs()
            .total_cmp(&signed_area(&chosen[*a]).abs())
    });
    let mut bodies: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut cutouts: Vec<Vec<[f64; 2]>> = Vec::new();
    for index in order {
        let ring = &chosen[index];
        if !usable(ring) {
            continue;
        }
        if bodies.iter().any(|body| inside(body, ring[0])) {
            cutouts.push(ring.clone());
        } else {
            bodies.push(ring.clone());
        }
    }
    if bodies.is_empty() {
        return vec![from_bounds(fallback, bounds)];
    }
    bodies.sort_by(|a, b| {
        let (ax, ay) = corner(a);
        let (bx, by) = corner(b);
        ax.total_cmp(&bx).then(ay.total_cmp(&by))
    });
    bodies.truncate(MAX_PLATES);

    bodies
        .iter()
        .map(|outer| {
            let mut outer = rings_of(outer);
            let holes: Vec<Vec<[f64; 2]>> = cutouts
                .iter()
                .chain(region_holes.iter())
                .filter(|hole| usable(hole) && inside(outer.as_slice(), hole[0]))
                .take(MAX_CUTOUTS)
                .map(|hole| {
                    let mut hole = rings_of(hole);
                    if signed_area(&hole).signum() == signed_area(&outer).signum() {
                        hole.reverse();
                    }
                    hole
                })
                .collect();
            if signed_area(&outer) < 0.0 {
                outer.reverse();
            }
            Plate { outer, holes }
        })
        .collect()
}

/// The plate containing `point`, if one does.
pub(super) fn plate_at(plates: &[Plate], point: [f64; 2]) -> Option<usize> {
    plates.iter().position(|plate| {
        inside(&plate.outer, point) && !plate.holes.iter().any(|hole| inside(hole, point))
    })
}

/// A closed copy of a ring, normalized and sampled.
fn rings_of(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut ring = points.to_vec();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    sampled(&ring, MAX_OUTLINE_POINTS)
}

/// Whether a ring can bound an area.
fn usable(ring: &[[f64; 2]]) -> bool {
    ring.len() >= 3 && signed_area(ring).abs() > 1e-9
}

/// The lexicographically smallest corner, for a stable body order.
fn corner(ring: &[[f64; 2]]) -> (f64, f64) {
    ring.iter()
        .fold((f64::INFINITY, f64::INFINITY), |min, point| {
            (min.0.min(point[0]), min.1.min(point[1]))
        })
}

/// Reads every outline object as a ring and its stored holes as cutouts.
fn collect_rings(
    layer: &etcharion_model::Layer,
    rings: &mut Vec<Ring>,
    holes: &mut Vec<Vec<[f64; 2]>>,
) {
    let frame = layer.name.starts_with("Panel_");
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
            rings.push(Ring {
                frame,
                points: ring,
            });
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
    let x = f64::from(bounds[0]);
    let y = f64::from(bounds[1]);
    Plate {
        outer: vec![
            [x, y],
            [x + width, y],
            [x + width, y + height],
            [x, y + height],
        ],
        holes: Vec::new(),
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
