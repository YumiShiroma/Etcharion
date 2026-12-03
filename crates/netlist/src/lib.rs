//! Connectivity extraction.
//!
//! Copper becomes nets by geometric contact, and a plated drill joins whatever
//! copper it lands in across layers. That is the same rule the reference
//! extractor uses, without believing the imported net names — which is the
//! point, because they are exactly what a fabricator wants checked.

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

/// One candidate's grown box, tagged with its slot in the layer list.
struct Query {
    envelope: AABB<[f64; 2]>,
    slot: usize,
}

impl RTreeObject for Query {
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

/// Gap below which two copper outlines are one conductor, in nm.
/// Gerber writes four decimals of a millimetre, so a trace drawn to a pad edge
/// can land a fraction of a micrometre short once the aperture and the
/// coordinates are converted to integer nanometres. Connectivity and DFM both
/// read this value: a pair closer than it is one conductor everywhere, not a
/// short in one answer and two nets in another. It is far below any
/// manufacturing spacing, so it cannot hide a real gap.
pub const CONNECTIVITY_TOLERANCE_NM: i64 = 2_000;

/// Extracts nets from a board.
#[must_use]
pub fn extract(board: &Board) -> Netlist {
    let mut entries: Vec<(usize, usize)> = Vec::new();
    let mut parent: Vec<usize> = Vec::new();

    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        for group in groups_on_layer(layer) {
            let base = entries.len();
            for object in &group {
                entries.push((layer_index, *object));
                parent.push(entries.len() - 1);
            }
            for member in 1..group.len() {
                union(&mut parent, base, base + member);
            }
        }
    }

