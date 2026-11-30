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
//!
//! A component is the exception: a part records the one entry it appended and
//! its index, not the list twice, because parts are created in rows and two
//! copies per placement would cost the square of the row.

use std::collections::VecDeque;

use etcharion_model::{
    ArcSpec, Board, Component, ComponentPin, DrillTool, Extent, GraphicObject, Layer, LayerColors,
    LayerKind, LayerSide, Library, Nm, ObjectKind, Point,
};

use crate::panel::PanelSpec;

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
        // `replace_object` rebuilds the record and leaves the arc hint and the
        // attributes at zero. A move must not reopen an arc as chords or drop
        // the object's net; a hint that no longer fits the points is refused by
        // the writer, so restoring it is safe either way.
        layer.set_arc(index, self.object.arc);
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
mod cut;
mod error;
mod flash;
mod layer;
mod net;
mod oversize;
mod part;
mod replay;
mod shapes;
mod trim;
mod via;
mod voltage;

pub use align::{AlignShift, align_layer};
pub use cut::{cut_region, cut_trace};
pub use error::EditError;
pub use flash::{draw_to_flash, place_flash};
pub use net::set_net;
pub use oversize::{oversize, oversize_to_new_layer};
pub use part::{delete_component, delete_components, quick_part};
pub use shapes::{add_arc, add_circle, add_ellipse, add_polygon, add_regions, add_trace};
pub use trim::{TrimReport, trim_line, trim_line_on};
pub use via::place_via;
pub use voltage::{NetVoltagesEdit, set_net_voltage};

use replay::{Direction, replay};

pub use layer::{
    LayerMetaState, add_aperture_definition, add_layer, delete_layer, move_layer,
    set_aperture_shape, set_layer_colors, set_layer_properties, set_layer_type,
};

/// One layer's two colours before and after a recolour.
#[derive(Clone, Debug)]
pub struct LayerColourEdit {
    /// Layer index.
    pub index: usize,
    /// The colours the layer drew with.
    pub before: LayerColors,
    /// The colours it draws with now.
    pub after: LayerColors,
}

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

/// The panel specification before and after a placed-tab edit.
///
/// The tabs live in [`PanelSpec`], not on the board, so a tab command records
/// the two specifications instead of a board snapshot. Only the spec changes:
/// the built panel is derived from it and is rebuilt by the interface.
#[derive(Clone, Debug)]
pub struct TabsEdit {
    /// The specification before the command.
    pub before: PanelSpec,
    /// The specification after the command.
    pub after: PanelSpec,
}

/// One component change inside a command.
///
/// A command that creates a part records the one component it appended and the
/// index it took, not the list twice: two copies of the list per placement made
/// a row of parts cost time and memory quadratic in the number of parts. There
/// is no whole-list variant because nothing in the history replaces the list —
/// a format import writes `board.components` directly and starts a new history.
#[derive(Clone, Debug)]
pub enum ComponentEdit {
    /// A component appended at `index`.
    Added {
        /// Position in the component list.
        index: usize,
        /// The component the command appended.
        component: Component,
    },
    /// A component replaced in place, such as a renamed designator.
    Changed {
        /// Position in the component list.
        index: usize,
        /// State before the command.
        before: Component,
        /// State after the command.
        after: Component,
    },
    /// A component taken out of the list at `index`.
    Removed {
        /// Position the component held.
        index: usize,
        /// The component the command removed, kept for undo.
        component: Component,
    },
}

/// A drill tool a command inserted, replaced or removed.
///
/// The drill table decides whether a hole is exported as a via or a component
/// hole, so a command that writes it has to record both sides like any other
/// change: an undo that restored only the flash would leave the hole labelled
/// as a via.
#[derive(Clone, Copy, Debug)]
pub struct DrillToolEdit {
    /// Layer index.
    pub layer: usize,
    /// D-code the tool belongs to.
    pub code: u32,
    /// The tool before the command, absent when the code had none.
    pub before: Option<DrillTool>,
    /// The tool after the command, absent when the code has none again.
    pub after: Option<DrillTool>,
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
    /// Per-net peak voltages before and after a voltage command.
    pub net_voltages: Option<NetVoltagesEdit>,
    /// A panel built from the board.
    pub panel: Option<PanelEdit>,
    /// The panel specification changed by a placed-tab command.
    pub tabs: Option<TabsEdit>,
    /// Layer properties changed by a command.
    pub meta: Vec<LayerMeta>,
    /// Layer colours changed by a command.
    pub colours: Vec<LayerColourEdit>,
    /// Per-object changes.
    pub changes: Vec<Change>,
    /// Object count per layer before a structural change.
    pub base_len: Vec<(usize, usize)>,
    /// Objects removed by a structural change, kept for undo.
    pub removed: Vec<Added>,
    /// Objects appended by a structural change.
    pub added: Vec<Added>,
    /// Drill tools a command inserted or replaced, for undo.
    pub drill_tools: Vec<DrillToolEdit>,
    /// Component deltas recorded by a placement or table command.
    pub components: Vec<ComponentEdit>,
}

