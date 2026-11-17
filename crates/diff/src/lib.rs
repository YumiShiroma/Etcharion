//! Revision comparison.
//!
//! A board is geometry, not a document with stable identifiers: a moved pad is
//! one object removed and one added. The report therefore counts multiset
//! differences per layer and per aperture instead of pretending to know which
//! object moved where. That is honest, deterministic and enough to answer the
//! question a CAM engineer asks first: what changed between these two drops?
//!
//! Layers are matched by name, objects by their full geometry — kind, aperture,
//! width, polarity, points and holes. Sorting is by key, never by input order.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod debris;

use std::collections::{BTreeMap, BTreeSet};

use etcharion_model::{Board, Component, GraphicObject, Layer, ObjectKind, Point};
use serde::{Deserialize, Serialize};

/// Totals across every layer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffSummary {
    /// Layers present only in the new revision.
    pub layers_added: usize,
    /// Layers present only in the old revision.
    pub layers_removed: usize,
    /// Layers present in both with any change.
    pub layers_changed: usize,
    /// Objects present only in the new revision.
    pub objects_added: usize,
    /// Objects present only in the old revision.
    pub objects_removed: usize,
    /// Aperture codes present only in the new revision.
    pub apertures_added: usize,
    /// Aperture codes present only in the old revision.
    pub apertures_removed: usize,
    /// Aperture codes whose shape changed.
    pub apertures_changed: usize,
}

/// One layer's contribution to the report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerDiff {
    /// Layer name.
    pub name: String,
    /// What kind of layer it is, in the same spelling `info` uses, so a report
    /// reader can tell artwork from drill without guessing by file name.
    pub kind: String,
    /// Objects before.
    pub before: usize,
    /// Objects after.
    pub after: usize,
    /// Objects added.
    pub added: usize,
    /// Objects removed.
    pub removed: usize,
    /// True when the kind or side changed.
    pub retyped: bool,
    /// Bounding box before, in millimetres.
    pub before_bounds: Option<[f64; 4]>,
    /// Bounding box after, in millimetres.
    pub after_bounds: Option<[f64; 4]>,
    /// Aperture codes added.
    pub apertures_added: Vec<u32>,
    /// Aperture codes removed.
    pub apertures_removed: Vec<u32>,
    /// Aperture codes whose shape changed.
    pub apertures_changed: Vec<u32>,
}

impl LayerDiff {
    /// Whether this layer has any difference worth reporting.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added == 0
            && self.removed == 0
            && !self.retyped
            && self.apertures_added.is_empty()
            && self.apertures_removed.is_empty()
            && self.apertures_changed.is_empty()
            && self.before_bounds == self.after_bounds
    }
}

/// One component whose fields changed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ComponentChange {
    /// Reference designator.
    pub reference: String,
    /// Names of the fields that differ.
    pub fields: Vec<String>,
}

/// Components added, removed and changed between two revisions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentDiff {
    /// References present only in the new revision.
    pub added: Vec<String>,
    /// References present only in the old revision.
    pub removed: Vec<String>,
    /// Components present in both with changed fields, sorted by reference.
    pub changed: Vec<ComponentChange>,
}

impl ComponentDiff {
    /// Whether nothing changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }
}

/// Connectivity counts for one revision, computed by the netlist crate.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NetStats {
    /// Number of nets.
    pub nets: usize,
    /// Objects that ended up in a net.
    pub connected: usize,
}

/// Connectivity differences.
///
/// Geometric nets carry no names, so their identity across revisions is not
/// defined. What can be compared is the component pin side: the net a pin is
/// assigned to, and the size of the extracted connectivity.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetDiff {
    /// Nets before, when connectivity was extracted.
    pub before_nets: Option<usize>,
    /// Nets after.
    pub after_nets: Option<usize>,
    /// Connected objects before.
    pub before_connected: Option<usize>,
    /// Connected objects after.
    pub after_connected: Option<usize>,
    /// Pins that gained a net assignment.
    pub pins_added: Vec<String>,
    /// Pins that lost their net.
    pub pins_removed: Vec<String>,
    /// Pins whose net name changed.
    pub pins_changed: Vec<String>,
}

impl NetDiff {
    /// Whether nothing changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.before_nets == self.after_nets
            && self.before_connected == self.after_connected
            && self.pins_added.is_empty()
            && self.pins_removed.is_empty()
            && self.pins_changed.is_empty()
    }
}

