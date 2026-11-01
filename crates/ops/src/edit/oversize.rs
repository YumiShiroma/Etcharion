//! Oversize and undersize: grow or shrink what is selected.
//!
//! The command is dimensional, not positional: a trace gets a wider or narrower
//! stroke, a pad gets a larger or smaller aperture. Because an aperture is shared
//! by every flash of its D-code, a resized pad gets an aperture of its own — the
//! new size is looked up among the existing ones first so a repeated command does
//! not litter the table.

use super::*;
use etcharion_model::{Aperture, ApertureShape};

/// The size a shape takes after the command.
///
/// `grow` is the change of the dimension itself — a pad of 0.8 mm told to grow by
/// −0.05 mm is 0.75 mm across, not 0.7 — and `percent` scales that original size.
/// Both are applied, so a dialog that uses one can leave the other neutral.
#[must_use]
pub(super) fn resized(shape: &ApertureShape, grow: Nm, percent: f64) -> Option<ApertureShape> {
    let scale = |value: Nm| {
        let scaled = value.get() as f64 * percent / 100.0;
        Nm::new((scaled.round() as i64).max(1))
    };
    let size = |value: Nm| Nm::new((scale(value).get() + grow.get()).max(1_000));
    Some(match shape {
        ApertureShape::Circle { diameter } => ApertureShape::Circle {
            diameter: size(*diameter),
        },
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            corner,
            mirror,
            corner_size,
        } => ApertureShape::Rectangle {
            width: size(*width),
            height: size(*height),
            rotation: *rotation,
            corner: *corner,
            mirror: *mirror,
            corner_size: *corner_size,
        },
        ApertureShape::Obround {
            width,
            height,
            rotation,
        } => ApertureShape::Obround {
            width: size(*width),
            height: size(*height),
            rotation: *rotation,
        },
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } => ApertureShape::RoundedRectangle {
            width: size(*width),
            height: size(*height),
            radius: size(*radius),
            rotation: *rotation,
        },
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation,
        } => ApertureShape::Polygon {
            diameter: size(*diameter),
            vertices: *vertices,
            rotation: *rotation,
        },
        _ => return None,
    })
}

/// Grows (`grow` positive) or shrinks the selected traces and pads.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] or [`EditError::NoObject`] when a target is
/// missing.
pub fn oversize(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    objects: &[usize],
    grow: Nm,
    percent: f64,
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    let mut changes = Vec::new();
    let mut apertures = layer.apertures.clone();
    for &index in objects {
        let before = Snapshot::capture(layer, index).ok_or(EditError::NoObject {
            layer: layer_index,
            object: index,
        })?;
        let after = match before.object.kind {
            ObjectKind::Trace | ObjectKind::Arc => {
                let width = Nm::new(
                    (before.object.width.get() as f64 * percent / 100.0).round() as i64
                        + grow.get(),
                );
                Snapshot {
                    object: GraphicObject {
                        width: Nm::new(width.get().max(1_000)),
                        ..before.object
                    },
                    points: before.points.clone(),
                    holes: before.holes.clone(),
                }
            }
            ObjectKind::Flash => {
                let Some(current) = layer.apertures.get(&before.object.aperture) else {
                    continue;
                };
                let Some(shape) = resized(&current.shape, grow, percent) else {
                    continue;
                };
                let code = match apertures
                    .values()
                    .find(|aperture| aperture.shape == shape)
                    .map(|aperture| aperture.code)
                {
                    Some(code) => code,
                    None => {
                        let code = apertures.keys().next_back().copied().unwrap_or(9) + 1;
                        apertures.insert(code, Aperture { code, shape });
                        code
                    }
                };
                Snapshot {
                    object: GraphicObject {
                        aperture: code,
                        ..before.object
                    },
                    points: before.points.clone(),
                    holes: before.holes.clone(),
                }
            }
            ObjectKind::Region => continue,
        };
        changes.push(Change {
            layer: layer_index,
            object: index,
            before,
            after,
        });
    }

    let layer = &mut board.layers[layer_index];
    layer.apertures = apertures;
    for change in &changes {
        change.after.restore(layer, change.object);
    }
    let count = changes.len();
    history.push(Commit {
        label: "oversize".to_owned(),
        changes,
        ..Commit::default()
    });
    Ok(count)
}
