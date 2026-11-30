//! Widen: one width change applied to every collected object.

use super::*;

/// Widens every collected object by `delta` nanometres, in one undo step.
///
/// Each object keeps its own width and takes the same change: Nudge moves the
/// whole set, so Widen must not make one object's width the width of all. The
/// lower clamp is the same one millimetre `set_width` uses. A target that names
/// a missing layer or object is an error, like [`set_width`].
pub fn widen_many(
    board: &mut Board,
    history: &mut History,
    targets: &[(usize, usize)],
    delta: i64,
) -> Result<usize, EditError> {
    let mut changes = Vec::with_capacity(targets.len());
    for &(layer, object) in targets {
        if changes
            .iter()
            .any(|change: &Change| change.layer == layer && change.object == object)
        {
            continue;
        }
        let layer_ref = board.layers.get(layer).ok_or(EditError::NoLayer(layer))?;
        let before =
            Snapshot::capture(layer_ref, object).ok_or(EditError::NoObject { layer, object })?;
        let width = Nm::new((before.object.width.get() + delta).max(1_000));
        let after = Snapshot {
            object: GraphicObject {
                width,
                ..before.object
            },
            points: before.points.clone(),
            holes: before.holes.clone(),
        };
        changes.push(Change {
            layer,
            object,
            before,
            after,
        });
    }
    let count = changes.len();
    for change in &changes {
        change
            .after
            .restore(&mut board.layers[change.layer], change.object);
    }
    history.push(Commit {
        label: "widen".to_owned(),
        changes,
        ..Commit::default()
    });
    Ok(count)
}
