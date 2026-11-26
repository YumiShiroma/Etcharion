//! Exact distance between two drawn objects.
//!
//! A clearance is the shortest gap between two pieces of copper, measured from
//! edge to edge. Two shortcuts are tempting and both are wrong: the distance
//! between centres ignores the pad size, and the distance between bounding boxes
//! is shorter than the truth for anything that is not an axis-aligned rectangle
//! — a trace at 45°, an oval pad, a rotated part. A bounding box that is
//! *smaller* than the object it encloses turns into a violation that does not
//! exist, which is the failure mode this module removes.
//!
//! The model here matches what the reference engine builds: a trace is its
//! centreline stroked with a round pen of half its width (a Minkowski sum), a
//! flash is its aperture outline, a region is its ring with its holes. The
//! distance is then the smallest distance between the rings, less the two pen
//! radii, and zero when one shape lies inside the other.
//!
//! Boxes still appear — as the R-tree key, where they only decide who is worth
//! measuring exactly.

use crate::*;

/// One object in an R-tree, with the layer its aperture lives on.
pub(crate) struct ShapeItem<'a> {
    /// Axis-aligned box, inflated when the tree is built for a query radius.
    pub envelope: rstar::AABB<[f64; 2]>,
    /// Uninflated box, for cheap rejection.
    pub bounds: etcharion_model::BBox,
    /// Layer that owns the object.
    pub layer: &'a etcharion_model::Layer,
    /// Index of that layer in the board.
    pub layer_index: usize,
    /// The object itself.
    pub object: &'a etcharion_model::GraphicObject,
    /// Index inside its layer.
    pub index: usize,
    /// Boundary segments, boxed and sorted, built once per object.
    pub segments: Segments,
    /// The outline, built once. A flash outline is computed from its aperture
    /// and would otherwise be rebuilt for every pair it is compared with, which
    /// is where a polygon-based rule spends all its time.
    pub ring: Vec<etcharion_model::Point>,
}

/// One ring cut into boxed segments, sorted by their left edge.
///
/// A pour has thousands of segments and is compared with hundreds of openings;
/// building and sorting this per comparison is the difference between a second
/// and a minute.
pub(crate) struct Segments {
    parts: Vec<(
        etcharion_model::Point,
        etcharion_model::Point,
        rstar::AABB<[f64; 2]>,
    )>,
    longest: f64,
}

impl Segments {
    /// Cuts a ring into segments.
    ///
    /// A closed ring — a flash or a region — has an edge from its last point
    /// back to its first, and that edge is copper like any other. Leaving it
    /// out made a rotated pad's corner edge invisible: a trace landing on it
    /// measured to the far side of the pad instead of to the edge it touches.
    fn build(ring: &[etcharion_model::Point], closed: bool) -> Self {
        let mut parts = ring
            .windows(2)
            .map(|pair| (pair[0], pair[1], segment_box(pair[0], pair[1])))
            .collect::<Vec<_>>();
        if closed && ring.len() > 2 {
            let (first, last) = (ring[0], ring[ring.len() - 1]);
            parts.push((last, first, segment_box(last, first)));
        }
        parts.sort_by(|left, right| left.2.lower()[0].total_cmp(&right.2.lower()[0]));
        let longest = parts
            .iter()
            .map(|(_, _, bounds)| bounds.upper()[0] - bounds.lower()[0])
            .fold(0.0_f64, f64::max);
        Self { parts, longest }
    }

    fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }
}

impl rstar::RTreeObject for ShapeItem<'_> {
    type Envelope = rstar::AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

/// Box of one object, in millimetres.
pub(crate) fn envelope_of(bounds: etcharion_model::BBox, margin_mm: f64) -> rstar::AABB<[f64; 2]> {
    rstar::AABB::from_corners(
        [
            bounds.min().x.to_mm() - margin_mm,
            bounds.min().y.to_mm() - margin_mm,
        ],
        [
            bounds.max().x.to_mm() + margin_mm,
            bounds.max().y.to_mm() + margin_mm,
        ],
    )
}

/// Every object of the given kinds on the given layer, indexed by box.
pub(crate) fn index_layer<'a>(
    layer: &'a etcharion_model::Layer,
    layer_index: usize,
    margin_mm: f64,
    kinds: &[ObjectKind],
) -> Vec<ShapeItem<'a>> {
    let mut items = Vec::new();
    for (index, object) in layer.objects.iter().enumerate() {
        if !kinds.contains(&object.kind) {
            continue;
        }
        let Some(bounds) = layer.object_bounds_geometry(object) else {
            continue;
        };
        let ring = object_ring(layer, object);
        if ring.is_empty() {
            continue;
        }
        items.push(ShapeItem {
            envelope: envelope_of(bounds, margin_mm),
            bounds,
            layer,
            layer_index,
            object,
            index,
            segments: Segments::build(&ring, is_closed(object.kind)),
            ring,
        });
    }
    items
}