    let landings = Landings::new(board);
    join_drills(&landings, &mut parent);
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

/// One layer's copper grouped by physical contact, including single objects.
///
/// Each object is indexed once, by its bounds grown by the tolerance. The
/// candidate query returns the pairs whose boxes can meet; the outline test
/// decides. The former per-vertex index built 64 segments per circular flash,
/// which is millions of entries on a dense board.
#[must_use]
pub fn groups_on_layer(layer: &etcharion_model::Layer) -> Vec<Vec<usize>> {
    let candidates = candidates_on(layer);
    if candidates.is_empty() {
        return Vec::new();
    }
    let margin = Nm::new(CONNECTIVITY_TOLERANCE_NM).to_mm();
    let query = candidates
        .iter()
        .enumerate()
        .map(|(slot, candidate)| Query {
            envelope: grown(candidate.envelope, margin),
            slot,
        })
        .collect::<Vec<_>>();
    let tree = RTree::bulk_load(query);
    let mut parent: Vec<usize> = (0..candidates.len()).collect();

    for (slot, candidate) in candidates.iter().enumerate() {
        let Some(left) = layer.objects.get(candidate.object as usize) else {
            continue;
        };
        for other in tree.locate_in_envelope_intersecting(grown(candidate.envelope, margin)) {
            if other.slot <= slot {
                continue;
            }
            let Some(right) = candidates
                .get(other.slot)
                .and_then(|candidate| layer.objects.get(candidate.object as usize))
            else {
                continue;
            };
            if objects_touch(layer, left, right) {
                union(&mut parent, slot, other.slot);
            }
        }
    }

    let mut slots: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for slot in 0..candidates.len() {
        slots.entry(find(&mut parent, slot)).or_default().push(slot);
    }
    slots
        .into_values()
        .map(|members| {
            members
                .into_iter()
                .map(|slot| candidates[slot].object as usize)
                .collect()
        })
        .collect()
}
/// A box grown by `margin`, in millimetres.
fn grown(envelope: AABB<[f64; 2]>, margin: f64) -> AABB<[f64; 2]> {
    AABB::from_corners(
        [envelope.lower()[0] - margin, envelope.lower()[1] - margin],
        [envelope.upper()[0] + margin, envelope.upper()[1] + margin],
    )
}

/// Whether the copper of two objects is one conductor.
///
/// A closed ring contains its inside unless it is a hole; an open trace is
/// stroked by half its width. Outlines within the tolerance meet.
fn objects_touch(
    layer: &etcharion_model::Layer,
    left: &etcharion_model::GraphicObject,
    right: &etcharion_model::GraphicObject,
) -> bool {
    let left_rings = rings(layer, left);
    let right_rings = rings(layer, right);
    if left_rings.is_empty() || right_rings.is_empty() {
        return false;
    }
    if is_closed(left.kind) && inside_copper(layer, left, &left_rings[0], &right_rings) {
        return true;
    }
    if is_closed(right.kind) && inside_copper(layer, right, &right_rings[0], &left_rings) {
        return true;
    }
    let reach = left.width.get() / 2 + right.width.get() / 2;
    let allowed = CONNECTIVITY_TOLERANCE_NM.saturating_add(reach);
    for left_ring in &left_rings {
        for right_ring in &right_rings {
            if let Some(distance) = outline_distance(
                left_ring,
                is_closed(left.kind),
                right_ring,
                is_closed(right.kind),
            ) && distance <= allowed
            {
                return true;
            }
        }
    }
    false
}

/// Whether every point of `contained` lies in the copper of `container`.
fn inside_copper(
    layer: &etcharion_model::Layer,
    container: &etcharion_model::GraphicObject,
    outer: &[Point],
    contained: &[Vec<Point>],
) -> bool {
    if outer.len() < 3
        || contained
            .iter()
            .any(|ring| ring.iter().any(|point| !point_in_polygon(*point, outer)))
    {
        return false;
    }
    let rings = rings(layer, container);
    layer
        .object_holes(container)
        .chain(rings.iter().skip(1).map(Vec::as_slice))
        .all(|hole| {
            !contained
                .iter()
                .all(|ring| ring.iter().all(|point| point_in_polygon(*point, hole)))
        })
}

/// Closed outlines: a region and a flash have an inside, a trace and an arc do
/// not.
fn is_closed(kind: ObjectKind) -> bool {
    matches!(kind, ObjectKind::Region | ObjectKind::Flash)
}

/// Smallest distance between two rings, in nanometres.
fn outline_distance(
    left: &[Point],
    left_closed: bool,
    right: &[Point],
    right_closed: bool,
) -> Option<i64> {
    let left = ring_segments(left, left_closed);
    let right = ring_segments(right, right_closed);
    if left.is_empty() || right.is_empty() {
        return None;
    }
    let mut best = i64::MAX;
    for (a, b) in &left {
        for (c, d) in &right {
            best = best.min(segment_distance(*a, *b, *c, *d));
            if best == 0 {
                return Some(0);
            }
        }
    }
    Some(best)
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

/// The copper index a drill is queried against.
///
/// The index keeps the drill join linear: a scan over every object per hole was
/// quadratic and took 141 s on the board-A board. Both the connectivity pass and
/// the span report read this one type, so neither can disagree about which
/// copper a hit reaches.
pub struct Landings<'a> {
    board: &'a Board,
    entries: Vec<(usize, usize)>,
    tree: RTree<Indexed>,
}

impl<'a> Landings<'a> {
    /// Indexes every copper object of a board.
    #[must_use]
    pub fn new(board: &'a Board) -> Self {
        let mut entries = Vec::new();
        for (layer_index, layer) in board.layers.iter().enumerate() {
            if layer.kind() != LayerKind::Copper {
                continue;
            }
            for candidate in candidates_on(layer) {
                entries.push((layer_index, candidate.object as usize));
            }
        }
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
            copper_index.push(Indexed {
                envelope: AABB::from_corners(
                    [bounds.min().x.to_mm(), bounds.min().y.to_mm()],
                    [bounds.max().x.to_mm(), bounds.max().y.to_mm()],
                ),
                index,
            });
        }
        Self {
            board,
            entries,
            tree: RTree::bulk_load(copper_index),
        }
    }

