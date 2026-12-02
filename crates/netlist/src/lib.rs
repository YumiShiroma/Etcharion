//! Connectivity extraction.
//!
//! Copper becomes nets by geometric contact: two objects on the same layer join
//! when their outlines touch, and a plated drill joins whatever copper it lands
//! in across layers. That is the same rule the reference extractor uses, without
//! believing the imported net names — which is the point, because the imported
//! names are exactly what a fabricator wants checked.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod ipc356;
pub mod spans;
pub mod testpoints;

pub use ipc356::{Comparison, Record, compare, parse as parse_ipc356, write as write_ipc356};

use std::collections::BTreeMap;

use etcharion_model::{Board, LayerKind, NetSource, Nm, ObjectKind, Plating, Point};
use rstar::{AABB, RTree, RTreeObject};

/// One extracted net.
#[derive(Clone, Debug, PartialEq)]
pub struct Net {
    /// Sequential identifier, assigned by size then position for determinism.
    pub id: u32,
    /// Objects in the net, as `(layer, object)`.
    pub objects: Vec<(usize, usize)>,
}

/// The extracted connectivity.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Netlist {
    /// Where the numbers came from.
    ///
    /// [`extract`] always answers [`NetSource::Extracted`]. An importer that
    /// reads nets from a file sets [`NetSource::Imported`] before handing the
    /// map to a rule engine, because then two touching names are a short the
    /// artwork can be held to, not a guess about the extractor's junctions.
    pub source: NetSource,
    /// Nets, largest first.
    pub nets: Vec<Net>,
}

impl Netlist {
    /// Net index of an object, if it belongs to one.
    #[must_use]
    pub fn net_of(&self, layer: usize, object: usize) -> Option<u32> {
        self.nets
            .iter()
            .find(|net| net.objects.contains(&(layer, object)))
            .map(|net| net.id)
    }

    /// Object to net id, for rules that need to compare connectivity.
    #[must_use]
    pub fn net_map(&self) -> BTreeMap<(usize, usize), u32> {
        let mut map = BTreeMap::new();
        for net in &self.nets {
            for object in &net.objects {
                map.insert(*object, net.id);
            }
        }
        map
    }

    /// Number of objects that ended up in a net.
    #[must_use]
    pub fn connected_objects(&self) -> usize {
        self.nets.iter().map(|net| net.objects.len()).sum()
    }
}

/// An entry tagged with its position, for the drill join.
struct Indexed {
    envelope: AABB<[f64; 2]>,
    index: usize,
}

impl RTreeObject for Indexed {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

/// One segment, tagged with its object, for the contact index.
struct Segment {
    envelope: AABB<[f64; 2]>,
    /// Position in the layer's candidate list, which is what the union indexes.
    slot: usize,
    a: Point,
    b: Point,
}

impl RTreeObject for Segment {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

struct Candidate {
    envelope: AABB<[f64; 2]>,
    object: u32,
}

impl RTreeObject for Candidate {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

/// Extracts nets from a board.
#[must_use]
pub fn extract(board: &Board) -> Netlist {
    let mut entries: Vec<(usize, usize)> = Vec::new();
    let mut parent: Vec<usize> = Vec::new();

    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        let candidates = candidates_on(layer);
        if candidates.len() < 2 {
            for candidate in &candidates {
                entries.push((layer_index, candidate.object as usize));
                parent.push(parent.len());
            }
            continue;
        }

        let base = entries.len();
        for candidate in &candidates {
            entries.push((layer_index, candidate.object as usize));
            parent.push(entries.len() - 1);
        }
        join_touching(layer, &candidates, base, &mut parent);
        join_contained(layer, &candidates, base, &mut parent);
    }

