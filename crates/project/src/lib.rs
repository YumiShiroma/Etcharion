//! `.etchio` project archives.
//!
//! Format version 6 is the Python implementation's format. The archive is a ZIP
//! containing `project.json` plus the fabrication sources. The manifest lists
//! every member; the geometry itself is re-read from those members, exactly as
//! the reference loader does.
//!
//! Rust writes version 6 and reads version 6. That is the whole point: an
//! archive written here opens in the Python build, and the reverse, without a
//! translation layer.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod apertures;
pub mod export3d;
pub mod frame;
pub mod job;
pub mod naming;

pub use apertures::{FileAperture, read_gerber_apertures};
pub use frame::{FrameArtwork, read_frame};
pub use guard::Archive;
pub use job::{JobError, JobReport, Recipe, Step, StepResult, read_recipe, run as run_recipe};

use std::io::{Read, Seek, Write};
use std::path::Path;

use etcharion_model::LayerType;
use etcharion_model::{Board, LayerKind, LayerSide};
use serde_json::{Value, json};
use thiserror::Error;

/// Manifest identifier.
pub const FORMAT: &str = "etcharion-project";
/// Format version this build writes and reads.
pub const VERSION: u64 = 6;
/// Manifest member name.
pub const MANIFEST: &str = "project.json";
/// Member holding the layer types the manifest cannot carry.
///
/// Version 6 is the Python oracle's interchange format and has no field for the
/// 44 reference layer types and this project's fiducial addition. This member
/// is not referenced by the manifest, so the oracle
/// never opens it, while this build restores the user's choice.
pub const LAYER_TYPES: &str = "etcharion/layer_types.json";
/// The same side-car for the stencil document.
const STENCIL_LAYER_TYPES: &str = "stencil/layer_types.json";
/// The same side-car for the stored panel.
const PANEL_LAYER_TYPES: &str = "panel/layer_types.json";

mod document;
mod guard;
mod layers;

/// One archived fabrication source.
#[derive(Clone, Debug)]
pub struct SourceFile {
    /// Path inside the archive.
    pub member: String,
    /// Layer name shown in the interface.
    pub name: String,
    /// Layer kind.
    pub kind: LayerKind,
    /// Board side.
    pub side: LayerSide,
    /// Original bytes, byte for byte.
    pub bytes: Vec<u8>,
}

/// A loaded project.
#[derive(Debug)]
pub struct Project {
    /// Project title: the board's display name, without the window prefix.
    pub title: String,
    /// Parsed board.
    pub board: Board,
    /// Sources as stored in the archive.
    pub sources: Vec<SourceFile>,
    /// Panel specification, when the project carried a panel.
    pub panel_spec: Option<etcharion_ops::PanelSpec>,
    /// The stored panel board, when the project carried one.
    ///
    /// It is the array as it was last built: the reader shows it as saved
    /// instead of rebuilding it from the spec and the current source.
    pub panel: Option<PanelDocument>,
    /// Film compensation the archive was written with, when it was.
    pub film: Option<etcharion_ops::FilmNote>,
    /// The stencil document, when the project carried one.
    ///
    /// It is a board of its own: the stencil job edits it without touching the
    /// source, and CAM and DFM never see it.
    pub stencil: Option<Board>,
}

/// A stored panel board together with the numbers of its build.
#[derive(Clone, Debug)]
pub struct PanelDocument {
    /// The built array.
    pub board: Board,
    /// Counts frozen with the build.
    pub summary: etcharion_ops::PanelSummary,
    /// Size and feature counts for the settings panel.
    pub metrics: Option<etcharion_ops::PanelMetrics>,
}

/// The panel half of a write: its board and the numbers of its build.
#[derive(Clone, Copy)]
pub struct PanelWrite<'a> {
    /// The built array.
    pub board: &'a Board,
    /// Counts frozen with the build.
    pub summary: etcharion_ops::PanelSummary,
    /// Size and feature counts for the settings panel.
    pub metrics: Option<etcharion_ops::PanelMetrics>,
}

