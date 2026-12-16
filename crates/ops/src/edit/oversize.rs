//! Oversize and undersize: grow or shrink what is selected.
//!
//! The command is dimensional, not positional: a trace gets a wider or narrower
//! stroke, a pad gets a larger or smaller aperture. Because an aperture is shared
//! by every flash of its D-code, a resized pad gets an aperture of its own — the
//! new size is looked up among the existing ones first so a repeated command does
//! not litter the table.
//!
//! The result lands either in place or on a new layer. The second form is the
//! reference's "destination" choice: the resized copies go to a layer of their
//! own at exactly the source coordinates, and the source keeps its size, so the
//! two versions can be compared or used separately.

use super::*;
use etcharion_model::{Aperture, ApertureShape};
use std::collections::BTreeMap;

/// The size a shape takes after the command.
///
/// `grow` is the change of the dimension itself — a pad of 0.8 mm told to grow by
/// −0.05 mm is 0.75 mm across, not 0.7 — and `percent` scales that original size.
/// Both are applied, so a dialog that uses one can leave the other neutral.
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
        ApertureShape::Donut {
            width,
            height,
            thickness,
            rotation,
        } => ApertureShape::Donut {
            width: size(*width),
            height: size(*height),
            thickness: size(*thickness),
            rotation: *rotation,
        },
        ApertureShape::Thermal {
            outer,
            inner,
            spokes,
            spoke_angle,
            gap,
            rotation,
        } => ApertureShape::Thermal {
            outer: size(*outer),
            inner: size(*inner),
            spokes: *spokes,
            spoke_angle: *spoke_angle,
            gap: size(*gap),
            rotation: *rotation,
        },
        ApertureShape::DPack {
            width,
            height,
            gap_x,
            gap_y,
            columns,
            rows,
            corner,
            rotation,
        } => ApertureShape::DPack {
            width: size(*width),
            height: size(*height),
            gap_x: size(*gap_x),
            gap_y: size(*gap_y),
            columns: *columns,
            rows: *rows,
            corner: size(*corner),
            rotation: *rotation,
        },
        ApertureShape::HomePlate {
            width,
            height,
            cut,
            corner_radius,
            rotation,
            variant,
        } => ApertureShape::HomePlate {
            width: size(*width),
            height: size(*height),
            cut: size(*cut),
            corner_radius: size(*corner_radius),
            rotation: *rotation,
            variant: *variant,
        },
        _ => return None,
    })
}

/// The resized copies and the aperture table that defines them.
struct Copies {
    /// Object index in the source layer and its resized state.
    after: Vec<(usize, Snapshot)>,
    /// The source's table plus any aperture the resize had to add.
    apertures: BTreeMap<u32, Aperture>,
}

/// Measures every selected object and leaves the geometry untouched.
fn measure(
    board: &Board,
    layer_index: usize,
    objects: &[usize],
    grow: Nm,
    percent: f64,
) -> Result<Copies, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    let mut apertures = layer.apertures.clone();
    let mut after = Vec::new();
    for &index in objects {
        let (_, before) = capture_in(board, layer_index, index)?;
        let object = match before.object.kind {
            ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon => {
                let width = (before.object.width.get() as f64 * percent / 100.0).round() as i64
                    + grow.get();
                GraphicObject {
                    width: Nm::new(width.max(1_000)),
                    ..before.object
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
                    None => etcharion_model::alloc_aperture(&mut apertures, shape),
                };
                GraphicObject {
                    aperture: code,
                    ..before.object
                }
            }
            ObjectKind::Region => continue,
        };
        after.push((
            index,
            Snapshot {
                object,
                points: before.points,
                holes: before.holes,
            },
        ));
    }
    Ok(Copies { after, apertures })
}

/// Grows (`grow` positive) or shrinks the selected traces and pads in place.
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
    let Copies { after, apertures } = measure(board, layer_index, objects, grow, percent)?;
    board.layers[layer_index].apertures = apertures;
    let mut changes = Vec::with_capacity(after.len());
    for (index, snapshot) in after {
        let (_, before) = capture_in(board, layer_index, index)?;
        let layer = &mut board.layers[layer_index];
        snapshot.restore(layer, index);
        changes.push(Change {
            layer: layer_index,
            object: index,
            before,
            after: snapshot,
        });
    }
    let count = changes.len();
    history.push(Commit {
        label: "oversize".to_owned(),
        changes,
        ..Commit::default()
    });
    Ok(count)
}

/// Copies the selected objects, resized, onto a new layer at the same
/// coordinates.
///
/// The source layer keeps its geometry and its size; the copy carries the type,
/// side and colours of the source, and only the apertures its objects use. The
/// whole operation is one commit, so undo removes the layer in one step.
///
/// Returns the new layer's index, or `None` when nothing in the selection can be
/// resized — no layer is created for an empty result.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] or [`EditError::NoObject`] when a target is
/// missing.
pub fn oversize_to_new_layer(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    objects: &[usize],
    grow: Nm,
    percent: f64,
    name: &str,
) -> Result<Option<usize>, EditError> {
    let source = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    let (ty, side, colors) = (source.ty, source.side, source.colors);
    let Copies { after, apertures } = measure(board, layer_index, objects, grow, percent)?;
    if after.is_empty() {
        return Ok(None);
    }

    let mut layer = Layer::with_type(unique_name(board, name), ty, side);
    layer.colors = colors;
    for (_, snapshot) in &after {
        if snapshot.object.aperture != 0
            && let Some(aperture) = apertures.get(&snapshot.object.aperture)
        {
            layer.apertures.insert(aperture.code, aperture.clone());
        }
        let holes = snapshot.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        layer.add_object_with_polarity(
            snapshot.object.kind,
            snapshot.object.aperture,
            snapshot.object.width,
            &snapshot.points,
            &holes,
            snapshot.object.clear,
        );
    }

    let index = board.layers.len();
    board.push(layer.clone());
    history.push(Commit::layers(
        "oversize",
        vec![LayerEdit {
            index,
            before: None,
            after: Some(layer),
        }],
    ));
    Ok(Some(index))
}

/// A layer name no other layer wears: the base, then `base 2`, `base 3`…
fn unique_name(board: &Board, base: &str) -> String {
    let base = match base.trim() {
        "" => "Resized layer",
        trimmed => trimmed,
    };
    let taken = |candidate: &str| {
        board
            .layers
            .iter()
            .any(|layer| layer.name.eq_ignore_ascii_case(candidate))
    };
    if !taken(base) {
        return base.to_owned();
    }
    let mut number = 2;
    loop {
        let candidate = format!("{base} {number}");
        if !taken(&candidate) {
            return candidate;
        }
        number += 1;
    }
}