/// The whole comparison.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BoardDiff {
    /// Totals.
    pub summary: DiffSummary,
    /// Per-layer rows, sorted by name.
    pub layers: Vec<LayerDiff>,
    /// Components.
    pub components: ComponentDiff,
    /// Connectivity.
    pub nets: NetDiff,
}

/// Full geometry of one object, used as its identity in a multiset.
///
/// Borrowed from the layer, so counting a layer compares its geometry in place
/// instead of copying every point into a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ObjectKey<'a> {
    kind: u8,
    aperture: u32,
    width: i64,
    clear: bool,
    points: &'a [Point],
    holes: Vec<&'a [Point]>,
}

impl<'a> ObjectKey<'a> {
    pub(crate) fn of(layer: &'a Layer, object: &'a GraphicObject) -> Self {
        Self {
            kind: match object.kind {
                ObjectKind::Trace => 0,
                ObjectKind::Arc => 1,
                ObjectKind::Region => 2,
                ObjectKind::Flash => 3,
                ObjectKind::Polygon => 4,
            },
            aperture: object.aperture,
            width: object.width.get(),
            clear: object.clear,
            points: layer.object_points(object),
            holes: layer.object_holes(object).collect(),
        }
    }
}

/// Point order, field by field, as the old owned key had it.
fn points_cmp(left: &[Point], right: &[Point]) -> std::cmp::Ordering {
    left.iter()
        .map(|point| (point.x.get(), point.y.get()))
        .cmp(right.iter().map(|point| (point.x.get(), point.y.get())))
}

fn holes_cmp(left: &[&[Point]], right: &[&[Point]]) -> std::cmp::Ordering {
    for (one, other) in left.iter().zip(right) {
        let order = points_cmp(one, other);
        if order != std::cmp::Ordering::Equal {
            return order;
        }
    }
    left.len().cmp(&right.len())
}

impl PartialOrd for ObjectKey<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ObjectKey<'_> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.kind
            .cmp(&other.kind)
            .then(self.aperture.cmp(&other.aperture))
            .then(self.width.cmp(&other.width))
            .then(self.clear.cmp(&other.clear))
            .then_with(|| points_cmp(self.points, other.points))
            .then_with(|| holes_cmp(&self.holes, &other.holes))
    }
}

fn counts(layer: &Layer) -> BTreeMap<ObjectKey<'_>, usize> {
    let mut map = BTreeMap::new();
    for object in &layer.objects {
        *map.entry(ObjectKey::of(layer, object)).or_insert(0) += 1;
    }
    map
}

fn apertures(layer: &Layer) -> BTreeMap<u32, &etcharion_model::ApertureShape> {
    layer
        .apertures
        .iter()
        .map(|(code, aperture)| (*code, &aperture.shape))
        .collect()
}

fn bounds(layer: &Layer) -> Option<[f64; 4]> {
    layer.bounds().map(|bbox| {
        [
            bbox.min().x.get() as f64 / 1e6,
            bbox.min().y.get() as f64 / 1e6,
            bbox.max().x.get() as f64 / 1e6,
            bbox.max().y.get() as f64 / 1e6,
        ]
    })
}

fn compare_layer(before: &Layer, after: &Layer) -> LayerDiff {
    let left = counts(before);
    let right = counts(after);
    let mut added = 0;
    let mut removed = 0;

    for (key, count) in &right {
        let old = left.get(key).copied().unwrap_or(0);
        added += count.saturating_sub(old);
    }
    for (key, count) in &left {
        let new = right.get(key).copied().unwrap_or(0);
        removed += count.saturating_sub(new);
    }

    let left_apertures = apertures(before);
    let right_apertures = apertures(after);
    let mut apertures_added = Vec::new();
    let mut apertures_removed = Vec::new();
    let mut apertures_changed = Vec::new();

    for (code, shape) in &right_apertures {
        match left_apertures.get(code) {
            None => apertures_added.push(*code),
            Some(old) if old != shape => apertures_changed.push(*code),
            Some(_) => {}
        }
    }
    for code in left_apertures.keys() {
        if !right_apertures.contains_key(code) {
            apertures_removed.push(*code);
        }
    }

    LayerDiff {
        name: after.name.clone(),
        // A layer that changed kind is named by what it is now.
        kind: kind_name(after.kind()),
        before: before.len(),
        after: after.len(),
        added,
        removed,
        retyped: before.ty != after.ty || before.side != after.side,
        before_bounds: bounds(before),
        after_bounds: bounds(after),
        apertures_added,
        apertures_removed,
        apertures_changed,
    }
}

