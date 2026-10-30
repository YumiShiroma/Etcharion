//! Spatial index and hit testing.
//!
//! Picking never reads the GPU. A bulk-loaded R-tree over object bounding boxes
//! narrows a click to a handful of candidates, then an exact test runs on those
//! candidates only: point-to-polyline distance for traces and arcs, point in
//! polygon for regions, box containment for flashes.
//!
//! The index is built once per document. On the million-object board it costs
//! more than a second, which is why the shell builds it on the same thread that
//! already parses the files and reports the cost in the status bar.

use etcharion_model::{Board, LayerKind, Nm, ObjectKind, Point};
use rstar::{AABB, RTree, RTreeObject};

/// One tagged bounding box.
#[derive(Clone, Copy, Debug)]
struct Entry {
    envelope: AABB<[f64; 2]>,
    layer: u32,
    object: u32,
    area: f64,
}

impl RTreeObject for Entry {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

/// A hit on the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Layer index.
    pub layer: usize,
    /// Object index inside the layer.
    pub object: usize,
}

/// Which part of an object a snap point belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapKind {
    /// A vertex, a flash centre or an outline point.
    Vertex,
    /// The nearest point on a trace, an arc or a region edge.
    Edge,
}

/// A snap target near the cursor.
///
/// The object is the one the point belongs to, so the interface can name it;
/// the point is already in world coordinates with a nanometre grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snap {
    /// Object that owns the point.
    pub hit: Hit,
    /// Snapped world point.
    pub point: Point,
    /// Whether the point is a vertex or lies on an edge.
    pub kind: SnapKind,
}

/// The picking index.
pub struct PickIndex {
    tree: RTree<Entry>,
    layers: usize,
}

impl PickIndex {
    /// Builds the index from a board.
    ///
    /// Objects without bounds are skipped rather than guessed at.
    #[must_use]
    pub fn build(board: &Board) -> Self {
        let mut entries = Vec::with_capacity(board.object_count());
        for (layer_index, layer) in board.layers.iter().enumerate() {
            for (object_index, object) in layer.objects.iter().enumerate() {
                let Some(bounds) = layer.object_bounds_geometry(object) else {
                    continue;
                };
                let min_x = bounds.min().x.get() as f64 / 1_000_000.0;
                let min_y = bounds.min().y.get() as f64 / 1_000_000.0;
                let max_x = bounds.max().x.get() as f64 / 1_000_000.0;
                let max_y = bounds.max().y.get() as f64 / 1_000_000.0;
                entries.push(Entry {
                    envelope: AABB::from_corners([min_x, min_y], [max_x, max_y]),
                    layer: layer_index as u32,
                    object: object_index as u32,
                    area: (max_x - min_x) * (max_y - min_y),
                });
            }
        }

        Self {
            tree: RTree::bulk_load(entries),
            layers: board.layers.len(),
        }
    }

