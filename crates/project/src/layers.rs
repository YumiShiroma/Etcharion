//! The side-car member that carries what the version 6 manifest cannot.
//!
//! The manifest is the Python implementation's interchange format: a layer is a
//! name, a coarse kind and a side, and there is no field for one of the 44 types
//! or for the two colours a layer draws with. Those travel in a member the
//! manifest never references, so the oracle — which opens the manifest and looks
//! members up through it — never reads this file.

use std::io::{Read, Seek};

use etcharion_model::{Board, LayerType};
use serde_json::Value;

use crate::LAYER_TYPES;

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

/// Restores types and colours, when the project has a side-car member.
///
/// A project written by the Python implementation has none, so its layers keep
/// the type the importer derived from the name, the kind and the side. A
/// malformed member is ignored for the same reason: a readable board is worth
/// more than a strict one.
pub(crate) fn restore<R: Read + Seek>(archive: &mut zip::ZipArchive<R>, board: &mut Board) {
    let Ok(mut member) = archive.by_name(LAYER_TYPES) else {
        return;
    };
    let mut text = String::new();
    if member.read_to_string(&mut text).is_err() {
        return;
    }
    drop(member);
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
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
