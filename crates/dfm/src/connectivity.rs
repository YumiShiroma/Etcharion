//! Copper that is one conductor, for rules that must tell clearance from a short.
//!
//! Connectivity extraction is the caller's job; this module only groups the
//! objects the caller already has and the nets it already knows. Two objects
//! belong to one group when their copper outlines touch or lie within rounding
//! of each other. A group that carries more than one net is electrically one
//! piece of metal with two nets on it: a short, not a clearance.

use std::collections::{BTreeMap, BTreeSet};

use crate::shape::{index_layer, rings_distance_to_item};
use crate::*;

/// Gap below which two copper outlines are treated as one conductor, in nm.
///
/// Gerber writes four decimals of a millimetre, so a trace drawn to a pad edge
/// can land a fraction of a micrometre short or long once the aperture and the
/// coordinates are converted to integer nanometres. The mask rules already use
/// 2 µm for the same reason; a pair closer than that is connectivity, not a
/// clearance. The value is far below any manufacturing spacing, so it cannot
/// hide a real gap.
pub(crate) const CONNECTIVITY_TOLERANCE_NM: i64 = 2_000;

/// What a group proves about its nets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NetState {
    /// No member carries an extracted net; a short cannot be proven.
    Unknown,
    /// Every attributed member agrees on this net.
    One(u32),
    /// Members carry more than one net: a short.
    Short,
}

/// One connected piece of copper on one layer.
pub(crate) struct Group {
    /// Object indices on the group's layer.
    pub objects: Vec<usize>,
    /// Distinct extracted nets carried by the members.
    pub nets: BTreeSet<u32>,
    /// A point on the group, for a finding about the group as a whole.
    pub point: [i64; 2],
}

/// One layer's groups.
pub(crate) struct LayerGroups {
    group_of: Vec<usize>,
    groups: Vec<Group>,
    net_names: BTreeMap<u32, String>,
}

/// Copper groups for every copper layer of a board.
pub(crate) struct Connectivity {
    layers: BTreeMap<usize, LayerGroups>,
}

impl Connectivity {
    /// Groups the copper on every copper layer, using the supplied net map.
    #[must_use]
    pub(crate) fn new(board: &Board, nets: &NetMap) -> Self {
        let mut layers = BTreeMap::new();
        for (layer_index, layer) in board.layers.iter().enumerate() {
            if layer.kind() != LayerKind::Copper {
                continue;
            }
            layers.insert(layer_index, LayerGroups::build(layer, layer_index, nets));
        }
        Self { layers }
    }

    /// A group, by layer and object index.
    pub(crate) fn group(&self, layer_index: usize, object: usize) -> Option<&Group> {
        self.layers
            .get(&layer_index)
            .and_then(|layer| layer.group(object))
    }

    /// The net state of one object's group.
    pub(crate) fn state(&self, layer_index: usize, object: usize) -> NetState {
        self.group(layer_index, object)
            .map_or(NetState::Unknown, |group| group.state())
    }

    /// Whether two objects are the same conductor.
    pub(crate) fn same_group(
        &self,
        left_layer: usize,
        left: usize,
        right_layer: usize,
        right: usize,
    ) -> bool {
        let Some(left_group) = self.group(left_layer, left) else {
            return false;
        };
        let Some(right_group) = self.group(right_layer, right) else {
            return false;
        };
        std::ptr::eq(left_group, right_group)
    }

    /// Groups on one layer, in deterministic order.
    pub(crate) fn layers(&self) -> impl Iterator<Item = (&usize, &LayerGroups)> {
        self.layers.iter()
    }

    /// The name a net carries in the artwork, or its extracted id.
    pub(crate) fn label(&self, layer_index: usize, net: u32) -> String {
        self.layers
            .get(&layer_index)
            .and_then(|layer| layer.net_names.get(&net).cloned())
            .unwrap_or_else(|| format!("#{net}"))
    }
}

impl Group {
    /// What the group's members prove about their nets.
    pub(crate) fn state(&self) -> NetState {
        match self.nets.len() {
            0 => NetState::Unknown,
            1 => NetState::One(*self.nets.iter().next().unwrap_or(&0)),
            _ => NetState::Short,
        }
    }
}