/// One object the manifest keeps under `board`, if the archive has it.
///
/// Version 6 carries the panel and the film note this way: the oracle ignores
/// what it does not know, and a missing or malformed value simply means "none".
fn board_extra<T: serde::de::DeserializeOwned>(manifest: &Value, key: &str) -> Option<T> {
    manifest
        .get("board")
        .and_then(|board| board.get(key))
        .filter(|value| value.is_object())
        .and_then(|value| etcharion_model::json::from_value(value).ok())
}

/// A failure while reading or writing a project.
#[derive(Debug, Error)]
pub enum ProjectError {
    /// The file could not be opened or written.
    #[error("cannot access {path}: {source}")]
    Io {
        /// Path involved.
        path: String,
        /// Underlying error.
        source: std::io::Error,
    },
    /// The ZIP structure is broken.
    #[error("cannot read the archive: {0}")]
    Archive(String),
    /// The manifest is missing, malformed, or from another product.
    #[error("cannot read {MANIFEST}: {0}")]
    Manifest(String),
    /// The manifest names a version this build does not handle.
    #[error("unsupported project version {0}; this build reads and writes {VERSION}")]
    Version(u64),
    /// A member listed in the manifest is absent.
    #[error("the archive is missing `{0}`")]
    MissingMember(String),
}

/// Writes a version 6 archive.
///
/// # Errors
///
/// Returns [`ProjectError`] when the file cannot be created, the archive cannot
/// be written, or a member name repeats.
/// Writes an archive including placed components and their pins.
///
/// # Errors
///
/// Returns [`ProjectError`] for the same reasons as [`write`].
pub fn write_board(
    path: &Path,
    title: &str,
    sources: &[SourceFile],
    board: &Board,
) -> Result<(), ProjectError> {
    write_project(
        path,
        title,
        sources,
        Some(board),
        Extras::default(),
        None,
        None,
    )
}

/// Writes a board and the stencil document beside it.
///
/// # Errors
///
/// Returns [`ProjectError`] for the same reasons as [`write_board`].
pub fn write_board_with_stencil(
    path: &Path,
    title: &str,
    sources: &[SourceFile],
    board: &Board,
    extras: Extras<'_>,
    stencil: Option<&Board>,
) -> Result<(), ProjectError> {
    write_project(path, title, sources, Some(board), extras, None, stencil)
}

/// Writes a board with its derived documents: the built panel and the stencil
/// copy, each stored as a board of its own.
///
/// # Errors
///
/// Returns [`ProjectError`] for the same reasons as [`write_board`].
pub fn write_board_with_documents(
    path: &Path,
    title: &str,
    sources: &[SourceFile],
    board: &Board,
    extras: Extras<'_>,
    panel: Option<PanelWrite<'_>>,
    stencil: Option<&Board>,
) -> Result<(), ProjectError> {
    write_project(path, title, sources, Some(board), extras, panel, stencil)
}

/// What an archive carries beyond the board itself.
#[derive(Clone, Copy, Default)]
pub struct Extras<'a> {
    /// Panel specification, when the job is an array.
    pub panel: Option<&'a etcharion_ops::PanelSpec>,
    /// Film compensation the geometry was written with.
    pub film: Option<&'a etcharion_ops::FilmNote>,
}

/// Writes a board with everything an archive can carry beside it.
///
/// # Errors
///
/// Returns [`ProjectError`] for the same reasons as [`write_board`].
pub fn write_board_with(
    path: &Path,
    title: &str,
    sources: &[SourceFile],
    board: &Board,
    extras: Extras<'_>,
) -> Result<(), ProjectError> {
    write_project(path, title, sources, Some(board), extras, None, None)
}