    join_drills(board, &entries, &mut parent);
    group_nets(entries, &mut parent)
}

/// The copper objects of one layer that can carry connectivity.
fn candidates_on(layer: &etcharion_model::Layer) -> Vec<Candidate> {
    let mut candidates = Vec::new();
    for (object_index, object) in layer.objects.iter().enumerate() {
        if !matches!(
            object.kind,
            ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Region | ObjectKind::Flash
        ) {
            continue;
        }
        let Some(bounds) = layer.object_bounds_geometry(object) else {
            continue;
        };
        candidates.push(Candidate {
            envelope: AABB::from_corners(
                [bounds.min().x.to_mm(), bounds.min().y.to_mm()],
                [bounds.max().x.to_mm(), bounds.max().y.to_mm()],
            ),
            object: object_index as u32,
        });
    }
    candidates
}

/// Joins candidates whose outlines touch, through one segment index per layer.
///
/// The pairwise sweep this replaces was O(vertices * vertices) and could not
/// finish the board-D board. The slot is the candidate position: object indices
/// skip anything that is not a candidate, and the union arrays are sized by
/// candidates.
fn join_touching(
    layer: &etcharion_model::Layer,
    candidates: &[Candidate],
    base: usize,
    parent: &mut [usize],
) {
    let mut segments = Vec::new();
    for (slot, candidate) in candidates.iter().enumerate() {
        let object = &layer.objects[candidate.object as usize];
        for ring in rings(layer, object) {
            for pair in ring.windows(2) {
                segments.push(Segment {
                    envelope: AABB::from_corners(
                        [
                            Nm::new(pair[0].x.get().min(pair[1].x.get())).to_mm(),
                            Nm::new(pair[0].y.get().min(pair[1].y.get())).to_mm(),
                        ],
                        [
                            Nm::new(pair[0].x.get().max(pair[1].x.get())).to_mm(),
                            Nm::new(pair[0].y.get().max(pair[1].y.get())).to_mm(),
                        ],
                    ),
                    slot,
                    a: pair[0],
                    b: pair[1],
                });
            }
        }
    }
    let tree = RTree::bulk_load(segments);

    for segment in tree.iter() {
        for other in tree.locate_in_envelope_intersecting(segment.envelope) {
            if other.slot == segment.slot {
                continue;
            }
            if segment_distance(segment.a, segment.b, other.a, other.b) == 0 {
                union(parent, base + segment.slot, base + other.slot);
            }
        }
    }
}

/// Joins a trace that lies wholly inside a pour.
///
/// Such a trace has no boundary contact at all, so containment is a separate
/// question from contact. It needs its own index: querying the segment tree
/// would miss a pour whose boundary is far from the object.
fn join_contained(
    layer: &etcharion_model::Layer,
    candidates: &[Candidate],
    base: usize,
    parent: &mut [usize],
) {
    let regions = candidates
        .iter()
        .enumerate()
        .filter(|(_, candidate)| {
            layer.objects[candidate.object as usize].kind == ObjectKind::Region
        })
        .map(|(slot, candidate)| Indexed {
            envelope: candidate.envelope,
            index: slot,
        })
        .collect::<Vec<_>>();

    if regions.is_empty() {
        return;
    }
    let region_tree = RTree::bulk_load(regions);
    for (slot, candidate) in candidates.iter().enumerate() {
        let object = &layer.objects[candidate.object as usize];
        if object.kind == ObjectKind::Region {
            continue;
        }
        let Some(own) = rings(layer, object).into_iter().next() else {
            continue;
        };
        let Some(mid) = midpoint(&own) else {
            continue;
        };
        for other in region_tree.locate_in_envelope_intersecting(candidate.envelope) {
            let neighbour = &layer.objects[other.index];
            let Some(outer) = rings(layer, neighbour).into_iter().next() else {
                continue;
            };
            if point_in_polygon(mid, &outer) {
                union(parent, base + slot, base + other.index);
                break;
            }
        }
    }
}

/// Groups the union roots into nets, largest first, numbered by that order.
fn group_nets(entries: Vec<(usize, usize)>, parent: &mut [usize]) -> Netlist {
    let mut groups: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    for (index, entry) in entries.iter().enumerate() {
        let root = find(parent, index);
        groups.entry(root).or_default().push(*entry);
    }

    let mut nets: Vec<Net> = groups
        .into_values()
        .filter(|objects| objects.len() > 1)
        .map(|mut objects| {
            objects.sort_unstable();
            Net { id: 0, objects }
        })
        .collect();

    nets.sort_by(|left, right| {
        right
            .objects
            .len()
            .cmp(&left.objects.len())
            .then_with(|| left.objects.cmp(&right.objects))
    });
    for (index, net) in nets.iter_mut().enumerate() {
        net.id = index as u32;
    }

    Netlist {
        source: NetSource::Extracted,
        nets,
    }
}

/// Every copper object the connectivity set can use, as `(layer, object)`.
fn copper_entries(board: &Board) -> Vec<(usize, usize)> {
    let mut entries = Vec::new();
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        for candidate in candidates_on(layer) {
            entries.push((layer_index, candidate.object as usize));
        }
    }
    entries
}

/// The copper index a drill is queried against.
///
/// The index keeps the drill join linear: a scan over every object per hole was
/// quadratic and took 141 s on the board-A board. Both the connectivity pass and
/// the span report build the same index, so neither can disagree about which
/// copper a hit reaches.
fn landing_index(board: &Board, entries: &[(usize, usize)]) -> RTree<Indexed> {
    let mut copper_index = Vec::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        let Some(copper) = board.layers.get(entry.0) else {
            continue;
        };
        let Some(copper_object) = copper.objects.get(entry.1) else {
            continue;
        };
        let Some(bounds) = copper.object_bounds_geometry(copper_object) else {
            continue;
        };
        copper_index.push((
            AABB::from_corners(
                [bounds.min().x.to_mm(), bounds.min().y.to_mm()],
                [bounds.max().x.to_mm(), bounds.max().y.to_mm()],
            ),
            index,
        ));
    }
    RTree::bulk_load(
        copper_index
            .into_iter()
            .map(|(envelope, index)| Indexed { envelope, index })
            .collect::<Vec<_>>(),
    )
}

