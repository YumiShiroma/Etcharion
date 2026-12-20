//! Reusable data: apertures, footprints and stencil recipes.
//!
//! A library item is a named, versioned payload. The payload is JSON so an item
//! written by one build can be read by another, and so a library file is
//! inspectable without this code. Only the payloads this build understands are
//! interpreted; the rest are carried and ignored, which keeps a vendor library
//! from being destroyed by a round trip.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

/// Marker written at the top of an exported library file.
pub const LIBRARY_FORMAT: &str = "etcharion-library";
/// Version of the exported library file.
pub const LIBRARY_VERSION: u32 = 1;

/// Failures while reading or writing a library file.
#[derive(Debug, Error)]
pub enum LibraryError {
    /// The file is not valid JSON.
    #[error("library is not valid JSON: {0}")]
    Json(String),
    /// The file belongs to another application.
    #[error("not an Etcharion library: {0}")]
    Format(String),
    /// The file was written by a newer build.
    #[error("library version {0} is not supported; this build reads version 1")]
    Version(u32),
    /// Two items share an id.
    #[error("duplicate library id `{0}`")]
    DuplicateId(String),
}

/// What an item holds.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibraryKind {
    /// An aperture definition.
    Aperture,
    /// A footprint: pads, pins and placement data.
    Part,
    /// A stencil recipe.
    Stencil,
    /// A documentation symbol.
    Symbol,
    /// Anything this build does not interpret.
    Other,
}

/// One reusable item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LibraryItem {
    /// Stable identifier, unique inside a library.
    pub id: String,
    /// What it holds.
    pub kind: LibraryKind,
    /// Display name.
    pub name: String,
    /// Payload version, for migrations.
    pub version: u32,
    /// Free-form tags used by search.
    pub tags: Vec<String>,
    /// The data itself.
    pub payload: Value,
}

impl LibraryItem {
    /// Creates an item.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        kind: LibraryKind,
        name: impl Into<String>,
        payload: Value,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            name: name.into(),
            version: 1,
            tags: Vec::new(),
            payload,
        }
    }
}

/// A collection of items.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Library {
    /// Items in insertion order.
    pub items: Vec<LibraryItem>,
}

impl Library {
    /// Adds an item, replacing one with the same id.
    pub fn insert(&mut self, item: LibraryItem) {
        match self
            .items
            .iter_mut()
            .find(|existing| existing.id == item.id)
        {
            Some(existing) => *existing = item,
            None => self.items.push(item),
        }
    }

