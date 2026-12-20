//! Auxiliary documents inside a project archive.
//!
//! The panel and the stencil job are documents of their own: their layers
//! travel in the same archive as the board, under their own members, so a
//! restart brings each copy back without CAM ever seeing it. Both share this
//! writer, differing only in the member prefix, the side-car name and the extra
//! numbers the panel stores with its build.

use etcharion_model::{Board, LayerKind, LayerSide, LayerType};
use serde_json::{Value, json};
use std::io::{Read, Seek, Write};

use crate::{ProjectError, kind_name, naming, origins_value, side_name};

/// The archive members a document's layers occupy, in layer order.
pub(crate) fn members(board: &Board, prefix: &str) -> Vec<String> {
    board
        .layers
        .iter()
        .enumerate()
        .map(|(index, layer)| {
            let extension = if layer.kind() == LayerKind::Drill {
                "drl"
            } else {
                "gbr"
            };
            format!(
                "{prefix}/{index:03}-{}.{extension}",
                naming::sanitize(&layer.name)
            )
        })
        .collect()
}

/// The manifest block that names a derived document.
pub(crate) fn manifest_value(
    board: &Board,
    members: &[String],
    extra: &Value,
) -> Result<Value, ProjectError> {
    let layers = board
        .layers
        .iter()
        .zip(members)
        .map(|(layer, member)| {
            json!({
                "path": member,
                "name": layer.name,
                "kind": kind_name(layer.kind()),
                "side": side_name(layer.side),
            })
        })
        .collect::<Vec<_>>();
    let mut block = json!({
        "layers": layers,
        "origins": origins_value(board),
    });
    // Apertures made in the document live in its own library; the source
    // board's library is the other one and must not receive them.
    block["library"] = serde_json::to_value(&board.library.items)
        .map_err(|error| ProjectError::Manifest(error.to_string()))?;
    if let Some(extra) = extra.as_object() {
        for (key, value) in extra {
            block[key] = value.clone();
        }
    }
    Ok(block)
}

/// Writes a document's members and its side-car into an open archive.
pub(crate) fn write_members<W: Write + Seek>(
    zip: &mut zip::ZipWriter<W>,
    options: zip::write::SimpleFileOptions,
    board: &Board,
    members: &[String],
    side_car: &str,
) -> Result<(), ProjectError> {
    let software = format!("Etcharion,{}", env!("CARGO_PKG_VERSION"));
    // Each layer is rendered when its member is written, as the board's own
    // members are, so the archive never holds two layers' text at once.
    for (layer, member) in board.layers.iter().zip(members) {
        let text = if layer.kind() == LayerKind::Drill {
            etcharion_excellon::excellon_text(layer)
        } else {
            etcharion_gerber::gerber_text(layer, &software)
        };
        zip.start_file(member.as_str(), options)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
        zip.write_all(text.as_bytes())
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
    }
    zip.start_file(side_car, options)
        .map_err(|error| ProjectError::Archive(error.to_string()))?;
    zip.write_all(crate::layers::meta_value(board).to_string().as_bytes())
        .map_err(|error| ProjectError::Archive(error.to_string()))?;
    Ok(())
}

/// One member a manifest entry names, with the defaults both readers apply.
pub(crate) struct Entry {
    /// Path inside the archive.
    pub(crate) member: String,
    /// Layer name shown in the interface, the path when the entry has none.
    pub(crate) name: String,
    /// Layer kind.
    pub(crate) kind: LayerKind,
    /// Board side.
    pub(crate) side: LayerSide,
}

/// Reads one manifest entry, or `None` when it names no member.
pub(crate) fn manifest_entry(entry: &Value, default_kind: LayerKind) -> Option<Entry> {
    let member = entry.get("path").and_then(Value::as_str)?;
    Some(Entry {
        member: member.to_owned(),
        name: entry
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(member)
            .to_owned(),
        kind: entry
            .get("kind")
            .and_then(Value::as_str)
            .map(crate::kind_from_str)
            .unwrap_or(default_kind),
        side: entry
            .get("side")
            .and_then(Value::as_str)
            .map(crate::side_from_str)
            .unwrap_or(LayerSide::None),
    })
}

/// Reads the optional stored copy of a section's edited layers.
///
/// The second value reports whether an entry was skipped because its bytes did
/// not parse; the caller then falls back to the archive's sources.
pub(crate) fn read_layers<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    guard: &mut crate::guard::Guard,
    manifest: &Value,
    section: &str,
) -> Result<(Option<Board>, bool), ProjectError> {
    let Some(entries) = manifest
        .get(section)
        .and_then(|block| block.get("layers"))
        .and_then(Value::as_array)
    else {
        return Ok((None, false));
    };
    let mut board = Board::new();
    let mut skipped = false;
    for entry in entries {
        let Some(fields) = manifest_entry(entry, LayerKind::Other) else {
            skipped = true;
            continue;
        };
        let bytes = guard
            .read(archive, &fields.member)?
            .ok_or_else(|| ProjectError::MissingMember(fields.member.clone()))?;
        let parsed = if fields.kind == LayerKind::Drill {
            etcharion_excellon::parse(&fields.name, &bytes)
                .map(|parsed| parsed.layer)
                .ok()
        } else {
            etcharion_gerber::parse(&fields.name, &bytes)
                .map(|parsed| parsed.layer)
                .ok()
        };
        if let Some(mut layer) = parsed {
            layer.ty = LayerType::from_name(&fields.name, fields.kind, fields.side);
            layer.name = fields.name;
            layer.side = fields.side;
            board.push(layer);
        } else {
            skipped = true;
        }
    }
    Ok((Some(board), skipped))
}

/// Writes the board origins a block carries.
pub(crate) fn apply_origins(board: &mut Board, manifest: &Value) {
    apply_origins_from(board, manifest.get("board"));
}

/// The same reader for any block that carries an `origins` object.
pub(crate) fn apply_origins_from(board: &mut Board, block: Option<&Value>) {
    let Some(origins) = block.and_then(|block| block.get("origins")) else {
        return;
    };
    let read = |key: &str| -> Option<etcharion_model::Point> {
        let pair = origins.get(key)?.as_array()?;
        Some(etcharion_model::Point::new(
            etcharion_model::Nm::new(pair.first()?.as_i64()?),
            etcharion_model::Nm::new(pair.get(1)?.as_i64()?),
        ))
    };
    if let Some(space) = read("space") {
        board
            .origins
            .set(etcharion_model::OriginKind::Space, Some(space));
    }
    board
        .origins
        .set(etcharion_model::OriginKind::Grid, read("grid"));
    board
        .origins
        .set(etcharion_model::OriginKind::FilmBox, read("film_box"));
    board
        .origins
        .set(etcharion_model::OriginKind::PanelArray, read("panel_array"));
    // An archive written before this key existed has no stencil origin, and
    // `read` returns `None`, which is the datum's own "not set" value.
    board
        .origins
        .set(etcharion_model::OriginKind::Stencil, read("stencil"));
}

/// Adds the library items a block carries, skipping entries that do not parse.
pub(crate) fn apply_library(board: &mut Board, block: Option<&Value>) {
    let Some(entries) = block
        .and_then(|block| block.get("library"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for entry in entries {
        if let Ok(item) = etcharion_model::json::from_value::<etcharion_model::LibraryItem>(entry) {
            board.library.insert(item);
        }
    }
}