/// Smallest distance between two objects, in nanometres.
///
/// `None` when either object has no outline this build can read — a macro
/// without a fallback, an empty polygon — because guessing there would invent a
/// clearance.
#[must_use]
pub(crate) fn shape_distance(
    left: (&etcharion_model::Layer, &etcharion_model::GraphicObject),
    right: (&etcharion_model::Layer, &etcharion_model::GraphicObject),
) -> Option<i64> {
    rings_distance(
        &object_ring(left.0, left.1),
        left.1,
        &object_ring(right.0, right.1),
        right.1,
    )
}

/// The same measurement, with the two points that achieve it.
///
/// The checklist draws a line between them, so the pair travels with the gap.
#[must_use]
pub(crate) fn shape_pair(
    left: (&etcharion_model::Layer, &etcharion_model::GraphicObject),
    right: (&etcharion_model::Layer, &etcharion_model::GraphicObject),
) -> Option<(i64, etcharion_model::Point, etcharion_model::Point)> {
    rings_pair(
        &object_ring(left.0, left.1),
        left.1,
        &object_ring(right.0, right.1),
        right.1,
    )
}

/// Same measurement, with the outlines already built.
pub(crate) fn rings_distance(
    left_ring: &[etcharion_model::Point],
    left: &etcharion_model::GraphicObject,
    right_ring: &[etcharion_model::Point],
    right: &etcharion_model::GraphicObject,
) -> Option<i64> {
    if left_ring.is_empty() || right_ring.is_empty() {
        return None;
    }
    // One inside the other is contact, not a positive gap: a pad inside its own
    // opening, a trace running over a pad, a via inside a pour. Only a closed
    // shape can contain anything — the points of a bent trace form a polygon if
    // they are taken as one, and a pad would test "inside" a trace it merely
    // passes near.
    if contains(left_ring, right_ring, left.kind, right.kind) {
        return Some(0);
    }
    let (centres, _, _) = ring_pair(
        left_ring,
        is_closed(left.kind),
        right_ring,
        is_closed(right.kind),
        i64::MAX,
    )?;
    let reach = left.width.get() / 2 + right.width.get() / 2;
    Some((centres - reach).max(0))
}

/// The same measurement, with the two points that achieved it.
pub(crate) fn rings_pair(
    left_ring: &[etcharion_model::Point],
    left: &etcharion_model::GraphicObject,
    right_ring: &[etcharion_model::Point],
    right: &etcharion_model::GraphicObject,
) -> Option<(i64, etcharion_model::Point, etcharion_model::Point)> {
    if left_ring.is_empty() || right_ring.is_empty() {
        return None;
    }
    if contains(left_ring, right_ring, left.kind, right.kind) {
        return Some((0, left_ring[0], right_ring[0]));
    }
    let (centres, a, b) = ring_pair(
        left_ring,
        is_closed(left.kind),
        right_ring,
        is_closed(right.kind),
        i64::MAX,
    )?;
    let reach = left.width.get() / 2 + right.width.get() / 2;
    Some(((centres - reach).max(0), a, b))
}

/// Distance from a loose ring to an indexed object, with its segments reused.
pub(crate) fn rings_distance_to_item(
    left_ring: &[etcharion_model::Point],
    left: &etcharion_model::GraphicObject,
    item: &ShapeItem<'_>,
    limit_nm: i64,
) -> Option<i64> {
    if left_ring.is_empty() || item.ring.is_empty() {
        return None;
    }
    if contains(left_ring, &item.ring, left.kind, item.object.kind) {
        return Some(0);
    }
    // The window has to allow for the strokes: the centreline of a 0.1 mm trace
    // sits 0.05 mm inside its own copper, so a query at the limit would miss the
    // trace that is exactly at it.
    let reach = left.width.get() / 2 + item.object.width.get() / 2;
    let (gap, _, _) = gap_with(
        left_ring,
        is_closed(left.kind),
        item.bounds,
        &item.segments,
        limit_nm.saturating_add(reach),
    )?;
    Some((gap - reach).max(0))
}

