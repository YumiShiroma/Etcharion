//! Editing commands with undo and redo.
//!
//! Every command is a list of object snapshots: the geometry before and after.
//! Applying a command writes the "after" state; undoing writes the "before"
//! state back. Because [`etcharion_model::Layer::replace_object`] appends new
//! points instead of rewriting the old range, a snapshot is just a copy of the
//! object plus its points, and restoring it never invalidates another snapshot.
//!
//! The cost is arena growth: each edit keeps both versions alive. The history is
//! bounded, and a session that edits a million-object board heavily will hold
//! the touched objects twice. That is the trade for a three-line undo.

use etcharion_model::{Board, GraphicObject, Layer, Nm, Point};
use thiserror::Error;

/// A point-in-time copy of one object.
#[derive(Clone, Debug)]
pub struct Snapshot {
    /// The object record.
    pub object: GraphicObject,
    /// Its points.
    pub points: Vec<Point>,
    /// Its holes.
    pub holes: Vec<Vec<Point>>,
}

impl Snapshot {
    /// Captures an object from a layer.
    #[must_use]
    pub fn capture(layer: &Layer, index: usize) -> Option<Self> {
        let object = *layer.objects.get(index)?;
        let points = layer.object_points(&object).to_vec();
        let holes = layer.object_holes(&object).map(<[Point]>::to_vec).collect();
        Some(Self {
            object,
            points,
            holes,
        })
    }

    pub(crate) fn restore(&self, layer: &mut Layer, index: usize) {
        let holes = self.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        layer.replace_object(
            index,
            etcharion_model::ObjectSpec {
                kind: self.object.kind,
                aperture: self.object.aperture,
                width: self.object.width,
                clear: self.object.clear,
            },
            &self.points,
            &holes,
        );
    }
}

/// One object's change inside a command.
#[derive(Clone, Debug)]
pub struct Change {
    /// Layer index.
    pub layer: usize,
    /// Object index.
    pub object: usize,
    /// State before the command.
    pub before: Snapshot,
    /// State after the command.
    pub after: Snapshot,
}

/// One object appended after the existing ones.
#[derive(Clone, Debug)]
pub struct Added {
    /// Layer index.
    pub layer: usize,
    /// Object record.
    pub object: GraphicObject,
    /// Its points.
    pub points: Vec<Point>,
    /// Its holes.
    pub holes: Vec<Vec<Point>>,
}

/// One undoable step.
#[derive(Clone, Debug)]
pub struct Commit {
    /// What the user asked for, shown in the interface.
    pub label: String,
    /// Per-object changes.
    pub changes: Vec<Change>,
    /// Object count per layer before a structural change.
    pub base_len: Vec<(usize, usize)>,
    /// Objects removed by a structural change, kept for undo.
    pub removed: Vec<Added>,
    /// Objects appended by a structural change.
    pub added: Vec<Added>,
}

/// The undo and redo stacks.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Commit>,
    redo: Vec<Commit>,
    limit: usize,
}

impl History {
    /// Creates a history bounded to `limit` steps.
    #[must_use]
    pub fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit: limit.max(1),
        }
    }

    /// Number of undoable steps.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.undo.len()
    }

    /// Number of redoable steps.
    #[must_use]
    pub fn redo_depth(&self) -> usize {
        self.redo.len()
    }

    /// Records an already-applied commit.
    pub fn push(&mut self, commit: Commit) {
        self.undo.push(commit);
        self.redo.clear();
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
    }

    /// Undoes the last step. Returns its label.
    pub fn undo(&mut self, board: &mut Board) -> Option<String> {
        let commit = self.undo.pop()?;
        for change in commit.changes.iter().rev() {
            if let Some(layer) = board.layers.get_mut(change.layer) {
                change.before.restore(layer, change.object);
            }
        }
        // A structural commit rebuilds the layer from its recorded base.
        for (layer_index, len) in commit.base_len.iter().rev() {
            if let Some(layer) = board.layers.get_mut(*layer_index) {
                layer.truncate_objects(*len);
            }
        }
        for removed in &commit.removed {
            if let Some(layer) = board.layers.get_mut(removed.layer) {
                let holes = removed.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
                layer.add_object_with_polarity(
                    removed.object.kind,
                    removed.object.aperture,
                    removed.object.width,
                    &removed.points,
                    &holes,
                    removed.object.clear,
                );
            }
        }

        let label = commit.label.clone();
        self.redo.push(commit);
        Some(label)
    }

    /// Redoes the last undone step. Returns its label.
    pub fn redo(&mut self, board: &mut Board) -> Option<String> {
        let commit = self.redo.pop()?;
        for change in &commit.changes {
            if let Some(layer) = board.layers.get_mut(change.layer) {
                change.after.restore(layer, change.object);
            }
        }
        for (layer_index, len) in &commit.base_len {
            if let Some(layer) = board.layers.get_mut(*layer_index) {
                layer.truncate_objects(*len);
            }
        }
        for added in &commit.added {
            if let Some(layer) = board.layers.get_mut(added.layer) {
                let holes = added.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
                layer.add_object_with_polarity(
                    added.object.kind,
                    added.object.aperture,
                    added.object.width,
                    &added.points,
                    &holes,
                    added.object.clear,
                );
            }
        }

        let label = commit.label.clone();
        self.undo.push(commit);
        Some(label)
    }
}

