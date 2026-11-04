//! Library operations: collect apertures, apply them, place footprints.
//!
//! The library stores payloads as JSON, so these functions are the only place
//! that knows what an aperture or a footprint payload means. Everything else
//! carries the items without interpreting them.

use etcharion_model::{
    Aperture, ApertureShape, Board, Layer, Library, LibraryItem, LibraryKind, Nm, ObjectKind, Point,
};

use crate::aperture_json::{aperture_payload, shape_from_payload};
use crate::edit::{Commit, History};
use serde_json::{Value, json};
use thiserror::Error;

/// A failure while working with a library.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum LibraryError {
    /// The item is not in the library.
    #[error("no library item `{0}`")]
    Missing(String),
    /// The item is the wrong kind.
    #[error("item `{0}` is not the expected kind")]
    Kind(String),
    /// The payload could not be read.
    #[error("item `{0}` has an unreadable payload")]
    Payload(String),
    /// The layer does not exist.
    #[error("no layer {0}")]
    NoLayer(usize),
}

/// Stores a stencil recipe and returns its item id.
#[must_use]
pub fn add_stencil(
    library: &mut Library,
    name: &str,
    thickness_nm: i64,
    expansion_nm: i64,
) -> String {
    let id = format!("stencil/{}", slug(name));
    let payload = json!({
        "thickness_nm": thickness_nm,
        "expansion_nm": expansion_nm,
    });
    library.insert(LibraryItem::new(
        id.clone(),
        LibraryKind::Stencil,
        name,
        payload,
    ));
    id
}

/// Stores a documentation symbol and returns its item id.
#[must_use]
pub fn add_symbol(library: &mut Library, name: &str, pins: &[(String, String)]) -> String {
    let id = format!("symbol/{}", slug(name));
    let payload = json!({
        "pins": pins
            .iter()
            .map(|(number, pin_name)| json!({"number": number, "name": pin_name}))
            .collect::<Vec<_>>(),
    });
    library.insert(LibraryItem::new(
        id.clone(),
        LibraryKind::Symbol,
        name,
        payload,
    ));
    id
}

/// Imports a package into the board library, with one undo step.
///
/// Items replace existing ones by id, which is the same rule as `insert`.
pub fn import_library(board: &mut Board, history: &mut History, items: Vec<LibraryItem>) -> usize {
    import_library_report(board, history, items).total()
}

fn slug(name: &str) -> String {
    name.to_ascii_lowercase()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '-'
            }
        })
        .collect()
}

/// Stores every aperture used by a board, returned as the new item count.
pub fn collect_apertures(board: &mut Board) -> usize {
    let mut added = 0;
    for layer in &board.layers {
        for (code, aperture) in &layer.apertures {
            let name = format!("{} D{code}", layer.name);
            let id = format!("aperture/{}/{}", layer.name, code);
            let payload = aperture_payload(&aperture.shape);
            board
                .library
                .insert(LibraryItem::new(id, LibraryKind::Aperture, name, payload));
            added += 1;
        }
    }
    added
}

/// Stores a custom aperture and returns its item id.
pub fn add_aperture(library: &mut Library, name: &str, shape: &ApertureShape) -> String {
    let slug = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>();
    let id = format!("aperture/custom/{slug}");
    let payload = aperture_payload(shape);
    library.insert(LibraryItem::new(
        id.clone(),
        LibraryKind::Aperture,
        name,
        payload,
    ));
    id
}

/// Applies a library aperture to a layer, returning its new D-code.
///
/// # Errors
///
/// Returns [`LibraryError`] when the item is missing, of another kind, or its
/// payload is unreadable.
pub fn apply_aperture(
    board: &mut Board,
    layer_index: usize,
    item_id: &str,
) -> Result<u32, LibraryError> {
    let item = board
        .library
        .get(item_id)
        .ok_or_else(|| LibraryError::Missing(item_id.to_owned()))?;
    if item.kind != LibraryKind::Aperture {
        return Err(LibraryError::Kind(item_id.to_owned()));
    }
    let shape = shape_from_payload(&item.payload)
        .ok_or_else(|| LibraryError::Payload(item_id.to_owned()))?;

    let layer = board
        .layers
        .get_mut(layer_index)
        .ok_or(LibraryError::NoLayer(layer_index))?;
    let code = layer.apertures.keys().next_back().copied().unwrap_or(9) + 1;
    layer.apertures.insert(code, Aperture { code, shape });
    Ok(code)
}