    /// The copper layer indices a hit reaches.
    #[must_use]
    pub fn layers_at(&self, hit: Point) -> Vec<usize> {
        let mut layers = self
            .slots_at(hit)
            .into_iter()
            .filter_map(|slot| self.entries.get(slot).map(|entry| entry.0))
            .collect::<Vec<_>>();
        layers.sort_unstable();
        layers.dedup();
        layers
    }

    /// The copper layer indices every part of a hole reaches.
    ///
    /// A slot is a routed path, not a stab: its span is the union of what each
    /// sampled point lands in, so a slot that only meets copper at its far end
    /// still lands there.
    #[must_use]
    pub fn layers_for(
        &self,
        layer: &etcharion_model::Layer,
        object: &etcharion_model::GraphicObject,
    ) -> Vec<usize> {
        let mut layers = self
            .slots_for(layer, object)
            .into_iter()
            .filter_map(|slot| self.entries.get(slot).map(|entry| entry.0))
            .collect::<Vec<_>>();
        layers.sort_unstable();
        layers.dedup();
        layers
    }

    /// The candidate slots every part of a hole lands in.
    fn slots_for(
        &self,
        layer: &etcharion_model::Layer,
        object: &etcharion_model::GraphicObject,
    ) -> Vec<usize> {
        let mut slots = Vec::new();
        for hit in layer.object_points(object) {
            for slot in self.slots_at(*hit) {
                if !slots.contains(&slot) {
                    slots.push(slot);
                }
            }
        }
        slots
    }

    /// The candidate slots one drill hit lands in.
    ///
    /// The bounding box is the cheap reject; the shape decides. A bent trace's
    /// box or a pour's cutout would otherwise report a connection the copper
    /// does not have.
    fn slots_at(&self, hit: Point) -> Vec<usize> {
        let point = [hit.x.to_mm(), hit.y.to_mm()];
        let mut slots = Vec::new();
        for candidate in self
            .tree
            .locate_in_envelope_intersecting(AABB::from_point(point))
        {
            let Some(&entry) = self.entries.get(candidate.index) else {
                continue;
            };
            let Some(copper) = self.board.layers.get(entry.0) else {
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
}

/// Joins copper through plated drill hits, across layers.
fn join_drills(landings: &Landings<'_>, parent: &mut [usize]) {
    for layer in &landings.board.layers {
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
            if layer.object_points(object).is_empty() {
                continue;
            }
            let mut joined: Option<usize> = None;
            for slot in landings.slots_for(layer, object) {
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
    fn traces_one_micrometre_apart_are_one_conductor() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::ZERO,
            &[point(0.0, 0.0), point(1.0, 0.0)],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::ZERO,
            &[point(1.001, 0.0), point(2.0, 0.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        let netlist = extract(&board);
        assert_eq!(netlist.nets.len(), 1, "the 2 µm allowance joins the pair");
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
    fn a_slot_joins_copper_that_it_reaches_only_at_its_far_end() {
        let far = [
            Point::new(Nm::new(5_000_000), Nm::ZERO),
            Point::new(Nm::new(6_000_000), Nm::ZERO),
        ];
        let mut top = copper("F.Cu", LayerSide::Top);
        top.add_object(ObjectKind::Trace, 0, Nm::new(200_000), &far, &[]);
        let mut bottom = copper("B.Cu", LayerSide::Bottom);
        bottom.add_object(ObjectKind::Trace, 0, Nm::new(200_000), &far, &[]);
        let mut holes = drill(Plating::Plated);
        holes.add_object(
            ObjectKind::Trace,
            1,
            Nm::ZERO,
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(5_000_000), Nm::ZERO),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(top);
        board.push(bottom);
        board.push(holes);

        let nets = extract(&board);
        assert_eq!(nets.nets.len(), 1, "the far end lands in both traces");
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