/// Distance from a ring to an indexed object, with the closest pair.
pub(crate) fn rings_pair_to_item(
    left_ring: &[etcharion_model::Point],
    left: &etcharion_model::GraphicObject,
    item: &ShapeItem<'_>,
    limit_nm: i64,
) -> Option<(i64, etcharion_model::Point, etcharion_model::Point)> {
    if left_ring.is_empty() || item.ring.is_empty() {
        return None;
    }
    if contains(left_ring, &item.ring, left.kind, item.object.kind) {
        return Some((0, left_ring[0], item.ring[0]));
    }
    let reach = left.width.get() / 2 + item.object.width.get() / 2;
    let (gap, a, b) = gap_with(
        left_ring,
        is_closed(left.kind),
        item.bounds,
        &item.segments,
        limit_nm.saturating_add(reach),
    )?;
    Some(((gap - reach).max(0), a, b))
}

/// Whether either ring lies inside the other.
///
/// A box test comes first: a pour covers the board, and asking whether its
/// thousands of boundary points sit inside a 0.2 mm opening is the most
/// expensive way to learn that they do not.
pub(crate) fn contains(
    left_ring: &[etcharion_model::Point],
    right_ring: &[etcharion_model::Point],
    left_kind: ObjectKind,
    right_kind: ObjectKind,
) -> bool {
    let (Some(left_bounds), Some(right_bounds)) = (
        etcharion_model::BBox::of_points(left_ring),
        etcharion_model::BBox::of_points(right_ring),
    ) else {
        return false;
    };
    let inside = |inner: etcharion_model::BBox, outer: etcharion_model::BBox| {
        outer.min().x <= inner.min().x
            && outer.min().y <= inner.min().y
            && outer.max().x >= inner.max().x
            && outer.max().y >= inner.max().y
    };
    (is_closed(right_kind)
        && inside(left_bounds, right_bounds)
        && ring_inside(left_ring, right_ring))
        || (is_closed(left_kind)
            && inside(right_bounds, left_bounds)
            && ring_inside(right_ring, left_ring))
}

fn ring_pair(
    left: &[etcharion_model::Point],
    left_closed: bool,
    right: &[etcharion_model::Point],
    right_closed: bool,
    limit_nm: i64,
) -> Option<(i64, etcharion_model::Point, etcharion_model::Point)> {
    if left.is_empty() || right.is_empty() {
        return None;
    }
    let right_bounds = etcharion_model::BBox::of_points(right)?;
    gap_with(
        left,
        left_closed,
        right_bounds,
        &Segments::build(right, right_closed),
        limit_nm,
    )
}

/// The shared inner loop: left ring against prebuilt right segments.
fn gap_with(
    left: &[etcharion_model::Point],
    left_closed: bool,
    right_bounds: etcharion_model::BBox,
    right: &Segments,
    limit_nm: i64,
) -> Option<(i64, etcharion_model::Point, etcharion_model::Point)> {
    if right.is_empty() {
        return None;
    }
    // Everything here is in nanometres: the boxes are built from `Nm` values.
    let margin = limit_nm as f64;
    let longest = right.longest;
    let parts = &right.parts;
    let mut best: Option<(i64, etcharion_model::Point, etcharion_model::Point)> = None;

    for (a, b, left_box) in boxes(left, left_closed) {
        if segment_box_distance(a, b, right_bounds) >= limit_nm {
            continue;
        }
        let from = left_box.lower()[0] - margin - longest;
        let start = parts.partition_point(|(_, _, bounds)| bounds.lower()[0] < from);
        for (c, d, right_box) in &parts[start..] {
            if right_box.lower()[0] > left_box.upper()[0] + margin {
                break;
            }
            if box_distance_mm(left_box, *right_box).get() >= limit_nm {
                continue;
            }
            let (distance, from, to) = crate::segment_closest(a, b, *c, *d);
            if best.is_none_or(|(current, _, _)| distance < current) {
                best = Some((distance, from, to));
            }
        }
    }
    best
}

fn boxes(
    ring: &[etcharion_model::Point],
    closed: bool,
) -> Vec<(
    etcharion_model::Point,
    etcharion_model::Point,
    rstar::AABB<[f64; 2]>,
)> {
    let mut parts = ring
        .windows(2)
        .map(|pair| (pair[0], pair[1], segment_box(pair[0], pair[1])))
        .collect::<Vec<_>>();
    if closed && ring.len() > 2 {
        let (first, last) = (ring[0], ring[ring.len() - 1]);
        parts.push((last, first, segment_box(last, first)));
    }
    parts
}

fn segment_box(a: etcharion_model::Point, b: etcharion_model::Point) -> rstar::AABB<[f64; 2]> {
    rstar::AABB::from_corners(
        [
            a.x.get().min(b.x.get()) as f64,
            a.y.get().min(b.y.get()) as f64,
        ],
        [
            a.x.get().max(b.x.get()) as f64,
            a.y.get().max(b.y.get()) as f64,
        ],
    )
}

