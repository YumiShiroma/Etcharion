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
    let value = etcharion_model::json::from_str::<Value>(text)
        .map_err(|error| ApertureFileError(error.to_string()))?;
    let items = if value.is_array() {
        etcharion_model::json::from_value::<Vec<LibraryItem>>(&value)
            .map_err(|error| ApertureFileError(error.to_string()))?
    } else {
        let format = match value.get("format") {
            None => {
                return Err(ApertureFileError(
                    "not an aperture library: no marker".to_owned(),
                ));
            }
            Some(Value::String(format)) => format.as_str(),
            Some(_) => {
                return Err(ApertureFileError(
                    "key `format` must be a string".to_owned(),
                ));
            }
        };
        if format != LIBRARY_FILE_FORMAT {
            return Err(ApertureFileError(format!(
                "not an aperture library: marker is `{format}`"
            )));
        }
        let version = match value.get("version") {
            None => 0,
            Some(Value::Number(number)) => number.as_u64().unwrap_or(0),
            Some(_) => {
                return Err(ApertureFileError(
                    "key `version` must be a non-negative integer".to_owned(),
                ));
            }
        };
        if version != LIBRARY_FILE_VERSION {
            return Err(ApertureFileError(format!(
                "library version {version} is not version {LIBRARY_FILE_VERSION}"
            )));
        }
        let items = match value.get("items") {
            None => return Err(ApertureFileError("no items in the library".to_owned())),
            Some(items @ Value::Array(_)) => items,
            Some(_) => {
                return Err(ApertureFileError("key `items` must be an array".to_owned()));
            }
        };
        etcharion_model::json::from_value::<Vec<LibraryItem>>(items)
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
        if let Some(shape) = super::aperture_shape_of(item) {
            shape
                .validate()
                .map_err(|error| ApertureFileError(format!("`{}`: {error}", item.id)))?;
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
/// Every entry is checked before it is read: a symlink is refused, a name may
/// not be absolute or leave the archive root, and the entry count, per-entry
/// and total byte budgets and the decompression-ratio cap all apply. The first
/// JSON member in archive order wins; if two entries share a name the zip
/// reader keeps the last one.
///
/// # Errors
///
/// Returns [`ApertureFileError`] when the archive or its JSON member cannot be
/// read, when an entry is refused, or when a limit is exceeded.
pub fn import_apertures_zip(
    board: &mut Board,
    history: &mut History,
    path: &str,
) -> Result<ImportReport, ApertureFileError> {
    let file = std::fs::File::open(path).map_err(|error| ApertureFileError(error.to_string()))?;
    let text = read_json_member(file)?;
    let items = parse_aperture_items(&text)?;
    Ok(import_library_report(board, history, items))
}

/// Largest number of entries an aperture pack may hold.
///
/// A pack is one JSON document; a few hundred entries would already be unusual.
/// 4 096 leaves room for a vendor archive that carries previews beside the
/// document and still refuses one whose only purpose is to make the reader loop.
const MAX_ENTRIES: usize = 4_096;

/// Largest uncompressed member, in bytes.
///
/// A 256 MiB aperture document is far beyond any real library; the cap is per
/// entry so one hostile member cannot exhaust memory.
const MAX_ENTRY_BYTES: u64 = 256 * 1024 * 1024;

/// Largest uncompressed total, in bytes, read from one archive.
///
/// One gigabyte covers a pack that carries full-size previews beside the
/// document, while a zip bomb stops long before memory does.
const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;

/// Largest decompression ratio, uncompressed over compressed, for one entry.
///
/// Aperture JSON compresses at roughly five to twenty times; real packs do not
/// approach 200:1, while a bomb of zeros inflates thousands of times.
const MAX_RATIO: u64 = 200;

/// Reads the first JSON member of a ZIP, bounded and with its entries checked.
fn read_json_member<R: std::io::Read + std::io::Seek>(
    file: R,
) -> Result<String, ApertureFileError> {
    use std::io::Read;

    let mut archive =
        zip::ZipArchive::new(file).map_err(|error| ApertureFileError(error.to_string()))?;
    if archive.len() > MAX_ENTRIES {
        return Err(ApertureFileError(format!(
            "the archive holds {} entries; the limit is {MAX_ENTRIES}",
            archive.len()
        )));
    }
    let mut total = 0u64;
    let mut text = None;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| ApertureFileError(error.to_string()))?;
        let name = entry
            .name()
            .map_err(|error| ApertureFileError(error.to_string()))?
            .to_string();
        if entry.is_symlink() {
            return Err(refused(&name, "a symlink entry"));
        }
        relative_path(&name).map_err(|why| refused(&name, why))?;
        let declared = entry.size();
        let compressed = entry.compressed_size();
        if declared > MAX_ENTRY_BYTES {
            return Err(refused(
                &name,
                &format!(
                    "uncompressed size {declared} exceeds the {MAX_ENTRY_BYTES}-byte entry limit"
                ),
            ));
        }
        if total.saturating_add(declared) > MAX_TOTAL_BYTES {
            return Err(refused(
                &name,
                &format!("the archive would exceed the {MAX_TOTAL_BYTES}-byte total limit"),
            ));
        }
        if ratio_exceeded(declared, compressed) {
            return Err(refused(
                &name,
                &format!(
                    "decompresses {declared} bytes from {compressed}; the {MAX_RATIO}x ratio limit is exceeded"
                ),
            ));
        }
        if text.is_none() && name.ends_with(".json") {
            let remaining = MAX_TOTAL_BYTES.saturating_sub(total);
            let limit = declared.min(MAX_ENTRY_BYTES).min(remaining);
            let mut bytes = Vec::new();
            entry
                .take(limit.saturating_add(1))
                .read_to_end(&mut bytes)
                .map_err(|error| ApertureFileError(error.to_string()))?;
            let written = bytes.len() as u64;
            if written > limit {
                return Err(refused(
                    &name,
                    &format!("inflates past the {limit}-byte limit"),
                ));
            }
            if ratio_exceeded(written, compressed) {
                return Err(refused(
                    &name,
                    &format!("the {MAX_RATIO}x ratio limit is exceeded"),
                ));
            }
            total += written;
            text = Some(
                String::from_utf8(bytes).map_err(|error| ApertureFileError(error.to_string()))?,
            );
        }
    }
    text.ok_or_else(|| ApertureFileError("the archive holds no JSON".to_owned()))
}

