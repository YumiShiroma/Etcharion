//! What a library row is, and which frame the job uses.
//!
//! Both are values: a row is the entry plus the choice and the reason its file
//! cannot be read, and the choice is the layout's `Option<String>`. Keeping the
//! rules here — and not inside the shell — is what lets the tests exercise
//! choosing, putting aside and removing without a window.

use crate::frame_book::FrameEntry;

/// The rectangle form's starting numbers, in millimetres.
///
/// The owner's sheet: 737 mm square with a 1 mm corner and a 1 mm line.
pub(crate) const RECTANGLE_DEFAULTS: [f64; 4] = [737.0, 737.0, 1.0, 1.0];

/// One library row: the entry, whether it is the job's frame, and its refusal.
pub(crate) struct FrameRow {
    /// Whether this entry is the one the panel and the canvas show.
    pub(crate) chosen: bool,
    /// Why the referenced file cannot be read, when it cannot.
    pub(crate) broken: Option<String>,
}

impl FrameRow {
    /// Reads one entry's state against the choice and the broken references.
    #[must_use]
    pub(crate) fn of(
        entry: &FrameEntry,
        chosen: Option<&str>,
        broken: &std::collections::BTreeMap<String, String>,
    ) -> Self {
        Self {
            chosen: chosen == Some(entry.id.as_str()),
            broken: broken.get(&entry.id).cloned(),
        }
    }

    /// Whether the row may be chosen: a broken reference cannot be.
    #[must_use]
    pub(crate) fn can_use(&self) -> bool {
        self.broken.is_none()
    }
}

/// Chooses `id`; a second choice of the same frame changes nothing.
///
/// Returns whether the choice changed, so `Use` on the chosen row writes no
/// file and reports nothing.
pub(crate) fn choose(choice: &mut Option<String>, id: &str) -> bool {
    if choice.as_deref() == Some(id) {
        return false;
    }
    *choice = Some(id.to_owned());
    true
}

/// Puts the chosen frame aside and returns it; the library keeps the entry.
pub(crate) fn put_aside(choice: &mut Option<String>) -> Option<String> {
    choice.take()
}

/// Forgets `id` when it was the choice; returns whether it was.
pub(crate) fn removed(choice: &mut Option<String>, id: &str) -> bool {
    if choice.as_deref() == Some(id) {
        *choice = None;
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_book::{FrameBook, FrameKind};
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    fn rectangle() -> FrameEntry {
        FrameEntry {
            id: "frame-1".to_owned(),
            name: "737 square".to_owned(),
            kind: FrameKind::Rectangle {
                width_mm: 737.0,
                height_mm: 737.0,
                corner_mm: 1.0,
                line_mm: 1.0,
            },
        }
    }

    fn book(entry: FrameEntry) -> FrameBook {
        let mut book = FrameBook::default();
        book.frames.push(entry);
        book
    }

    #[test]
    fn a_chosen_entry_is_marked_as_chosen() {
        let entry = rectangle();
        assert!(FrameRow::of(&entry, Some("frame-1"), &BTreeMap::new()).chosen);
        assert!(!FrameRow::of(&entry, None, &BTreeMap::new()).chosen);
        assert!(!FrameRow::of(&entry, Some("frame-2"), &BTreeMap::new()).chosen);
    }

    #[test]
    fn a_chosen_entry_is_marked_and_put_aside_keeps_it() {
        let entry = rectangle();
        let book = book(entry.clone());
        let mut choice = None;
        assert!(choose(&mut choice, "frame-1"), "the first Use chooses");
        assert!(FrameRow::of(&entry, choice.as_deref(), &BTreeMap::new()).chosen);
        assert!(
            !choose(&mut choice, "frame-1"),
            "Use on the chosen row is idempotent"
        );
        assert_eq!(put_aside(&mut choice).as_deref(), Some("frame-1"));
        assert_eq!(choice, None);
        assert!(
            book.get("frame-1").is_some(),
            "the entry stays in the library"
        );
        assert!(!FrameRow::of(&entry, choice.as_deref(), &BTreeMap::new()).chosen);
    }

    #[test]
    fn remove_deletes_the_entry_and_clears_the_choice() {
        let entry = rectangle();
        let mut book = book(entry);
        let mut choice = Some("frame-1".to_owned());
        book.remove_from("frame-1", None)
            .expect("a book with no file has no write to refuse");
        assert!(removed(&mut choice, "frame-1"));
        assert_eq!(choice, None);
        assert!(book.frames.is_empty());
    }

    #[test]
    fn removing_another_entry_leaves_the_choice_alone() {
        let mut choice = Some("frame-1".to_owned());
        assert!(!removed(&mut choice, "frame-2"));
        assert_eq!(choice.as_deref(), Some("frame-1"));
    }

    #[test]
    fn a_broken_reference_lists_with_its_reason_and_cannot_be_chosen() {
        let entry = FrameEntry {
            id: "frame-3".to_owned(),
            name: "Frame".to_owned(),
            kind: FrameKind::Gerber {
                path: PathBuf::from("/absent/frame.gbr"),
                width_mm: 10.1,
                height_mm: 6.1,
                segments: 4,
                arcs: 0,
            },
        };
        let mut broken = BTreeMap::new();
        broken.insert(
            entry.id.clone(),
            "cannot read: the file is missing".to_owned(),
        );
        let row = FrameRow::of(&entry, Some("frame-3"), &broken);
        assert_eq!(
            row.broken.as_deref(),
            Some("cannot read: the file is missing")
        );
        assert!(!row.can_use());
    }
}
