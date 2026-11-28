//! Writing one commit's state back into the board.
//!
//! A commit records both sides of every change it made. Replay walks them in the
//! order the direction needs — undo backwards, redo forwards — and writes the
//! side it names into the board; nothing here decides what an edit is.

use etcharion_model::{Board, Layer};

use super::{Added, Commit, ComponentEdit, apply_meta};

/// Which state of a commit a replay writes.
#[derive(Clone, Copy)]
pub(super) enum Direction {
    /// The state before the command.
    Back,
    /// The state after the command.
    Forward,
}

impl Direction {
    /// Walks records in the order the direction needs them: undo replays a
    /// step backwards, redo forwards.
    fn order<'a, T>(self, items: &'a [T]) -> impl Iterator<Item = &'a T> + 'a {
        let len = items.len();
        let backwards = matches!(self, Self::Back);
        (0..len).map(move |step| {
            if backwards {
                &items[len - 1 - step]
            } else {
                &items[step]
            }
        })
    }

    /// Picks the state this direction restores.
    pub(super) fn state<'a, T>(self, before: &'a T, after: &'a T) -> &'a T {
        match self {
            Self::Back => before,
            Self::Forward => after,
        }
    }

    /// Picks the objects this direction puts back on their layers.
    fn objects<'a>(self, removed: &'a [Added], added: &'a [Added]) -> &'a [Added] {
        match self {
            Self::Back => removed,
            Self::Forward => added,
        }
    }
}

/// Writes one commit's `direction` state into the board.
pub(super) fn replay(board: &mut Board, commit: &Commit, direction: Direction) {
    if let Some(panel) = &commit.panel {
        match direction {
            Direction::Back => *board = panel.before.clone(),
            Direction::Forward => {
                if let Ok((rebuilt, _)) = crate::panel::panelize(&panel.before, &panel.spec) {
                    *board = rebuilt;
                }
            }
        }
        return;
    }
    for edit in direction.order(&commit.layers) {
        let state = direction.state(&edit.before, &edit.after).as_ref();
        // A side that is absent means the layer was inserted or removed, not
        // replaced: the other side being `None` is what tells the two apart.
        let insert = match direction {
            Direction::Back => edit.after.is_none(),
            Direction::Forward => edit.before.is_none(),
        };
        apply_layer(board, edit.index, state, insert);
    }
    for meta in direction.order(&commit.meta) {
        let state = direction.state(&meta.before, &meta.after);
        apply_meta(board, meta.index, state);
    }
    for edit in direction.order(&commit.colours) {
        let colours = direction.state(&edit.before, &edit.after);
        if let Some(layer) = board.layers.get_mut(edit.index) {
            layer.colors = *colours;
        }
    }
    if let Some(library) = &commit.library {
        board.library = direction.state(&library.before, &library.after).clone();
    }
    if let Some(voltages) = &commit.net_voltages {
        board.net_voltages = direction.state(&voltages.before, &voltages.after).clone();
    }
    // A component delta touches only the entries it names, in the order the
    // command made them: undo takes an appended component out and puts a changed
    // one back, redo does the reverse.
    replay_components(board, &commit.components, direction);
    for change in direction.order(&commit.changes) {
        let state = direction.state(&change.before, &change.after);
        if let Some(layer) = board.layers.get_mut(change.layer) {
            state.restore(layer, change.object);
        }
    }
    // A structural commit rebuilds the layer from its recorded base.
    for (layer_index, len) in direction.order(&commit.base_len) {
        if let Some(layer) = board.layers.get_mut(*layer_index) {
            layer.truncate_objects(*len);
        }
    }
    // A drill tool is not part of an object: a via that reused a D-code has to
    // put the previous plating and hole class back, or the undo leaves every
    // hole of that tool labelled as a via.
    for edit in direction.order(&commit.drill_tools) {
        let tool = direction.state(&edit.before, &edit.after);
        if let Some(layer) = board.layers.get_mut(edit.layer) {
            match tool {
                Some(tool) => {
                    layer.drill_tools.insert(edit.code, *tool);
                }
                None => {
                    layer.drill_tools.remove(&edit.code);
                }
            }
        }
    }
    for object in direction.objects(&commit.removed, &commit.added) {
        if let Some(layer) = board.layers.get_mut(object.layer) {
            let holes = object.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
            layer.add_object_with_polarity(
                object.object.kind,
                object.object.aperture,
                object.object.width,
                &object.points,
                &holes,
                object.object.clear,
            );
            // The call above writes geometry and polarity only, so the exact
            // record has to be put back by hand: the hint, or a redone arc
            // would reopen as a polyline, and the attributes, or an undo of a
            // pour would strip every `.N` net from the layer.
            let index = layer.objects.len() - 1;
            layer.set_arc(index, object.object.arc);
            layer.assign_attributes(index, object.object.attributes);
        }
    }
}

/// Writes the component deltas of one commit in the direction's order.
fn replay_components(board: &mut Board, edits: &[ComponentEdit], direction: Direction) {
    for edit in direction.order(edits) {
        match (direction, edit) {
            (Direction::Back, ComponentEdit::Added { index, .. }) => {
                if *index < board.components.len() {
                    board.components.remove(*index);
                }
            }
            (Direction::Forward, ComponentEdit::Added { index, component }) => {
                let at = (*index).min(board.components.len());
                board.components.insert(at, component.clone());
            }
            (Direction::Back, ComponentEdit::Changed { index, before, .. }) => {
                if let Some(slot) = board.components.get_mut(*index) {
                    *slot = before.clone();
                }
            }
            (Direction::Forward, ComponentEdit::Changed { index, after, .. }) => {
                if let Some(slot) = board.components.get_mut(*index) {
                    *slot = after.clone();
                }
            }
            (Direction::Back, ComponentEdit::Removed { index, component }) => {
                let at = (*index).min(board.components.len());
                board.components.insert(at, component.clone());
            }
            (Direction::Forward, ComponentEdit::Removed { index, .. }) => {
                if *index < board.components.len() {
                    board.components.remove(*index);
                }
            }
        }
    }
}

/// Replaces, inserts or removes one layer.
///
/// `insert` says an absent opposite side makes this a stack change rather than
/// a replacement, so the layers below move down instead of being overwritten.
fn apply_layer(board: &mut Board, index: usize, layer: Option<&Layer>, insert: bool) {
    match layer {
        Some(layer) => {
            if insert || index >= board.layers.len() {
                board
                    .layers
                    .insert(index.min(board.layers.len()), layer.clone());
            } else {
                board.layers[index] = layer.clone();
            }
        }
        None => {
            if index < board.layers.len() {
                board.layers.remove(index);
            }
        }
    }
}
