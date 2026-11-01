//! Film compensation.
//!
//! Etching undercuts copper and lamination shrinks the panel, so the film a
//! photoplotter writes is not the artwork: copper is grown by a small offset and
//! the whole film is scaled about a datum. This module applies both and reports
//! what it skipped.
//!
//! Regions are scaled but not grown: offsetting a filled polygon needs the
//! outline offset kernel, which is a separate operation. They are counted, not
//! silently left alone.

use etcharion_model::{ApertureShape, Board, LayerKind, Nm, ObjectKind, ObjectSpec, Point};
use thiserror::Error;

/// What a compensation pass touched.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilmSummary {
    /// Layers compensated.
    pub layers: usize,
    /// Objects whose geometry moved.
    pub objects: usize,
    /// Apertures grown.
    pub apertures: usize,
    /// Regions that were scaled but not grown.
    pub regions_not_grown: usize,
}

/// A compensation failure.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum FilmError {
    /// Scale or offset would produce degenerate geometry.
    #[error("scale must be positive and offset must be sane")]
    InvalidParameters,
}

/// Applies film compensation to every copper layer.
///
/// `offset_nm` grows copper symmetrically; `scale` multiplies every coordinate
/// about the board origin, which is the datum a photoplotter uses.
///
/// # Errors
///
/// Returns [`FilmError`] when the scale is not positive.
pub fn compensate(board: &mut Board, offset_nm: i64, scale: f64) -> Result<FilmSummary, FilmError> {
    if !(scale.is_finite() && scale > 0.0) {
        return Err(FilmError::InvalidParameters);
    }

    let mut summary = FilmSummary::default();

    for layer in board.layers.iter_mut() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        summary.layers += 1;

        let codes = layer.apertures.keys().copied().collect::<Vec<_>>();
        for code in codes {
            let Some(aperture) = layer.apertures.get(&code).cloned() else {
                continue;
            };
            if let Some(shape) = grow(&aperture.shape, offset_nm) {
                layer
                    .apertures
                    .insert(code, etcharion_model::Aperture { code, shape });
                summary.apertures += 1;
            }
        }

        for index in 0..layer.objects.len() {
            let object = layer.objects[index];
            if object.len == 0 {
                continue;
            }
            let points = layer
                .object_points(&object)
                .iter()
                .map(|point| scaled(*point, scale))
                .collect::<Vec<_>>();
            let holes = layer
                .object_holes(&object)
                .map(|ring| {
                    ring.iter()
                        .map(|point| scaled(*point, scale))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let hole_slices = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();

            let width = if matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
                Nm::new((object.width.get() + offset_nm * 2).max(1))
            } else {
                object.width
            };

            if object.kind == ObjectKind::Region && offset_nm != 0 {
                summary.regions_not_grown += 1;
            }

            layer.replace_object(
                index,
                ObjectSpec {
                    kind: object.kind,
                    aperture: object.aperture,
                    width,
                    clear: object.clear,
                },
                &points,
                &hole_slices,
            );
            summary.objects += 1;
        }
    }

    Ok(summary)
}

fn scaled(point: Point, scale: f64) -> Point {
    Point::new(
        Nm::new((point.x.get() as f64 * scale).round() as i64),
        Nm::new((point.y.get() as f64 * scale).round() as i64),
    )
}

fn grow(shape: &ApertureShape, offset_nm: i64) -> Option<ApertureShape> {
    if offset_nm == 0 {
        return None;
    }
    let twice = offset_nm * 2;
    let grown = |value: Nm| -> Option<Nm> {
        let result = value.get() + twice;
        (result > 0).then_some(Nm::new(result))
    };
    match shape {
        ApertureShape::Circle { diameter } => Some(ApertureShape::Circle {
            diameter: grown(*diameter)?,
        }),
        ApertureShape::Rectangle { width, height, .. } => Some(ApertureShape::Rectangle {
            width: grown(*width)?,
            height: grown(*height)?,
            rotation: etcharion_model::Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: etcharion_model::Nm::ZERO,
        }),
        ApertureShape::Obround { width, height, .. } => Some(ApertureShape::Obround {
            width: grown(*width)?,
            height: grown(*height)?,
            rotation: etcharion_model::Deg::ZERO,
        }),
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } => Some(ApertureShape::RoundedRectangle {
            width: grown(*width)?,
            height: grown(*height)?,
            radius: Nm::new((radius.get() + offset_nm).max(0)),
            rotation: *rotation,
        }),
        ApertureShape::Polygon { .. }
        | ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, Layer, LayerSide};

    fn board() -> Board {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(1_000_000), Nm::new(0)),
                Point::new(Nm::new(2_000_000), Nm::new(0)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn scaling_moves_every_coordinate() {
        let mut board = board();
        compensate(&mut board, 0, 2.0).unwrap();
        let point = board.layers[0].object_points(&board.layers[0].objects[0])[1];
        assert_eq!(point, Point::new(Nm::new(4_000_000), Nm::new(0)));
    }

    #[test]
    fn offset_grows_the_stroke_and_the_aperture() {
        let mut board = board();
        compensate(&mut board, 25_000, 1.0).unwrap();
        assert_eq!(board.layers[0].objects[0].width.get(), 250_000);
        match board.layers[0].apertures[&10].shape {
            ApertureShape::Circle { diameter } => assert_eq!(diameter.get(), 1_050_000),
            ref other => panic!("expected a circle, got {other:?}"),
        }
    }

    #[test]
    fn a_zero_scale_is_rejected() {
        let mut board = board();
        assert_eq!(
            compensate(&mut board, 0, 0.0),
            Err(FilmError::InvalidParameters)
        );
    }
}
