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
}
