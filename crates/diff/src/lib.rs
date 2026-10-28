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

use etcharion_model::{Board, Layer, ObjectKind};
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

/// The whole comparison.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BoardDiff {
    /// Totals.
    pub summary: DiffSummary,
    /// Per-layer rows, sorted by name.
    pub layers: Vec<LayerDiff>,
}

/// Full geometry of one object, used as its identity in a multiset.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ObjectKey {
    kind: u8,
    aperture: u32,
    width: i64,
    clear: bool,
    points: Vec<(i64, i64)>,
    holes: Vec<Vec<(i64, i64)>>,
}

impl ObjectKey {
    pub(crate) fn of(layer: &Layer, object: &etcharion_model::GraphicObject) -> Self {
        Self {
            kind: match object.kind {
                ObjectKind::Trace => 0,
                ObjectKind::Arc => 1,
                ObjectKind::Region => 2,
                ObjectKind::Flash => 3,
            },
            aperture: object.aperture,
            width: object.width.get(),
            clear: object.clear,
            points: layer
                .object_points(object)
                .iter()
                .map(|point| (point.x.get(), point.y.get()))
                .collect(),
            holes: layer
                .object_holes(object)
                .map(|ring| {
                    ring.iter()
                        .map(|point| (point.x.get(), point.y.get()))
                        .collect()
                })
                .collect(),
        }
    }
}

fn counts(layer: &Layer) -> BTreeMap<ObjectKey, usize> {
    let mut map = BTreeMap::new();
    for object in &layer.objects {
        *map.entry(ObjectKey::of(layer, object)).or_insert(0) += 1;
    }
    map
}

fn apertures(layer: &Layer) -> BTreeMap<u32, String> {
    layer
        .apertures
        .iter()
        .map(|(code, aperture)| (*code, format!("{:?}", aperture.shape)))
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

    for code in right_apertures.keys() {
        match left_apertures.get(code) {
            None => apertures_added.push(*code),
            Some(shape) if shape != &right_apertures[code] => apertures_changed.push(*code),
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
        before: before.len(),
        after: after.len(),
        added,
        removed,
        retyped: before.kind != after.kind || before.side != after.side,
        before_bounds: bounds(before),
        after_bounds: bounds(after),
        apertures_added,
        apertures_removed,
        apertures_changed,
    }
}

/// Compares two revisions of a board.
#[must_use]
pub fn compare(before: &Board, after: &Board) -> BoardDiff {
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
    BoardDiff { summary, layers }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, LayerKind, LayerSide, Nm, Point};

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
}