/// Writes a board together with the panel specification that describes it.
///
/// The panel itself is derived: the archive carries the spec, and the reader
/// rebuilds the panel from the board it belongs to.
///
/// # Errors
///
/// Returns [`ProjectError`] for the same reasons as [`write_board`].
pub fn write_board_with_panel(
    path: &Path,
    title: &str,
    sources: &[SourceFile],
    board: &Board,
    panel: Option<&etcharion_ops::PanelSpec>,
) -> Result<(), ProjectError> {
    write_project(
        path,
        title,
        sources,
        Some(board),
        Extras { panel, film: None },
        None,
        None,
    )
}

fn write_project(
    path: &Path,
    title: &str,
    sources: &[SourceFile],
    board: Option<&Board>,
    extras: Extras<'_>,
    panel: Option<PanelWrite<'_>>,
    stencil: Option<&Board>,
) -> Result<(), ProjectError> {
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

    // The archive is written beside the target and renamed over it: a full
    // disk, a panic or a killed process then leaves the previous project
    // intact instead of truncating it.
    let temporary = temporary_path(path);
    let documents = Documents {
        board,
        board_members: &board_members,
        panel: panel.map(|panel| panel.board),
        panel_members: &panel_members,
        stencil,
        stencil_members: &stencil_members,
    };
    if let Err(error) = write_archive(&temporary, &manifest, documents, sources) {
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

/// The file a project is written to before it is renamed into place.
fn temporary_path(path: &Path) -> std::path::PathBuf {
    path.with_extension("etchio.tmp")
}

/// The board and the derived documents one archive write carries.
struct Documents<'a> {
    /// The source board, when the archive has one.
    board: Option<&'a Board>,
    board_members: &'a [String],
    /// The stored panel, when there is one.
    panel: Option<&'a Board>,
    panel_members: &'a [String],
    /// The stored stencil copy, when there is one.
    stencil: Option<&'a Board>,
    stencil_members: &'a [String],
}

/// Writes the whole archive to `path`, leaving it to the caller to rename it.
fn write_archive(
    path: &Path,
    manifest: &Value,
    documents: Documents<'_>,
    sources: &[SourceFile],
) -> Result<(), ProjectError> {
    let file = std::fs::File::create(path).map_err(|source| ProjectError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let mut zip = zip::ZipWriter::new(file);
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
        zip.start_file(LAYER_TYPES, options)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
        zip.write_all(layers::meta_value(board).to_string().as_bytes())
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
    }

    if let Some(panel) = documents.panel {
        document::write_members(
            &mut zip,
            options,
            panel,
            documents.panel_members,
            PANEL_LAYER_TYPES,
        )?;
    }

    if let Some(stencil) = documents.stencil {
        document::write_members(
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

    let file = zip
        .finish()
        .map_err(|error| ProjectError::Archive(error.to_string()))?;
    file.sync_all().map_err(|source| ProjectError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(())
}

/// Reads a version 6 archive and parses every member into a board.
///
/// # Errors
///
/// Returns [`ProjectError`] for an unreadable archive, a foreign or unsupported
/// manifest, or a missing member.
pub fn read(path: &Path) -> Result<Project, ProjectError> {
    let file = std::fs::File::open(path).map_err(|source| ProjectError::Io {
        path: path.display().to_string(),
        source,
    })?;
    read_from(file)
}

/// Reads the panel and stencil blocks of an archive.
///
/// A damaged block is dropped rather than taking the whole project with it: the
/// source board is the part a project cannot lose.
fn read_documents<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    guard: &mut guard::Guard,
    manifest: &Value,
) -> Result<(Option<PanelDocument>, Option<Board>), ProjectError> {
    // A damaged stencil document is dropped rather than taking the whole
    // project with it: the source board is the part a project cannot lose.
    let panel = match document::read_layers(archive, guard, manifest, "panel") {
        Ok((Some(mut panel), false)) => {
            let block = manifest.get("panel");
            document::apply_origins_from(&mut panel, block);
            document::apply_library(&mut panel, block);
            if let Ok(Some(sidecar)) = guard.read(archive, PANEL_LAYER_TYPES) {
                layers::restore(Some(&sidecar), &mut panel);
            }
            let summary = block
                .and_then(|block| block.get("summary"))
                .cloned()
                .and_then(|value| etcharion_model::json::from_value(&value).ok())
                .unwrap_or_default();
            let metrics = block
                .and_then(|block| block.get("metrics"))
                .filter(|value| value.is_object())
                .and_then(|value| etcharion_model::json::from_value(value).ok());
            Some(PanelDocument {
                board: panel,
                summary,
                metrics,
            })
        }
        // An archive written before the panel was stored still restores it
        // from its specification; a damaged block is dropped like the rest.
        _ => None,
    };
    let stencil = match document::read_layers(archive, guard, manifest, "stencil") {
        Ok((Some(mut stencil), false)) => {
            let block = manifest.get("stencil");
            document::apply_origins_from(&mut stencil, block);
            document::apply_library(&mut stencil, block);
            if let Ok(Some(sidecar)) = guard.read(archive, STENCIL_LAYER_TYPES) {
                layers::restore(Some(&sidecar), &mut stencil);
            }
            Some(stencil)
        }
        // The board is the part a project cannot lose; a stencil copy that
        // cannot be read is dropped instead of taking the archive with it.
        _ => None,
    };
    Ok((panel, stencil))
}

fn read_from<R: Read + Seek>(reader: R) -> Result<Project, ProjectError> {
    let mut archive =
        zip::ZipArchive::new(reader).map_err(|error| ProjectError::Archive(error.to_string()))?;
    let mut guard = guard::Guard::new(&mut archive)?;

    let manifest_bytes = guard
        .read(&mut archive, MANIFEST)?
        .ok_or_else(|| ProjectError::Manifest("the manifest is absent".to_owned()))?;
    let manifest = etcharion_model::json::from_slice::<Value>(&manifest_bytes)
        .map_err(|error| ProjectError::Manifest(error.to_string()))?;

    if manifest.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(ProjectError::Manifest(
            "the file is not an Etcharion project".to_owned(),
        ));
    }
    let version = manifest.get("version").and_then(Value::as_u64).unwrap_or(0);
    if version != VERSION {
        return Err(ProjectError::Version(version));
    }

    // The archive stores the board's display name, not the window title.
    // Archives written before 0.0.811 stored the title, which already carried
    // the prefix, so every save-and-open added another one; it is stripped
    // here as many times as it repeats.
    let title = manifest
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("project");
    let title = display_name(title);

    let mut sources = Vec::new();
    for key in ["layers", "drills"] {
        let Some(entries) = manifest.get(key).and_then(Value::as_array) else {
            continue;
        };
        let default_kind = if key == "drills" {
            LayerKind::Drill
        } else {
            LayerKind::Other
        };
        for entry in entries {
            let Some(fields) = document::manifest_entry(entry, default_kind) else {
                continue;
            };

            let buffer = guard
                .read(&mut archive, &fields.member)?
                .ok_or_else(|| ProjectError::MissingMember(fields.member.clone()))?;

            sources.push(SourceFile {
                member: fields.member,
                name: fields.name,
                kind: fields.kind,
                side: fields.side,
                bytes: buffer,
            });
        }
    }

    if sources.is_empty() {
        return Err(ProjectError::Manifest(
            "the project contains no sources".to_owned(),
        ));
    }

    let (board, skipped) = document::read_layers(&mut archive, &mut guard, &manifest, "board")?;
    let mut board = match board {
        // A member that did not parse leaves the edited copy incomplete; the
        // sources the archive also carries are the fallback, so a damaged
        // board file never hides the layers the project was made from.
        Some(board) if !skipped => board,
        _ => crate::parse_sources(&sources),
    };
    apply_components(&mut board, &manifest);
    document::apply_origins(&mut board, &manifest);
    apply_stackup(&mut board, &manifest);
    apply_net_voltages(&mut board, &manifest)?;
    let sidecar = guard.read(&mut archive, LAYER_TYPES)?;
    layers::restore(sidecar.as_deref(), &mut board);
    let (panel, stencil) = read_documents(&mut archive, &mut guard, &manifest)?;
    document::apply_library(&mut board, Some(&manifest));
    let panel_spec = board_extra(&manifest, "panel_spec");
    let film = board_extra(&manifest, "film");

    Ok(Project {
        title,
        board,
        sources,
        panel_spec,
        panel,
        film,
        stencil,
    })
}

/// Parses archived sources into a board, skipping files that fail to read.
#[must_use]
pub fn parse_sources(sources: &[SourceFile]) -> Board {
    let mut board = Board::new();
    // The stack follows the default rendering template, whatever order the
    // files arrived in; the sort is stable, so two layers of one type keep
    // their import order.
    for source in sources {
        if source.kind == LayerKind::Drill {
            if let Ok(parsed) = etcharion_excellon::parse(&source.member, &source.bytes) {
                board.push(parsed.layer);
            }
            continue;
        }
        if let Ok(parsed) = etcharion_gerber::parse(&source.member, &source.bytes) {
            let mut layer = parsed.layer;
            apply_file_function(&mut layer);
            board.push(layer);
        }
    }
    board.layers.sort_by_key(|layer| layer.ty.render_rank());
    board
}

/// Lets an X2 `.FileFunction` attribute decide what a fallback layer is.
///
/// A damaged archive is re-read from its sources. That path used only the file
/// name, so an extensionless mask stayed Other even though the content says
/// `%TF.FileFunction,Soldermask,Top*%`.
fn apply_file_function(layer: &mut etcharion_model::Layer) {
    let Some(value) = layer.attributes.get(".FileFunction").cloned() else {
        return;
    };
    if let Some((ty, side)) = LayerType::from_file_function(&value) {
        layer.ty = ty;
        if side != LayerSide::None {
            layer.side = side;
        }
    }
}

pub(crate) fn origins_value(board: &Board) -> Value {
    let pair = |point: etcharion_model::Point| json!([point.x.get(), point.y.get()]);
    let origins = board.origins;
    let space = origins.space();
    let optional = |point: etcharion_model::Point, follows: etcharion_model::Point| {
        if point == follows {
            Value::Null
        } else {
            pair(point)
        }
    };
    json!({
        "space": pair(space),
        "grid": optional(origins.grid(), space),
        "film_box": optional(origins.film_box(), origins.grid()),
        "panel_array": optional(origins.panel_array(), origins.grid()),
        // The stencil datum never follows space, so an absent one is written as
        // null rather than as the space point it would be compared with.
        "stencil": origins.stencil().map_or(Value::Null, pair),
    })
}

/// Reads the optional origins block; an older archive has none.
/// Writes the per-net peak voltages beside the nets the artwork carries.
///
/// The key is the `.N` name a copper object states. An empty map is written as
/// `{}` rather than omitted, because the field is optional in the schema and a
/// reader that predates it ignores it either way.
fn net_voltages_value(board: &Board) -> Value {
    json!(board.net_voltages)
}

/// Reads the optional per-net voltage map; an older archive has none.
///
/// A missing object is the empty map, which is the archive's `serde(default)`
/// for this field. A present entry must be a positive finite number: zero and
/// a negative value are not voltages the IPC table can use, and silently
/// dropping one would make the spacing check look stricter or looser than the
/// archive says.
fn apply_net_voltages(board: &mut Board, manifest: &Value) -> Result<(), ProjectError> {
    let Some(entries) = manifest
        .get("board")
        .and_then(|board| board.get("net_voltages"))
    else {
        return Ok(());
    };
    let Some(entries) = entries.as_object() else {
        return Err(ProjectError::Manifest(
            "board.net_voltages is not an object".to_owned(),
        ));
    };
    for (net, value) in entries {
        let Some(volts) = value.as_f64() else {
            return Err(ProjectError::Manifest(format!(
                "net `{net}` voltage is not a number"
            )));
        };
        board
            .set_net_voltage(net, Some(volts))
            .map_err(|error| ProjectError::Manifest(error.to_string()))?;
    }
    Ok(())
}

fn components_value(board: &Board) -> Value {
    Value::Array(
        board
            .components
            .iter()
            .map(|component| {
                let mut attributes = component.properties.clone();
                attributes.insert("footprint".to_owned(), component.footprint.clone());
                json!({
                    "refdes": component.reference,
                    "part": component.value,
                    "side": side_name(component.side),
                    "position_nm": [component.position.x.get(), component.position.y.get()],
                    "rotation_deg": component.rotation.get(),
                    "attributes": attributes,
                    "pins": component.pins.iter().map(|pin| json!({
                        "number": pin.number,
                        "name": "",
                        "net": pin.net,
                        "position_nm": [pin.position.x.get(), pin.position.y.get()],
                    })).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

/// Reads the optional stackup block; an older archive has none.
///
/// The stackup is physical data, not geometry, so a member that fails to parse
/// leaves the default rather than refusing the whole archive. The board was
/// parsed with an empty stackup, which is the same thing the default gives.
fn apply_stackup(board: &mut Board, manifest: &Value) {
    let Some(value) = manifest.get("board").and_then(|board| board.get("stackup")) else {
        return;
    };
    if let Ok(stackup) = etcharion_model::json::from_value::<etcharion_model::Stackup>(value) {
        board.stackup = stackup;
    }
}

fn apply_components(board: &mut Board, manifest: &Value) {
    let Some(entries) = manifest
        .get("board")
        .and_then(|board| board.get("components"))
        .and_then(Value::as_array)
    else {
        return;
    };
    let mut components = Vec::new();
    for entry in entries {
        let Some(reference) = entry.get("refdes").and_then(Value::as_str) else {
            continue;
        };
        let position = entry
            .get("position_nm")
            .and_then(Value::as_array)
            .and_then(|values| Some((values.first()?.as_i64()?, values.get(1)?.as_i64()?)))
            .unwrap_or((0, 0));
        let side = entry
            .get("side")
            .and_then(Value::as_str)
            .map(side_from_str)
            .unwrap_or(LayerSide::None);
        let rotation = entry
            .get("rotation_deg")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let mut properties = std::collections::BTreeMap::new();
        if let Some(attributes) = entry.get("attributes").and_then(Value::as_object) {
            for (key, value) in attributes {
                if let Some(value) = value.as_str() {
                    properties.insert(key.clone(), value.to_owned());
                }
            }
        }
        let footprint = properties.remove("footprint").unwrap_or_else(|| {
            entry
                .get("part")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        });
        let mut pins = Vec::new();
        if let Some(entries) = entry.get("pins").and_then(Value::as_array) {
            for pin in entries {
                let Some(number) = pin.get("number").and_then(Value::as_str) else {
                    continue;
                };
                let position = pin
                    .get("position_nm")
                    .and_then(Value::as_array)
                    .and_then(|values| Some((values.first()?.as_i64()?, values.get(1)?.as_i64()?)))
                    .unwrap_or((0, 0));
                let mut created = etcharion_model::ComponentPin::new(
                    number,
                    etcharion_model::Point::new(
                        etcharion_model::Nm::new(position.0),
                        etcharion_model::Nm::new(position.1),
                    ),
                );
                created.net = pin
                    .get("net")
                    .and_then(Value::as_str)
                    .filter(|net| !net.is_empty())
                    .map(str::to_owned);
                pins.push(created);
            }
        }
        let value = entry
            .get("part")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let mut component = etcharion_model::Component::new(
            reference,
            value,
            footprint,
            side,
            etcharion_model::Point::new(
                etcharion_model::Nm::new(position.0),
                etcharion_model::Nm::new(position.1),
            ),
            etcharion_model::Deg::new(rotation),
        );
        component.pins = pins;
        component.properties = properties;
        components.push(component);
    }
    board.components = components;
}

/// The board name a stored or on-screen title carries.
///
/// The archive's `title` is the board's display name. An archive written by an
/// older build stored the window title, which was already `Etcharion — name`,
/// so a save and an open added the prefix again and again; every leading
/// occurrence is dropped here so a damaged archive opens with the name it
/// meant. An empty result falls back to `project`.
pub fn display_name(title: &str) -> String {
    let mut name = title.trim();
    while let Some(rest) = name.strip_prefix("Etcharion —") {
        name = rest.trim_start();
    }
    if name.is_empty() {
        "project".to_owned()
    } else {
        name.to_owned()
    }
}

/// The archive's manifest, before its board is written beside it.
/// Builds the manifest value for a set of sources.
#[must_use]
pub fn manifest_value(title: &str, sources: &[SourceFile]) -> Value {
    let mut layers = Vec::new();
    let mut drills = Vec::new();

    for source in sources {
        if source.kind == LayerKind::Drill {
            drills.push(json!({
                "path": source.member,
                "name": source.name,
                "nc_role": "primary",
            }));
        } else {
            layers.push(json!({
                "path": source.member,
                "name": source.name,
                "kind": kind_name(source.kind),
                "side": side_name(source.side),
                "index": Value::Null,
            }));
        }
    }

    json!({
        "format": FORMAT,
        "version": VERSION,
        "title": title,
        "view": {},
        "layers": layers,
        "drills": drills,
        "board": {
            "metadata": {},
            "stackup": [],
            "materials": [],
            "stackup_zones": [],
            "components": [],
            "libraries": [],
            "library_paths": [],
            "object_nets": [],
            "net_voltages": {},
            "aperture_descriptions": [],
            "net_points": {},
            "tool_tables": [],
            "padstacks": [],
            "vias": [],
            "test_points": {},
            "panel_spec": Value::Null,
            "panel_source": Value::Null,
        },
    })
}

/// Manifest name for a layer kind.
#[must_use]
pub fn kind_name(kind: LayerKind) -> &'static str {
    match kind {
        LayerKind::Copper => "copper",
        LayerKind::SolderMask => "solder_mask",
        LayerKind::Silkscreen => "silkscreen",
        LayerKind::Paste => "paste",
        LayerKind::Drill => "drill",
        LayerKind::Outline => "outline",
        LayerKind::Mechanical => "mechanical",
        LayerKind::Other => "other",
    }
}

/// Manifest name for a board side.
#[must_use]
pub fn side_name(side: LayerSide) -> &'static str {
    match side {
        LayerSide::Top => "top",
        LayerSide::Bottom => "bottom",
        LayerSide::Inner => "inner",
        LayerSide::None => "none",
    }
}

pub(crate) fn kind_from_str(value: &str) -> LayerKind {
    match value {
        "copper" => LayerKind::Copper,
        "solder_mask" => LayerKind::SolderMask,
        "silkscreen" => LayerKind::Silkscreen,
        "paste" => LayerKind::Paste,
        "drill" => LayerKind::Drill,
        "outline" => LayerKind::Outline,
        "mechanical" => LayerKind::Mechanical,
        _ => LayerKind::Other,
    }
}

pub(crate) fn side_from_str(value: &str) -> LayerSide {
    match value {
        "top" => LayerSide::Top,
        "bottom" => LayerSide::Bottom,
        "inner" => LayerSide::Inner,
        _ => LayerSide::None,
    }
}

#[cfg(test)]
#[path = "document_tests.rs"]
mod document_tests;

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