/// Turns an entry name into a path relative to the archive root.
///
/// The check is component-wise and treats both `/` and `\` as separators, so a
/// name written for Windows cannot carry a `..` past a Unix check. A parent
/// component, a root, a drive letter, a colon, an empty name and a NUL are
/// refused; the result is rebuilt from the accepted components.
fn relative_path(name: &str) -> Result<std::path::PathBuf, &'static str> {
    if name.is_empty() || name.contains('\0') {
        return Err("an empty or NUL-containing name");
    }
    if name.starts_with('/') || name.starts_with('\\') {
        return Err("an absolute path");
    }
    let mut path = std::path::PathBuf::new();
    for part in name.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err("a parent-directory component");
        }
        if part.contains(':') {
            return Err("a colon (drive letter or alternate stream)");
        }
        path.push(part);
    }
    if path.as_os_str().is_empty() {
        return Err("an empty name");
    }
    Ok(path)
}

/// The error for one refused entry, naming the entry and the rule.
fn refused(name: &str, why: &str) -> ApertureFileError {
    ApertureFileError(format!("entry `{name}` refused: {why}"))
}

/// Whether `uncompressed` bytes from `compressed` bytes exceed [`MAX_RATIO`].
fn ratio_exceeded(uncompressed: u64, compressed: u64) -> bool {
    uncompressed > 0 && uncompressed > compressed.max(1).saturating_mul(MAX_RATIO)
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
    let text = etcharion_model::json::read_text(std::path::Path::new(path))
        .map_err(|error| ApertureFileError(error.to_string()))?;
    let items = parse_aperture_items(&text)?;
    Ok(import_library_report(board, history, items).total())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn zip_bytes(entries: &[(&str, &[u8], u32)]) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            for (name, data, attributes) in entries {
                let mut options = zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated);
                if *attributes != 0 {
                    options = options.external_attributes(*attributes);
                }
                writer.start_file(*name, options).unwrap();
                std::io::Write::write_all(&mut writer, data).unwrap();
            }
            writer.finish().unwrap();
        }
        cursor.into_inner()
    }

    #[test]
    fn a_parent_component_is_refused() {
        let bytes = zip_bytes(&[("../escape.json", b"{}", 0)]);
        let error = read_json_member(Cursor::new(bytes)).unwrap_err();
        assert!(error.to_string().contains("../escape.json"), "{error}");
    }

    #[test]
    fn an_absolute_path_is_refused() {
        let bytes = zip_bytes(&[("/etc/etcharion.json", b"{}", 0)]);
        let error = read_json_member(Cursor::new(bytes)).unwrap_err();
        assert!(error.to_string().contains("/etc/etcharion.json"), "{error}");
    }

    #[test]
    fn ten_thousand_entries_hit_the_count_cap() {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            for index in 0..10_000 {
                writer
                    .start_file(
                        format!("f{index}"),
                        zip::write::SimpleFileOptions::default(),
                    )
                    .unwrap();
                std::io::Write::write_all(&mut writer, b"x").unwrap();
            }
            writer.finish().unwrap();
        }
        let error = read_json_member(cursor).unwrap_err();
        assert!(error.to_string().contains("limit is 4096"), "{error}");
    }

    #[test]
    fn a_member_that_inflates_a_thousandfold_hits_the_ratio_cap() {
        let zeros = vec![b'0'; 1024 * 1024];
        let bytes = zip_bytes(&[("apertures.json", &zeros, 0)]);
        let error = read_json_member(Cursor::new(bytes)).unwrap_err();
        assert!(error.to_string().contains("ratio"), "{error}");
    }

    #[test]
    fn a_symlink_entry_is_refused() {
        let bytes = zip_bytes(&[("link.json", b"{}", 0o120777 << 16)]);
        let error = read_json_member(Cursor::new(bytes)).unwrap_err();
        assert!(error.to_string().contains("symlink"), "{error}");
    }
}
