//! Library operations: collect apertures, apply them, place footprints.
//!
//! The library stores payloads as JSON, so these functions are the only place
//! that knows what an aperture or a footprint payload means. Everything else
//! carries the items without interpreting them.

use etcharion_model::{
    ApertureShape, Board, Component, ComponentPin, Deg, Layer, Library, LibraryItem, LibraryKind,
    Nm, ObjectKind, Point,
};

use crate::aperture_json::{aperture_payload, shape_from_payload};
use crate::edit::{Commit, History};
use serde_json::{Value, json};
use thiserror::Error;

mod store;

use store::parse_aperture_items;
pub use store::{
    ApertureFileError, export_apertures_file, export_apertures_zip, import_apertures_file,
    import_apertures_zip,
};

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
    Ok(layer.alloc_aperture(shape))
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

/// One pin of a footprint, attached to one of its pads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FootprintPin {
    /// Pin number or designator.
    pub number: String,
    /// Pin function name.
    pub name: String,
    /// Index into the footprint's pad list.
    pub pad: usize,
}

/// Where a footprint was placed and the component created when it had pins.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FootprintPlacement {
    /// Flash pads written to the layer.
    pub pads: usize,
    /// Component index when the footprint carries pins.
    pub component: Option<usize>,
}

/// Stores a footprint and returns its item id.
pub fn add_footprint(library: &mut Library, name: &str, pads: &[FootprintPad]) -> String {
    add_footprint_with(library, name, pads, &[], None)
}

/// Stores a footprint with optional pins and a symbol reference.
pub fn add_footprint_with(
    library: &mut Library,
    name: &str,
    pads: &[FootprintPad],
    pins: &[FootprintPin],
    symbol: Option<&str>,
) -> String {
    let id = format!("part/{}", name.to_ascii_lowercase().replace(' ', "-"));
    let mut payload = json!({
        "pads": pads
            .iter()
            .map(|pad| json!({"x": pad.x_nm, "y": pad.y_nm, "d": pad.diameter_nm}))
            .collect::<Vec<_>>(),
    });
    if !pins.is_empty() {
        payload["pins"] = json!(
            pins.iter()
                .map(|pin| { json!({"number": pin.number, "name": pin.name, "pad": pin.pad}) })
                .collect::<Vec<_>>()
        );
    }
    if let Some(symbol) = symbol.filter(|name| !name.trim().is_empty()) {
        payload["symbol"] = json!(symbol);
    }
    library.insert(LibraryItem::new(
        id.clone(),
        LibraryKind::Part,
        name,
        payload,
    ));
    id
}

/// Reads the pins a footprint payload carries; an older payload has none.
#[must_use]
pub fn footprint_pins_of(item: &LibraryItem) -> Option<Vec<FootprintPin>> {
    if item.kind != LibraryKind::Part {
        return None;
    }
    let Some(value) = item.payload.get("pins") else {
        return Some(Vec::new());
    };
    value
        .as_array()?
        .iter()
        .map(|pin| {
            Some(FootprintPin {
                number: pin.get("number")?.as_str()?.to_owned(),
                name: pin
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                pad: usize::try_from(pin.get("pad")?.as_u64()?).ok()?,
            })
        })
        .collect()
}

/// Reads the symbol reference a footprint payload carries, when set.
#[must_use]
pub fn footprint_symbol_of(item: &LibraryItem) -> Option<String> {
    if item.kind != LibraryKind::Part {
        return None;
    }
    item.payload
        .get("symbol")
        .and_then(Value::as_str)
        .filter(|symbol| !symbol.trim().is_empty())
        .map(ToOwned::to_owned)
}

/// Reads the pins a symbol payload carries; an older payload has none.
#[must_use]
pub fn symbol_pins_of(item: &LibraryItem) -> Option<Vec<(String, String)>> {
    if item.kind != LibraryKind::Symbol {
        return None;
    }
    let Some(value) = item.payload.get("pins") else {
        return Some(Vec::new());
    };
    value
        .as_array()?
        .iter()
        .map(|pin| {
            Some((
                pin.get("number")?.as_str()?.to_owned(),
                pin.get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
            ))
        })
        .collect()
}