fn segment_box_distance(
    a: etcharion_model::Point,
    b: etcharion_model::Point,
    bounds: etcharion_model::BBox,
) -> i64 {
    let dx = (a.x.get().min(b.x.get()) - bounds.max().x.get())
        .max(bounds.min().x.get() - a.x.get().max(b.x.get()))
        .max(0);
    let dy = (a.y.get().min(b.y.get()) - bounds.max().y.get())
        .max(bounds.min().y.get() - a.y.get().max(b.y.get()))
        .max(0);
    dx.max(dy)
}

fn box_distance_mm(left: rstar::AABB<[f64; 2]>, right: rstar::AABB<[f64; 2]>) -> Nm {
    let dx = (left.lower()[0] - right.upper()[0])
        .max(right.lower()[0] - left.upper()[0])
        .max(0.0);
    let dy = (left.lower()[1] - right.upper()[1])
        .max(right.lower()[1] - left.upper()[1])
        .max(0.0);
    Nm::new(dx.max(dy).max(0.0).round() as i64)
}

/// Whether an object's outline encloses an area rather than tracing a path.
fn is_closed(kind: ObjectKind) -> bool {
    matches!(kind, ObjectKind::Flash | ObjectKind::Region)
}

/// Nearest object of the tree to `object`, or `None` when nothing is close.
///
/// The tree must have been built with a margin at least as large as the caller's
/// limit; the boxes only decide who is measured, [`shape_distance`] decides the
/// answer.
pub(crate) fn nearest<'tree>(
    tree: &'tree rstar::RTree<ShapeItem<'tree>>,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    limit_nm: i64,
) -> Option<(i64, &'tree ShapeItem<'tree>)> {
    let bounds = layer.object_bounds_geometry(object)?;
    let ring = object_ring(layer, object);
    if ring.is_empty() {
        return None;
    }
    let mut best: Option<(i64, &ShapeItem<'_>)> = None;
    for candidate in tree.locate_in_envelope_intersecting(envelope_of(bounds, 0.0)) {
        // A box distance above the limit proves the shapes are further apart:
        // boxes are smaller than the shapes' bounding region is, so this can
        // only reject, never hide a violation.
        if box_distance(bounds, candidate.bounds) >= limit_nm {
            continue;
        }
        let Some(distance) = rings_distance_to_item(&ring, object, candidate, limit_nm) else {
            continue;
        };
        if best.is_none_or(|(current, _)| distance < current) {
            best = Some((distance, candidate));
            if distance == 0 {
                break;
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copper() -> etcharion_model::Layer {
        etcharion_model::Layer::new("F.CU", LayerKind::Copper, etcharion_model::LayerSide::Top)
    }

    fn point(x: i64, y: i64) -> etcharion_model::Point {
        etcharion_model::Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn two_parallel_traces_are_a_stroke_apart() {
        // Centrelines 0.25 mm apart, each stroke 0.2 mm: 0.05 mm of copper gap.
        let mut layer = copper();
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0, 0), point(5_000_000, 0)],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0, 250_000), point(5_000_000, 250_000)],
            &[],
        );
        let distance = shape_distance((&layer, &layer.objects[0]), (&layer, &layer.objects[1]));
        assert_eq!(distance, Some(50_000));
    }

    #[test]
    fn a_trace_under_a_pad_is_touching_not_a_positive_gap() {
        let mut layer = copper();
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: etcharion_model::ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(-2_000_000, 0), point(2_000_000, 0)],
            &[],
        );
        assert_eq!(
            shape_distance((&layer, &layer.objects[0]), (&layer, &layer.objects[1])),
            Some(0),
            "a trace crossing a pad is a connection, not a gap"
        );
    }

    #[test]
    fn a_diagonal_trace_is_further_away_than_its_box_suggests() {
        // The trace runs corner to corner; its box covers the whole square, so a
        // box rule would call a pad at (2.0, 0.0) touching. The stroke's edge is
        // sqrt(2)/2 - 0.1 mm away.
        let mut layer = copper();
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: etcharion_model::ApertureShape::Circle {
                    diameter: Nm::new(200_000),
                },
            },
        );
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(2_000_000, 0)], &[]);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0, 0), point(2_000_000, 2_000_000)],
            &[],
        );
        let distance = shape_distance((&layer, &layer.objects[0]), (&layer, &layer.objects[1]))
            .expect("measured");
        // Distance from (2, 0) to the line y = x is sqrt(2) mm, less the trace
        // radius and the pad radius.
        let expected = (2.0_f64.sqrt() * 1e6 - 100_000.0 - 100_000.0).round() as i64;
        assert!(
            (distance - expected).abs() <= 2,
            "expected about {expected}, got {distance}"
        );
        assert!(distance > 1_000_000, "a box would report zero here");
    }
}
