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

use etcharion_model::{
    Board, Component, ComponentPin, GraphicObject, Layer, LayerKind, LayerSide, Library, Nm,
    ObjectKind, Point,
};

use crate::panel::PanelSpec;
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
        // `replace_object` rebuilds the record and leaves attributes at zero;
        // a move must not drop the object's net.
        layer.assign_attributes(index, self.object.attributes);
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

/// A whole layer replaced, inserted or removed by one command.
#[derive(Clone, Debug)]
pub struct LayerEdit {
    /// Layer index.
    pub index: usize,
    /// The layer before the command, absent when it was inserted.
    pub before: Option<Layer>,
    /// The layer after the command, absent when it was removed.
    pub after: Option<Layer>,
}

/// The project library before and after one command.
#[derive(Clone, Debug)]
pub struct LibraryEdit {
    /// Library before the command.
    pub before: Library,
    /// Library after the command.
    pub after: Library,
}

mod align;
mod flash;
mod layer;
mod net;
mod oversize;
mod part;
mod shapes;
mod via;

pub use align::{AlignShift, align_layer};
pub use flash::{draw_to_flash, place_flash};
pub use net::set_net;
pub use oversize::{oversize, oversize_to_new_layer};
pub use part::quick_part;
pub use shapes::{add_polygon, add_regions, add_trace};
pub use via::place_via;

pub use layer::{
    LayerMetaState, add_layer, delete_layer, move_layer, set_aperture_shape, set_layer_colors,
    set_layer_properties, set_layer_type,
};

/// A layer whose name, kind or side changed.
#[derive(Clone, Debug)]
pub struct LayerMeta {
    /// Layer index.
    pub index: usize,
    /// Properties before the command.
    pub before: LayerMetaState,
    /// Properties after the command.
    pub after: LayerMetaState,
}

/// A panel built from the board, kept as its source and specification.
///
/// Redo re-runs the panelizer instead of storing a second copy of the board:
/// `panelize` is deterministic, and a second copy of a large board is the one
/// thing this history must not hold.
#[derive(Clone, Debug)]
pub struct PanelEdit {
    /// The board before panelization.
    pub before: Board,
    /// The specification that produced the panel.
    pub spec: PanelSpec,
}

/// The component list before and after one command.
#[derive(Clone, Debug)]
pub struct ComponentsEdit {
    /// Components before the command.
    pub before: Vec<Component>,
    /// Components after the command.
    pub after: Vec<Component>,
}

/// One undoable step.
#[derive(Clone, Debug, Default)]
pub struct Commit {
    /// What the user asked for, shown in the interface.
    pub label: String,
    /// Whole layers replaced by a heavy command.
    pub layers: Vec<LayerEdit>,
    /// Library contents before and after a library command.
    pub library: Option<LibraryEdit>,
    /// A panel built from the board.
    pub panel: Option<PanelEdit>,
    /// Layer properties changed by a command.
    pub meta: Vec<LayerMeta>,
    /// Per-object changes.
    pub changes: Vec<Change>,
    /// Object count per layer before a structural change.
    pub base_len: Vec<(usize, usize)>,
    /// Objects removed by a structural change, kept for undo.
    pub removed: Vec<Added>,
    /// Objects appended by a structural change.
    pub added: Vec<Added>,
    /// Components before and after a placement command.
    pub components: Option<ComponentsEdit>,
}

/// The undo and redo stacks.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Commit>,
    redo: Vec<Commit>,
    limit: usize,
}

impl Commit {
    /// A commit that replaced, inserted or removed whole layers.
    #[must_use]
    pub fn layers(label: impl Into<String>, layers: Vec<LayerEdit>) -> Self {
        Self {
            label: label.into(),
            layers,
            library: None,
            panel: None,
            meta: Vec::new(),
            changes: Vec::new(),
            base_len: Vec::new(),
            removed: Vec::new(),
            added: Vec::new(),
            components: None,
        }
    }

