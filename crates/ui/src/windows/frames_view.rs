//! What one library row is: the entry plus its state.
//!
//! Keeping the row's rules here — and not inside the shell — is what lets a
//! test pin that a chosen entry is marked and a broken one cannot be chosen
//! without a window.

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_book::FrameKind;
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

    #[test]
    fn a_chosen_entry_is_marked_as_chosen() {
        let entry = rectangle();
        assert!(FrameRow::of(&entry, Some("frame-1"), &BTreeMap::new()).chosen);
        assert!(!FrameRow::of(&entry, None, &BTreeMap::new()).chosen);
        assert!(!FrameRow::of(&entry, Some("frame-2"), &BTreeMap::new()).chosen);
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