/// Errors raised by an edit.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum EditError {
    /// The layer does not exist.
    #[error("layer {0} does not exist")]
    NoLayer(usize),
    /// The object does not exist in the layer.
    #[error("object {object} does not exist in layer {layer}")]
    NoObject {
        /// Layer index.
        layer: usize,
        /// Object index.
        object: usize,
    },
}

/// Rotates a point around a pivot by an angle in degrees.
#[must_use]
pub fn rotate_point(point: Point, pivot: Point, degrees: f64) -> Point {
    let angle = degrees.to_radians();
    let (sin, cos) = angle.sin_cos();
    let dx = (point.x.get() - pivot.x.get()) as f64;
    let dy = (point.y.get() - pivot.y.get()) as f64;
    Point::new(
        Nm::new(pivot.x.get() + (dx * cos - dy * sin).round() as i64),
        Nm::new(pivot.y.get() + (dx * sin + dy * cos).round() as i64),
    )
}

/// Applies a pure point transform to a set of objects and records one commit.
fn transform(
    board: &mut Board,
    history: &mut History,
    label: &str,
    layer_index: usize,
    objects: &[usize],
    apply: impl Fn(Point) -> Point,
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;

    let mut changes = Vec::with_capacity(objects.len());
    for &index in objects {
        let before = Snapshot::capture(layer, index).ok_or(EditError::NoObject {
            layer: layer_index,
            object: index,
        })?;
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

        let after = Snapshot {
            object: before.object,
            points,
            holes,
        };
        changes.push(Change {
            layer: layer_index,
            object: index,
            before,
            after,
        });
    }

    let layer = &mut board.layers[layer_index];
    for change in &changes {
        change.after.restore(layer, change.object);
    }

    let count = changes.len();
    history.push(Commit {
        label: label.to_owned(),
        changes,
        base_len: Vec::new(),
        removed: Vec::new(),
        added: Vec::new(),
    });
    Ok(count)
}

/// Translates objects by a delta in nanometres.
///
/// # Errors
///
/// Returns [`EditError`] when a layer or object is missing.
pub fn translate(
    board: &mut Board,
    history: &mut History,
    layer: usize,
    objects: &[usize],
    dx: Nm,
    dy: Nm,
) -> Result<usize, EditError> {
    transform(board, history, "move", layer, objects, |point| {
        Point::new(point.x + dx, point.y + dy)
    })
}

/// Rotates objects around a pivot.
///
/// # Errors
///
/// Returns [`EditError`] when a layer or object is missing.
pub fn rotate(
    board: &mut Board,
    history: &mut History,
    layer: usize,
    objects: &[usize],
    pivot: Point,
    degrees: f64,
) -> Result<usize, EditError> {
    transform(board, history, "rotate", layer, objects, |point| {
        rotate_point(point, pivot, degrees)
    })
}

/// Mirrors objects across a vertical (`horizontal == false`) or horizontal axis
/// through `pivot`.
///
/// # Errors
///
/// Returns [`EditError`] when a layer or object is missing.
pub fn mirror(
    board: &mut Board,
    history: &mut History,
    layer: usize,
    objects: &[usize],
    pivot: Point,
    horizontal: bool,
) -> Result<usize, EditError> {
    transform(board, history, "mirror", layer, objects, |point| {
        if horizontal {
            Point::new(point.x, Nm::new(2 * pivot.y.get() - point.y.get()))
        } else {
            Point::new(Nm::new(2 * pivot.x.get() - point.x.get()), point.y)
        }
    })
}