/// Compares two revisions of a board without connectivity counts.
#[must_use]
pub fn compare(before: &Board, after: &Board) -> BoardDiff {
    compare_with(before, after, None, None)
}

/// Compares geometry, components and connectivity.
///
/// Net statistics are passed in rather than extracted here: the diff crate
/// depends on the model only, and the caller already has both boards loaded.
#[must_use]
pub fn compare_with(
    before: &Board,
    after: &Board,
    before_stats: Option<NetStats>,
    after_stats: Option<NetStats>,
) -> BoardDiff {
    let mut diff = compare_geometry(before, after);
    diff.components = compare_components(before, after);
    diff.nets = compare_nets(before, after, before_stats, after_stats);
    diff
}

fn compare_components(before: &Board, after: &Board) -> ComponentDiff {
    let left = before
        .components
        .iter()
        .map(|component| (component.reference.clone(), component))
        .collect::<BTreeMap<_, _>>();
    let right = after
        .components
        .iter()
        .map(|component| (component.reference.clone(), component))
        .collect::<BTreeMap<_, _>>();

    let mut diff = ComponentDiff::default();
    for reference in left.keys() {
        if !right.contains_key(reference) {
            diff.removed.push(reference.clone());
        }
    }
    for (reference, component) in &right {
        match left.get(reference) {
            None => diff.added.push(reference.clone()),
            Some(old) => {
                let fields = changed_fields(old, component);
                if !fields.is_empty() {
                    diff.changed.push(ComponentChange {
                        reference: reference.clone(),
                        fields,
                    });
                }
            }
        }
    }
    diff
}

fn changed_fields(before: &Component, after: &Component) -> Vec<String> {
    let mut fields = Vec::new();
    if before.value != after.value {
        fields.push("value".to_owned());
    }
    if before.footprint != after.footprint {
        fields.push("footprint".to_owned());
    }
    if before.side != after.side {
        fields.push("side".to_owned());
    }
    if before.position != after.position {
        fields.push("position".to_owned());
    }
    if before.rotation != after.rotation {
        fields.push("rotation".to_owned());
    }
    if pin_nets(before) != pin_nets(after) {
        fields.push("pins".to_owned());
    }
    fields
}

/// Pin numbers mapped to their net names.
fn pin_nets(component: &Component) -> BTreeMap<&str, Option<&str>> {
    component
        .pins
        .iter()
        .map(|pin| (pin.number.as_str(), pin.net.as_deref()))
        .collect()
}

fn compare_nets(
    before: &Board,
    after: &Board,
    before_stats: Option<NetStats>,
    after_stats: Option<NetStats>,
) -> NetDiff {
    let mut diff = NetDiff {
        before_nets: before_stats.map(|stats| stats.nets),
        after_nets: after_stats.map(|stats| stats.nets),
        before_connected: before_stats.map(|stats| stats.connected),
        after_connected: after_stats.map(|stats| stats.connected),
        ..NetDiff::default()
    };

    let pins = |board: &Board| {
        let mut map = BTreeMap::new();
        for component in &board.components {
            for pin in &component.pins {
                map.insert(
                    (component.reference.clone(), pin.number.clone()),
                    pin.net.clone(),
                );
            }
        }
        map
    };
    let left = pins(before);
    let right = pins(after);

    for (key, old) in &left {
        let label = format!("{}.{}", key.0, key.1);
        match right.get(key) {
            None => diff
                .pins_removed
                .push(format!("{label}: {} -> —", old.as_deref().unwrap_or("—"))),
            Some(new) if new != old => diff.pins_changed.push(format!(
                "{label}: {} -> {}",
                old.as_deref().unwrap_or("—"),
                new.as_deref().unwrap_or("—")
            )),
            Some(_) => {}
        }
    }
    for (key, new) in &right {
        if !left.contains_key(key) {
            diff.pins_added.push(format!(
                "{}.{}: — -> {}",
                key.0,
                key.1,
                new.as_deref().unwrap_or("—")
            ));
        }
    }
    diff
}

/// Compares geometry only.
/// The layer kind as the reports spell it.
fn kind_name(kind: etcharion_model::LayerKind) -> String {
    format!("{kind:?}").to_lowercase()
}

