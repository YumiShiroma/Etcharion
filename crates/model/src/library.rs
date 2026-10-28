//! Reusable data: apertures, footprints and stencil recipes.
//!
//! A library item is a named, versioned payload. The payload is JSON so an item
//! written by one build can be read by another, and so a library file is
//! inspectable without this code. Only the payloads this build understands are
//! interpreted; the rest are carried and ignored, which keeps a vendor library
//! from being destroyed by a round trip.

use serde::{Deserialize, Serialize};
use serde_json::Value;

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
}
