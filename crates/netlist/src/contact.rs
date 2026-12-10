//! Outline geometry for connectivity.
//!
//! Copper touches when its outlines meet or when one outline lies inside the
//! other. Every object is prepared once into a [`Shape`], because the passes on
//! a dense board ask the same object about many neighbours.

use etcharion_model::{Nm, ObjectKind, Point};
use rstar::{AABB, RTree, RTreeObject};

use crate::CONNECTIVITY_TOLERANCE_NM;

/// A box in nanometres: `(min x, min y, max x, max y)`.
type Box = (i64, i64, i64, i64);

/// One edge of an outline, indexed by its box.
struct Segment {
    start: Point,
    end: Point,
    envelope: AABB<[f64; 2]>,
}

impl RTreeObject for Segment {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

/// One object's outline, prepared once for the contact test.
#[derive(Default)]
pub(crate) struct Shape {
    rings: Vec<Vec<Point>>,
    /// Box of every ring.
    boxes: Vec<Box>,
    /// Box of the whole object.
    bounds: Option<Box>,
    /// Edges of every ring, closing edge included.
    edges: Vec<(Point, Point)>,
    /// The same edges indexed by `rstar`, for a near test in log time.
    tree: RTree<Segment>,
    /// Whether the outline has an inside.
    closed: bool,
}

impl Shape {
    pub(crate) fn of(
        layer: &etcharion_model::Layer,
        object: &etcharion_model::GraphicObject,
    ) -> Self {
        let rings = rings(layer, object);
        let closed = is_closed(object.kind);
        let boxes = rings.iter().map(|ring| ring_box(ring)).collect::<Vec<_>>();
        let bounds = boxes.iter().copied().reduce(|left, right| {
            (
                left.0.min(right.0),
                left.1.min(right.1),
                left.2.max(right.2),
                left.3.max(right.3),
            )
        });
        let edges = rings
            .iter()
            .flat_map(|ring| ring_segments(ring, closed))
            .collect::<Vec<_>>();
        let tree = RTree::bulk_load(
            edges
                .iter()
                .map(|(start, end)| Segment {
                    start: *start,
                    end: *end,
                    envelope: segment_envelope(*start, *end),
                })
                .collect(),
        );
        Self {
            rings,
            boxes,
            bounds,
            edges,
            tree,
            closed,
        }
    }
}

/// Whether the copper of two objects is one conductor.
///
/// A closed ring contains its inside unless it is a hole; an open trace is
/// stroked by half its width. Outlines within the tolerance meet.
pub(crate) fn objects_touch(
    layer: &etcharion_model::Layer,
    left: &etcharion_model::GraphicObject,
    right: &etcharion_model::GraphicObject,
    left_shape: &Shape,
    right_shape: &Shape,
) -> bool {
    let (Some(left_bounds), Some(right_bounds)) = (left_shape.bounds, right_shape.bounds) else {
        return false;
    };
    let reach = left.width.get() / 2 + right.width.get() / 2;
    let allowed = CONNECTIVITY_TOLERANCE_NM.saturating_add(reach);
    // Objects whose bounds cannot meet within reach cannot touch, and one
    // cannot sit inside the other either: this skips most pairs before any
    // outline is walked.
    if box_distance(left_bounds, right_bounds) > allowed {
        return false;
    }
    if left_shape.closed && inside_copper(layer, left, left_shape, right_shape) {
        return true;
    }
    if right_shape.closed && inside_copper(layer, right, right_shape, left_shape) {
        return true;
    }
    outlines_meet(left_shape, right_shape, allowed)
}

/// Axis-aligned box of a ring, in nanometres.
fn ring_box(ring: &[Point]) -> Box {
    let mut box_ = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for point in ring {
        box_.0 = box_.0.min(point.x.get());
        box_.1 = box_.1.min(point.y.get());
        box_.2 = box_.2.max(point.x.get());
        box_.3 = box_.3.max(point.y.get());
    }
    box_
}

/// Smallest distance between two boxes: 0 when they meet.
fn box_distance(a: Box, b: Box) -> i64 {
    let dx = (a.0 - b.2).max(b.0 - a.2).max(0);
    let dy = (a.1 - b.3).max(b.1 - a.3).max(0);
    dx.saturating_mul(dx)
        .saturating_add(dy.saturating_mul(dy))
        .isqrt()
}

/// Whether every point of `contained` lies in the copper of `container`.
fn inside_copper(
    layer: &etcharion_model::Layer,
    container: &etcharion_model::GraphicObject,
    container_shape: &Shape,
    contained: &Shape,
) -> bool {
    let Some(outer) = container_shape.rings.first() else {
        return false;
    };
    if outer.len() < 3 {
        return false;
    }
    // The box rejects the common case before any edge is walked: most pairs
    // checked here are an object that does not sit inside the container.
    let outer_box = container_shape.boxes[0];
    let outside = |point: &Point| {
        point.x.get() < outer_box.0
            || point.y.get() < outer_box.1
            || point.x.get() > outer_box.2
            || point.y.get() > outer_box.3
    };
    if contained.rings.iter().any(|ring| ring.iter().any(outside)) {
        return false;
    }
    if contained
        .rings
        .iter()
        .any(|ring| ring.iter().any(|point| !point_in_polygon(*point, outer)))
    {
        return false;
    }
    layer
        .object_holes(container)
        .chain(container_shape.rings.iter().skip(1).map(Vec::as_slice))
        .all(|hole| {
            !contained
                .rings
                .iter()
                .all(|ring| ring.iter().all(|point| point_in_polygon(*point, hole)))
        })
}

/// Closed outlines: a region and a flash have an inside, a trace and an arc do
/// not.
fn is_closed(kind: ObjectKind) -> bool {
    matches!(kind, ObjectKind::Region | ObjectKind::Flash)
}

/// Whether any edge of one outline comes within `limit` nanometres of an edge
/// of the other.
///
/// A board-wide net of copper pours holds thousands of edges per ring, so the
/// pairs used to be walked in full and cost seconds per layer. The edges are
/// indexed, and each edge is looked up in a box grown by the reach instead.
fn outlines_meet(left: &Shape, right: &Shape, limit: i64) -> bool {
    if left.edges.is_empty() || right.edges.is_empty() {
        return false;
    }
    // Walking the shorter outline keeps the tree queries down.
    if left.edges.len() > right.edges.len() {
        return outlines_meet(right, left, limit);
    }
    let grown = Nm::new(limit).to_mm();
    for (start, end) in &left.edges {
        let envelope = grown_by(segment_envelope(*start, *end), grown);
        for candidate in right.tree.locate_in_envelope_intersecting(envelope) {
            if segment_distance(*start, *end, candidate.start, candidate.end) <= limit {
                return true;
            }
        }
    }
    false
}

fn segment_envelope(a: Point, b: Point) -> AABB<[f64; 2]> {
    let a = [a.x.to_mm(), a.y.to_mm()];
    let b = [b.x.to_mm(), b.y.to_mm()];
    AABB::from_corners(
        [a[0].min(b[0]), a[1].min(b[1])],
        [a[0].max(b[0]), a[1].max(b[1])],
    )
}

fn grown_by(envelope: AABB<[f64; 2]>, margin: f64) -> AABB<[f64; 2]> {
    AABB::from_corners(
        [envelope.lower()[0] - margin, envelope.lower()[1] - margin],
        [envelope.upper()[0] + margin, envelope.upper()[1] + margin],
    )
}

/// The edges of one ring, including the closing edge when it is closed.
fn ring_segments(ring: &[Point], closed: bool) -> Vec<(Point, Point)> {
    let mut segments = ring
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .collect::<Vec<_>>();
    if closed && ring.len() > 1 {
        segments.push((ring[ring.len() - 1], ring[0]));
    } else if ring.len() == 1 {
        segments.push((ring[0], ring[0]));
    }
    segments
}

pub(crate) fn point_in_polygon(point: Point, ring: &[Point]) -> bool {
    if ring.len() < 3 {
        return false;
    }
    let x = point.x.get() as f64;
    let y = point.y.get() as f64;
    let mut inside = false;
    let mut previous = ring[ring.len() - 1];
    for current in ring {
        let xi = current.x.get() as f64;
        let yi = current.y.get() as f64;
        let xj = previous.x.get() as f64;
        let yj = previous.y.get() as f64;
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        previous = *current;
    }
    inside
}

pub(crate) fn rings(
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
) -> Vec<Vec<Point>> {
    let rings = layer.object_rings(object);
    if object.kind == ObjectKind::Flash {
        return rings;
    }
    rings.into_iter().filter(|ring| ring.len() >= 2).collect()
}

fn segment_distance(a: Point, b: Point, c: Point, d: Point) -> i64 {
    if intersects(a, b, c, d) {
        return 0;
    }
    let mut best = i64::MAX;
    for (start, end, point) in [(a, b, c), (a, b, d), (c, d, a), (c, d, b)] {
        best = best.min(point_segment(point, start, end));
    }
    best
}

pub(crate) fn point_segment(point: Point, start: Point, end: Point) -> i64 {
    let px = point.x.get() as f64;
    let py = point.y.get() as f64;
    let ax = start.x.get() as f64;
    let ay = start.y.get() as f64;
    let bx = end.x.get() as f64;
    let by = end.y.get() as f64;
    let dx = bx - ax;
    let dy = by - ay;
    let length_squared = dx * dx + dy * dy;
    if length_squared <= f64::EPSILON {
        return (px - ax).hypot(py - ay) as i64;
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / length_squared).clamp(0.0, 1.0);
    ((px - (ax + t * dx)).hypot(py - (ay + t * dy))) as i64
}

fn intersects(a: Point, b: Point, c: Point, d: Point) -> bool {
    let orient = |p: Point, q: Point, r: Point| -> i128 {
        (i128::from(q.x.get()) - i128::from(p.x.get()))
            * (i128::from(r.y.get()) - i128::from(p.y.get()))
            - (i128::from(q.y.get()) - i128::from(p.y.get()))
                * (i128::from(r.x.get()) - i128::from(p.x.get()))
    };
    orient(a, b, c) * orient(a, b, d) < 0 && orient(c, d, a) * orient(c, d, b) < 0
}