/// Reads and validates a footprint's pads before any board mutation.
fn footprint_pads_of(item: &LibraryItem) -> Result<Vec<(i64, i64, i64)>, LibraryError> {
    let entry = item
        .payload
        .get("pads")
        .and_then(Value::as_array)
        .ok_or_else(|| LibraryError::Payload(item.id.clone()))?;
    entry
        .iter()
        .map(|pad| {
            Some((
                pad.get("x")?.as_i64()?,
                pad.get("y")?.as_i64()?,
                pad.get("d")?.as_i64()?,
            ))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| LibraryError::Payload(item.id.clone()))
}

/// Writes a footprint's pads to a layer as flashes.
fn write_footprint_pads(layer: &mut Layer, pads: &[(i64, i64, i64)], at: Point) -> usize {
    let mut placed = 0;
    for &(x, y, diameter) in pads {
        let code = layer
            .apertures
            .values()
            .find(|aperture| matches!(aperture.shape, ApertureShape::Circle { diameter: d } if d.get() == diameter))
            .map(|aperture| aperture.code)
            .unwrap_or_else(|| {
                layer.alloc_aperture(ApertureShape::Circle {
                    diameter: Nm::new(diameter),
                })
            });
        let position = Point::new(Nm::new(at.x.get() + x), Nm::new(at.y.get() + y));
        layer.add_object_with_polarity(ObjectKind::Flash, code, Nm::ZERO, &[position], &[], false);
        placed += 1;
    }
    placed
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
        .ok_or_else(|| LibraryError::Missing(item_id.to_owned()))?
        .clone();
    if item.kind != LibraryKind::Part {
        return Err(LibraryError::Kind(item_id.to_owned()));
    }
    let pads = footprint_pads_of(&item)?;
    let layer = board
        .layers
        .get_mut(layer_index)
        .ok_or(LibraryError::NoLayer(layer_index))?;
    Ok(write_footprint_pads(layer, &pads, at))
}

/// Places a footprint's pads and, when it carries pins, its component.
///
/// The component's pins sit at the placed pad positions; a footprint with no
/// pins still places only its pads. The caller records the layer and component
/// deltas in one undo step.
///
/// # Errors
///
/// Returns [`LibraryError`] when the item is missing, of another kind, its
/// payload is unreadable or a pin names a pad that does not exist.
pub fn place_footprint_part(
    board: &mut Board,
    layer_index: usize,
    item_id: &str,
    at: Point,
    reference: &str,
) -> Result<FootprintPlacement, LibraryError> {
    let item = board
        .library
        .get(item_id)
        .ok_or_else(|| LibraryError::Missing(item_id.to_owned()))?
        .clone();
    if item.kind != LibraryKind::Part {
        return Err(LibraryError::Kind(item_id.to_owned()));
    }
    let pads = footprint_pads_of(&item)?;
    let pins = footprint_pins_of(&item).ok_or_else(|| LibraryError::Payload(item_id.to_owned()))?;
    if let Some(pin) = pins.iter().find(|pin| pin.pad >= pads.len()) {
        return Err(LibraryError::Payload(format!(
            "{} pin {} names pad {}",
            item_id, pin.number, pin.pad
        )));
    }
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(LibraryError::NoLayer(layer_index))?;
    let side = layer.side;
    let placed = write_footprint_pads(
        board
            .layers
            .get_mut(layer_index)
            .ok_or(LibraryError::NoLayer(layer_index))?,
        &pads,
        at,
    );
    let component = if pins.is_empty() {
        None
    } else {
        let side = if side == etcharion_model::LayerSide::Bottom {
            etcharion_model::LayerSide::Bottom
        } else {
            etcharion_model::LayerSide::Top
        };
        let reference = if reference.trim().is_empty() {
            format!("U{}", board.components.len() + 1)
        } else {
            reference.trim().to_owned()
        };
        let mut part = Component::new(
            reference,
            item.name.clone(),
            item.name.clone(),
            side,
            at,
            Deg::ZERO,
        );
        for pin in pins {
            let (x, y, _) = pads[pin.pad];
            part.pins.push(ComponentPin::new(
                pin.number,
                Point::new(Nm::new(at.x.get() + x), Nm::new(at.y.get() + y)),
            ));
        }
        let index = board.components.len();
        board.components.push(part);
        Some(index)
    };
    Ok(FootprintPlacement {
        pads: placed,
        component,
    })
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

/// True when a path names an archive rather than a JSON document.
#[must_use]
pub fn is_archive(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".zip")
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
        let text = etcharion_model::json::read_text(std::path::Path::new(path))
            .map_err(|error| ApertureFileError(error.to_string()))?;
        let items = parse_aperture_items(&text)?;
        Ok(import_library_report(board, history, items))
    }
}

#[cfg(test)]
mod tests;
