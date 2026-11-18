//! Debris: geometry that is legal but useless.
//!
//! Zero-length strokes, duplicate objects and flashes without an aperture are
//! the usual leftovers of an edit session or a bad export. They do not break a
//! board, but they inflate files and hide real differences, so a CAM pass should
//! report them before release.

use serde::{Deserialize, Serialize};

use etcharion_model::{Board, Layer, ObjectKind};
use std::collections::BTreeMap;

/// One suspicious object.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebrisItem {
    /// Layer name.
    pub layer: String,
    /// Object index on the layer.
    pub object: usize,
    /// Object kind.
    pub kind: String,
    /// First point in nanometres.
    pub position: [i64; 2],
}

/// A group of identical objects on one layer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateGroup {
    /// Layer name.
    pub layer: String,
    /// How many copies exist.
    pub count: usize,
    /// Kind of the duplicated object.
    pub kind: String,
    /// First point in nanometres.
    pub position: [i64; 2],
}

/// Everything the scan found.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebrisReport {
    /// Strokes with no length.
    pub zero_length: Vec<DebrisItem>,
    /// Identical objects on the same layer.
    pub duplicates: Vec<DuplicateGroup>,
    /// Flashes whose aperture code has no definition.
    pub missing_aperture: Vec<DebrisItem>,
}

/// One layer-and-kind group of objects drawn past the border.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutsideGroup {
    /// Layer name.
    pub layer: String,
    /// Object kind.
    pub kind: String,
    /// How many objects on that layer and kind reach past a side.
    pub count: usize,
    /// Largest reach past a border side, in nanometres.
    pub overshoot: i64,
    /// First point of the first offending object, in nanometres.
    pub position: [i64; 2],
}

impl DebrisReport {
    /// Total number of reported items.
    #[must_use]
    pub fn total(&self) -> usize {
        self.zero_length.len() + self.duplicates.len() + self.missing_aperture.len()
    }
}

fn item(layer: &Layer, index: usize) -> DebrisItem {
    let object = &layer.objects[index];
    let position = layer
        .object_points(object)
        .first()
        .map_or([0, 0], |point| [point.x.get(), point.y.get()]);
    DebrisItem {
        layer: layer.name.clone(),
        object: index,
        kind: format!("{:?}", object.kind).to_lowercase(),
        position,
    }
}

/// Reports which objects are drawn beyond the board's outline, grouped by layer.
///
/// The border is [`Board::outline_bounds`]: the outline's drawn path, not its
/// stroke, so the outline layers themselves never appear and an edge line's own
/// half width is not mistaken for an overshoot. Each group carries the furthest
/// reach past any side, which is how a scribe line whose centre sits inside the
/// edge still shows up once its aperture is accounted for.
#[must_use]
pub fn outside_border(board: &Board) -> Vec<OutsideGroup> {
    use etcharion_model::LayerKind;

    let Some(border) = board.outline_bounds() else {
        return Vec::new();
    };
    let mut groups: BTreeMap<(String, String), OutsideGroup> = BTreeMap::new();
    for layer in &board.layers {
        if layer.kind() == LayerKind::Outline {
            continue;
        }
        for object in &layer.objects {
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            let overshoot = [
                border.min().x.get() - bounds.min().x.get(),
                border.min().y.get() - bounds.min().y.get(),
                bounds.max().x.get() - border.max().x.get(),
                bounds.max().y.get() - border.max().y.get(),
            ]
            .into_iter()
            .max()
            .unwrap_or(0);
            if overshoot <= 0 {
                continue;
            }
            let kind = format!("{:?}", object.kind).to_lowercase();
            let group = groups
                .entry((layer.name.clone(), kind.clone()))
                .or_insert_with(|| OutsideGroup {
                    layer: layer.name.clone(),
                    kind,
                    count: 0,
                    overshoot: 0,
                    position: layer
                        .object_points(object)
                        .first()
                        .map_or([0, 0], |point| [point.x.get(), point.y.get()]),
                });
            group.count += 1;
            group.overshoot = group.overshoot.max(overshoot);
        }
    }
    groups.into_values().collect()
}