/// The candidate slots one drill hit lands in.
///
/// The bounding box is the cheap reject; the shape decides. A bent trace's box
/// or a pour's cutout would otherwise report a connection the copper does not
/// have. The slots index `entries`, so both the union and the report read the
/// same answer.
fn landing_slots(
    board: &Board,
    tree: &RTree<Indexed>,
    entries: &[(usize, usize)],
    hit: Point,
) -> Vec<usize> {
    let point = [hit.x.to_mm(), hit.y.to_mm()];
    let mut slots = Vec::new();
    for candidate in tree.locate_in_envelope_intersecting(AABB::from_point(point)) {
        let entry = entries[candidate.index];
        let Some(copper) = board.layers.get(entry.0) else {
            continue;
        };
        let Some(copper_object) = copper.objects.get(entry.1) else {
            continue;
        };
        let Some(bounds) = copper.object_bounds_geometry(copper_object) else {
            continue;
        };
        if !bounds.contains(hit) || !hole_lands_in(copper, copper_object, hit) {
            continue;
        }
        if !slots.contains(&candidate.index) {
            slots.push(candidate.index);
        }
    }
    slots
}

/// Joins copper through plated drill hits, across layers.
fn join_drills(board: &Board, entries: &[(usize, usize)], parent: &mut [usize]) {
    let copper_tree = landing_index(board, entries);

    for layer in &board.layers {
        if layer.kind() != LayerKind::Drill {
            continue;
        }
        for object in &layer.objects {
            // A non-plated hole is bare laminate: copper on both sides does not
            // meet through it. Unknown plating keeps joining, because that is
            // what a shop that omitted the attribute means.
            let plated = layer
                .drill_tools
                .get(&object.aperture)
                .is_none_or(|tool| tool.plating != Plating::NonPlated);
            if !plated {
                continue;
            }
            let Some(hit) = layer.object_points(object).first().copied() else {
                continue;
            };
            let mut joined: Option<usize> = None;
            for slot in landing_slots(board, &copper_tree, entries, hit) {
                if let Some(first) = joined {
                    union(parent, first, slot);
                } else {
                    joined = Some(slot);
                }
            }
        }
    }
}