/// One pad of a footprint, relative to its origin.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FootprintPad {
    /// Horizontal offset from the footprint origin, nanometres.
    pub x_nm: i64,
    /// Vertical offset, nanometres.
    pub y_nm: i64,
    /// Pad diameter, nanometres.
    pub diameter_nm: i64,
}

/// Stores a footprint and returns its item id.
pub fn add_footprint(library: &mut Library, name: &str, pads: &[FootprintPad]) -> String {
    let id = format!("part/{}", name.to_ascii_lowercase().replace(' ', "-"));
    let payload = json!({
        "pads": pads
            .iter()
            .map(|pad| json!({"x": pad.x_nm, "y": pad.y_nm, "d": pad.diameter_nm}))
            .collect::<Vec<_>>(),
    });
    library.insert(LibraryItem::new(
        id.clone(),
        LibraryKind::Part,
        name,
        payload,
    ));
    id
}

/// Places a footprint on a layer as flashes, returning how many were added.
///
/// # Errors
///
/// Returns [`LibraryError`] when the item is missing, of another kind, or its
/// payload is unreadable.
pub fn place_footprint(
    board: &mut Board,
    layer_index: usize,
    item_id: &str,
    at: Point,
) -> Result<usize, LibraryError> {
    let item = board
        .library
        .get(item_id)
        .ok_or_else(|| LibraryError::Missing(item_id.to_owned()))?;
    if item.kind != LibraryKind::Part {
        return Err(LibraryError::Kind(item_id.to_owned()));
    }
    let pads = item
        .payload
        .get("pads")
        .and_then(Value::as_array)
        .ok_or_else(|| LibraryError::Payload(item_id.to_owned()))?
        .iter()
        .filter_map(|pad| {
            Some((
                pad.get("x")?.as_i64()?,
                pad.get("y")?.as_i64()?,
                pad.get("d")?.as_i64()?,
            ))
        })
        .collect::<Vec<_>>();

    let layer: &mut Layer = board
        .layers
        .get_mut(layer_index)
        .ok_or(LibraryError::NoLayer(layer_index))?;

    let mut placed = 0;
    for (x, y, diameter) in pads {
        let code = layer
            .apertures
            .values()
            .find(|aperture| matches!(aperture.shape, ApertureShape::Circle { diameter: d } if d.get() == diameter))
            .map(|aperture| aperture.code)
            .unwrap_or_else(|| {
                let code = layer.apertures.keys().next_back().copied().unwrap_or(9) + 1;
                layer.apertures.insert(
                    code,
                    Aperture {
                        code,
                        shape: ApertureShape::Circle {
                            diameter: Nm::new(diameter),
                        },
                    },
                );
                code
            });
        let position = Point::new(Nm::new(at.x.get() + x), Nm::new(at.y.get() + y));
        layer.add_object_with_polarity(ObjectKind::Flash, code, Nm::ZERO, &[position], &[], false);
        placed += 1;
    }

    Ok(placed)
}

/// What an import did to the library.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Items the library did not have.
    pub added: usize,
    /// Items that replaced one with the same id.
    pub replaced: usize,
}

impl ImportReport {
    /// Everything the import wrote.
    #[must_use]
    pub fn total(self) -> usize {
        self.added + self.replaced
    }
}

/// Imports items and says which of them replaced an existing one.
///
/// The library keys items by id, so a second import of the same file is all
/// replacements; the window says so instead of reporting a silent overwrite.
pub fn import_library_report(
    board: &mut Board,
    history: &mut History,
    items: Vec<LibraryItem>,
) -> ImportReport {
    let before = board.library.clone();
    let mut report = ImportReport::default();
    for item in &items {
        if board.library.get(&item.id).is_some() {
            report.replaced += 1;
        } else {
            report.added += 1;
        }
        board.library.insert(item.clone());
    }
    if !items.is_empty() {
        history.push(Commit::library(
            "import library",
            before,
            board.library.clone(),
        ));
    }
    report
}

/// Removes one item, in one undo step; false when it was not there.
pub fn delete_library_item(board: &mut Board, history: &mut History, id: &str) -> bool {
    let before = board.library.clone();
    let count = board.library.items.len();
    board.library.items.retain(|item| item.id != id);
    if board.library.items.len() == count {
        return false;
    }
    history.push(Commit::library(
        "delete library item",
        before,
        board.library.clone(),
    ));
    true
}