/// Scans every layer for zero-length strokes, duplicates and bad flashes.
#[must_use]
pub fn scan(board: &Board) -> DebrisReport {
    let mut report = DebrisReport::default();

    for layer in &board.layers {
        let mut counts: BTreeMap<crate::ObjectKey<'_>, (usize, usize)> = BTreeMap::new();

        for (index, object) in layer.objects.iter().enumerate() {
            if matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
                let points = layer.object_points(object);
                let empty = points.len() < 2
                    || points
                        .windows(2)
                        .all(|pair| pair[0].x == pair[1].x && pair[0].y == pair[1].y);
                if empty {
                    report.zero_length.push(item(layer, index));
                }
            }

            if object.aperture != 0 && !layer.apertures.contains_key(&object.aperture) {
                report.missing_aperture.push(item(layer, index));
            }

            let entry = counts
                .entry(crate::ObjectKey::of(layer, object))
                .or_insert((index, 0));
            entry.1 += 1;
        }

        for (_, (first, count)) in counts {
            if count > 1 {
                let object = &layer.objects[first];
                let position = layer
                    .object_points(object)
                    .first()
                    .map_or([0, 0], |point| [point.x.get(), point.y.get()]);
                report.duplicates.push(DuplicateGroup {
                    layer: layer.name.clone(),
                    count,
                    kind: format!("{:?}", object.kind).to_lowercase(),
                    position,
                });
            }
        }
    }

    report
        .zero_length
        .sort_by(|left, right| (&left.layer, left.object).cmp(&(&right.layer, right.object)));
    report
        .missing_aperture
        .sort_by(|left, right| (&left.layer, left.object).cmp(&(&right.layer, right.object)));
    report.duplicates.sort_by(|left, right| {
        (&left.layer, left.position[1], left.position[0]).cmp(&(
            &right.layer,
            right.position[1],
            right.position[0],
        ))
    });
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, LayerKind, LayerSide, Nm, Point};

    fn point(x: f64, y: f64) -> Point {
        Point::new(Nm::new((x * 1e6) as i64), Nm::new((y * 1e6) as i64))
    }

    #[test]
    fn a_zero_length_trace_is_reported() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(1.0, 1.0), point(1.0, 1.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let report = scan(&board);
        assert_eq!(report.zero_length.len(), 1);
    }

    #[test]
    fn duplicate_flashes_are_grouped() {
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
        for _ in 0..3 {
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);
        }
        let mut board = Board::new();
        board.push(layer);
        let report = scan(&board);
        assert_eq!(report.duplicates.len(), 1);
        assert_eq!(report.duplicates[0].count, 3);
    }

    #[test]
    fn a_flash_without_aperture_is_reported() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(ObjectKind::Flash, 99, Nm::ZERO, &[point(0.0, 0.0)], &[]);
        let mut board = Board::new();
        board.push(layer);
        let report = scan(&board);
        assert_eq!(report.missing_aperture.len(), 1);
    }

    #[test]
    fn a_clean_board_reports_nothing() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(0.0, 0.0), point(1.0, 0.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        assert_eq!(scan(&board).total(), 0);
    }

    #[test]
    fn a_stroke_whose_aperture_crosses_the_border_is_grouped() {
        let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
        border.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(10_000),
            &[
                point(0.0, 0.0),
                point(10.0, 0.0),
                point(10.0, 5.0),
                point(0.0, 5.0),
                point(0.0, 0.0),
            ],
            &[],
        );
        let mut scribe = Layer::new("ScribeRez", LayerKind::Other, LayerSide::None);
        scribe.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(300_000),
            &[point(0.06, 0.06), point(0.06, 4.94)],
            &[],
        );
        let mut board = Board::new();
        board.push(border);
        board.push(scribe);

        let groups = outside_border(&board);
        assert_eq!(groups.len(), 1, "the outline itself is not an overshoot");
        assert_eq!(groups[0].layer, "ScribeRez");
        assert_eq!(groups[0].kind, "trace");
        assert_eq!(groups[0].count, 1);
        assert_eq!(groups[0].overshoot, 90_000);
        assert_eq!(groups[0].position, [60_000, 60_000]);
    }

    #[test]
    fn a_board_without_an_outline_has_no_outside() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(0.0, 0.0), point(100.0, 0.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        assert!(outside_border(&board).is_empty());
    }
}
