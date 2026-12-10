//! Connectivity extraction.
//!
//! Copper becomes nets by geometric contact, and a plated drill joins whatever
//! copper it lands in across layers. That is the same rule the reference
//! extractor uses, without believing the imported net names — which is the
//! point, because they are exactly what a fabricator wants checked.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod contact;
pub mod ipc356;
pub mod spans;
pub mod testpoints;

pub use ipc356::{Comparison, Record, compare, parse as parse_ipc356, write as write_ipc356};

use std::collections::BTreeMap;

use etcharion_model::{Board, LayerKind, NetSource, Nm, ObjectKind, Plating, Point};
use rstar::{AABB, RTree, RTreeObject};

use contact::{Shape, objects_touch, point_in_polygon, point_segment, rings};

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
    // Where each object sits in `entries`. The groups arrive in group order,
    // not file order, so a drill that names an object has to be translated
    // before it can union anything.
    let mut positions: Vec<Vec<usize>> = board
        .layers
        .iter()
        .map(|layer| vec![usize::MAX; layer.objects.len()])
        .collect();

    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        for group in groups_on_layer(layer) {
            let base = entries.len();
            for object in &group {
                if let Some(slot) = positions[layer_index].get_mut(*object) {
                    *slot = entries.len();
                }
                entries.push((layer_index, *object));
                parent.push(entries.len() - 1);
            }
            for member in 1..group.len() {
                union(&mut parent, base, base + member);
            }
        }
    }

    let landings = Landings::new(board);
    join_drills(&landings, &positions, &mut parent);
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
    // Each outline is prepared once: rings, boxes and segments used to be
    // rebuilt for every candidate pair, which dominated the pass on a dense
    // board.
    let shapes: Vec<Shape> = candidates
        .iter()
        .map(|candidate| {
            layer
                .objects
                .get(candidate.object as usize)
                .map(|object| Shape::of(layer, object))
                .unwrap_or_default()
        })
        .collect();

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
            if objects_touch(layer, left, right, &shapes[slot], &shapes[other.slot]) {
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

    /// The copper objects `(layer, object)` every part of a hole lands in.
    #[must_use]
    pub fn objects_for(
        &self,
        layer: &etcharion_model::Layer,
        object: &etcharion_model::GraphicObject,
    ) -> Vec<(usize, usize)> {
        self.slots_for(layer, object)
            .into_iter()
            .filter_map(|slot| self.entries.get(slot).copied())
            .collect()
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
fn join_drills(landings: &Landings<'_>, positions: &[Vec<usize>], parent: &mut [usize]) {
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
            for (layer_index, object_index) in landings.objects_for(layer, object) {
                let position = positions
                    .get(layer_index)
                    .and_then(|layer_positions| layer_positions.get(object_index))
                    .copied()
                    .unwrap_or(usize::MAX);
                if position == usize::MAX {
                    continue;
                }
                if let Some(first) = joined {
                    union(parent, first, position);
                } else {
                    joined = Some(position);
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

/// Whether a drill hit really lands in copper, not merely inside its box.
///
/// A bounding box says yes for a hole in the corner of a bent trace or inside a
/// pour cutout, and joining there invents a connection that the copper does not
/// have.
pub(crate) fn hole_lands_in(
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

    fn point(x: f64, y: f64) -> Point {
        Point::new(Nm::new((x * 1e6) as i64), Nm::new((y * 1e6) as i64))
    }

    #[test]
    fn a_trace_ending_in_a_pad_is_one_net() {
        let mut layer = copper("F.Cu", LayerSide::Top);
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(600_000),
                },
            },
        );
        layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(5.0, 0.0)], &[]);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, 0.0), point(5.0, 0.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        let netlist = extract(&board);
        assert_eq!(netlist.nets.len(), 1, "a trace ends at the pad centre");
        assert_eq!(netlist.nets[0].objects.len(), 2);
    }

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
    fn a_drill_joins_the_object_it_actually_lands_in() {
        let mut top = copper("F.Cu", LayerSide::Top);
        // Two traces meeting at x = 5 are one group, and file order puts an
        // unrelated trace between them: the group list is not file order.
        top.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, 0.0), point(5.0, 0.0)],
            &[],
        );
        top.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, 10.0), point(1.0, 10.0)],
            &[],
        );
        top.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(5.0, 0.0), point(9.0, 0.0)],
            &[],
        );
        let mut bottom = copper("B.Cu", LayerSide::Bottom);
        bottom.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, 0.0), point(9.0, 0.0)],
            &[],
        );
        let mut holes = drill(Plating::Plated);
        // Lands in the second top trace and in the bottom one, not in the
        // isolated trace above them.
        holes.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(7.0, 0.0)], &[]);
        let mut board = Board::new();
        board.push(top);
        board.push(bottom);
        board.push(holes);

        let nets = extract(&board);
        assert_eq!(nets.nets.len(), 1, "the drill joins the copper under it");
        assert_eq!(nets.nets[0].objects.len(), 3);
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