/// The undo and redo stacks.
#[derive(Debug, Default)]
pub struct History {
    undo: VecDeque<Commit>,
    redo: VecDeque<Commit>,
    limit: usize,
}

impl Commit {
    /// A commit that replaced, inserted or removed whole layers.
    pub fn layers(label: impl Into<String>, layers: Vec<LayerEdit>) -> Self {
        Self {
            label: label.into(),
            layers,
            ..Self::default()
        }
    }

    /// A commit that changed only the project library.
    pub fn library(label: impl Into<String>, before: Library, after: Library) -> Self {
        Self {
            label: label.into(),
            library: Some(LibraryEdit { before, after }),
            ..Self::default()
        }
    }

    /// A commit that changed layer properties.
    pub fn layer_meta(label: impl Into<String>, meta: Vec<LayerMeta>) -> Self {
        Self {
            label: label.into(),
            meta,
            ..Self::default()
        }
    }

    /// A commit that changed nothing but layer colours.
    pub fn colours(label: impl Into<String>, colours: Vec<LayerColourEdit>) -> Self {
        Self {
            label: label.into(),
            colours,
            ..Self::default()
        }
    }

    /// Whether the step changed nothing but layer colours.
    fn only_colours(&self) -> bool {
        !self.colours.is_empty()
            && self.layers.is_empty()
            && self.library.is_none()
            && self.net_voltages.is_none()
            && self.panel.is_none()
            && self.tabs.is_none()
            && self.meta.is_empty()
            && self.changes.is_empty()
            && self.base_len.is_empty()
            && self.removed.is_empty()
            && self.added.is_empty()
            && self.drill_tools.is_empty()
            && self.components.is_empty()
    }

    /// Replaces the `after` colours of a colour step with a later change to the
    /// same layers.
    fn absorb_colours(&mut self, newer: &[LayerColourEdit]) {
        for edit in &mut self.colours {
            if let Some(new) = newer.iter().find(|new| new.index == edit.index) {
                edit.after = new.after;
            }
        }
    }

    /// A commit that replaced the board with a panel.
    pub fn panel(label: impl Into<String>, before: Board, spec: PanelSpec) -> Self {
        Self {
            label: label.into(),
            panel: Some(PanelEdit { before, spec }),
            ..Self::default()
        }
    }

    /// A commit that changed only the panel's placed tabs.
    #[must_use]
    pub fn tabs(label: impl Into<String>, before: PanelSpec, after: PanelSpec) -> Self {
        Self {
            label: label.into(),
            tabs: Some(TabsEdit { before, after }),
            ..Self::default()
        }
    }

    /// A commit that appended one component at `index`.
    #[must_use]
    pub fn component_added(label: impl Into<String>, index: usize, component: Component) -> Self {
        Self {
            label: label.into(),
            components: vec![ComponentEdit::Added { index, component }],
            ..Self::default()
        }
    }

    /// A commit that replaced one component in place.
    #[must_use]
    pub fn component_changed(
        label: impl Into<String>,
        index: usize,
        before: Component,
        after: Component,
    ) -> Self {
        Self {
            label: label.into(),
            components: vec![ComponentEdit::Changed {
                index,
                before,
                after,
            }],
            ..Self::default()
        }
    }

    /// A commit that removed one component at `index`.
    #[must_use]
    pub fn component_removed(label: impl Into<String>, index: usize, component: Component) -> Self {
        Self {
            label: label.into(),
            components: vec![ComponentEdit::Removed { index, component }],
            ..Self::default()
        }
    }
}