fn find(parent: &mut [usize], mut index: usize) -> usize {
    while parent[index] != index {
        parent[index] = parent[parent[index]];
        index = parent[index];
    }
    index
}

fn union(parent: &mut [usize], left: usize, right: usize) {
    let left_root = find(parent, left);
    let right_root = find(parent, right);
    if left_root != right_root {
        parent[right_root] = left_root;
    }
}

fn midpoint(ring: &[Point]) -> Option<Point> {
    if ring.is_empty() {
        return None;
    }
    let count = ring.len() as i64;
    let x: i64 = ring.iter().map(|point| point.x.get()).sum();
    let y: i64 = ring.iter().map(|point| point.y.get()).sum();
    Some(Point::new(Nm::new(x / count), Nm::new(y / count)))
}

fn point_in_polygon(point: Point, ring: &[Point]) -> bool {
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

/// Whether a drill hit really lands in copper, not merely inside its box.
///
/// A bounding box says yes for a hole in the corner of a bent trace or inside a
/// pour cutout, and joining there invents a connection that the copper does not
/// have.
fn hole_lands_in(
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    hit: Point,
) -> bool {
    match object.kind {
        ObjectKind::Region => {
            let Some(outer) = rings(layer, object).into_iter().next() else {
                return false;
            };
            point_in_polygon(hit, &outer)
                && !layer
                    .object_holes(object)
                    .any(|hole| point_in_polygon(hit, hole))
        }
        ObjectKind::Flash => rings(layer, object)
            .iter()
            .any(|ring| point_in_polygon(hit, ring)),
        ObjectKind::Trace | ObjectKind::Arc => {
            let points = layer.object_points(object);
            let half = object.width.get() / 2;
            match points.len() {
                0 => false,
                1 => point_segment(hit, points[0], points[0]) <= half,
                _ => points
                    .windows(2)
                    .any(|pair| point_segment(hit, pair[0], pair[1]) <= half),
            }
        }
        _ => false,
    }
}

fn rings(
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

fn point_segment(point: Point, start: Point, end: Point) -> i64 {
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

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, Layer, LayerSide};

    fn point(x: f64, y: f64) -> Point {
        Point::new(Nm::new((x * 1e6) as i64), Nm::new((y * 1e6) as i64))
    }

    #[test]
    fn touching_traces_form_one_net() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, 0.0), point(5.0, 0.0)],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(5.0, 0.0), point(5.0, 5.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        let netlist = extract(&board);
        assert_eq!(netlist.source, NetSource::Extracted);
        assert_eq!(netlist.nets.len(), 1);
        assert_eq!(netlist.nets[0].objects.len(), 2);
    }

    #[test]
    fn separated_traces_stay_apart() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, 0.0), point(1.0, 0.0)],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(3.0, 0.0), point(4.0, 0.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        assert!(extract(&board).nets.is_empty());
    }

    #[test]
    fn a_drill_joins_layers() {
        let mut top = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        top.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(2_000_000),
                },
            },
        );
        top.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);

        let mut bottom = Layer::new("B.CU", LayerKind::Copper, LayerSide::Bottom);
        bottom.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(2_000_000),
                },
            },
        );
        bottom.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);

        let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(500_000),
                },
            },
        );
        drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);

        let mut board = Board::new();
        board.push(top);
        board.push(bottom);
        board.push(drill);

        let netlist = extract(&board);
        assert_eq!(netlist.nets.len(), 1);
        assert_eq!(netlist.nets[0].objects.len(), 2);
    }
}

