//! Layer properties: name, type and side.
//!
//! The type is the stored truth and the side follows it when the type carries
//! one, so the two cannot disagree. Every command here is one undo step.

use super::*;
use etcharion_model::{Aperture, ApertureShape, LayerColors, LayerType};

/// The editable properties of a layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerMetaState {
    /// Layer name.
    pub name: String,
    /// The board's own word for the layer.
    pub ty: LayerType,
    /// Board side.
    pub side: LayerSide,
}

/// Changes a layer's name, category and side.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing,
/// [`EditError::EmptyLayerName`] for a blank name, and
/// [`EditError::DuplicateLayerName`] when another layer already has that name.
pub fn set_layer_properties(
    board: &mut Board,
    history: &mut History,
    index: usize,
    name: &str,
    kind: LayerKind,
    side: LayerSide,
) -> Result<(), EditError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(EditError::EmptyLayerName);
    }
    if board
        .layers
        .iter()
        .enumerate()
        .any(|(other, layer)| other != index && layer.name.eq_ignore_ascii_case(trimmed))
    {
        return Err(EditError::DuplicateLayerName);
    }

    let layer = board.layers.get(index).ok_or(EditError::NoLayer(index))?;
    let before = LayerMetaState {
        name: layer.name.clone(),
        ty: layer.ty,
        side: layer.side,
    };
    // Keep the exact type when neither the bucket nor the side moved; a side
    // change maps the type onto the new side, because `Top` cannot stay `Top`
    // on the bottom of the board.
    let ty = match layer.ty.side() {
        Some(current) if current == side && kind == layer.kind() => layer.ty,
        _ => LayerType::default_for(kind, side),
    };
    let after = LayerMetaState {
        name: trimmed.to_owned(),
        ty,
        side,
    };
    if before == after {
        return Ok(());
    }
    let was_default = board.layers[index].colors == LayerColors::default_for(before.ty);

    apply_meta(board, index, &after);
    // The palette follows the type while the layer still wears the old one's
    // colours; a colour the user chose is never overwritten.
    if was_default && ty != before.ty {
        board.layers[index].colors = LayerColors::default_for(ty);
    }
    history.push(Commit::layer_meta(
        "layer",
        vec![LayerMeta {
            index,
            before,
            after,
        }],
    ));
    Ok(())
}

/// Sets a layer's type, and the side the type implies.
///
/// A type that carries a side (`Top`, `Internal`, `Silkscreen Bottom`) moves the
/// layer to that side, so the two fields cannot disagree; a type without one
/// (`Graphic`, `Border`) keeps the current side.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing.
pub fn set_layer_type(
    board: &mut Board,
    history: &mut History,
    index: usize,
    ty: LayerType,
) -> Result<(), EditError> {
    let layer = board.layers.get(index).ok_or(EditError::NoLayer(index))?;
    let before = LayerMetaState {
        name: layer.name.clone(),
        ty: layer.ty,
        side: layer.side,
    };
    let after = LayerMetaState {
        name: layer.name.clone(),
        ty,
        side: ty.side().unwrap_or(layer.side),
    };
    if before == after {
        return Ok(());
    }
    let previous_default = LayerColors::default_for(before.ty);
    let was_default = board.layers[index].colors == previous_default;
    apply_meta(board, index, &after);
    // A layer that still wears its type's palette takes the new type's palette;
    // colours the user chose are never overwritten.
    if was_default {
        board.layers[index].colors = LayerColors::default_for(ty);
    }
    history.push(Commit::layer_meta(
        "layer type",
        vec![LayerMeta {
            index,
            before,
            after,
        }],
    ));
    Ok(())
}

/// Adds an empty layer at the end of the stack and returns its index.
///
/// The layer is named `Layer N` with the first free number, so two adds never
/// collide.
#[must_use]
pub fn add_layer(board: &mut Board, history: &mut History, ty: LayerType) -> usize {
    let mut number = board.layers.len() + 1;
    while board
        .layers
        .iter()
        .any(|layer| layer.name == format!("Layer {number}"))
    {
        number += 1;
    }
    let mut layer = Layer::with_type(format!("Layer {number}"), ty, ty.side().unwrap_or_default());
    layer.colors = LayerColors::default_for(ty);
    let index = board.layers.len();
    board.push(layer.clone());
    history.push(Commit::layers(
        "add layer",
        vec![LayerEdit {
            index,
            before: None,
            after: Some(layer),
        }],
    ));
    index
}