fn compare_geometry(before: &Board, after: &Board) -> BoardDiff {
    let left = before
        .layers
        .iter()
        .map(|layer| (layer.name.clone(), layer))
        .collect::<BTreeMap<_, _>>();
    let mut names = left.keys().cloned().collect::<BTreeSet<_>>();
    names.extend(after.layers.iter().map(|layer| layer.name.clone()));

    let mut summary = DiffSummary::default();
    let mut layers = Vec::new();

    for name in names {
        match (
            left.get(&name),
            after.layers.iter().find(|layer| layer.name == name),
        ) {
            (Some(old), Some(new)) => {
                let diff = compare_layer(old, new);
                summary.objects_added += diff.added;
                summary.objects_removed += diff.removed;
                summary.apertures_added += diff.apertures_added.len();
                summary.apertures_removed += diff.apertures_removed.len();
                summary.apertures_changed += diff.apertures_changed.len();
                if !diff.is_empty() {
                    summary.layers_changed += 1;
                }
                layers.push(diff);
            }
            (None, Some(new)) => {
                let diff = LayerDiff {
                    name: new.name.clone(),
                    kind: kind_name(new.kind()),
                    before: 0,
                    after: new.len(),
                    added: new.len(),
                    removed: 0,
                    retyped: false,
                    before_bounds: None,
                    after_bounds: bounds(new),
                    apertures_added: new.apertures.keys().copied().collect(),
                    apertures_removed: Vec::new(),
                    apertures_changed: Vec::new(),
                };
                summary.layers_added += 1;
                summary.objects_added += diff.added;
                summary.apertures_added += diff.apertures_added.len();
                layers.push(diff);
            }
            (Some(old), None) => {
                let diff = LayerDiff {
                    name: old.name.clone(),
                    kind: kind_name(old.kind()),
                    before: old.len(),
                    after: 0,
                    added: 0,
                    removed: old.len(),
                    retyped: false,
                    before_bounds: bounds(old),
                    after_bounds: None,
                    apertures_added: Vec::new(),
                    apertures_removed: old.apertures.keys().copied().collect(),
                    apertures_changed: Vec::new(),
                };
                summary.layers_removed += 1;
                summary.objects_removed += diff.removed;
                summary.apertures_removed += diff.apertures_removed.len();
                layers.push(diff);
            }
            (None, None) => {}
        }
    }

    layers.retain(|layer| !layer.is_empty());
    BoardDiff {
        summary,
        layers,
        ..BoardDiff::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, ComponentPin, LayerKind, LayerSide, Nm, Point};

    fn board(objects: usize) -> Board {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(500_000),
                },
            },
        );
        for index in 0..objects {
            layer.add_object(
                ObjectKind::Flash,
                10,
                Nm::ZERO,
                &[Point::new(Nm::new(index as i64 * 1_000_000), Nm::new(0))],
                &[],
            );
        }
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn an_added_pad_is_one_addition() {
        let diff = compare(&board(2), &board(3));
        assert_eq!(diff.summary.objects_added, 1);
        assert_eq!(diff.summary.objects_removed, 0);
        assert_eq!(diff.summary.layers_changed, 1);
    }

    #[test]
    fn a_moved_pad_is_one_removal_and_one_addition() {
        let mut after = board(1);
        let layer = &mut after.layers[0];
        let object = layer.objects[0];
        layer.replace_object(
            0,
            etcharion_model::ObjectSpec {
                kind: object.kind,
                aperture: object.aperture,
                width: object.width,
                clear: object.clear,
            },
            &[Point::new(Nm::new(5_000_000), Nm::new(0))],
            &[],
        );
        let diff = compare(&board(1), &after);
        assert_eq!(diff.summary.objects_added, 1);
        assert_eq!(diff.summary.objects_removed, 1);
    }

    #[test]
    fn an_added_layer_is_reported_once() {
        let mut after = board(1);
        after.push(Layer::new("B.Cu", LayerKind::Copper, LayerSide::Bottom));
        let diff = compare(&board(1), &after);
        assert_eq!(diff.summary.layers_added, 1);
        assert_eq!(diff.summary.layers_changed, 0);
    }

    #[test]
    fn an_unchanged_board_is_empty() {
        let diff = compare(&board(2), &board(2));
        assert!(diff.layers.is_empty());
        assert_eq!(diff.summary, DiffSummary::default());
    }

    #[test]
    fn a_changed_aperture_shape_is_reported_changed() {
        // The shape is compared, not its debug text: the same code with a
        // different diameter is a change, the same diameter is not.
        let aperture = |diameter: i64| {
            let mut board = board(1);
            board.layers[0].apertures.insert(
                10,
                Aperture {
                    code: 10,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(diameter),
                    },
                },
            );
            board
        };
        let diff = compare(&aperture(500_000), &aperture(600_000));
        assert_eq!(diff.layers[0].apertures_changed, vec![10]);
        assert_eq!(diff.summary.apertures_changed, 1);
        assert!(
            compare(&aperture(500_000), &aperture(500_000))
                .layers
                .is_empty()
        );
    }

    #[test]
    fn a_hole_is_part_of_an_objects_identity() {
        let square = [
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(2_000_000), Nm::new(0)),
            Point::new(Nm::new(2_000_000), Nm::new(2_000_000)),
            Point::new(Nm::new(0), Nm::new(2_000_000)),
        ];
        let hole = [
            Point::new(Nm::new(500_000), Nm::new(500_000)),
            Point::new(Nm::new(1_500_000), Nm::new(500_000)),
            Point::new(Nm::new(1_500_000), Nm::new(1_500_000)),
        ];
        let pour = |holes: &[&[Point]]| {
            let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
            layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &square, holes);
            let mut board = Board::new();
            board.push(layer);
            board
        };
        let solid = pour(&[]);
        let hollow = pour(&[&hole]);
        let diff = compare(&solid, &hollow);
        assert_eq!(diff.layers[0].removed, 1);
        assert_eq!(diff.layers[0].added, 1);
        assert!(compare(&hollow, &hollow).layers.is_empty());
    }

    fn component(reference: &str, value: &str, x: i64) -> Component {
        let mut component = Component::new(
            reference,
            value,
            "0603",
            etcharion_model::LayerSide::Top,
            Point::new(Nm::new(x), Nm::ZERO),
            etcharion_model::Deg::ZERO,
        );
        component.pins.push(ComponentPin::new("1", Point::ORIGIN));
        component
    }

    #[test]
    fn components_are_added_removed_and_changed() {
        let mut before = board(1);
        before.components.push(component("R1", "10k", 0));
        before.components.push(component("R2", "1k", 5_000_000));

        let mut after = board(1);
        let mut moved = component("R1", "22k", 10_000_000);
        moved.rotation = etcharion_model::Deg::new(90.0);
        after.components.push(moved);
        after.components.push(component("R3", "100n", 0));

        let diff = compare(&before, &after);
        assert_eq!(diff.components.added, vec!["R3".to_owned()]);
        assert_eq!(diff.components.removed, vec!["R2".to_owned()]);
        assert_eq!(diff.components.changed.len(), 1);
        assert_eq!(diff.components.changed[0].reference, "R1");
        assert_eq!(
            diff.components.changed[0].fields,
            vec!["value", "position", "rotation"]
        );
    }

    #[test]
    fn a_pin_net_change_is_reported() {
        let mut before = board(1);
        let mut left = component("R1", "10k", 0);
        left.pins[0].net = Some("GND".to_owned());
        before.components.push(left);

        let mut after = board(1);
        let mut right = component("R1", "10k", 0);
        right.pins[0].net = Some("VCC".to_owned());
        after.components.push(right);

        let diff = compare(&before, &after);
        assert!(
            diff.nets
                .pins_changed
                .iter()
                .any(|line| line.contains("R1.1"))
        );
        assert!(
            diff.nets
                .pins_changed
                .iter()
                .any(|line| line.contains("GND -> VCC"))
        );
        assert_eq!(diff.components.changed.len(), 1, "pins count as a field");
        assert_eq!(diff.components.changed[0].fields, vec!["pins"]);
    }

    #[test]
    fn connectivity_counts_are_carried_through() {
        let before = board(1);
        let after = board(2);
        let diff = compare_with(
            &before,
            &after,
            Some(NetStats {
                nets: 78,
                connected: 2937,
            }),
            Some(NetStats {
                nets: 79,
                connected: 2950,
            }),
        );
        assert_eq!(diff.nets.before_nets, Some(78));
        assert_eq!(diff.nets.after_nets, Some(79));
        assert_eq!(diff.nets.after_connected, Some(2950));
        assert!(!diff.nets.is_empty());
    }

    #[test]
    fn an_unchanged_board_reports_no_component_or_net_change() {
        let mut before = board(1);
        before.components.push(component("R1", "10k", 0));
        let after = before.clone();
        let diff = compare(&before, &after);
        assert!(diff.components.is_empty());
        assert!(diff.nets.is_empty());
    }
}