#[cfg(test)]
mod connectivity_tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, DrillTool, HoleKind, LayerSide};

    fn copper(name: &str, side: LayerSide) -> etcharion_model::Layer {
        etcharion_model::Layer::new(name, LayerKind::Copper, side)
    }

    fn drill(plating: Plating) -> etcharion_model::Layer {
        let mut layer = etcharion_model::Layer::new("drill", LayerKind::Drill, LayerSide::None);
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(300_000),
                },
            },
        );
        layer.drill_tools.insert(
            1,
            DrillTool {
                plating,
                kind: etcharion_model::DrillKind::Drill,
                hole: HoleKind::Via,
            },
        );
        layer
    }

    fn trace() -> [Point; 2] {
        [
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(10_000_000), Nm::new(0)),
        ]
    }

    #[test]
    fn a_skipped_object_does_not_shift_the_net_indices() {
        let mut layer = copper("F.Cu", LayerSide::Top);
        // A polygon is not part of the connectivity candidate set; before the
        // fix its index shifted every union and the board-A board panicked.
        layer.add_object(
            ObjectKind::Polygon,
            0,
            Nm::new(100_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::ZERO),
                Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
            ],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(5_000_000), Nm::ZERO),
            ],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(5_000_000), Nm::ZERO),
                Point::new(Nm::new(9_000_000), Nm::ZERO),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let nets = extract(&board);
        assert_eq!(nets.nets.len(), 1, "the two traces meet");
        assert_eq!(nets.nets[0].objects.len(), 2);
    }

    #[test]
    fn a_plated_hole_joins_copper_across_layers() {
        let mut top = copper("F.Cu", LayerSide::Top);
        top.add_object(ObjectKind::Trace, 0, Nm::new(200_000), &trace(), &[]);
        let mut bottom = copper("B.Cu", LayerSide::Bottom);
        bottom.add_object(ObjectKind::Trace, 0, Nm::new(200_000), &trace(), &[]);
        let mut holes = drill(Plating::Plated);
        holes.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(Nm::new(5_000_000), Nm::ZERO)],
            &[],
        );
        let mut board = Board::new();
        board.push(top);
        board.push(bottom);
        board.push(holes);

        let nets = extract(&board);
        assert_eq!(nets.nets.len(), 1, "one net through the barrel");
        assert_eq!(nets.nets[0].objects.len(), 2);
    }

    #[test]
    fn a_non_plated_hole_does_not_join_anything() {
        let mut top = copper("F.Cu", LayerSide::Top);
        top.add_object(ObjectKind::Trace, 0, Nm::new(200_000), &trace(), &[]);
        let mut bottom = copper("B.Cu", LayerSide::Bottom);
        bottom.add_object(ObjectKind::Trace, 0, Nm::new(200_000), &trace(), &[]);
        let mut holes = drill(Plating::NonPlated);
        holes.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(Nm::new(5_000_000), Nm::ZERO)],
            &[],
        );
        let mut board = Board::new();
        board.push(top);
        board.push(bottom);
        board.push(holes);

        let nets = extract(&board);
        assert!(nets.nets.is_empty(), "bare laminate is not a connection");
    }

    #[test]
    fn a_hole_in_the_corner_of_a_bent_trace_is_not_copper() {
        let mut top = copper("F.Cu", LayerSide::Top);
        top.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(10_000_000), Nm::new(0)),
                Point::new(Nm::new(10_000_000), Nm::new(10_000_000)),
            ],
            &[],
        );
        let mut bottom = copper("B.Cu", LayerSide::Bottom);
        bottom.add_object(ObjectKind::Trace, 0, Nm::new(200_000), &trace(), &[]);
        let mut holes = drill(Plating::Plated);
        // Inside the bent trace's bounding box, far from its copper.
        holes.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(Nm::new(2_000_000), Nm::new(2_000_000))],
            &[],
        );
        let mut board = Board::new();
        board.push(top);
        board.push(bottom);
        board.push(holes);

        let nets = extract(&board);
        assert!(nets.nets.is_empty(), "the box is not the copper");
    }
}
