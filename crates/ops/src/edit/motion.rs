//! The shared point transform behind move, rotate and mirror.
//!
//! Every transform records one snapshot per object and, for a flash, moves its
//! aperture to a turned or mirrored D-code on a working copy of the layer
//! table that is written back before the objects are restored.

use super::flash::{mirror_aperture, turn_aperture};
use super::*;

/// What a point transform does to each `Flash` aperture.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ShapeTransform {
    /// Leave apertures as they are.
    None,
    /// Turn each aperture by quarter turns, both for right-angle rotations.
    Rotate(i32),
    /// Reflect each aperture across the given axis.
    Mirror(Mirror),
}

/// Applies a pure point transform to objects on any layer, as one commit.
///
/// `flips_arc` says the transform reverses orientation, which a mirror does:
/// the arc hint has to follow its samples or the arc reopens as chords.
///
/// `shape` turns or reflects each `Flash` aperture with the points: a
/// right-angle rotation or any mirror changes a pad's opening, while a
/// non-multiple of 90° rotation leaves the aperture as it was. New shapes are
/// allocated on a working copy of each affected layer's table and written back
/// once; undo restores the old D-code, and the created aperture stays unused in
/// the table like `draw_to_flash` documents.
pub(super) fn transform_targets(
    board: &mut Board,
    history: &mut History,
    label: &str,
    targets: &[(usize, usize)],
    flips_arc: bool,
    shape: ShapeTransform,
    apply: impl Fn(Point) -> Point,
) -> Result<usize, EditError> {
    let mut changes = Vec::with_capacity(targets.len());
    let mut apertures: BTreeMap<usize, BTreeMap<u32, Aperture>> = BTreeMap::new();
    for &(layer_index, object) in targets {
        let (_, before) = capture_in(board, layer_index, object)?;
        let points = before
            .points
            .iter()
            .copied()
            .map(&apply)
            .collect::<Vec<_>>();
        let holes = before
            .holes
            .iter()
            .map(|ring| ring.iter().copied().map(&apply).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        let arc = before.object.arc.map(|spec| ArcSpec {
            centre: apply(spec.centre),
            clockwise: spec.clockwise != flips_arc,
        });
        let mut after_object = GraphicObject {
            arc,
            ..before.object
        };
        if shape != ShapeTransform::None && before.object.kind == ObjectKind::Flash {
            let table = apertures
                .entry(layer_index)
                .or_insert_with(|| board.layers[layer_index].apertures.clone());
            let code = match shape {
                ShapeTransform::None => Some(before.object.aperture),
                ShapeTransform::Rotate(quarter) => {
                    turn_aperture(table, before.object.aperture, quarter)
                }
                ShapeTransform::Mirror(axis) => {
                    mirror_aperture(table, before.object.aperture, axis)
                }
            };
            if let Some(code) = code {
                after_object.aperture = code;
            }
        }

        let after = Snapshot {
            object: after_object,
            points,
            holes,
        };
        changes.push(Change {
            layer: layer_index,
            object,
            before,
            after,
        });
    }

    for (layer_index, table) in apertures {
        if let Some(layer) = board.layers.get_mut(layer_index) {
            layer.apertures = table;
        }
    }
    for change in &changes {
        if let Some(layer) = board.layers.get_mut(change.layer) {
            change.after.restore(layer, change.object);
        }
    }

    let count = changes.len();
    history.push(Commit {
        label: label.to_owned(),
        changes,
        ..Commit::default()
    });
    Ok(count)
}
