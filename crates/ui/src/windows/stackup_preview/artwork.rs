//! Per-layer copper silhouettes for the Stackup preview.
//!
//! A copper row's plate is its layer's artwork, not the outline: a trace is its
//! stroked band, an arc is the band over its sampled centreline, a region is its
//! ring with its stored holes, a polygon is its closed stroked ring, and a flash
//! is the aperture's real outline placed on the flash point. `Layer::object_rings`
//! supplies the aperture rings, so a donut, thermal, D-pack or macro keeps the
//! shape the renderer uses.
//!
//! Every ring here is in board millimetres and in the layer's own coordinates.
//! The caller subtracts the plate origin and projects it. The builder stops at
//! the global face cap, so a plane made of ten thousand segments cannot turn the
//! diagram into a mesh of its own.

use etcharion_model::{Layer, ObjectKind, Point};

/// One filled silhouette in board millimetres.
pub(super) struct FaceShape {
    /// Outer ring.
    pub(super) outer: Vec<[f64; 2]>,
    /// Cutouts inside the outer ring.
    pub(super) holes: Vec<Vec<[f64; 2]>>,
}

/// Builds at most `budget` faces from one layer's objects.
pub(super) fn faces(layer: &Layer, budget: usize) -> Vec<FaceShape> {
    let mut faces = Vec::new();
    for object in &layer.objects {
        if faces.len() >= budget {
            break;
        }
        // A clear object removes copper; without a boolean pass the preview
        // leaves it out rather than filling the hole it cuts.
        if object.clear {
            continue;
        }
        match object.kind {
            ObjectKind::Flash => {
                for ring in layer.object_rings(object) {
                    push_ring(&mut faces, mm_ring(&ring), Vec::new(), budget);
                    if faces.len() >= budget {
                        break;
                    }
                }
            }
            ObjectKind::Region => {
                let ring = mm_ring(layer.object_points(object));
                let holes = layer
                    .object_holes(object)
                    .filter(|hole| hole.len() >= 3)
                    .map(mm_ring)
                    .collect();
                push_ring(&mut faces, ring, holes, budget);
            }
            ObjectKind::Polygon => {
                band(
                    &mut faces,
                    layer.object_points(object),
                    object.width.get(),
                    true,
                    budget,
                );
            }
            ObjectKind::Trace | ObjectKind::Arc => {
                band(
                    &mut faces,
                    layer.object_points(object),
                    object.width.get(),
                    false,
                    budget,
                );
            }
        }
    }
    faces
}

/// Adds one filled ring, dropping degenerate ones.
fn push_ring(
    faces: &mut Vec<FaceShape>,
    outer: Vec<[f64; 2]>,
    holes: Vec<Vec<[f64; 2]>>,
    budget: usize,
) {
    if faces.len() < budget && outer.len() >= 3 {
        faces.push(FaceShape { outer, holes });
    }
}

/// Turns a stroked centreline into one quad per segment.
///
/// A polygon closes back to its first point; a trace or an arc does not. Round
/// caps and joins are left square: at the preview's scale they are below a
/// pixel, and keeping one quad per segment keeps the face count predictable.
fn band(faces: &mut Vec<FaceShape>, points: &[Point], width_nm: i64, closed: bool, budget: usize) {
    let half = (width_nm.max(0) as f64 / 1_000_000.0) * 0.5;
    if half <= 0.0 || points.len() < 2 {
        return;
    }
    let edges = if closed {
        points.len()
    } else {
        points.len() - 1
    };
    for index in 0..edges {
        if faces.len() >= budget {
            break;
        }
        let a = mm(points[index]);
        let b = mm(points[(index + 1) % points.len()]);
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let length = dx.hypot(dy);
        if length <= f64::EPSILON {
            continue;
        }
        let nx = -dy / length * half;
        let ny = dx / length * half;
        faces.push(FaceShape {
            outer: vec![
                [a[0] + nx, a[1] + ny],
                [b[0] + nx, b[1] + ny],
                [b[0] - nx, b[1] - ny],
                [a[0] - nx, a[1] - ny],
            ],
            holes: Vec::new(),
        });
    }
}

/// A point run in millimetres, with a repeated closing point removed.
fn mm_ring(points: &[Point]) -> Vec<[f64; 2]> {
    let mut ring: Vec<[f64; 2]> = points.iter().copied().map(mm).collect();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    ring
}

/// One point in millimetres.
fn mm(point: Point) -> [f64; 2] {
    [
        point.x.get() as f64 / 1_000_000.0,
        point.y.get() as f64 / 1_000_000.0,
    ]
}
