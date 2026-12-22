//! Writing the version 7 encrypted project archive.

use std::io::{self, Read, Seek, Write};
use std::path::Path;

use crate::container::{EncryptedWriter, Protection};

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

/// The destination stream of an archive: encrypted v7 or a plain v6 ZIP.
enum ArchiveSink {
    /// Writes the ZIP bytes straight to the file for an unprotected copy.
    Plain(std::fs::File),
    /// Encrypts each frame of the ZIP stream.
    Encrypted(EncryptedWriter<std::fs::File>),
}

impl Write for ArchiveSink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(file) => file.write(bytes),
            Self::Encrypted(writer) => writer.write(bytes),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(file) => file.flush(),
            Self::Encrypted(writer) => writer.flush(),
        }
    }
}

impl ArchiveSink {
    /// Finishes the container and returns the underlying file for syncing.
    fn finish(self) -> Result<std::fs::File, ProjectError> {
        match self {
            Self::Plain(file) => Ok(file),
            Self::Encrypted(writer) => writer.finish().map_err(ProjectError::Archive),
        }
    }
}

/// Key material and protection mode for one archive write.
pub(crate) struct ArchiveKeys<'a> {
    /// Installation key, when the container is encrypted.
    pub(crate) device_key: Option<&'a [u8; 32]>,
    /// Shared-copy password slot, when this is a password-only copy.
    pub(crate) password: Option<&'a str>,
    /// Recovery password slot from the installation sidecar.
    pub(crate) recovery: Option<&'a container::RecoveryKey>,
    /// Write a plain v6 ZIP without encryption.
    pub(crate) unprotected: bool,
}

/// Writes an archive to `path`, encrypted unless `keys.unprotected`, leaving
/// it to the caller to rename it.
pub(crate) fn write_archive(
    path: &std::path::Path,
    manifest: &serde_json::Value,
    documents: Documents<'_>,
    sources: &[SourceFile],
    keys: ArchiveKeys<'_>,
) -> Result<(), ProjectError> {
    let file = std::fs::File::create(path).map_err(|source| ProjectError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let sink = if keys.unprotected {
        ArchiveSink::Plain(file)
    } else {
        let device_key = keys.device_key.ok_or_else(|| {
            ProjectError::Archive("an encrypted project needs an installation key".to_owned())
        })?;
        let encrypted = EncryptedWriter::new(
            file,
            Protection {
                device_key: if keys.password.is_some() {
                    None
                } else {
                    Some(device_key)
                },
                password: keys.password,
                recovery: keys.recovery,
            },
        )
        .map_err(ProjectError::Archive)?;
        ArchiveSink::Encrypted(encrypted)
    };
    // The stream is forward-only: the ZIP writer emits streaming entries and
    // the central directory without seeking back into the file.
    let mut zip = zip::ZipWriter::new_stream(sink);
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
    let file = stream.into_inner().finish()?;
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
