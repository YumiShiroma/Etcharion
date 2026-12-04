//! The stencil document's part of a project archive.
//!
//! The stencil job is a document of its own: its layers travel in the same
//! archive as the board, under their own members, so a restart brings the copy
//! back without CAM ever seeing it.

use etcharion_model::{Board, LayerKind};
use serde_json::{Value, json};
use std::io::{Seek, Write};

use crate::{ProjectError, STENCIL_LAYER_TYPES, kind_name, naming, origins_value, side_name};

/// The archive members the stencil layers occupy, in layer order.
pub(crate) fn members(stencil: &Board) -> Vec<String> {
    stencil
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
                "stencil/{index:03}-{}.{extension}",
                naming::sanitize(&layer.name)
            )
        })
        .collect()
}

/// The manifest block that names the stencil document.
pub(crate) fn manifest_value(stencil: &Board, members: &[String]) -> Result<Value, ProjectError> {
    let layers = stencil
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
        "origins": origins_value(stencil),
    });
    // Apertures made in Stencil live in the stencil document's library; the
    // source board's library is the other one and must not receive them.
    block["library"] = serde_json::to_value(&stencil.library.items)
        .map_err(|error| ProjectError::Manifest(error.to_string()))?;
    Ok(block)
}

/// Writes the stencil members and their side-car into an open archive.
pub(crate) fn write_members<W: Write + Seek>(
    zip: &mut zip::ZipWriter<W>,
    options: zip::write::SimpleFileOptions,
    stencil: &Board,
    members: &[String],
) -> Result<(), ProjectError> {
    let software = format!("Etcharion,{}", env!("CARGO_PKG_VERSION"));
    // Each layer is rendered when its member is written, as the board's own
    // members are, so the archive never holds two layers' text at once.
    for (layer, member) in stencil.layers.iter().zip(members) {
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
    zip.start_file(STENCIL_LAYER_TYPES, options)
        .map_err(|error| ProjectError::Archive(error.to_string()))?;
    zip.write_all(crate::layers::meta_value(stencil).to_string().as_bytes())
        .map_err(|error| ProjectError::Archive(error.to_string()))?;
    Ok(())
}
