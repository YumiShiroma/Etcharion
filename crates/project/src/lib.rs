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
pub mod job;

pub use apertures::{FileAperture, read_gerber_apertures};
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
/// 44 layer types. This member is not referenced by the manifest, so the oracle
/// never opens it, while this build restores the user's choice.
pub const LAYER_TYPES: &str = "etcharion/layer_types.json";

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
    /// Project title.
    pub title: String,
    /// Parsed board.
    pub board: Board,
    /// Sources as stored in the archive.
    pub sources: Vec<SourceFile>,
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
    write_project(path, title, sources, Some(board))
}

fn write_project(
    path: &Path,
    title: &str,
    sources: &[SourceFile],
    board: Option<&Board>,
) -> Result<(), ProjectError> {
    let mut manifest = manifest_value(title, sources);
    let mut board_members = Vec::new();
    if let Some(board) = board {
        manifest["board"] = json!({
            "components": components_value(board),
            "layers": [],
            "origins": origins_value(board),
        });
        let software = format!("Etcharion,{}", env!("CARGO_PKG_VERSION"));
        let mut board_manifest = Vec::new();
        for (index, layer) in board.layers.iter().enumerate() {
            let (extension, text) = if layer.kind() == LayerKind::Drill {
                ("drl", etcharion_excellon::excellon_text(layer))
            } else {
                ("gbr", etcharion_gerber::gerber_text(layer, &software))
            };
            let member = format!("board/{index:03}-{}.{}", sanitize(&layer.name), extension);
            board_manifest.push(json!({
                "path": member,
                "name": layer.name,
                "kind": kind_name(layer.kind()),
                "side": side_name(layer.side),
            }));
            board_members.push((member, text.into_bytes()));
        }
        manifest["board"]["layers"] = Value::Array(board_manifest);
        manifest["library"] = serde_json::to_value(&board.library.items)
            .map_err(|error| ProjectError::Manifest(error.to_string()))?;
    }

    let file = std::fs::File::create(path).map_err(|source| ProjectError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    zip.start_file(MANIFEST, options)
        .map_err(|error| ProjectError::Archive(error.to_string()))?;
    let text = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| ProjectError::Manifest(error.to_string()))?;
    zip.write_all(&text)
        .map_err(|error| ProjectError::Archive(error.to_string()))?;
    zip.write_all(b"\n")
        .map_err(|error| ProjectError::Archive(error.to_string()))?;

    for (member, bytes) in &board_members {
        zip.start_file(member.as_str(), options)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
        zip.write_all(bytes)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
    }

    if let Some(board) = board {
        zip.start_file(LAYER_TYPES, options)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
        zip.write_all(layers::meta_value(board).to_string().as_bytes())
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
    }

    for source in sources {
        zip.start_file(source.member.as_str(), options)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
        zip.write_all(&source.bytes)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
    }

    zip.finish()
        .map_err(|error| ProjectError::Archive(error.to_string()))?;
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

fn read_from<R: Read + Seek>(reader: R) -> Result<Project, ProjectError> {
    let mut archive =
        zip::ZipArchive::new(reader).map_err(|error| ProjectError::Archive(error.to_string()))?;

    let manifest = {
        let mut member = archive
            .by_name(MANIFEST)
            .map_err(|_| ProjectError::Manifest("the manifest is absent".to_owned()))?;
        let mut text = String::new();
        member
            .read_to_string(&mut text)
            .map_err(|error| ProjectError::Manifest(error.to_string()))?;
        serde_json::from_str::<Value>(&text)
            .map_err(|error| ProjectError::Manifest(error.to_string()))?
    };

    if manifest.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(ProjectError::Manifest(
            "the file is not an Etcharion project".to_owned(),
        ));
    }
    let version = manifest.get("version").and_then(Value::as_u64).unwrap_or(0);
    if version != VERSION {
        return Err(ProjectError::Version(version));
    }

    let title = manifest
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("project")
        .to_owned();

    let mut sources = Vec::new();
    for key in ["layers", "drills"] {
        let Some(entries) = manifest.get(key).and_then(Value::as_array) else {
            continue;
        };
        for entry in entries {
            let Some(member) = entry.get("path").and_then(Value::as_str) else {
                continue;
            };
            let name = entry
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(member)
                .to_owned();
            let kind = entry
                .get("kind")
                .and_then(Value::as_str)
                .map(kind_from_str)
                .unwrap_or_else(|| {
                    if key == "drills" {
                        LayerKind::Drill
                    } else {
                        LayerKind::Other
                    }
                });
            let side = entry
                .get("side")
                .and_then(Value::as_str)
                .map(side_from_str)
                .unwrap_or(LayerSide::None);

            let mut buffer = Vec::new();
            let mut member_file = archive
                .by_name(member)
                .map_err(|_| ProjectError::MissingMember(member.to_owned()))?;
            member_file
                .read_to_end(&mut buffer)
                .map_err(|error| ProjectError::Archive(error.to_string()))?;

            sources.push(SourceFile {
                member: member.to_owned(),
                name,
                kind,
                side,
                bytes: buffer,
            });
        }
    }

    if sources.is_empty() {
        return Err(ProjectError::Manifest(
            "the project contains no sources".to_owned(),
        ));
    }

    let mut board = match read_board_layers(&mut archive, &manifest)? {
        Some(board) => board,
        None => crate::parse_sources(&sources),
    };
    apply_components(&mut board, &manifest);
    apply_origins(&mut board, &manifest);
    layers::restore(&mut archive, &mut board);
    if let Some(entries) = manifest.get("library").and_then(Value::as_array) {
        for entry in entries {
            if let Ok(item) = serde_json::from_value::<etcharion_model::LibraryItem>(entry.clone())
            {
                board.library.insert(item);
            }
        }
    }
    Ok(Project {
        title,
        board,
        sources,
    })
}