    /// Finds an item by id.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&LibraryItem> {
        self.items.iter().find(|item| item.id == id)
    }

    /// Items of one kind.
    #[must_use]
    pub fn by_kind(&self, kind: LibraryKind) -> Vec<&LibraryItem> {
        self.items.iter().filter(|item| item.kind == kind).collect()
    }

    /// Items whose name or tags contain a needle.
    #[must_use]
    pub fn search(&self, needle: &str) -> Vec<&LibraryItem> {
        let needle = needle.to_ascii_lowercase();
        self.items
            .iter()
            .filter(|item| {
                item.name.to_ascii_lowercase().contains(&needle)
                    || item
                        .tags
                        .iter()
                        .any(|tag| tag.to_ascii_lowercase().contains(&needle))
            })
            .collect()
    }

    /// Serialises the library as a portable file.
    ///
    /// # Errors
    ///
    /// Returns [`LibraryError::Json`] when an item's payload cannot be encoded.
    pub fn to_package(&self) -> Result<String, LibraryError> {
        let document = serde_json::json!({
            "format": LIBRARY_FORMAT,
            "version": LIBRARY_VERSION,
            "items": self.items,
        });
        serde_json::to_string_pretty(&document)
            .map_err(|error| LibraryError::Json(error.to_string()))
    }

    /// Reads a library file.
    ///
    /// Duplicate ids inside the file are an error rather than a silent
    /// replacement: a vendor file that lists one id twice is ambiguous.
    ///
    /// # Errors
    ///
    /// Returns [`LibraryError`] for malformed JSON, a foreign format, an
    /// unsupported version or a duplicate id.
    pub fn from_package(text: &str) -> Result<Self, LibraryError> {
        let document: Value =
            crate::json::from_str(text).map_err(|error| LibraryError::Json(error.to_string()))?;
        let format = match document.get("format") {
            None => return Err(LibraryError::Format("no format field".to_owned())),
            Some(Value::String(format)) => format.as_str(),
            Some(_) => {
                return Err(LibraryError::Json(
                    "library key `format` must be a string".to_owned(),
                ));
            }
        };
        if format != LIBRARY_FORMAT {
            return Err(LibraryError::Format(format.to_owned()));
        }
        let version = match document.get("version") {
            None => 0,
            Some(Value::Number(number)) => number.as_u64().unwrap_or(0) as u32,
            Some(_) => {
                return Err(LibraryError::Json(
                    "library key `version` must be a non-negative integer".to_owned(),
                ));
            }
        };
        if version != LIBRARY_VERSION {
            return Err(LibraryError::Version(version));
        }
        let items = match document.get("items") {
            None => return Err(LibraryError::Json("the items array is missing".to_owned())),
            Some(Value::Array(items)) => items,
            Some(_) => {
                return Err(LibraryError::Json(
                    "library key `items` must be an array".to_owned(),
                ));
            }
        };
        let mut library = Self::default();
        let mut seen = std::collections::BTreeSet::new();
        for (index, entry) in items.iter().enumerate() {
            let item: LibraryItem = crate::json::from_value(entry)
                .map_err(|error| LibraryError::Json(format!("library item {index}: {error}")))?;
            if !seen.insert(item.id.clone()) {
                return Err(LibraryError::DuplicateId(item.id));
            }
            library.items.push(item);
        }
        Ok(library)
    }

    /// Number of items.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// True when empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn items_round_trip_through_json() {
        let mut library = Library::default();
        library.insert(LibraryItem::new(
            "a1",
            LibraryKind::Aperture,
            "Round 0.3",
            json!({"d": 300000}),
        ));
        library.insert(LibraryItem::new(
            "p1",
            LibraryKind::Part,
            "0603",
            json!({"pads": 2}),
        ));

        let text = serde_json::to_string(&library).unwrap();
        let back: Library = serde_json::from_str(&text).unwrap();
        assert_eq!(back, library);
        assert_eq!(back.by_kind(LibraryKind::Part).len(), 1);
    }

    #[test]
    fn inserting_the_same_id_replaces() {
        let mut library = Library::default();
        library.insert(LibraryItem::new(
            "a1",
            LibraryKind::Aperture,
            "old",
            json!({}),
        ));
        library.insert(LibraryItem::new(
            "a1",
            LibraryKind::Aperture,
            "new",
            json!({}),
        ));
        assert_eq!(library.len(), 1);
        assert_eq!(library.get("a1").unwrap().name, "new");
    }

    #[test]
    fn search_matches_names_and_tags() {
        let mut library = Library::default();
        let mut item = LibraryItem::new("a1", LibraryKind::Aperture, "Round 0.3", json!({}));
        item.tags.push("smd".to_owned());
        library.insert(item);

        assert_eq!(library.search("round").len(), 1);
        assert_eq!(library.search("smd").len(), 1);
        assert!(library.search("bga").is_empty());
    }

    #[test]
    fn a_library_round_trips_through_the_package_format() {
        let mut library = Library::default();
        let mut item = LibraryItem::new(
            "aperture/test/1",
            LibraryKind::Aperture,
            "Round 0.3",
            json!({"shape": "circle", "diameter_nm": 300000}),
        );
        item.tags.push("smd".to_owned());
        library.insert(item);

        let text = library.to_package().unwrap();
        let back = Library::from_package(&text).unwrap();
        assert_eq!(back, library);
        assert!(text.contains("\"format\": \"etcharion-library\""));
    }

    #[test]
    fn a_wrong_typed_key_is_refused_by_name() {
        let error =
            Library::from_package(r#"{"format":"etcharion-library","version":"one","items":[]}"#)
                .expect_err("wrong version type");
        assert!(error.to_string().contains("version"), "{error}");

        let error =
            Library::from_package(r#"{"format":"etcharion-library","version":1,"items":{}}"#)
                .expect_err("wrong items type");
        assert!(error.to_string().contains("items"), "{error}");

        let error = Library::from_package(
            r#"{"format":"etcharion-library","version":1,"items":[{"id":"a","kind":"aperture","name":7,"version":1,"tags":[],"payload":{}}]}"#,
        )
        .expect_err("wrong name type");
        assert!(error.to_string().contains("name"), "{error}");
    }

    #[test]
    fn a_foreign_or_future_library_is_rejected() {
        assert!(matches!(
            Library::from_package(r#"{"format":"other","version":1,"items":[]}"#),
            Err(LibraryError::Format(_))
        ));
        assert!(matches!(
            Library::from_package(r#"{"format":"etcharion-library","version":2,"items":[]}"#),
            Err(LibraryError::Version(2))
        ));
    }

    #[test]
    fn a_duplicate_id_in_the_file_is_rejected() {
        let text = r#"{
            "format": "etcharion-library",
            "version": 1,
            "items": [
                {"id":"a","kind":"aperture","name":"one","version":1,"tags":[],"payload":{}},
                {"id":"a","kind":"aperture","name":"two","version":1,"tags":[],"payload":{}}
            ]
        }"#;
        assert!(matches!(
            Library::from_package(text),
            Err(LibraryError::DuplicateId(id)) if id == "a"
        ));
    }
}
