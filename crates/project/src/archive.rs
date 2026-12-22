//! Writing the version 7 encrypted project archive.

use std::io::Write;

use crate::container::{EncryptedWriter, Protection};
use std::io::{Read, Seek};
use std::path::Path;

use crate::{
    Documents, LAYER_TYPES, MANIFEST, PANEL_LAYER_TYPES, Project, ProjectError,
    STENCIL_LAYER_TYPES, SourceFile, container, key_store, read_from,
};

/// What an archive carries beyond the board itself.
#[derive(Clone, Copy, Default)]
pub struct Extras<'a> {
    /// Panel specification, when the job is an array.
    pub panel: Option<&'a etcharion_ops::PanelSpec>,
    /// Film compensation the geometry was written with.
    pub film: Option<&'a etcharion_ops::FilmNote>,
}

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
    password: Option<&str>,
    recovery: Option<&container::RecoveryKey>,
) -> Result<(), ProjectError> {
    let file = std::fs::File::create(path).map_err(|source| ProjectError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let encrypted = EncryptedWriter::new(
        file,
        Protection {
            device_key: if password.is_some() {
                None
            } else {
                Some(device_key)
            },
            password,
            recovery,
        },
    )
    .map_err(ProjectError::Archive)?;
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

/// Reads a v6 archive or a v7 encrypted container into a project.
///
/// # Errors
///
/// Returns [`ProjectError`] for an unreadable archive, a foreign or unsupported
/// manifest, or a missing member. A password-protected shared copy that has no
/// device-key slot returns [`ProjectError::PasswordRequired`].
pub fn read(path: &Path) -> Result<Project, ProjectError> {
    read_path(path, None)
}

/// Reads a shared copy with its password.
///
/// # Errors
///
/// Returns [`ProjectError`] for the same reasons as [`read`], with
/// [`ProjectError::WrongPassword`] when the password does not unlock the key.
pub fn read_with_password(path: &Path, password: &str) -> Result<Project, ProjectError> {
    read_path(path, Some(password))
}

fn read_path(path: &Path, password: Option<&str>) -> Result<Project, ProjectError> {
    let mut file = std::fs::File::open(path).map_err(|source| ProjectError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let mut prefix = [0u8; 8];
    let read = file.read(&mut prefix).map_err(|source| ProjectError::Io {
        path: path.display().to_string(),
        source,
    })?;
    file.seek(std::io::SeekFrom::Start(0))
        .map_err(|source| ProjectError::Io {
            path: path.display().to_string(),
            source,
        })?;
    if container::is_container(&prefix[..read]) {
        let device_key = if password.is_some() {
            None
        } else {
            match key_store::load() {
                Ok(key) => Some(key),
                Err(error) => {
                    // A shared copy with a password slot asks for its password
                    // before the missing device key is reported as an error.
                    return match container::EncryptedReader::new(file, None, None) {
                        Err(container::UnlockError::PasswordRequired) => {
                            Err(ProjectError::PasswordRequired)
                        }
                        _ => Err(ProjectError::Archive(error)),
                    };
                }
            }
        };
        let reader = match container::EncryptedReader::new(file, device_key.as_ref(), password) {
            Ok(reader) => reader,
            Err(container::UnlockError::PasswordRequired) => {
                return Err(ProjectError::PasswordRequired);
            }
            Err(container::UnlockError::WrongPassword) => return Err(ProjectError::WrongPassword),
            Err(container::UnlockError::Damaged(message)) => {
                return Err(ProjectError::Archive(message));
            }
        };
        return read_from(reader);
    }
    read_from(file)
}