/// Keeps an archive member name to letters, digits, dots, dashes and underscores.
fn sanitize(name: &str) -> String {
    name.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect()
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
            board.push(parsed.layer);
        }
    }
    board.layers.sort_by_key(|layer| layer.ty.render_rank());
    board
}

fn origins_value(board: &Board) -> Value {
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
        "film_box": optional(origins.film_box(), space),
        "panel_array": optional(origins.panel_array(), space),
    })
}

/// Reads the optional origins block; an older archive has none.
fn apply_origins(board: &mut Board, manifest: &Value) {
    let Some(origins) = manifest.get("board").and_then(|board| board.get("origins")) else {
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

/// Reads the optional `board/` copy of the edited layers.
fn read_board_layers<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    manifest: &Value,
) -> Result<Option<Board>, ProjectError> {
    let Some(entries) = manifest
        .get("board")
        .and_then(|board| board.get("layers"))
        .and_then(Value::as_array)
    else {
        return Ok(None);
    };
    let mut board = Board::new();
    for entry in entries {
        let Some(member) = entry.get("path").and_then(Value::as_str) else {
            continue;
        };
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(member)
            .to_owned();
        let kind = entry
            .get("kind")
            .and_then(Value::as_str)
            .map(kind_from_str)
            .unwrap_or(LayerKind::Other);
        let side = entry
            .get("side")
            .and_then(Value::as_str)
            .map(side_from_str)
            .unwrap_or(LayerSide::None);
        let mut bytes = Vec::new();
        let mut file = archive
            .by_name(member)
            .map_err(|_| ProjectError::MissingMember(member.to_owned()))?;
        file.read_to_end(&mut bytes)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
        let parsed = if kind == LayerKind::Drill {
            etcharion_excellon::parse(&name, &bytes)
                .map(|parsed| parsed.layer)
                .ok()
        } else {
            etcharion_gerber::parse(&name, &bytes)
                .map(|parsed| parsed.layer)
                .ok()
        };
        if let Some(mut layer) = parsed {
            layer.ty = LayerType::from_name(&name, kind, side);
            layer.name = name;
            layer.side = side;
            board.push(layer);
        }
    }
    Ok(Some(board))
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

fn kind_from_str(value: &str) -> LayerKind {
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

fn side_from_str(value: &str) -> LayerSide {
    match value {
        "top" => LayerSide::Top,
        "bottom" => LayerSide::Bottom,
        "inner" => LayerSide::Inner,
        _ => LayerSide::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Layer, NM_PER_MM, Nm, ObjectKind, Point};

    const GERBER: &str = "%FSLAX46Y46*%
%MOMM*%
%ADD10C,1.0*%
D10*
X10000000Y10000000D03*
M02*
";

    fn sample() -> Vec<SourceFile> {
        vec![SourceFile {
            member: "gerbers/top-F_Cu.gtl".to_owned(),
            name: "top-F_Cu.gtl".to_owned(),
            kind: LayerKind::Copper,
            side: LayerSide::Top,
            bytes: GERBER.as_bytes().to_vec(),
        }]
    }

    #[test]
    fn imported_layers_follow_the_default_render_order() {
        // The files arrive mask → bottom → silk, which is not the stack order;
        // the template puts silk over mask over the bottom copper.
        let sources = vec![
            SourceFile {
                member: "mask.gts".to_owned(),
                name: "board-F_Mask.gts".to_owned(),
                kind: LayerKind::SolderMask,
                side: LayerSide::Top,
                bytes: GERBER.as_bytes().to_vec(),
            },
            SourceFile {
                member: "bottom.gbl".to_owned(),
                name: "board-B_Cu.gbl".to_owned(),
                kind: LayerKind::Copper,
                side: LayerSide::Bottom,
                bytes: GERBER.as_bytes().to_vec(),
            },
            SourceFile {
                member: "silk.gto".to_owned(),
                name: "board-F_Silkscreen.gto".to_owned(),
                kind: LayerKind::Silkscreen,
                side: LayerSide::Top,
                bytes: GERBER.as_bytes().to_vec(),
            },
        ];
        let board = parse_sources(&sources);
        let ranks = board
            .layers
            .iter()
            .map(|layer| layer.ty.render_rank())
            .collect::<Vec<_>>();
        let mut sorted = ranks.clone();
        sorted.sort_unstable();
        assert_eq!(ranks, sorted, "the stack is not in template order");
        assert_eq!(
            board.layers[0].ty,
            etcharion_model::LayerType::SilkscreenTop
        );
    }

    #[test]
    fn a_written_archive_reads_back() {
        let dir = std::env::temp_dir().join("etcharion-project-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("roundtrip.etchio");

        let sources = sample();
        write_board(&path, "roundtrip", &sources, &parse_sources(&sources)).unwrap();
        let project = read(&path).unwrap();

        assert_eq!(project.title, "roundtrip");
        assert_eq!(project.board.layers.len(), 1);
        assert_eq!(project.board.object_count(), 1);
        assert_eq!(project.sources.len(), 1);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn components_survive_a_project_archive() {
        use etcharion_model::{Component, ComponentPin};

        let dir = std::env::temp_dir().join("etcharion-project-components");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("components.etchio");

        let sources = sample();
        let mut board = parse_sources(&sources);
        let mut component = Component::new(
            "R1",
            "10k",
            "R0402",
            LayerSide::Top,
            Point::new(Nm::new(2_000_000), Nm::new(3_000_000)),
            etcharion_model::Deg::new(90.0),
        );
        let mut pin = ComponentPin::new("1", Point::new(Nm::new(2_000_000), Nm::new(3_000_000)));
        pin.net = Some("GND".to_owned());
        component.pins.push(pin);
        component
            .properties
            .insert("LCSC_Part".to_owned(), "C1".to_owned());
        board.components.push(component);

        write_board(&path, "components", &sources, &board).unwrap();
        let project = read(&path).unwrap();
        assert_eq!(project.board.components.len(), 1);
        let component = &project.board.components[0];
        assert_eq!(component.reference, "R1");
        assert_eq!(component.value, "10k");
        assert_eq!(component.footprint, "R0402");
        assert_eq!(component.rotation.get(), 90.0);
        assert_eq!(component.pins[0].net.as_deref(), Some("GND"));
        assert_eq!(
            component.properties.get("LCSC_Part").map(String::as_str),
            Some("C1")
        );
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_layer_type_survives_a_round_trip() {
        let dir = std::env::temp_dir().join("etcharion-project-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("layer-types.etchio");
        let sources = sample();
        let mut board = parse_sources(&sources);
        board.layers[0].ty = LayerType::NegativePlane;
        board.layers[0].side = etcharion_model::LayerSide::Inner;
        board.layers[0].colors.flash = [1, 2, 3, 4];
        board.layers[0].colors.draw = [5, 6, 7, 8];

        write_board(&path, "types", &sources, &board).unwrap();
        let project = read(&path).unwrap();
        assert_eq!(project.board.layers[0].ty, LayerType::NegativePlane);
        assert_eq!(project.board.layers[0].colors.flash, [1, 2, 3, 4]);
        assert_eq!(project.board.layers[0].colors.draw, [5, 6, 7, 8]);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_manifest_still_carries_only_the_version_six_fields() {
        // The manifest is the Python oracle's format: the layer type must not
        // leak into it, or a project written here stops opening there.
        let value = manifest_value("t", &sample());
        assert!(value.get("layer_types").is_none());
        assert!(value["layers"][0].get("type").is_none());
    }

    #[test]
    fn the_manifest_matches_the_reference_shape() {
        let value = manifest_value("t", &sample());
        assert_eq!(value["format"], FORMAT);
        assert_eq!(value["version"], 6);
        assert_eq!(value["layers"][0]["path"], "gerbers/top-F_Cu.gtl");
        assert_eq!(value["layers"][0]["kind"], "copper");
        assert_eq!(value["layers"][0]["side"], "top");
        assert!(value["board"]["metadata"].is_object());
    }

    #[test]
    fn a_foreign_archive_is_rejected() {
        let dir = std::env::temp_dir().join("etcharion-project-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("foreign.etchio");

        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        zip.start_file(MANIFEST, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(br#"{"format":"something-else","version":6}"#)
            .unwrap();
        zip.finish().unwrap();

        assert!(matches!(read(&path), Err(ProjectError::Manifest(_))));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_future_version_is_rejected() {
        let dir = std::env::temp_dir().join("etcharion-project-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("future.etchio");

        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        zip.start_file(MANIFEST, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(br#"{"format":"etcharion-project","version":7}"#)
            .unwrap();
        zip.finish().unwrap();

        assert!(matches!(read(&path), Err(ProjectError::Version(7))));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_drill_source_becomes_a_drill_layer() {
        let drill = "M48\nMETRIC\nT1C0.8\n%\nT1\nX10.0Y10.0\nM30\n";
        let sources = vec![SourceFile {
            member: "drills/board.drl".to_owned(),
            name: "board.drl".to_owned(),
            kind: LayerKind::Drill,
            side: LayerSide::None,
            bytes: drill.as_bytes().to_vec(),
        }];
        let value = manifest_value("t", &sources);
        assert_eq!(value["drills"][0]["nc_role"], "primary");

        let board = parse_sources(&sources);
        assert_eq!(board.layers.len(), 1);
        assert_eq!(board.layers[0].kind(), LayerKind::Drill);
        assert_eq!(board.layers[0].objects[0].kind, ObjectKind::Flash);
    }

    #[test]
    fn the_gerber_fixture_parses_into_the_expected_point() {
        let board = parse_sources(&sample());
        let layer = &board.layers[0];
        assert_eq!(layer.len(), 1);
        let point = layer.object_points(&layer.objects[0])[0];
        assert_eq!(
            point,
            Point::new(Nm::new(10 * NM_PER_MM), Nm::new(10 * NM_PER_MM))
        );
        let _ = Layer::new("unused", LayerKind::Other, LayerSide::None);
    }

    #[test]
    fn an_edited_board_survives_the_archive() {
        let sources = sample();
        let mut board = parse_sources(&sources);
        let layer = &mut board.layers[0];
        layer.name = "renamed-top".to_owned();
        let object = layer.objects[0];
        let moved = Point::new(Nm::new(20_000_000), Nm::new(10_000_000));
        layer.replace_object(
            0,
            etcharion_model::ObjectSpec {
                kind: object.kind,
                aperture: object.aperture,
                width: object.width,
                clear: object.clear,
            },
            &[moved],
            &[],
        );

        let dir = std::env::temp_dir().join("etcharion-project-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("edited.etchio");
        write_board(&path, "edited", &sources, &board).unwrap();
        let project = read(&path).unwrap();

        assert_eq!(project.board.layers[0].name, "renamed-top");
        let point = project.board.layers[0].object_points(&project.board.layers[0].objects[0])[0];
        assert_eq!(point.x, Nm::new(20_000_000), "the move was saved");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn origins_survive_the_archive() {
        use etcharion_model::OriginKind;

        let sources = sample();
        let mut board = parse_sources(&sources);
        board.origins.set(
            OriginKind::Space,
            Some(Point::new(Nm::new(5_000_000), Nm::new(-2_000_000))),
        );
        board.origins.set(
            OriginKind::Grid,
            Some(Point::new(Nm::new(1_000_000), Nm::new(2_000_000))),
        );
        board.origins.set(OriginKind::FilmBox, None);

        let dir = std::env::temp_dir().join("etcharion-project-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("origins.etchio");
        write_board(&path, "origins", &sources, &board).unwrap();
        let project = read(&path).unwrap();

        assert_eq!(project.board.origins.space(), board.origins.space());
        assert_eq!(project.board.origins.grid(), board.origins.grid());
        assert_eq!(project.board.origins.film_box(), board.origins.film_box());
        assert!(project.board.origins.is_set(OriginKind::Grid));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_library_survives_the_archive() {
        let sources = sample();
        let mut board = parse_sources(&sources);
        board.library.insert(etcharion_model::LibraryItem::new(
            "aperture/test/1",
            etcharion_model::LibraryKind::Aperture,
            "Round 0.3",
            serde_json::json!({"shape": "circle"}),
        ));

        let dir = std::env::temp_dir().join("etcharion-project-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("library.etchio");
        write_board(&path, "library", &sources, &board).unwrap();
        let project = read(&path).unwrap();
        assert_eq!(project.board.library.len(), 1);
        assert_eq!(
            project.board.library.get("aperture/test/1").unwrap().name,
            "Round 0.3"
        );
        std::fs::remove_file(&path).ok();
    }
}