/// The shape an aperture library item carries, if its payload can be read.
#[must_use]
pub fn aperture_shape_of(item: &LibraryItem) -> Option<ApertureShape> {
    if item.kind != LibraryKind::Aperture {
        return None;
    }
    shape_from_payload(&item.payload)
}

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
fn parse_aperture_items(text: &str) -> Result<Vec<LibraryItem>, ApertureFileError> {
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

/// True when a path names an archive rather than a JSON document.
#[must_use]
pub fn is_archive(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".zip")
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

/// Writes the library's apertures to `path`, JSON or ZIP by its extension.
///
/// # Errors
///
/// Returns the error text when the file cannot be written.
pub fn export_apertures_to(board: &Board, path: &str) -> Result<usize, String> {
    let result = if is_archive(path) {
        export_apertures_zip(board, path)
    } else {
        export_apertures_file(board, path)
    };
    result.map_err(|error| error.to_string())
}

/// Reads apertures from `path`, JSON or ZIP by its extension.
///
/// # Errors
///
/// Returns [`ApertureFileError`] when the file cannot be read or parsed.
pub fn import_apertures_from(
    board: &mut Board,
    history: &mut History,
    path: &str,
) -> Result<ImportReport, ApertureFileError> {
    if is_archive(path) {
        import_apertures_zip(board, history, path)
    } else {
        let text =
            std::fs::read_to_string(path).map_err(|error| ApertureFileError(error.to_string()))?;
        let items = parse_aperture_items(&text)?;
        Ok(import_library_report(board, history, items))
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{LayerKind, LayerSide};

    fn board() -> Board {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn apertures_are_collected_and_applied() {
        let mut board = board();
        assert_eq!(collect_apertures(&mut board), 1);

        let item = board.library.items[0].id.clone();
        let code = apply_aperture(&mut board, 0, &item).unwrap();
        assert_eq!(board.layers[0].apertures.len(), 2);
        assert!(board.layers[0].apertures.contains_key(&code));
    }

    #[test]
    fn every_shape_survives_the_library_payload() {
        use crate::aperture_json::{aperture_payload, shape_from_payload};
        use etcharion_model::{CornerStyle, Deg, HomePlateVariant, MacroShape, Mirror};
        let shapes = [
            ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
            ApertureShape::Rectangle {
                width: Nm::new(2_000_000),
                height: Nm::new(900_000),
                rotation: Deg::new(30.0),
                corner: CornerStyle::Round,
                mirror: Mirror::X,
                corner_size: Nm::new(250_000),
            },
            ApertureShape::RoundedRectangle {
                width: Nm::new(1_500_000),
                height: Nm::new(800_000),
                radius: Nm::new(200_000),
                rotation: Deg::new(-15.0),
            },
            ApertureShape::Obround {
                width: Nm::new(1_500_000),
                height: Nm::new(700_000),
                rotation: Deg::new(90.0),
            },
            ApertureShape::Polygon {
                diameter: Nm::new(1_200_000),
                vertices: 8,
                rotation: Deg::new(22.5),
            },
            ApertureShape::Outline {
                points: vec![
                    Point::new(Nm::ZERO, Nm::ZERO),
                    Point::new(Nm::new(1_000_000), Nm::ZERO),
                    Point::new(Nm::new(500_000), Nm::new(800_000)),
                ],
            },
            ApertureShape::Macro {
                shapes: vec![
                    MacroShape::Circle {
                        centre: Point::new(Nm::ZERO, Nm::ZERO),
                        diameter: Nm::new(600_000),
                    },
                    MacroShape::Rectangle {
                        centre: Point::new(Nm::new(900_000), Nm::ZERO),
                        width: Nm::new(400_000),
                        height: Nm::new(200_000),
                        rotation: Deg::new(45.0),
                    },
                ],
            },
            ApertureShape::Donut {
                width: Nm::new(1_300_000),
                height: Nm::new(1_300_000),
                thickness: Nm::new(300_000),
                rotation: Deg::ZERO,
            },
            ApertureShape::Thermal {
                outer: Nm::new(1_400_000),
                inner: Nm::new(700_000),
                spokes: 4,
                spoke_angle: Deg::new(45.0),
                gap: Nm::new(200_000),
                rotation: Deg::ZERO,
            },
            ApertureShape::DPack {
                width: Nm::new(1_000_000),
                height: Nm::new(1_000_000),
                gap_x: Nm::new(150_000),
                gap_y: Nm::new(150_000),
                columns: 3,
                rows: 2,
                rotation: Deg::ZERO,
            },
            ApertureShape::HomePlate {
                width: Nm::new(1_200_000),
                height: Nm::new(900_000),
                cut: Nm::new(300_000),
                rotation: Deg::ZERO,
                variant: HomePlateVariant::Radius,
            },
        ];
        for shape in shapes {
            let payload = aperture_payload(&shape);
            assert_eq!(
                shape_from_payload(&payload),
                Some(shape.clone()),
                "{shape:?} did not survive its payload"
            );
            // The name and the parameters stay for the inspector's table.
            assert!(payload.get("shape").and_then(Value::as_str).is_some());
        }
    }

    #[test]
    fn the_first_payload_format_still_reads() {
        use crate::aperture_json::shape_from_payload;
        let circle = json!({"shape": "circle", "parameters": [600_000]});
        assert_eq!(
            shape_from_payload(&circle),
            Some(ApertureShape::Circle {
                diameter: Nm::new(600_000)
            })
        );
        let outline = json!({
            "shape": "outline",
            "parameters": [0, 0, 1_000_000, 0, 500_000, 800_000],
        });
        assert!(matches!(
            shape_from_payload(&outline),
            Some(ApertureShape::Outline { points }) if points.len() == 3
        ));
    }

    #[test]
    fn an_import_says_what_it_added_and_what_it_replaced() {
        let mut board = board();
        collect_apertures(&mut board);
        let mut history = History::new(4);
        let before = count_aperture_items(&board);
        let item = board.library.items[0].clone();
        let report = import_library_report(&mut board, &mut history, vec![item.clone()]);
        assert_eq!(
            report,
            ImportReport {
                added: 0,
                replaced: 1
            }
        );
        assert_eq!(count_aperture_items(&board), before);

        let fresh = LibraryItem::new(
            "aperture/custom/one",
            LibraryKind::Aperture,
            "One",
            json!({"shape": "circle", "parameters": [1_000_000]}),
        );
        let report = import_library_report(&mut board, &mut history, vec![fresh]);
        assert_eq!(
            report,
            ImportReport {
                added: 1,
                replaced: 0
            }
        );
        assert_eq!(count_aperture_items(&board), before + 1);
    }

    #[test]
    fn a_deleted_item_comes_back_with_undo() {
        let mut board = board();
        let mut history = History::new(4);
        collect_apertures(&mut board);
        let id = board.library.items[0].id.clone();
        assert!(delete_library_item(&mut board, &mut history, &id));
        assert!(board.library.get(&id).is_none());
        history.undo(&mut board).unwrap();
        assert!(board.library.get(&id).is_some());
        assert!(!delete_library_item(&mut board, &mut history, "nope"));
    }

    fn count_aperture_items(board: &Board) -> usize {
        board
            .library
            .items
            .iter()
            .filter(|item| item.kind == LibraryKind::Aperture)
            .count()
    }

    #[test]
    fn an_archive_round_trips_through_its_json_member() {
        let mut board = board();
        collect_apertures(&mut board);
        let dir = std::env::temp_dir().join("etcharion-aperture-library-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("apertures.zip");
        let path_text = path.to_string_lossy().to_string();
        assert_eq!(export_apertures_zip(&board, &path_text).unwrap(), 1);

        let mut other = Board::new();
        other.push(Layer::new("B.CU", LayerKind::Copper, LayerSide::Bottom));
        let mut history = History::new(4);
        let report = import_apertures_from(&mut other, &mut history, &path_text).unwrap();
        assert_eq!(report.added, 1);
        let item = &other.library.items[0];
        assert_eq!(
            aperture_shape_of(item),
            Some(ApertureShape::Circle {
                diameter: Nm::new(1_000_000)
            })
        );
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_foreign_library_file_is_refused() {
        let error =
            parse_aperture_items(r#"{"format":"kicad","version":1,"items":[]}"#).unwrap_err();
        assert!(error.0.contains("marker"), "{}", error.0);
        let error =
            parse_aperture_items(r#"{"format":"etcharion-library","version":9,"items":[]}"#)
                .unwrap_err();
        assert!(error.0.contains("version 9"), "{}", error.0);
    }

    #[test]
    fn a_repeated_id_is_refused() {
        let item = json!({
            "id": "aperture/custom/one",
            "kind": "aperture",
            "name": "One",
            "version": 1,
            "tags": [],
            "payload": {"shape": "circle", "parameters": [1_000_000]},
        });
        let document = json!({
            "format": "etcharion-library",
            "version": 1,
            "items": [item, item],
        });
        let error = parse_aperture_items(&document.to_string()).unwrap_err();
        assert!(error.0.contains("twice"), "{}", error.0);
    }

    #[test]
    fn the_bare_list_written_before_the_marker_still_reads() {
        let items = json!([{
            "id": "aperture/custom/one",
            "kind": "aperture",
            "name": "One",
            "version": 1,
            "tags": [],
            "payload": {"shape": "circle", "parameters": [1_000_000]},
        }]);
        let items = parse_aperture_items(&items.to_string()).unwrap();
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn a_missing_item_is_an_error() {
        let mut board = board();
        assert!(matches!(
            apply_aperture(&mut board, 0, "nope"),
            Err(LibraryError::Missing(_))
        ));
    }

    #[test]
    fn a_footprint_places_its_pads() {
        let mut board = board();
        let pads = [
            FootprintPad {
                x_nm: -500_000,
                y_nm: 0,
                diameter_nm: 600_000,
            },
            FootprintPad {
                x_nm: 500_000,
                y_nm: 0,
                diameter_nm: 600_000,
            },
        ];
        let id = add_footprint(&mut board.library, "0603", &pads);
        let placed = place_footprint(
            &mut board,
            0,
            &id,
            Point::new(Nm::new(2_000_000), Nm::new(3_000_000)),
        )
        .unwrap();

        assert_eq!(placed, 2);
        assert_eq!(board.layers[0].objects.len(), 2);
        let first = board.layers[0].object_points(&board.layers[0].objects[0])[0];
        assert_eq!(first, Point::new(Nm::new(1_500_000), Nm::new(3_000_000)));
    }

    #[test]
    fn a_custom_aperture_round_trips_into_a_layer() {
        let mut library = etcharion_model::Library::default();
        let shape = ApertureShape::RoundedRectangle {
            width: Nm::new(1_600_000),
            height: Nm::new(900_000),
            radius: Nm::new(150_000),
            rotation: etcharion_model::Deg::ZERO,
        };
        let id = add_aperture(&mut library, "SOIC pad", &shape);

        let mut board = board();
        board.library = library;
        let code = apply_aperture(&mut board, 0, &id).unwrap();
        assert_eq!(board.layers[0].apertures[&code].shape, shape);
    }

    #[test]
    fn a_stencil_and_a_symbol_can_be_authored() {
        let mut library = Library::default();
        let stencil = add_stencil(&mut library, "Fine pitch 0.12", 120_000, 50_000);
        let symbol = add_symbol(
            &mut library,
            "Op-amp",
            &[
                ("1".to_owned(), "OUT".to_owned()),
                ("2".to_owned(), "IN-".to_owned()),
            ],
        );
        assert_eq!(library.by_kind(LibraryKind::Stencil).len(), 1);
        assert_eq!(library.by_kind(LibraryKind::Symbol).len(), 1);
        let stencil_item = library.get(&stencil).unwrap();
        assert_eq!(stencil_item.payload["thickness_nm"], 120_000);
        assert_eq!(
            library.get(&symbol).unwrap().payload["pins"][1]["name"],
            "IN-"
        );
    }

    #[test]
    fn importing_a_library_is_one_undo_step() {
        let mut board = board();
        let mut history = History::new(10);
        let items = vec![
            LibraryItem::new("aperture/a", LibraryKind::Aperture, "A", json!({})),
            LibraryItem::new("part/b", LibraryKind::Part, "B", json!({})),
        ];
        assert_eq!(import_library(&mut board, &mut history, items), 2);
        assert_eq!(board.library.len(), 2);
        assert_eq!(history.depth(), 1);
        history.undo(&mut board);
        assert_eq!(board.library.len(), 0);
        history.redo(&mut board);
        assert_eq!(board.library.len(), 2);
    }
}