    /// A commit that changed only the project library.
    #[must_use]
    pub fn library(label: impl Into<String>, before: Library, after: Library) -> Self {
        Self {
            label: label.into(),
            layers: Vec::new(),
            library: Some(LibraryEdit { before, after }),
            panel: None,
            meta: Vec::new(),
            changes: Vec::new(),
            base_len: Vec::new(),
            removed: Vec::new(),
            added: Vec::new(),
            components: None,
        }
    }

    /// A commit that changed layer properties.
    #[must_use]
    pub fn layer_meta(label: impl Into<String>, meta: Vec<LayerMeta>) -> Self {
        Self {
            label: label.into(),
            layers: Vec::new(),
            library: None,
            panel: None,
            meta,
            changes: Vec::new(),
            base_len: Vec::new(),
            removed: Vec::new(),
            added: Vec::new(),
            components: None,
        }
    }

    /// A commit that replaced the board with a panel.
    #[must_use]
    pub fn panel(label: impl Into<String>, before: Board, spec: PanelSpec) -> Self {
        Self {
            label: label.into(),
            layers: Vec::new(),
            library: None,
            panel: Some(PanelEdit { before, spec }),
            meta: Vec::new(),
            changes: Vec::new(),
            base_len: Vec::new(),
            removed: Vec::new(),
            added: Vec::new(),
            components: None,
        }
    }

