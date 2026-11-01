//! Library operations: collect apertures, apply them, place footprints.
//!
//! The library stores payloads as JSON, so these functions are the only place
//! that knows what an aperture or a footprint payload means. Everything else
//! carries the items without interpreting them.

use etcharion_model::{
    Aperture, ApertureShape, Board, Deg, Layer, Library, LibraryItem, LibraryKind, Nm, ObjectKind,
    Point,
};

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
    let before = board.library.clone();
    for item in &items {
        board.library.insert(item.clone());
    }
    if !items.is_empty() {
        history.push(Commit::library(
            "import library",
            before,
            board.library.clone(),
        ));
    }
    items.len()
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
            let payload = json!({
                "shape": shape_name(&aperture.shape),
                "parameters": shape_parameters(&aperture.shape),
            });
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
    let payload = json!({
        "shape": shape_name(shape),
        "parameters": shape_parameters(shape),
    });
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

fn shape_name(shape: &ApertureShape) -> &'static str {
    match shape {
        ApertureShape::Circle { .. } => "circle",
        ApertureShape::Rectangle { .. } => "rectangle",
        ApertureShape::RoundedRectangle { .. } => "rounded_rectangle",
        ApertureShape::Obround { .. } => "obround",
        ApertureShape::Polygon { .. } => "polygon",
        ApertureShape::Outline { .. } => "outline",
        ApertureShape::Macro { .. } => "macro",
        ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => "unsupported",
    }
}

fn shape_parameters(shape: &ApertureShape) -> Vec<i64> {
    match shape {
        ApertureShape::Circle { diameter } => vec![diameter.get()],
        ApertureShape::Rectangle { width, height, .. }
        | ApertureShape::Obround { width, height, .. } => {
            vec![width.get(), height.get()]
        }
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            ..
        } => vec![width.get(), height.get(), radius.get()],
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation,
        } => vec![diameter.get(), i64::from(*vertices), rotation.get() as i64],
        ApertureShape::Outline { points } => points
            .iter()
            .flat_map(|point| [point.x.get(), point.y.get()])
            .collect(),
        ApertureShape::Macro { .. }
        | ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => Vec::new(),
    }
}

fn shape_from_payload(payload: &Value) -> Option<ApertureShape> {
    let shape = payload.get("shape")?.as_str()?;
    let parameters = payload
        .get("parameters")?
        .as_array()?
        .iter()
        .filter_map(Value::as_i64)
        .collect::<Vec<_>>();

    match shape {
        "circle" => Some(ApertureShape::Circle {
            diameter: Nm::new(*parameters.first()?),
        }),
        "rectangle" => Some(ApertureShape::Rectangle {
            width: Nm::new(*parameters.first()?),
            height: Nm::new(*parameters.get(1)?),
            rotation: etcharion_model::Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: etcharion_model::Nm::ZERO,
        }),
        "obround" => Some(ApertureShape::Obround {
            width: Nm::new(*parameters.first()?),
            height: Nm::new(*parameters.get(1)?),
            rotation: etcharion_model::Deg::ZERO,
        }),
        "rounded_rectangle" => Some(ApertureShape::RoundedRectangle {
            width: Nm::new(*parameters.first()?),
            height: Nm::new(*parameters.get(1)?),
            radius: Nm::new(*parameters.get(2)?),
            rotation: Deg::ZERO,
        }),
        "polygon" => Some(ApertureShape::Polygon {
            diameter: Nm::new(*parameters.first()?),
            vertices: *parameters.get(1)? as u32,
            rotation: Deg::new(*parameters.get(2).unwrap_or(&0) as f64),
        }),
        _ => None,
    }
}

/// Writes the aperture items of the project library to a JSON file.
///
/// # Errors
///
/// Returns the I/O error, or a serialisation error wrapped in it, when the file
/// cannot be written.
pub fn export_apertures_file(board: &Board, path: &str) -> std::io::Result<usize> {
    let items = board
        .library
        .items
        .iter()
        .filter(|item| item.kind == LibraryKind::Aperture)
        .cloned()
        .collect::<Vec<_>>();
    let text = serde_json::to_string_pretty(&items)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::write(path, text)?;
    Ok(items.len())
}

/// Reads aperture items from a JSON file into the project library.
///
/// # Errors
///
/// Returns the I/O error when the file cannot be read, or a parse error wrapped
/// in it when the file is not a library list.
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
    let items = serde_json::from_str::<Vec<LibraryItem>>(&text)
        .map_err(|error| ApertureFileError(error.to_string()))?;
    let items = items
        .into_iter()
        .filter(|item| item.kind == LibraryKind::Aperture)
        .collect::<Vec<_>>();
    Ok(import_library(board, history, items))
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
            rotation: Deg::ZERO,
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