    /// Number of indexed objects.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tree.size()
    }

    /// Reports whether the index is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tree.size() == 0
    }

    /// Number of layers the index was built from.
    #[must_use]
    pub fn layers(&self) -> usize {
        self.layers
    }

    /// Returns the objects intersecting a world rectangle.
    ///
    /// `kind` filters before the limit is applied, so asking for flashes does
    /// not come back with a full page of region candidates. The result is
    /// unsorted; callers that draw labels care about count, not order.
    #[must_use]
    pub fn query(
        &self,
        board: &Board,
        min: Point,
        max: Point,
        visible: &[bool],
        kind: Option<ObjectKind>,
        limit: usize,
    ) -> Vec<Hit> {
        let envelope = AABB::from_corners(
            [
                min.x.get() as f64 / 1_000_000.0,
                min.y.get() as f64 / 1_000_000.0,
            ],
            [
                max.x.get() as f64 / 1_000_000.0,
                max.y.get() as f64 / 1_000_000.0,
            ],
        );

        let mut hits = Vec::new();
        for entry in self.tree.locate_in_envelope_intersecting(envelope) {
            if hits.len() >= limit {
                break;
            }
            if !visible.get(entry.layer as usize).copied().unwrap_or(true) {
                continue;
            }
            let Some(layer) = board.layers.get(entry.layer as usize) else {
                continue;
            };
            let Some(object) = layer.objects.get(entry.object as usize) else {
                continue;
            };
            if kind.is_some_and(|wanted| object.kind != wanted) {
                continue;
            }
            hits.push(Hit {
                layer: entry.layer as usize,
                object: entry.object as usize,
            });
        }
        hits
    }

    /// Finds the topmost object under `point`.
    ///
    /// `tolerance` widens the search so a thin trace is still pickable when the
    /// cursor is a pixel away. Among the candidates that pass the exact test the
    /// smallest wins, which matches what a user expects from a dense pour with
    /// pads on top.
    ///
    /// `visible` is indexed by layer; a hidden layer is never picked.
    #[must_use]
    pub fn pick(
        &self,
        board: &Board,
        point: Point,
        tolerance: i64,
        visible: &[bool],
    ) -> Option<Hit> {
        let x = point.x.get() as f64 / 1_000_000.0;
        let y = point.y.get() as f64 / 1_000_000.0;
        let pad = tolerance as f64 / 1_000_000.0;

        let envelope = AABB::from_corners([x - pad, y - pad], [x + pad, y + pad]);

        let mut best: Option<(u8, u8, f64, Hit)> = None;
        for entry in self.tree.locate_in_envelope_intersecting(envelope) {
            if !visible.get(entry.layer as usize).copied().unwrap_or(true) {
                continue;
            }
            let Some(layer) = board.layers.get(entry.layer as usize) else {
                continue;
            };
            let Some(object) = layer.objects.get(entry.object as usize) else {
                continue;
            };
            if !hits_object(layer, object, point, tolerance) {
                continue;
            }
            // Copper wins over the mask opening drawn on top of it: clicking a
            // pad must select the pad, not the solder-mask flash that exposes
            // it. A pad on top of a trace is the more useful hit even when the
            // trace has the smaller bounding box.
            let layer_rank = layer_rank(layer.kind);
            let object_rank = object_rank(object.kind);
            let better = best
                .as_ref()
                .is_none_or(|(old_layer, old_object, area, _)| {
                    (layer_rank, object_rank) < (*old_layer, *old_object)
                        || ((layer_rank, object_rank) == (*old_layer, *old_object)
                            && entry.area < *area)
                });
            if better {
                best = Some((
                    layer_rank,
                    object_rank,
                    entry.area,
                    Hit {
                        layer: entry.layer as usize,
                        object: entry.object as usize,
                    },
                ));
            }
        }

        best.map(|(_, _, _, hit)| hit)
    }

    /// Sorting key for a hit: layer first, then object kind.
    ///
    /// Box selection uses it so the primary object is a copper pad rather than
    /// whichever layer happens to come first in the file.
    #[must_use]
    pub fn rank(&self, board: &Board, hit: Hit) -> (u8, u8) {
        let Some(layer) = board.layers.get(hit.layer) else {
            return (u8::MAX, u8::MAX);
        };
        let Some(object) = layer.objects.get(hit.object) else {
            return (u8::MAX, u8::MAX);
        };
        (layer_rank(layer.kind), object_rank(object.kind))
    }

    /// Every object under `point`, best first.
    ///
    /// Used by <kbd>Tab</kbd> to cycle through overlapping objects: a pad, the
    /// trace under it and the solder-mask opening all sit at one pixel. The
    /// order is the same as [`pick`](Self::pick), so the first entry is what a
    /// click selects.
    #[must_use]
    pub fn pick_all(
        &self,
        board: &Board,
        point: Point,
        tolerance: i64,
        visible: &[bool],
    ) -> Vec<Hit> {
        let x = point.x.get() as f64 / 1_000_000.0;
        let y = point.y.get() as f64 / 1_000_000.0;
        let pad = tolerance as f64 / 1_000_000.0;
        let envelope = AABB::from_corners([x - pad, y - pad], [x + pad, y + pad]);

        let mut hits: Vec<(u8, u8, f64, Hit)> = Vec::new();
        for entry in self.tree.locate_in_envelope_intersecting(envelope) {
            if !visible.get(entry.layer as usize).copied().unwrap_or(true) {
                continue;
            }
            let Some(layer) = board.layers.get(entry.layer as usize) else {
                continue;
            };
            let Some(object) = layer.objects.get(entry.object as usize) else {
                continue;
            };
            if !hits_object(layer, object, point, tolerance) {
                continue;
            }
            hits.push((
                layer_rank(layer.kind),
                object_rank(object.kind),
                entry.area,
                Hit {
                    layer: entry.layer as usize,
                    object: entry.object as usize,
                },
            ));
        }
        hits.sort_by(|a, b| {
            (a.0, a.1, a.2)
                .partial_cmp(&(b.0, b.1, b.2))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        hits.into_iter().map(|(_, _, _, hit)| hit).collect()
    }

    /// Nearest snap point within `tolerance`, for cursor snapping.
    ///
    /// Unlike [`pick`](Self::pick), this is not limited to the object under the
    /// cursor: a trace endpoint six pixels away is a target even when the
    /// pointer is over empty board. Every vertex and every edge of every nearby
    /// object is considered, and the closest wins. A vertex beats an edge at the
    /// same distance, and a flash beats a trace, so a pad centre is reachable
    /// inside a dense area.
    #[must_use]
    pub fn nearest_snap(
        &self,
        board: &Board,
        point: Point,
        tolerance: i64,
        visible: &[bool],
    ) -> Option<Snap> {
        let x = point.x.get() as f64 / 1_000_000.0;
        let y = point.y.get() as f64 / 1_000_000.0;
        let pad = tolerance as f64 / 1_000_000.0;
        let envelope = AABB::from_corners([x - pad, y - pad], [x + pad, y + pad]);
        let limit = i128::from(tolerance) * i128::from(tolerance);

        let mut best: Option<(i128, u8, u8, Snap)> = None;
        for entry in self.tree.locate_in_envelope_intersecting(envelope) {
            if !visible.get(entry.layer as usize).copied().unwrap_or(true) {
                continue;
            }
            let Some(layer) = board.layers.get(entry.layer as usize) else {
                continue;
            };
            let Some(object) = layer.objects.get(entry.object as usize) else {
                continue;
            };
            let rank = object_rank(object.kind);
            let points = layer.object_points(object);
            let mut consider = |candidate: Point, kind: SnapKind| {
                let distance = distance_squared(candidate, point);
                if distance > limit {
                    return;
                }
                let kind_rank = match kind {
                    SnapKind::Vertex => 0,
                    SnapKind::Edge => 1,
                };
                let better = best.as_ref().is_none_or(|(old, old_kind, old_rank, _)| {
                    distance < *old
                        || (distance == *old && (kind_rank, rank) < (*old_kind, *old_rank))
                });
                if better {
                    best = Some((
                        distance,
                        kind_rank,
                        rank,
                        Snap {
                            hit: Hit {
                                layer: entry.layer as usize,
                                object: entry.object as usize,
                            },
                            point: candidate,
                            kind,
                        },
                    ));
                }
            };
            for vertex in points {
                consider(*vertex, SnapKind::Vertex);
            }
            if object.kind != ObjectKind::Flash {
                for pair in points.windows(2) {
                    consider(nearest_on_segment(point, pair[0], pair[1]), SnapKind::Edge);
                }
                // A region ring is closed; traces and arcs are open polylines.
                if object.kind == ObjectKind::Region
                    && points.len() > 2
                    && let (Some(first), Some(last)) = (points.first(), points.last())
                {
                    consider(nearest_on_segment(point, *last, *first), SnapKind::Edge);
                }
            }
        }
        best.map(|(_, _, _, snap)| snap)
    }
}

/// Picking rank of a layer: copper first, mechanical last.
fn layer_rank(kind: LayerKind) -> u8 {
    match kind {
        LayerKind::Copper => 0,
        LayerKind::Drill => 1,
        LayerKind::Outline => 2,
        LayerKind::Silkscreen => 3,
        LayerKind::SolderMask => 4,
        LayerKind::Paste => 5,
        LayerKind::Mechanical | LayerKind::Other => 6,
    }
}

/// Picking rank of an object inside its layer: a pad beats the trace under it.
fn object_rank(kind: ObjectKind) -> u8 {
    match kind {
        ObjectKind::Flash => 0,
        ObjectKind::Region => 1,
        ObjectKind::Trace | ObjectKind::Arc => 2,
    }
}

fn hits_object(
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    point: Point,
    tolerance: i64,
) -> bool {
    let points = layer.object_points(object);
    if points.is_empty() {
        return false;
    }

    match object.kind {
        ObjectKind::Flash => flash_hits(layer, object, point, tolerance),
        ObjectKind::Trace | ObjectKind::Arc => {
            let max = object.width.get() / 2 + tolerance;
            points
                .windows(2)
                .any(|pair| distance_to_segment(point, pair[0], pair[1]) <= max)
                || (points.len() == 1 && distance(point, points[0]) <= max)
        }
        ObjectKind::Region => {
            point_in_polygon(point, points)
                || points
                    .windows(2)
                    .any(|pair| distance_to_segment(point, pair[0], pair[1]) <= tolerance)
        }
    }
}

fn flash_hits(
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    point: Point,
    tolerance: i64,
) -> bool {
    let Some(centre) = layer.object_points(object).first().copied() else {
        return false;
    };
    let (half_width, half_height) = layer.flash_extent(object.aperture);
    let dx = (point.x.get() - centre.x.get()).abs();
    let dy = (point.y.get() - centre.y.get()).abs();

    let Some(aperture) = layer.apertures.get(&object.aperture) else {
        return false;
    };
    match &aperture.shape {
        etcharion_model::ApertureShape::Circle { diameter }
        | etcharion_model::ApertureShape::Polygon { diameter, .. } => {
            let radius = diameter.get() / 2 + tolerance;
            dx * dx + dy * dy <= radius * radius
        }
        etcharion_model::ApertureShape::Outline { .. }
        | etcharion_model::ApertureShape::Macro { .. } => {
            let Some(rings) = aperture.shape.outline() else {
                return false;
            };
            rings.iter().any(|ring| {
                let absolute = ring
                    .iter()
                    .map(|offset| {
                        Point::new(
                            etcharion_model::Nm::new(centre.x.get() + offset.x.get()),
                            etcharion_model::Nm::new(centre.y.get() + offset.y.get()),
                        )
                    })
                    .collect::<Vec<_>>();
                point_in_polygon(point, &absolute)
                    || absolute
                        .windows(2)
                        .any(|pair| distance_to_segment(point, pair[0], pair[1]) <= tolerance)
            })
        }
        _ => dx <= half_width.get() + tolerance && dy <= half_height.get() + tolerance,
    }
}

fn distance(a: Point, b: Point) -> i64 {
    let dx = (a.x.get() - b.x.get()) as f64;
    let dy = (a.y.get() - b.y.get()) as f64;
    (dx.hypot(dy)) as i64
}

fn distance_squared(a: Point, b: Point) -> i128 {
    let dx = i128::from(a.x.get()) - i128::from(b.x.get());
    let dy = i128::from(a.y.get()) - i128::from(b.y.get());
    dx * dx + dy * dy
}

/// Closest point on the segment `a`–`b`, in world nanometres.
///
/// The result is rounded to the nanometre grid, which is the precision of the
/// model; snapping to a sub-nanometre point would only add noise.
fn nearest_on_segment(point: Point, a: Point, b: Point) -> Point {
    let ax = a.x.get() as f64;
    let ay = a.y.get() as f64;
    let dx = b.x.get() as f64 - ax;
    let dy = b.y.get() as f64 - ay;
    let length_squared = dx * dx + dy * dy;
    if length_squared <= f64::EPSILON {
        return a;
    }
    let px = point.x.get() as f64 - ax;
    let py = point.y.get() as f64 - ay;
    let t = ((px * dx + py * dy) / length_squared).clamp(0.0, 1.0);
    Point::new(
        Nm::new((ax + t * dx).round() as i64),
        Nm::new((ay + t * dy).round() as i64),
    )
}

fn distance_to_segment(point: Point, a: Point, b: Point) -> i64 {
    let px = point.x.get() as f64;
    let py = point.y.get() as f64;
    let ax = a.x.get() as f64;
    let ay = a.y.get() as f64;
    let bx = b.x.get() as f64;
    let by = b.y.get() as f64;

    let dx = bx - ax;
    let dy = by - ay;
    let length_squared = dx * dx + dy * dy;
    if length_squared <= f64::EPSILON {
        return ((px - ax).hypot(py - ay)) as i64;
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / length_squared).clamp(0.0, 1.0);
    let cx = ax + t * dx;
    let cy = ay + t * dy;
    ((px - cx).hypot(py - cy)) as i64
}

fn point_in_polygon(point: Point, ring: &[Point]) -> bool {
    let x = point.x.get() as f64;
    let y = point.y.get() as f64;
    let mut inside = false;
    let mut previous = ring[ring.len() - 1];
    for current in ring {
        let xi = current.x.get() as f64;
        let yi = current.y.get() as f64;
        let xj = previous.x.get() as f64;
        let yj = previous.y.get() as f64;
        let crosses = (yi > y) != (yj > y)
            && x < (xj - xi) * (y - yi) / (yj - yi).max(f64::MIN_POSITIVE) + xi;
        if crosses {
            inside = !inside;
        }
        previous = *current;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{ApertureShape, Layer, LayerKind, LayerSide, Nm, ObjectKind};

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    fn board_with(objects: impl FnOnce(&mut Layer)) -> Board {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        objects(&mut layer);
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn a_trace_is_picked_near_its_axis() {
        let board = board_with(|layer| {
            layer.add_object(
                ObjectKind::Trace,
                10,
                Nm::new(200_000),
                &[point(0, 0), point(10_000_000, 0)],
                &[],
            );
        });
        let index = PickIndex::build(&board);
        let visible = [true];

        assert!(
            index
                .pick(&board, point(5_000_000, 0), 10_000, &visible)
                .is_some()
        );
        assert!(
            index
                .pick(&board, point(5_000_000, 105_000), 10_000, &visible)
                .is_some()
        );
        assert!(
            index
                .pick(&board, point(5_000_000, 500_000), 10_000, &visible)
                .is_none()
        );
    }

    #[test]
    fn a_flash_is_picked_inside_its_aperture() {
        let board = board_with(|layer| {
            layer.apertures.insert(
                10,
                etcharion_model::Aperture {
                    code: 10,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(2_000_000),
                    },
                },
            );
            layer.add_object(
                ObjectKind::Flash,
                10,
                Nm::ZERO,
                &[point(5_000_000, 5_000_000)],
                &[],
            );
        });
        let index = PickIndex::build(&board);
        let visible = [true];

        assert!(
            index
                .pick(&board, point(5_500_000, 5_000_000), 0, &visible)
                .is_some()
        );
        assert!(
            index
                .pick(&board, point(8_000_000, 5_000_000), 0, &visible)
                .is_none()
        );
    }

    #[test]
    fn a_region_is_picked_inside_its_outline() {
        let board = board_with(|layer| {
            layer.add_object(
                ObjectKind::Region,
                0,
                Nm::ZERO,
                &[
                    point(0, 0),
                    point(10_000_000, 0),
                    point(10_000_000, 10_000_000),
                    point(0, 10_000_000),
                ],
                &[],
            );
        });
        let index = PickIndex::build(&board);
        let visible = [true];

        assert!(
            index
                .pick(&board, point(5_000_000, 5_000_000), 0, &visible)
                .is_some()
        );
        assert!(
            index
                .pick(&board, point(15_000_000, 5_000_000), 0, &visible)
                .is_none()
        );
    }

    #[test]
    fn hidden_layers_are_not_picked() {
        let board = board_with(|layer| {
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
        });
        let index = PickIndex::build(&board);
        assert_eq!(index.len(), 1);
        assert!(index.pick(&board, point(0, 0), 0, &[false]).is_none());
    }

    #[test]
    fn the_smallest_candidate_wins() {
        let board = board_with(|layer| {
            layer.apertures.insert(
                10,
                etcharion_model::Aperture {
                    code: 10,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(1_000_000),
                    },
                },
            );
            layer.add_object(
                ObjectKind::Region,
                0,
                Nm::ZERO,
                &[
                    point(0, 0),
                    point(10_000_000, 0),
                    point(10_000_000, 10_000_000),
                    point(0, 10_000_000),
                ],
                &[],
            );
            layer.add_object(
                ObjectKind::Flash,
                10,
                Nm::ZERO,
                &[point(5_000_000, 5_000_000)],
                &[],
            );
        });
        let index = PickIndex::build(&board);
        let hit = index
            .pick(&board, point(5_000_000, 5_000_000), 0, &[true])
            .unwrap();
        assert_eq!(hit.object, 1, "the small flash should win over the pour");
    }

    #[test]
    fn a_pad_wins_the_snap_over_a_nearby_trace() {
        use etcharion_model::{Aperture, ObjectKind};

        let board = board_with(|layer| {
            layer.apertures.insert(
                10,
                Aperture {
                    code: 10,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(2_000_000),
                    },
                },
            );
            layer.add_object(
                ObjectKind::Flash,
                10,
                Nm::ZERO,
                &[point(1_000_000, 1_000_000)],
                &[],
            );
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(100_000),
                &[point(0, 0), point(0, 2_000_000)],
                &[],
            );
        });
        let index = PickIndex::build(&board);
        let snap = index
            .nearest_snap(&board, point(1_050_000, 1_000_000), 300_000, &[true])
            .expect("snap");
        assert_eq!(
            board.layers[snap.hit.layer].objects[snap.hit.object].kind,
            ObjectKind::Flash
        );
        assert_eq!(snap.point, point(1_000_000, 1_000_000));
        assert_eq!(snap.kind, SnapKind::Vertex);
    }

    #[test]
    fn a_trace_axis_is_a_snap_target_away_from_its_ends() {
        let board = board_with(|layer| {
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(100_000),
                &[point(0, 0), point(10_000_000, 0)],
                &[],
            );
        });
        let index = PickIndex::build(&board);
        let snap = index
            .nearest_snap(&board, point(5_000_000, 300_000), 500_000, &[true])
            .expect("snap");
        assert_eq!(snap.point, point(5_000_000, 0));
        assert_eq!(snap.kind, SnapKind::Edge);
    }

    #[test]
    fn a_region_ring_snaps_on_its_closing_edge() {
        let board = board_with(|layer| {
            layer.add_object(
                ObjectKind::Region,
                0,
                Nm::ZERO,
                &[
                    point(0, 0),
                    point(10_000_000, 0),
                    point(10_000_000, 10_000_000),
                    point(0, 10_000_000),
                ],
                &[],
            );
        });
        let index = PickIndex::build(&board);
        let snap = index
            .nearest_snap(&board, point(5_000_000, 200_000), 500_000, &[true])
            .expect("snap");
        assert_eq!(snap.point, point(5_000_000, 0));
        assert_eq!(snap.kind, SnapKind::Edge);

        // The closing segment runs from the last vertex back to the first, so a
        // point near the left edge must find it rather than fall through.
        let snap = index
            .nearest_snap(&board, point(200_000, 5_000_000), 500_000, &[true])
            .expect("snap");
        assert_eq!(snap.point, point(0, 5_000_000));
    }

    #[test]
    fn cycling_lists_a_pad_then_the_trace_then_the_mask() {
        let board = {
            let aperture = etcharion_model::Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            };
            let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
            mask.apertures.insert(10, aperture.clone());
            mask.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
            let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
            copper.apertures.insert(10, aperture);
            copper.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(100_000),
                &[point(-2_000_000, 0), point(2_000_000, 0)],
                &[],
            );
            copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
            let mut board = Board::new();
            board.push(mask);
            board.push(copper);
            board
        };
        let index = PickIndex::build(&board);
        let hits = index.pick_all(&board, point(0, 0), 100_000, &[true, true]);
        assert_eq!(hits.len(), 3);
        assert_eq!(
            board.layers[hits[0].layer].objects[hits[0].object].kind,
            ObjectKind::Flash,
            "the copper pad is the first click"
        );
        assert_eq!(board.layers[hits[0].layer].kind, LayerKind::Copper);
        assert_eq!(
            board.layers[hits[1].layer].objects[hits[1].object].kind,
            ObjectKind::Trace
        );
        assert_eq!(board.layers[hits[2].layer].kind, LayerKind::SolderMask);
        assert_eq!(
            index.rank(&board, hits[0]),
            (0, 0),
            "the pad ranks above the mask opening"
        );
    }

    #[test]
    fn a_snap_ignores_hidden_layers() {
        let board = board_with(|layer| {
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
        });
        let index = PickIndex::build(&board);
        assert!(
            index
                .nearest_snap(&board, point(50_000, 0), 100_000, &[false])
                .is_none()
        );
    }

    #[test]
    fn copper_wins_over_the_mask_opening_above_it() {
        let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
        mask.apertures.insert(
            2,
            etcharion_model::Aperture {
                code: 2,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(2_200_000),
                },
            },
        );
        mask.add_object(
            ObjectKind::Flash,
            2,
            Nm::ZERO,
            &[point(5_000_000, 5_000_000)],
            &[],
        );
        let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            1,
            etcharion_model::Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(2_000_000),
                },
            },
        );
        copper.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[point(5_000_000, 5_000_000)],
            &[],
        );
        let mut board = Board::new();
        // Mask first, as a Gerber directory sorts it: the old tie-break let the
        // iteration order decide.
        board.push(mask);
        board.push(copper);

        let index = PickIndex::build(&board);
        let hit = index
            .pick(&board, point(5_000_000, 5_000_000), 100_000, &[true, true])
            .expect("hit");
        assert_eq!(board.layers[hit.layer].kind, LayerKind::Copper);
    }

    #[test]
    fn a_pad_on_a_trace_is_picked_first() {
        use etcharion_model::{Aperture, ObjectKind};

        let board = board_with(|layer| {
            layer.apertures.insert(
                10,
                Aperture {
                    code: 10,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(2_000_000),
                    },
                },
            );
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(100_000),
                &[point(-2_000_000, 0), point(2_000_000, 0)],
                &[],
            );
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
        });
        let index = PickIndex::build(&board);
        let hit = index
            .pick(&board, point(0, 0), 100_000, &[true])
            .expect("hit");
        assert_eq!(
            board.layers[hit.layer].objects[hit.object].kind,
            ObjectKind::Flash
        );
    }
}