    /// A commit that added or changed components.
    #[must_use]
    pub fn components(
        label: impl Into<String>,
        before: Vec<Component>,
        after: Vec<Component>,
    ) -> Self {
        Self {
            label: label.into(),
            components: Some(ComponentsEdit { before, after }),
            ..Self::default()
        }
    }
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
        if let Some(panel) = &commit.panel {
            *board = panel.before.clone();
            let label = commit.label.clone();
            self.redo.push(commit);
            return Some(label);
        }
        for edit in commit.layers.iter().rev() {
            apply_layer(board, edit.index, edit.before.as_ref());
        }
        for meta in commit.meta.iter().rev() {
            apply_meta(board, meta.index, &meta.before);
        }
        if let Some(library) = &commit.library {
            board.library = library.before.clone();
        }
        if let Some(components) = &commit.components {
            board.components = components.before.clone();
        }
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
        if let Some(panel) = &commit.panel {
            if let Ok((rebuilt, _)) = crate::panel::panelize(&panel.before, &panel.spec) {
                *board = rebuilt;
            }
            let label = commit.label.clone();
            self.undo.push(commit);
            return Some(label);
        }
        for edit in &commit.layers {
            apply_layer(board, edit.index, edit.after.as_ref());
        }
        for meta in &commit.meta {
            apply_meta(board, meta.index, &meta.after);
        }
        if let Some(library) = &commit.library {
            board.library = library.after.clone();
        }
        if let Some(components) = &commit.components {
            board.components = components.after.clone();
        }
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

/// Writes layer properties back.
fn apply_meta(board: &mut Board, index: usize, state: &LayerMetaState) {
    if let Some(layer) = board.layers.get_mut(index) {
        layer.name.clone_from(&state.name);
        layer.ty = state.ty;
        layer.side = state.side;
    }
}

/// Replaces, inserts or removes one layer.
fn apply_layer(board: &mut Board, index: usize, layer: Option<&Layer>) {
    match layer {
        Some(layer) => {
            if index < board.layers.len() {
                board.layers[index] = layer.clone();
            } else {
                board
                    .layers
                    .insert(index.min(board.layers.len()), layer.clone());
            }
        }
        None => {
            if index < board.layers.len() {
                board.layers.remove(index);
            }
        }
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
    /// A layer name cannot be blank.
    #[error("a layer name cannot be empty")]
    EmptyLayerName,
    /// Two layers cannot share a name.
    #[error("another layer already has this name")]
    DuplicateLayerName,
    /// The aperture is not defined on the layer.
    #[error("aperture D{code} is not defined on layer {layer}")]
    NoAperture {
        /// Layer index.
        layer: usize,
        /// Aperture code.
        code: u32,
    },
    /// A component needs a designator.
    #[error("a component needs a designator")]
    EmptyReference,
    /// Two components cannot share a designator.
    #[error("another component already uses {0}")]
    DuplicateReference(String),
    /// A quick part is built from pads.
    #[error("object {object} on layer {layer} is not a pad")]
    NotAFlash {
        /// Layer index.
        layer: usize,
        /// Object index.
        object: usize,
    },
    /// A via needs copper, a drill layer and positive sizes.
    #[error("a via needs copper, a drill layer and positive sizes")]
    InvalidVia,
    /// A quick part needs at least one pad.
    #[error("a quick part needs at least one pad")]
    NoPads,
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

/// Applies a pure point transform to objects on any layer, as one commit.
fn transform_targets(
    board: &mut Board,
    history: &mut History,
    label: &str,
    targets: &[(usize, usize)],
    apply: impl Fn(Point) -> Point,
) -> Result<usize, EditError> {
    let mut changes = Vec::with_capacity(targets.len());
    for &(layer_index, object) in targets {
        let layer = board
            .layers
            .get(layer_index)
            .ok_or(EditError::NoLayer(layer_index))?;
        let before = Snapshot::capture(layer, object).ok_or(EditError::NoObject {
            layer: layer_index,
            object,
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
            object,
            before,
            after,
        });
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

/// Applies a point transform to objects of one layer.
fn transform(
    board: &mut Board,
    history: &mut History,
    label: &str,
    layer_index: usize,
    objects: &[usize],
    apply: impl Fn(Point) -> Point,
) -> Result<usize, EditError> {
    let targets = objects
        .iter()
        .map(|&object| (layer_index, object))
        .collect::<Vec<_>>();
    transform_targets(board, history, label, &targets, apply)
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

/// Copies an object in place and returns the index of the copy.
///
/// The copy is the last object of the layer; selecting it lets the user drag it
/// away. Undo truncates the layer back to its previous length.
///
/// # Errors
///
/// Returns [`EditError`] when the layer or the object is missing.
pub fn duplicate(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    object: usize,
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    let before = Snapshot::capture(layer, object).ok_or(EditError::NoObject {
        layer: layer_index,
        object,
    })?;
    let base_len = layer.objects.len();
    let attributes = before.object.attributes;

    let layer = &mut board.layers[layer_index];
    let holes = before.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let copy = layer.add_object_with_polarity(
        before.object.kind,
        before.object.aperture,
        before.object.width,
        &before.points,
        &holes,
        before.object.clear,
    );
    let index = layer.objects.len() - 1;
    if attributes != 0 {
        layer.assign_attributes(index, attributes);
    }

    history.push(Commit {
        label: "copy".to_owned(),
        base_len: vec![(layer_index, base_len)],
        added: vec![Added {
            layer: layer_index,
            object: copy,
            points: before.points,
            holes: before.holes,
        }],
        ..Commit::default()
    });
    Ok(index)
}

/// Translates objects from any layer, as one undo step.
///
/// # Errors
///
/// Returns [`EditError`] when a layer or object is missing.
pub fn translate_many(
    board: &mut Board,
    history: &mut History,
    targets: &[(usize, usize)],
    dx: Nm,
    dy: Nm,
) -> Result<usize, EditError> {
    transform_targets(board, history, "move", targets, |point| {
        Point::new(point.x + dx, point.y + dy)
    })
}

/// Rotates objects from any layer around a pivot, as one undo step.
///
/// # Errors
///
/// Returns [`EditError`] when a layer or object is missing.
pub fn rotate_many(
    board: &mut Board,
    history: &mut History,
    targets: &[(usize, usize)],
    pivot: Point,
    degrees: f64,
) -> Result<usize, EditError> {
    transform_targets(board, history, "rotate", targets, |point| {
        rotate_point(point, pivot, degrees)
    })
}

/// Mirrors objects from any layer, as one undo step.
///
/// # Errors
///
/// Returns [`EditError`] when a layer or object is missing.
pub fn mirror_many(
    board: &mut Board,
    history: &mut History,
    targets: &[(usize, usize)],
    pivot: Point,
    horizontal: bool,
) -> Result<usize, EditError> {
    transform_targets(board, history, "mirror", targets, |point| {
        if horizontal {
            Point::new(point.x, Nm::new(2 * pivot.y.get() - point.y.get()))
        } else {
            Point::new(Nm::new(2 * pivot.x.get() - point.x.get()), point.y)
        }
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
        ..Commit::default()
    });
    Ok(count)
}

/// Deletes objects from any layer, clearing their geometry as one undo step.
///
/// # Errors
///
/// Returns [`EditError`] when a layer or object is missing.
pub fn delete_many(
    board: &mut Board,
    history: &mut History,
    targets: &[(usize, usize)],
) -> Result<usize, EditError> {
    let mut changes = Vec::with_capacity(targets.len());
    for &(layer_index, object) in targets {
        let layer = board
            .layers
            .get(layer_index)
            .ok_or(EditError::NoLayer(layer_index))?;
        let before = Snapshot::capture(layer, object).ok_or(EditError::NoObject {
            layer: layer_index,
            object,
        })?;
        let after = Snapshot {
            object: before.object,
            points: Vec::new(),
            holes: Vec::new(),
        };
        changes.push(Change {
            layer: layer_index,
            object,
            before,
            after,
        });
    }
    for change in &changes {
        if let Some(layer) = board.layers.get_mut(change.layer) {
            change.after.restore(layer, change.object);
        }
    }
    let count = changes.len();
    history.push(Commit {
        label: "delete".to_owned(),
        changes,
        ..Commit::default()
    });
    Ok(count)
}

/// Sets the aperture of one object.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`], [`EditError::NoObject`] or
/// [`EditError::NoAperture`] when the layer, the object or the D-code is
/// missing.
pub fn set_object_aperture(
    board: &mut Board,
    history: &mut History,
    layer: usize,
    object: usize,
    code: u32,
) -> Result<(), EditError> {
    if !board
        .layers
        .get(layer)
        .ok_or(EditError::NoLayer(layer))?
        .apertures
        .contains_key(&code)
    {
        return Err(EditError::NoAperture { layer, code });
    }
    set_object(board, history, layer, object, "aperture", |record| {
        GraphicObject {
            aperture: code,
            ..*record
        }
    })
}

/// Sets the polarity of one object.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] or [`EditError::NoObject`].
pub fn set_object_polarity(
    board: &mut Board,
    history: &mut History,
    layer: usize,
    object: usize,
    clear: bool,
) -> Result<(), EditError> {
    set_object(board, history, layer, object, "polarity", |record| {
        GraphicObject { clear, ..*record }
    })
}

/// Rewrites one object record, keeping its geometry for undo.
fn set_object(
    board: &mut Board,
    history: &mut History,
    layer: usize,
    object: usize,
    label: &str,
    update: impl FnOnce(&GraphicObject) -> GraphicObject,
) -> Result<(), EditError> {
    let layer_ref = board.layers.get(layer).ok_or(EditError::NoLayer(layer))?;
    let before =
        Snapshot::capture(layer_ref, object).ok_or(EditError::NoObject { layer, object })?;
    let after = Snapshot {
        object: update(&before.object),
        points: before.points.clone(),
        holes: before.holes.clone(),
    };
    let change = Change {
        layer,
        object,
        before,
        after,
    };
    change
        .after
        .restore(&mut board.layers[layer], change.object);
    history.push(Commit {
        label: label.to_owned(),
        changes: vec![change],
        ..Commit::default()
    });
    Ok(())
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
        ..Commit::default()
    });
    Ok(count)
}

#[cfg(test)]
#[cfg(test)]
#[cfg(test)]
#[cfg(test)]
mod tests;

#[cfg(test)]
mod commit_tests;

#[cfg(test)]
mod property_tests;
