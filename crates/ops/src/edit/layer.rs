//! Layer properties: name, type and side.
//!
//! The type is the stored truth and the side follows it when the type carries
//! one, so the two cannot disagree. Every command here is one undo step.

use super::*;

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

    apply_meta(board, index, &after);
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
    apply_meta(board, index, &after);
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