/// Removes a layer, keeping it in the history for undo.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing.
pub fn delete_layer(
    board: &mut Board,
    history: &mut History,
    index: usize,
) -> Result<(), EditError> {
    if index >= board.layers.len() {
        return Err(EditError::NoLayer(index));
    }
    let before = board.layers.remove(index);
    history.push(Commit::layers(
        "delete layer",
        vec![LayerEdit {
            index,
            before: Some(before),
            after: None,
        }],
    ));
    Ok(())
}

/// Moves a layer to another position in the stack.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when either index is out of range.
pub fn move_layer(
    board: &mut Board,
    history: &mut History,
    from: usize,
    to: usize,
) -> Result<(), EditError> {
    if from >= board.layers.len() || to >= board.layers.len() {
        return Err(EditError::NoLayer(if from >= board.layers.len() {
            from
        } else {
            to
        }));
    }
    if from == to {
        return Ok(());
    }
    let layer = board.layers.remove(from);
    board.layers.insert(to, layer.clone());
    // The renderer and the picker address layers by index, so a reorder is a
    // whole-stack change rather than one insert.
    history.push(Commit::layers(
        "move layer",
        vec![
            LayerEdit {
                index: from,
                before: Some(layer.clone()),
                after: None,
            },
            LayerEdit {
                index: to,
                before: None,
                after: Some(layer),
            },
        ],
    ));
    Ok(())
}

/// Replaces the colours of one or more layers in one undo step.
///
/// Appearance is not an edit of the board geometry: nothing moves, no aperture
/// changes and no object is touched, so the commit holds the two colours of
/// each layer it painted and nothing else. A picker drag reports a change on
/// every frame, so `coalesce` folds the rest of the drag into the first step.
///
/// Returns whether any layer actually changed.
pub fn set_layer_colors(
    board: &mut Board,
    history: &mut History,
    edits: &[(usize, LayerColors)],
    coalesce: bool,
) -> bool {
    let mut recorded = Vec::new();
    for &(index, colors) in edits {
        let Some(layer) = board.layers.get_mut(index) else {
            continue;
        };
        if layer.colors == colors {
            continue;
        }
        let before = layer.colors;
        layer.colors = colors;
        recorded.push(LayerColourEdit {
            index,
            before,
            after: colors,
        });
    }
    if recorded.is_empty() {
        return false;
    }
    history.push_colours(recorded, coalesce);
    true
}

/// Defines a new D-code on a layer and returns it.
///
/// The editor's "create a code from this shape" needs a code that exists before
/// it can be applied; without this a new pad had to travel through the library
/// first. The code follows the highest one on the layer (never below 10), and
/// the layer is one undo step, like a shape change.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing.
pub fn add_aperture_definition(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    shape: ApertureShape,
) -> Result<u32, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    let before = layer.clone();
    let mut after = before.clone();
    let code = etcharion_model::alloc_aperture(&mut after.apertures, shape);
    board.layers[layer_index] = after.clone();
    history.push(Commit::layers(
        "aperture",
        vec![LayerEdit {
            index: layer_index,
            before: Some(before),
            after: Some(after),
        }],
    ));
    Ok(code)
}

/// Replaces the shape of one D-code, with every flash of that code following it.
///
/// Apertures are shared: the dialog edits a definition, not one pad, so the whole
/// layer is recorded for undo rather than the flashes that happen to use it.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing and
/// [`EditError::NoAperture`] when the D-code is not defined on it.
pub fn set_aperture_shape(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    code: u32,
    shape: ApertureShape,
) -> Result<(), EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    if !layer.apertures.contains_key(&code) {
        return Err(EditError::NoAperture {
            layer: layer_index,
            code,
        });
    }
    let before = layer.clone();
    let mut after = before.clone();
    after.apertures.insert(code, Aperture { code, shape });
    board.layers[layer_index] = after.clone();
    history.push(Commit::layers(
        "aperture",
        vec![LayerEdit {
            index: layer_index,
            before: Some(before),
            after: Some(after),
        }],
    ));
    Ok(())
}
