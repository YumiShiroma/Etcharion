//! Copper that is one conductor, for rules that must tell clearance from a short.
//!
//! Connectivity extraction is the caller's job; this module only groups the
//! objects the caller already has and the nets it already knows. Two objects
//! belong to one group when their copper outlines touch or lie within rounding
//! of each other. A group that carries more than one net is electrically one
//! piece of metal with two nets on it: a short, not a clearance.

use std::collections::{BTreeMap, BTreeSet};

use crate::*;

/// The connectivity tolerance and contact grouping come from the netlist.
///
/// DFM must not answer "one conductor" differently from the extractor: a pair
/// the netlist joins is one copper group here too.
pub(crate) use etcharion_netlist::CONNECTIVITY_TOLERANCE_NM;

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
    /// Groups the objects of one copper layer with the extractor's own rule.
    fn build(layer: &etcharion_model::Layer, layer_index: usize, nets: &NetMap) -> Self {
        let members = etcharion_netlist::groups_on_layer(layer);
        let mut group_of = vec![usize::MAX; layer.objects.len()];
        let mut groups = Vec::with_capacity(members.len());
        let mut net_names = BTreeMap::new();
        for (index, objects) in members.into_iter().enumerate() {
            let mut group_nets = BTreeSet::new();
            let mut point: Option<[i64; 2]> = None;
            for object in &objects {
                group_of[*object] = index;
                if let Some(net) = nets.get(&(layer_index, *object)).copied() {
                    group_nets.insert(net);
                    if !net_names.contains_key(&net)
                        && let Some(name) = layer
                            .object_attributes(&layer.objects[*object])
                            .and_then(|attributes| attributes.get(".N"))
                            .filter(|name| !name.is_empty())
                    {
                        net_names.insert(net, name.clone());
                    }
                }
                if point.is_none() {
                    point = Some(
                        layer
                            .object_points(&layer.objects[*object])
                            .first()
                            .map_or([0, 0], |point| [point.x.get(), point.y.get()]),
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
