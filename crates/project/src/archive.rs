//! Writing the version 7 encrypted project archive.

use std::io::Write;

use crate::container::EncryptedWriter;
use crate::{
    Documents, LAYER_TYPES, MANIFEST, PANEL_LAYER_TYPES, ProjectError, STENCIL_LAYER_TYPES,
    SourceFile,
};

/// The file a project is written to before it is renamed into place.
pub(crate) fn temporary_path(path: &std::path::Path) -> std::path::PathBuf {
    path.with_extension("etchio.tmp")
}

/// Writes the whole encrypted archive to `path`, leaving it to the caller to
/// rename it.
pub(crate) fn write_archive(
    path: &std::path::Path,
    manifest: &serde_json::Value,
    documents: Documents<'_>,
    sources: &[SourceFile],
    device_key: &[u8; 32],
) -> Result<(), ProjectError> {
    let file = std::fs::File::create(path).map_err(|source| ProjectError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let encrypted = EncryptedWriter::new(file, device_key).map_err(ProjectError::Archive)?;
    // The encrypted stream is forward-only: the ZIP writer emits streaming
    // entries and the central directory without seeking back into the file.
    let mut zip = zip::ZipWriter::new_stream(encrypted);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    zip.start_file(MANIFEST, options)
        .map_err(|error| ProjectError::Archive(error.to_string()))?;
    let text = serde_json::to_vec_pretty(manifest)
        .map_err(|error| ProjectError::Manifest(error.to_string()))?;
    zip.write_all(&text)
        .map_err(|error| ProjectError::Archive(error.to_string()))?;
    zip.write_all(b"\n")
        .map_err(|error| ProjectError::Archive(error.to_string()))?;

    // Each layer is rendered when its member is written, so the archive never
    // holds more than one layer's file text at a time.
    if let Some(board) = documents.board {
        let software = format!("Etcharion,{}", env!("CARGO_PKG_VERSION"));
        for (layer, member) in board.layers.iter().zip(documents.board_members) {
            let text = if layer.kind() == etcharion_model::LayerKind::Drill {
                etcharion_excellon::excellon_text(layer)
            } else {
                etcharion_gerber::gerber_text(layer, &software)
            };
            zip.start_file(member.as_str(), options)
                .map_err(|error| ProjectError::Archive(error.to_string()))?;
            zip.write_all(text.as_bytes())
                .map_err(|error| ProjectError::Archive(error.to_string()))?;
        }
        zip.start_file(LAYER_TYPES, options)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
        zip.write_all(crate::layers::meta_value(board).to_string().as_bytes())
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
    }

    if let Some(panel) = documents.panel {
        crate::document::write_members(
            &mut zip,
            options,
            panel,
            documents.panel_members,
            PANEL_LAYER_TYPES,
        )?;
    }
    if let Some(stencil) = documents.stencil {
        crate::document::write_members(
            &mut zip,
            options,
            stencil,
            documents.stencil_members,
            STENCIL_LAYER_TYPES,
        )?;
    }

    for source in sources {
        zip.start_file(source.member.as_str(), options)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
        zip.write_all(&source.bytes)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
    }

    let stream = zip
        .finish()
        .map_err(|error| ProjectError::Archive(error.to_string()))?;
    let file = stream
        .into_inner()
        .finish()
        .map_err(ProjectError::Archive)?;
    file.sync_all().map_err(|source| ProjectError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(())
}
