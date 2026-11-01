//! Probe access points.
//!
//! A test point here is a copper pad large enough for a probe. The selection is
//! geometric and does not guess fixture access: it lists candidates with their
//! position, size, layer and net, and leaves the fixture decision to the caller.

use etcharion_model::{Board, LayerKind, ObjectKind};
use serde::{Deserialize, Serialize};

/// One candidate probe point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TestPoint {
    /// Position in nanometres.
    pub position: [i64; 2],
    /// Smaller pad dimension.
    pub diameter_nm: i64,
    /// Layer that carries the pad.
    pub layer: String,
    /// Layer index in the board.
    pub layer_index: usize,
    /// Object index on the layer.
    pub object: usize,
    /// Net id, when connectivity was supplied.
    pub net: Option<u32>,
}

/// Selects one candidate per position from the topmost copper pad that is large
/// enough.
#[must_use]
pub fn select(board: &Board, minimum_nm: i64) -> Vec<TestPoint> {
    let mut points: Vec<TestPoint> = Vec::new();
    let mut seen: std::collections::BTreeSet<(i64, i64)> = std::collections::BTreeSet::new();

    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        for (object_index, object) in layer.objects.iter().enumerate() {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(point) = layer.object_points(object).first() else {
                continue;
            };
            let Some(aperture) = layer.apertures.get(&object.aperture) else {
                continue;
            };
            let Some(diameter) = pad_dimension(&aperture.shape) else {
                continue;
            };
            if diameter < minimum_nm {
                continue;
            }
            if !seen.insert((point.x.get(), point.y.get())) {
                continue;
            }
            points.push(TestPoint {
                position: [point.x.get(), point.y.get()],
                diameter_nm: diameter,
                layer: layer.name.clone(),
                layer_index,
                object: object_index,
                net: None,
            });
        }
    }

    points.sort_by(|left, right| {
        (left.position[1], left.position[0]).cmp(&(right.position[1], right.position[0]))
    });
    points
}

fn pad_dimension(shape: &etcharion_model::ApertureShape) -> Option<i64> {
    use etcharion_model::ApertureShape;
    match shape {
        ApertureShape::Circle { diameter } => Some(diameter.get()),
        ApertureShape::Rectangle { width, height, .. }
        | ApertureShape::Obround { width, height, .. }
        | ApertureShape::RoundedRectangle { width, height, .. } => {
            Some(width.get().min(height.get()))
        }
        _ => None,
    }
}

/// Marker so a caller can use the module's minimum without importing `Nm`.
pub const DEFAULT_MINIMUM_MM: f64 = 1.0;
/// Default minimum converted to nanometres.
#[must_use]
pub fn default_minimum_nm() -> i64 {
    (DEFAULT_MINIMUM_MM * 1_000_000.0) as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, Layer, LayerSide, Nm, Point};

    fn board() -> Board {
        let mut top = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        top.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_500_000),
                },
            },
        );
        top.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(1_000_000), Nm::new(1_000_000))],
            &[],
        );

        let mut bottom = Layer::new("B.Cu", LayerKind::Copper, LayerSide::Bottom);
        bottom.apertures.insert(
            11,
            Aperture {
                code: 11,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_500_000),
                },
            },
        );
        bottom.add_object(
            ObjectKind::Flash,
            11,
            Nm::ZERO,
            &[Point::new(Nm::new(1_000_000), Nm::new(1_000_000))],
            &[],
        );

        let mut small = Layer::new("F.Cu2", LayerKind::Copper, LayerSide::Top);
        small.apertures.insert(
            12,
            Aperture {
                code: 12,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(500_000),
                },
            },
        );
        small.add_object(
            ObjectKind::Flash,
            12,
            Nm::ZERO,
            &[Point::new(Nm::new(5_000_000), Nm::new(5_000_000))],
            &[],
        );

        let mut board = Board::new();
        board.push(top);
        board.push(bottom);
        board.push(small);
        board
    }

    #[test]
    fn a_shared_position_is_listed_once() {
        let points = select(&board(), 1_000_000);
        assert_eq!(points.len(), 1);
        assert_eq!(points[0].layer, "F.Cu");
    }

    #[test]
    fn a_small_pad_is_not_a_test_point() {
        let points = select(&board(), 1_000_000);
        assert!(points.iter().all(|point| point.diameter_nm >= 1_000_000));
    }
}
