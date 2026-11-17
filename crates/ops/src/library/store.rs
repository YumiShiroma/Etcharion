//! The aperture library file: the document it writes and the reader it accepts.
//!
//! An aperture file is a JSON document with a marker and a version, so a vendor
//! file that says it is something else is refused rather than half-imported. A
//! bare list written before the marker still reads. Errors are
//! [`ApertureFileError`], whose text reaches the window unchanged.

use etcharion_model::{Board, LibraryItem, LibraryKind};
use serde_json::{Value, json};

use super::{ImportReport, import_library_report};
use crate::edit::History;

/// The marker `docs/libraries.md` promises a library file carries.
const LIBRARY_FILE_FORMAT: &str = "etcharion-library";
/// The version this build writes and reads.
const LIBRARY_FILE_VERSION: u64 = 1;

/// The aperture items of a library as a JSON document.
fn aperture_items(board: &Board) -> Vec<LibraryItem> {
    board
        .library
        .items
        .iter()
        .filter(|item| item.kind == LibraryKind::Aperture)
        .cloned()
        .collect()
}

/// The document an aperture file holds: a marker, a version and the items.
fn aperture_document(items: &[LibraryItem]) -> Result<String, ApertureFileError> {
    serde_json::to_string_pretty(&json!({
        "format": LIBRARY_FILE_FORMAT,
        "version": LIBRARY_FILE_VERSION,
        "items": items,
    }))
    .map_err(|error| ApertureFileError(error.to_string()))
}

/// Reads the document, or the bare list the editor wrote before the marker.
///
/// A foreign marker, an unknown version and a repeated id are errors: a vendor
/// file that says it is something else must not be half-imported, and two items
/// with one id have no order to merge in.
pub(super) fn parse_aperture_items(text: &str) -> Result<Vec<LibraryItem>, ApertureFileError> {
    let value = serde_json::from_str::<Value>(text)
        .map_err(|error| ApertureFileError(error.to_string()))?;
    let items = if value.is_array() {
        serde_json::from_value::<Vec<LibraryItem>>(value)
            .map_err(|error| ApertureFileError(error.to_string()))?
    } else {
        let format = value.get("format").and_then(Value::as_str);
        if format != Some(LIBRARY_FILE_FORMAT) {
            return Err(ApertureFileError(
                "not an aperture library: no marker".to_owned(),
            ));
        }
        let version = value.get("version").and_then(Value::as_u64).unwrap_or(0);
        if version != LIBRARY_FILE_VERSION {
            return Err(ApertureFileError(format!(
                "library version {version} is not version {LIBRARY_FILE_VERSION}"
            )));
        }
        serde_json::from_value::<Vec<LibraryItem>>(
            value
                .get("items")
                .cloned()
                .ok_or_else(|| ApertureFileError("no items in the library".to_owned()))?,
        )
        .map_err(|error| ApertureFileError(error.to_string()))?
    };
    let items = items
        .into_iter()
        .filter(|item| item.kind == LibraryKind::Aperture)
        .collect::<Vec<_>>();
    let mut seen = std::collections::BTreeSet::new();
    for item in &items {
        if !seen.insert(item.id.as_str()) {
            return Err(ApertureFileError(format!("`{}` appears twice", item.id)));
        }
    }
    Ok(items)
}
/// Writes the library's apertures as a ZIP holding `apertures.json`.
///
/// # Errors
///
/// Returns the I/O error, or an archive error wrapped in it, when the file
/// cannot be written.
pub fn export_apertures_zip(board: &Board, path: &str) -> std::io::Result<usize> {
    let items = aperture_items(board);
    let text =
        aperture_document(&items).map_err(|error| std::io::Error::other(error.to_string()))?;
    let file = std::fs::File::create(path)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("apertures.json", options)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::io::Write::write_all(&mut zip, text.as_bytes())?;
    zip.finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    Ok(items.len())
}

/// Reads aperture items from the first JSON member of a ZIP.
///
/// # Errors
///
/// Returns [`ApertureFileError`] when the archive or its JSON member cannot be
/// read.
pub fn import_apertures_zip(
    board: &mut Board,
    history: &mut History,
    path: &str,
) -> Result<ImportReport, ApertureFileError> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|error| ApertureFileError(error.to_string()))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|error| ApertureFileError(error.to_string()))?;
    let mut text = String::new();
    let mut found = false;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| ApertureFileError(error.to_string()))?;
        let name = entry
            .name()
            .map_err(|error| ApertureFileError(error.to_string()))?
            .to_string();
        if name.ends_with(".json") {
            entry
                .read_to_string(&mut text)
                .map_err(|error| ApertureFileError(error.to_string()))?;
            found = true;
            break;
        }
    }
    if !found {
        return Err(ApertureFileError("the archive holds no JSON".to_owned()));
    }
    let items = parse_aperture_items(&text)?;
    Ok(import_library_report(board, history, items))
}
/// Writes the aperture items of the project library to a JSON file.
///
/// # Errors
///
/// Returns the I/O error, or a serialisation error wrapped in it, when the file
/// cannot be written.
pub fn export_apertures_file(board: &Board, path: &str) -> std::io::Result<usize> {
    let items = aperture_items(board);
    let text =
        aperture_document(&items).map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::write(path, text)?;
    Ok(items.len())
}

/// Reads aperture items from a JSON file into the project library.
///
/// # Errors
///
/// Returns the I/O error when the file cannot be read, or a parse error wrapped
/// in it when the file is not a library list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApertureFileError(pub String);

impl std::fmt::Display for ApertureFileError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Imports aperture items from a JSON file.
///
/// # Errors
///
/// Returns [`ApertureFileError`] when the file cannot be read or parsed.
pub fn import_apertures_file(
    board: &mut Board,
    history: &mut History,
    path: &str,
) -> Result<usize, ApertureFileError> {
    let text =
        std::fs::read_to_string(path).map_err(|error| ApertureFileError(error.to_string()))?;
    let items = parse_aperture_items(&text)?;
    Ok(import_library_report(board, history, items).total())
}
