//! DFM waivers saved beside the layout.
//!
//! A waiver is a decision about one board, so the file keeps them per board
//! name: an accepted clearance on the video board must not silence the same
//! rule on another board that happens to have a finding at the same place.
//! Rule, layer and position are stored exactly as the engine wrote them, so a
//! saved waiver matches the way a session one does.

use etcharion_dfm::Waiver;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Every saved waiver, grouped by the board it was accepted on.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct WaiverBook {
    /// Board name to its waivers.
    #[serde(default)]
    pub(crate) boards: BTreeMap<String, Vec<Waiver>>,
}

impl WaiverBook {
    /// Reads the book, falling back to empty for a missing or broken file.
    #[must_use]
    pub(crate) fn load() -> Self {
        let Some(path) = path() else {
            return Self::default();
        };
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Waivers accepted on one board.
    #[must_use]
    pub(crate) fn for_board(&self, board: &str) -> Vec<Waiver> {
        self.boards.get(board).cloned().unwrap_or_default()
    }

    /// Adds a waiver and writes the book.
    pub(crate) fn record(&mut self, board: &str, waiver: Waiver) {
        self.add(board, waiver);
        self.save();
    }

    /// Adds a waiver to the in-memory book, ignoring one already there.
    pub(crate) fn add(&mut self, board: &str, waiver: Waiver) {
        let entry = self.boards.entry(board.to_owned()).or_default();
        let same = entry.iter().any(|other| {
            other.rule == waiver.rule
                && other.layer == waiver.layer
                && other.position_mm == waiver.position_mm
        });
        if !same {
            entry.push(waiver);
        }
    }

    /// Forgets every waiver accepted on one board and writes the book.
    pub(crate) fn clear_board(&mut self, board: &str) {
        self.forget(board);
        self.save();
    }

    /// Forgets every waiver accepted on one board, in memory only.
    pub(crate) fn forget(&mut self, board: &str) {
        self.boards.remove(board);
    }

    /// Writes the book, ignoring failures for the same reason as the layout.
    fn save(&self) {
        let Some(path) = path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::layout::config_path().map(|path| path.with_file_name("dfm-waivers.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiver(rule: &str, position: Option<[f64; 2]>) -> Waiver {
        Waiver {
            rule: rule.to_owned(),
            layer: Some("F.Cu".to_owned()),
            position_mm: position,
            reason: Some("accepted".to_owned()),
        }
    }

    #[test]
    fn waivers_are_kept_per_board_and_added_once() {
        let mut book = WaiverBook::default();
        book.add("video", waiver("copper.spacing", Some([1.0, 2.0])));
        book.add("video", waiver("copper.spacing", Some([1.0, 2.0])));
        book.add("video", waiver("copper.spacing", Some([3.0, 4.0])));
        book.add("arduino", waiver("via.aspect_ratio", None));

        assert_eq!(
            book.for_board("video").len(),
            2,
            "the same waiver is not stored twice"
        );
        assert_eq!(book.for_board("arduino").len(), 1);
        assert!(book.for_board("missing").is_empty());
    }

    #[test]
    fn forgetting_a_board_leaves_the_others_alone() {
        let mut book = WaiverBook::default();
        book.add("video", waiver("copper.spacing", None));
        book.add("arduino", waiver("copper.spacing", None));
        book.forget("video");
        assert!(book.for_board("video").is_empty());
        assert_eq!(book.for_board("arduino").len(), 1);
    }
}
