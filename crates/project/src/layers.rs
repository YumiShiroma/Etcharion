//! The side-car member that carries what the version 6 manifest cannot.
//!
//! The manifest is the Python implementation's interchange format: a layer is a
//! name, a coarse kind and a side, and there is no field for one of the layer
//! types
//! or for the two colours a layer draws with. Those travel in a member the
//! manifest never references, so the oracle — which opens the manifest and looks
//! members up through it — never reads this file.

use etcharion_model::{Board, LayerType};
use serde_json::Value;

/// Builds the side-car payload for a board.
pub(crate) fn meta_value(board: &Board) -> Value {
    serde_json::json!({
        "layers": board
            .layers
            .iter()
            .map(|layer| {
                serde_json::json!({
                    "name": layer.name,
                    "type": layer.ty.to_string(),
                    "flash": layer.colors.flash,
                    "draw": layer.colors.draw,
                })
            })
            .collect::<Vec<_>>(),
    })
}

/// Restores types and colours from the side-car member, when the project has one.
///
/// A project written by the Python implementation has none, so its layers keep
/// the type the importer derived from the name, the kind and the side. A
/// malformed member is ignored for the same reason: a readable board is worth
/// more than a strict one. The member is already bounded by the archive guard.
pub(crate) fn restore(bytes: Option<&[u8]>, board: &mut Board) {
    let Some(bytes) = bytes else {
        return;
    };
    let Ok(value) = etcharion_model::json::from_slice::<Value>(bytes) else {
        return;
    };
    let Some(entries) = value.get("layers").and_then(Value::as_array) else {
        return;
    };
    for entry in entries {
        let Some(name) = entry.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(layer) = board.layers.iter_mut().find(|layer| layer.name == name) else {
            continue;
        };
        if let Some(known) = entry.get("type").and_then(Value::as_str)
            && let Ok(ty) = known.parse::<LayerType>()
        {
            layer.ty = ty;
        }
        if let Some(colour) = entry.get("flash").and_then(colour) {
            layer.colors.flash = colour;
        }
        if let Some(colour) = entry.get("draw").and_then(colour) {
            layer.colors.draw = colour;
        }
    }
}

/// Reads an `[r, g, b, a]` array.
fn colour(value: &Value) -> Option<[u8; 4]> {
    let items = value.as_array()?;
    if items.len() != 4 {
        return None;
    }
    let mut colour = [0u8; 4];
    for (slot, item) in colour.iter_mut().zip(items) {
        *slot = u8::try_from(item.as_u64()?).ok()?;
    }
    Some(colour)
}
