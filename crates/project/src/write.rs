//! Writing a project archive from the manifest and its derived documents.

use crate::archive::{ArchiveKeys, temporary_path, write_archive};
use crate::*;

/// How an archive protects its payload.
pub(crate) enum ProjectProtection<'a> {
    /// Encrypted container with the device key and optional password/recovery slots.
    Encrypted {
        /// Shared-copy password slot.
        password: Option<&'a str>,
        /// Installation recovery slot.
        recovery: Option<&'a container::RecoveryKey>,
    },
    /// Plain v6 ZIP without encryption.
    Unprotected,
}

pub(crate) fn write_project(
    path: &Path,
    title: &str,
    sources: &[SourceFile],
    board: Option<&Board>,
    documents: WriteDocuments<'_>,
    password: Option<&str>,
    unprotected: bool,
) -> Result<(), ProjectError> {
    if unprotected {
        return write_project_protected(
            path,
            title,
            sources,
            board,
            documents,
            ProjectProtection::Unprotected,
        );
    }
    let recovery = if password.is_some() {
        None
    } else {
        key_store::load_recovery().map_err(ProjectError::Archive)?
    };
    write_project_protected(
        path,
        title,
        sources,
        board,
        documents,
        ProjectProtection::Encrypted {
            password,
            recovery: recovery.as_ref(),
        },
    )
}

pub(crate) fn write_project_protected(
    path: &Path,
    title: &str,
    sources: &[SourceFile],
    board: Option<&Board>,
    documents: WriteDocuments<'_>,
    protection: ProjectProtection<'_>,
) -> Result<(), ProjectError> {
    let (password, recovery, unprotected) = match protection {
        ProjectProtection::Encrypted { password, recovery } => (password, recovery, false),
        ProjectProtection::Unprotected => (None, None, true),
    };
    let extras = documents.extras;
    let panel = documents.panel;
    let stencil = documents.stencil;
    let mut manifest = manifest_value(title, sources);
    let mut board_members = Vec::new();
    let panel_members = panel
        .map(|panel| document::members(panel.board, "panel"))
        .unwrap_or_default();
    let stencil_members = stencil
        .map(|stencil| document::members(stencil, "stencil"))
        .unwrap_or_default();
    if let Some(board) = board {
        let stackup = serde_json::to_value(&board.stackup)
            .map_err(|error| ProjectError::Manifest(error.to_string()))?;
        manifest["board"] = json!({
            "components": components_value(board),
            "layers": [],
            "stackup": stackup,
            "origins": origins_value(board),
            "net_voltages": net_voltages_value(board),
            "panel_spec": extras.panel.map_or(Value::Null, |spec| {
                serde_json::to_value(spec).unwrap_or(Value::Null)
            }),
            // The pass rewrites the geometry, so the note is the only trace of
            // what the plot was compensated with.
            "film": extras.film.map_or(Value::Null, |film| {
                serde_json::to_value(film).unwrap_or(Value::Null)
            }),
        });
        let mut board_manifest = Vec::new();
        for (index, layer) in board.layers.iter().enumerate() {
            let extension = if layer.kind() == LayerKind::Drill {
                "drl"
            } else {
                "gbr"
            };
            let member = format!(
                "board/{index:03}-{}.{}",
                naming::sanitize(&layer.name),
                extension
            );
            board_manifest.push(json!({
                "path": member.clone(),
                "name": layer.name,
                "kind": kind_name(layer.kind()),
                "side": side_name(layer.side),
            }));
            board_members.push(member);
        }
        manifest["board"]["layers"] = Value::Array(board_manifest);
        manifest["library"] = serde_json::to_value(&board.library.items)
            .map_err(|error| ProjectError::Manifest(error.to_string()))?;
    }

    if let Some(panel) = panel {
        let summary = serde_json::to_value(panel.summary)
            .map_err(|error| ProjectError::Manifest(error.to_string()))?;
        let metrics = panel.metrics.map_or(Ok(Value::Null), |metrics| {
            serde_json::to_value(metrics).map_err(|error| ProjectError::Manifest(error.to_string()))
        })?;
        manifest["panel"] = document::manifest_value(
            panel.board,
            &panel_members,
            &json!({ "summary": summary, "metrics": metrics }),
        )?;
    }

    if let Some(stencil) = stencil {
        manifest["stencil"] = document::manifest_value(stencil, &stencil_members, &Value::Null)?;
    }

    let documents = Documents {
        board,
        board_members: &board_members,
        panel: panel.map(|panel| panel.board),
        panel_members: &panel_members,
        stencil,
        stencil_members: &stencil_members,
    };
    let device_key = if unprotected {
        None
    } else {
        Some(key_store::load_or_create().map_err(ProjectError::Archive)?)
    };
    let keys = ArchiveKeys {
        device_key: device_key.as_ref(),
        password,
        recovery,
        unprotected,
    };
    commit_archive(path, &manifest, documents, sources, keys)
}

/// Writes beside the target and renames over it: a full disk, a panic or a
/// killed process leaves the previous project intact instead of truncating it.
fn commit_archive(
    path: &Path,
    manifest: &serde_json::Value,
    documents: Documents<'_>,
    sources: &[SourceFile],
    keys: ArchiveKeys<'_>,
) -> Result<(), ProjectError> {
    let temporary = temporary_path(path);
    if let Err(error) = write_archive(&temporary, manifest, documents, sources, keys) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    if let Err(source) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(ProjectError::Io {
            path: path.display().to_string(),
            source,
        });
    }
    Ok(())
}