impl History {
    /// Creates a history bounded to `limit` steps.
    #[must_use]
    pub fn new(limit: usize) -> Self {
        Self {
            undo: VecDeque::new(),
            redo: VecDeque::new(),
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
        self.undo.push_back(commit);
        self.redo.clear();
        if self.undo.len() > self.limit {
            self.undo.pop_front();
        }
    }

    /// Records a colour change, folding a picker drag into the step it began.
    ///
    /// A colour picker reports a change on every frame it is dragged, and one
    /// undo step per frame would bury every earlier edit. While `coalesce` is
    /// true and the step on top changed the same layers and nothing else, the
    /// newer colours replace its result instead of pushing another step.
    pub fn push_colours(&mut self, colours: Vec<LayerColourEdit>, coalesce: bool) {
        if coalesce
            && let Some(top) = self.undo.back_mut()
            && top.only_colours()
            && same_layers(&top.colours, &colours)
        {
            top.absorb_colours(&colours);
            return;
        }
        self.push(Commit::colours("colour", colours));
    }

    /// Undoes the last step. Returns its label.
    pub fn undo(&mut self, board: &mut Board) -> Option<String> {
        self.travel(board, None, Direction::Back)
    }

    /// Redoes the last undone step. Returns its label.
    pub fn redo(&mut self, board: &mut Board) -> Option<String> {
        self.travel(board, None, Direction::Forward)
    }

    /// Undoes the last step when it changed the panel specification.
    ///
    /// The panel in front is derived from the source, so a board step must not
    /// be replayed into it; only a tabs step carries a spec to restore. Returns
    /// [`None`] for any other top step and leaves both stacks alone, which is
    /// what keeps a stray `Ctrl+Z` from undoing a source edit behind the panel.
    pub fn undo_tabs(&mut self, board: &mut Board, spec: &mut PanelSpec) -> Option<String> {
        self.undo.back()?.tabs.as_ref()?;
        self.travel(board, Some(spec), Direction::Back)
    }

    /// Redoes the last undone step when it changed the panel specification.
    pub fn redo_tabs(&mut self, board: &mut Board, spec: &mut PanelSpec) -> Option<String> {
        self.redo.back()?.tabs.as_ref()?;
        self.travel(board, Some(spec), Direction::Forward)
    }

    /// Moves one commit from the stack it is popped from to the other one,
    /// writing the state `direction` names into the board and, for a tabs
    /// commit, into the specification when the caller supplied one.
    fn travel(
        &mut self,
        board: &mut Board,
        spec: Option<&mut PanelSpec>,
        direction: Direction,
    ) -> Option<String> {
        let (from, to) = match direction {
            Direction::Back => (&mut self.undo, &mut self.redo),
            Direction::Forward => (&mut self.redo, &mut self.undo),
        };
        let commit = from.pop_back()?;
        if let (Some(edit), Some(spec)) = (&commit.tabs, spec) {
            *spec = direction.state(&edit.before, &edit.after).clone();
        }
        replay(board, &commit, direction);
        let label = commit.label.clone();
        to.push_back(commit);
        Some(label)
    }
}

/// Whether two colour records name the same layers.
fn same_layers(first: &[LayerColourEdit], second: &[LayerColourEdit]) -> bool {
    first.len() == second.len()
        && first
            .iter()
            .all(|edit| second.iter().any(|other| other.index == edit.index))
}

/// Writes layer properties back.
fn apply_meta(board: &mut Board, index: usize, state: &LayerMetaState) {
    if let Some(layer) = board.layers.get_mut(index) {
        layer.name.clone_from(&state.name);
        layer.ty = state.ty;
        layer.side = state.side;
    }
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

/// Fetches a layer and captures one of its objects for undo.
///
/// The two failures stay distinct: a layer index past the end of the board is
/// [`EditError::NoLayer`], an object index past the end of that layer is
/// [`EditError::NoObject`]. Every command that records a change asks this
/// instead of repeating the fetch and the capture.
fn capture_in(board: &Board, layer: usize, object: usize) -> Result<(&Layer, Snapshot), EditError> {
    let layer_ref = board.layers.get(layer).ok_or(EditError::NoLayer(layer))?;
    let before =
        Snapshot::capture(layer_ref, object).ok_or(EditError::NoObject { layer, object })?;
    Ok((layer_ref, before))
}

/// Applies a pure point transform to objects on any layer, as one commit.
///
/// `flips_arc` says the transform reverses orientation, which a mirror does:
/// the arc hint has to follow its samples or the arc reopens as chords.
fn transform_targets(
    board: &mut Board,
    history: &mut History,
    label: &str,
    targets: &[(usize, usize)],
    flips_arc: bool,
    apply: impl Fn(Point) -> Point,
) -> Result<usize, EditError> {
    let mut changes = Vec::with_capacity(targets.len());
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

        let after = Snapshot {
            object: GraphicObject {
                arc,
                ..before.object
            },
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
    transform_targets(board, history, label, &targets, false, apply)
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
    let (layer, before) = capture_in(board, layer_index, object)?;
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
    // The copy shares the points, so the hint still describes it.
    layer.set_arc(index, before.object.arc);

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
    transform_targets(board, history, "move", targets, false, |point| {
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
    transform_targets(board, history, "rotate", targets, false, |point| {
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
    transform_targets(board, history, "mirror", targets, true, |point| {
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
    let targets = objects
        .iter()
        .map(|&object| (layer, object))
        .collect::<Vec<_>>();
    mirror_many(board, history, &targets, pivot, horizontal)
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
    let targets = objects
        .iter()
        .map(|&object| (layer, object))
        .collect::<Vec<_>>();
    delete_many(board, history, &targets)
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
        let (_, before) = capture_in(board, layer_index, object)?;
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
    let (_, before) = capture_in(board, layer, object)?;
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