/// Deletes objects by clearing their geometry.
///
/// The object record stays in place with zero points, so other snapshots keep
/// their indices. Renderers and picking already skip empty objects.
///
/// # Errors
///
/// Returns [`EditError`] when a layer or object is missing.
pub fn delete(
    board: &mut Board,
    history: &mut History,
    layer: usize,
    objects: &[usize],
) -> Result<usize, EditError> {
    let layer_ref = board.layers.get(layer).ok_or(EditError::NoLayer(layer))?;

    let mut changes = Vec::with_capacity(objects.len());
    for &index in objects {
        let before = Snapshot::capture(layer_ref, index).ok_or(EditError::NoObject {
            layer,
            object: index,
        })?;
        let after = Snapshot {
            object: before.object,
            points: Vec::new(),
            holes: Vec::new(),
        };
        changes.push(Change {
            layer,
            object: index,
            before,
            after,
        });
    }

    let layer_ref = &mut board.layers[layer];
    for change in &changes {
        change.after.restore(layer_ref, change.object);
    }

    let count = changes.len();
    history.push(Commit {
        label: "delete".to_owned(),
        changes,
        base_len: Vec::new(),
        removed: Vec::new(),
        added: Vec::new(),
    });
    Ok(count)
}

/// Sets the stroke width of objects.
///
/// # Errors
///
/// Returns [`EditError`] when a layer or object is missing.
pub fn set_width(
    board: &mut Board,
    history: &mut History,
    layer: usize,
    objects: &[usize],
    width: Nm,
) -> Result<usize, EditError> {
    let layer_ref = board.layers.get(layer).ok_or(EditError::NoLayer(layer))?;

    let mut changes = Vec::with_capacity(objects.len());
    for &index in objects {
        let before = Snapshot::capture(layer_ref, index).ok_or(EditError::NoObject {
            layer,
            object: index,
        })?;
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
            object: index,
            before,
            after,
        });
    }

    let layer_ref = &mut board.layers[layer];
    for change in &changes {
        change.after.restore(layer_ref, change.object);
    }

    let count = changes.len();
    history.push(Commit {
        label: "width".to_owned(),
        changes,
        base_len: Vec::new(),
        removed: Vec::new(),
        added: Vec::new(),
    });
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{LayerKind, LayerSide, ObjectKind};

    fn board() -> Board {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(100_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(0)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn translate_moves_points_and_undo_restores_them() {
        let mut board = board();
        let mut history = History::new(10);

        translate(
            &mut board,
            &mut history,
            0,
            &[0],
            Nm::new(500),
            Nm::new(250),
        )
        .unwrap();
        let moved = board.layers[0].object_points(&board.layers[0].objects[0])[0];
        assert_eq!(moved, Point::new(Nm::new(500), Nm::new(250)));

        history.undo(&mut board).unwrap();
        let restored = board.layers[0].object_points(&board.layers[0].objects[0])[0];
        assert_eq!(restored, Point::new(Nm::new(0), Nm::new(0)));

        history.redo(&mut board).unwrap();
        let again = board.layers[0].object_points(&board.layers[0].objects[0])[0];
        assert_eq!(again, Point::new(Nm::new(500), Nm::new(250)));
    }

    #[test]
    fn rotate_is_exact_for_right_angles() {
        let mut board = board();
        let mut history = History::new(10);
        rotate(
            &mut board,
            &mut history,
            0,
            &[0],
            Point::new(Nm::new(0), Nm::new(0)),
            90.0,
        )
        .unwrap();

        let end = board.layers[0].object_points(&board.layers[0].objects[0])[1];
        assert_eq!(end, Point::new(Nm::new(0), Nm::new(1_000_000)));
    }

    #[test]
    fn delete_empties_the_object_and_keeps_the_index() {
        let mut board = board();
        let mut history = History::new(4);
        delete(&mut board, &mut history, 0, &[0]).unwrap();

        assert_eq!(board.layers[0].objects.len(), 1);
        assert_eq!(board.layers[0].objects[0].len, 0);
        assert!(
            board.layers[0]
                .object_bounds(&board.layers[0].objects[0])
                .is_none()
        );

        history.undo(&mut board).unwrap();
        assert_eq!(board.layers[0].objects[0].len, 2);
    }

    #[test]
    fn the_history_is_bounded() {
        let mut board = board();
        let mut history = History::new(2);
        for _ in 0..5 {
            translate(&mut board, &mut history, 0, &[0], Nm::new(10), Nm::new(0)).unwrap();
        }
        assert_eq!(history.depth(), 2);
    }

    #[test]
    fn a_new_edit_clears_redo() {
        let mut board = board();
        let mut history = History::new(10);
        translate(&mut board, &mut history, 0, &[0], Nm::new(10), Nm::new(0)).unwrap();
        history.undo(&mut board);
        assert_eq!(history.redo_depth(), 1);
        translate(&mut board, &mut history, 0, &[0], Nm::new(20), Nm::new(0)).unwrap();
        assert_eq!(history.redo_depth(), 0);
    }

    #[test]
    fn a_missing_object_is_an_error() {
        let mut board = board();
        let mut history = History::new(10);
        assert!(matches!(
            translate(&mut board, &mut history, 0, &[7], Nm::ZERO, Nm::ZERO),
            Err(EditError::NoObject { .. })
        ));
    }
}