impl LayerGroups {
    /// Groups the objects of one copper layer.
    fn build(layer: &etcharion_model::Layer, layer_index: usize, nets: &NetMap) -> Self {
        let margin = Nm::new(CONNECTIVITY_TOLERANCE_NM).to_mm();
        let items = index_layer(
            layer,
            layer_index,
            margin,
            &[
                ObjectKind::Trace,
                ObjectKind::Arc,
                ObjectKind::Flash,
                ObjectKind::Region,
            ],
        );
        let mut parent: Vec<usize> = (0..items.len()).collect();
        let candidates = items
            .iter()
            .enumerate()
            .map(|(slot, item)| Candidate {
                envelope: item.envelope,
                slot,
            })
            .collect::<Vec<_>>();
        let tree = rstar::RTree::bulk_load(candidates);

        for (slot, item) in items.iter().enumerate() {
            for other in tree.locate_in_envelope_intersecting(item.envelope) {
                if other.slot <= slot {
                    continue;
                }
                let right = &items[other.slot];
                if let Some(distance) = rings_distance_to_item(
                    &item.ring,
                    item.object,
                    right,
                    CONNECTIVITY_TOLERANCE_NM,
                ) && distance <= CONNECTIVITY_TOLERANCE_NM
                    && !inside_a_hole(layer, item, right)
                    && !inside_a_hole(layer, right, item)
                {
                    union(&mut parent, slot, other.slot);
                }
            }
        }

        let mut slots: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for slot in 0..items.len() {
            let root = find(&mut parent, slot);
            slots.entry(root).or_default().push(slot);
        }

        let mut group_of = vec![usize::MAX; layer.objects.len()];
        let mut groups = Vec::with_capacity(slots.len());
        let mut net_names = BTreeMap::new();
        for members in slots.into_values() {
            let index = groups.len();
            let mut objects = Vec::with_capacity(members.len());
            let mut group_nets = BTreeSet::new();
            let mut point: Option<[i64; 2]> = None;
            for slot in members {
                let item = &items[slot];
                objects.push(item.index);
                group_of[item.index] = index;
                if let Some(net) = nets.get(&(layer_index, item.index)).copied() {
                    group_nets.insert(net);
                    if !net_names.contains_key(&net)
                        && let Some(name) = item
                            .layer
                            .object_attributes(item.object)
                            .and_then(|attributes| attributes.get(".N"))
                            .filter(|name| !name.is_empty())
                    {
                        net_names.insert(net, name.clone());
                    }
                }
                if point.is_none() {
                    let centre = item.bounds.centre();
                    point = Some(
                        layer
                            .object_points(item.object)
                            .first()
                            .map_or([centre.x.get(), centre.y.get()], |point| {
                                [point.x.get(), point.y.get()]
                            }),
                    );
                }
            }
            groups.push(Group {
                objects,
                nets: group_nets,
                point: point.unwrap_or([0, 0]),
            });
        }

        Self {
            group_of,
            groups,
            net_names,
        }
    }

    /// The group that owns an object.
    pub(crate) fn group(&self, object: usize) -> Option<&Group> {
        self.group_of
            .get(object)
            .copied()
            .filter(|index| *index != usize::MAX)
            .and_then(|index| self.groups.get(index))
    }

    /// Groups in deterministic order.
    pub(crate) fn groups(&self) -> impl Iterator<Item = &Group> {
        self.groups.iter()
    }
}

/// Whether every point of `contained` lies strictly inside a hole of `container`.
///
/// A pour's outline includes the board, so a pad sitting in a clearance hole is
/// inside the outer ring without touching copper. Treating that as containment
/// would short every net the pour isolates. A point on the hole's edge is
/// contact, not a hole, so the test is strict.
fn inside_a_hole(
    layer: &etcharion_model::Layer,
    container: &crate::shape::ShapeItem<'_>,
    contained: &crate::shape::ShapeItem<'_>,
) -> bool {
    if !matches!(
        container.object.kind,
        ObjectKind::Region | ObjectKind::Flash
    ) || contained.ring.is_empty()
    {
        return false;
    }
    for hole in layer.object_holes(container.object) {
        if !contained
            .ring
            .iter()
            .all(|point| crate::point_in_ring(*point, hole))
        {
            continue;
        }
        let edges = crate::ring_segments(hole);
        let on_edge = contained.ring.iter().any(|point| {
            edges
                .iter()
                .any(|(a, b)| crate::point_segment_closest(*point, *a, *b).0 == 0)
        });
        if !on_edge {
            return true;
        }
    }
    false
}

struct Candidate {
    envelope: rstar::AABB<[f64; 2]>,
    slot: usize,
}

impl rstar::RTreeObject for Candidate {
    type Envelope = rstar::AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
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
