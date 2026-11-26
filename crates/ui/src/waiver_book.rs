//! DFM waivers saved beside the layout.
//!
//! A waiver is a decision about one board, so the file keeps it per board. The
//! key is the board's *content* — its layer names — rather than the window
//! title: renaming the project file or moving the folder must not throw the
//! decisions away, and the layer names travel with the Gerbers. A board whose
//! layer set changes is a different board for waiver purposes.
//!
//! Files written before the signature existed are keyed by the title; the book
//! adopts those into the signature on first use and keeps the old section so an
//! older build still finds it.

use etcharion_dfm::Waiver;
use etcharion_model::Board;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Every saved waiver, grouped by board.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct WaiverBook {
    /// Waivers filed by board name, from files written before signatures.
    #[serde(default)]
    pub(crate) boards: BTreeMap<String, Vec<Waiver>>,
    /// Waivers filed by board content signature.
    #[serde(default)]
    pub(crate) signatures: BTreeMap<String, Vec<Waiver>>,
}

impl WaiverBook {
    /// Reads the book, falling back to empty for a missing or broken file.
    #[must_use]
    pub(crate) fn load() -> Self {
        Self::load_from(path().as_deref())
    }

    /// Reads the book at `path`, or empty when it is absent or refused.
    fn load_from(path: Option<&std::path::Path>) -> Self {
        let Some(path) = path else {
            return Self::default();
        };
        let Ok(book) = etcharion_model::json::read::<Self>(path) else {
            return Self::default();
        };
        let valid = book
            .boards
            .values()
            .chain(book.signatures.values())
            .flatten()
            .all(|waiver| waiver.validate().is_ok());
        if valid { book } else { Self::default() }
    }

    /// Waivers for one board, adopting an old name-keyed entry if that is all
    /// the file has.
    pub(crate) fn resolve(&mut self, signature: &str, name: &str) -> Vec<Waiver> {
        if let Some(waivers) = self.signatures.get(signature) {
            return waivers.clone();
        }
        let Some(old) = self.boards.get(name).cloned() else {
            return Vec::new();
        };
        self.signatures.insert(signature.to_owned(), old.clone());
        self.save();
        old
    }

    /// Adds a waiver and writes the book.
    pub(crate) fn record(&mut self, signature: &str, waiver: Waiver) {
        self.add(signature, waiver);
        self.save();
    }

    /// Adds a waiver to the in-memory book, ignoring one already there.
    pub(crate) fn add(&mut self, signature: &str, waiver: Waiver) {
        let entry = self.signatures.entry(signature.to_owned()).or_default();
        let same = entry.iter().any(|other| {
            other.rule == waiver.rule
                && other.layer == waiver.layer
                && other.position_mm == waiver.position_mm
                && other.profile == waiver.profile
        });
        if !same {
            entry.push(waiver);
        }
    }

    /// Forgets one rule waiver of a board and writes the book.
    ///
    /// A rule waiver is identified by its rule, its layer and the profile it was
    /// made under, so two layers of the same rule keep their own entries and
    /// un-waiving one leaves the other in force.
    pub(crate) fn forget_rule(
        &mut self,
        signature: &str,
        rule: &str,
        layer: Option<&str>,
        profile: Option<&str>,
    ) {
        if let Some(entry) = self.signatures.get_mut(signature) {
            entry.retain(|waiver| {
                !(waiver.position_mm.is_none()
                    && waiver.rule == rule
                    && waiver.layer.as_deref() == layer
                    && waiver.profile.as_deref() == profile)
            });
        }
        self.save();
    }

    /// Forgets every waiver of one board and writes the book.
    pub(crate) fn clear_board(&mut self, signature: &str, name: &str) {
        self.forget(signature, name);
        self.save();
    }

    /// Forgets every waiver of one board, in memory only.
    pub(crate) fn forget(&mut self, signature: &str, name: &str) {
        self.signatures.remove(signature);
        self.boards.remove(name);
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

/// The board's content signature: its layer names, hashed.
///
/// FNV-1a over the names with a separator, so `["A", "B"]` and `["AB"]` differ.
#[must_use]
pub(crate) fn board_signature(board: &Board) -> String {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET;
    for layer in &board.layers {
        for byte in layer.name.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(PRIME);
        }
        hash ^= 0x1f;
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{hash:016x}")
}

fn path() -> Option<std::path::PathBuf> {
    crate::layout::config_path().map(|path| path.with_file_name("dfm-waivers.json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Layer, LayerKind, LayerSide};

    fn waiver(rule: &str, position: Option<[f64; 2]>) -> Waiver {
        Waiver {
            rule: rule.to_owned(),
            layer: Some("F.Cu".to_owned()),
            position_mm: position,
            profile: None,
            reason: Some("accepted".to_owned()),
            created: None,
            count_at_time: None,
        }
    }

    fn bulk(rule: &str, layer: Option<&str>, profile: &str) -> Waiver {
        Waiver {
            rule: rule.to_owned(),
            layer: layer.map(str::to_owned),
            position_mm: None,
            profile: Some(profile.to_owned()),
            reason: Some("accepted".to_owned()),
            created: Some(1_700_000_000),
            count_at_time: Some(216),
        }
    }

    fn board(layers: &[&str]) -> Board {
        let mut board = Board::new();
        for name in layers {
            board.push(Layer::new(*name, LayerKind::Copper, LayerSide::Top));
        }
        board
    }

    #[test]
    fn waivers_are_filed_by_content_and_added_once() {
        let mut book = WaiverBook::default();
        let signature = board_signature(&board(&["F.Cu", "B.Cu"]));
        book.add(&signature, waiver("copper.spacing", Some([1.0, 2.0])));
        book.add(&signature, waiver("copper.spacing", Some([1.0, 2.0])));
        book.add(&signature, waiver("copper.spacing", Some([3.0, 4.0])));
        assert_eq!(book.resolve(&signature, "video").len(), 2);
        assert!(book.resolve("other", "video").is_empty());
    }

    #[test]
    fn a_renamed_board_keeps_its_signature() {
        let first = board(&["video-F_Cu.gtl", "video-B_Cu.gbl"]);
        let second = board(&["video-F_Cu.gtl", "video-B_Cu.gbl"]);
        assert_eq!(board_signature(&first), board_signature(&second));
        let mut changed = board(&["video-F_Cu.gtl", "video-B_Cu.gbl"]);
        changed.push(Layer::new("extra.gbr", LayerKind::Copper, LayerSide::Top));
        assert_ne!(board_signature(&first), board_signature(&changed));
    }

    #[test]
    fn a_rename_bumps_the_revision_the_waiver_key_uses() {
        // The shell asks whether the waiver signature can have changed by
        // comparing the board's identity and revision. A rename must therefore
        // bump the revision, or the new layer name would keep the old waivers.
        let mut shared = crate::shared::SharedBoard::new(board(&["F.Cu"]));
        let before = shared.revision();
        let signature = board_signature(&shared);
        let mut history = etcharion_ops::History::new(10);
        etcharion_ops::set_layer_properties(
            &mut shared,
            &mut history,
            0,
            "F_Cu.gtl",
            LayerKind::Copper,
            LayerSide::Top,
        )
        .expect("the rename is valid");
        assert!(shared.revision() > before, "the key sees the rename");
        assert_ne!(
            board_signature(&shared),
            signature,
            "and the signature moved with it"
        );
    }

    #[test]
    fn an_old_name_keyed_book_is_adopted() {
        let mut book = WaiverBook::default();
        book.boards
            .insert("video".to_owned(), vec![waiver("copper.spacing", None)]);
        let signature = board_signature(&board(&["F.Cu"]));
        let waivers = book.resolve(&signature, "video");
        assert_eq!(waivers.len(), 1, "the old entry is found by name");
        assert!(book.signatures.contains_key(&signature), "and adopted");
    }

    #[test]
    fn forgetting_clears_both_keys() {
        let mut book = WaiverBook::default();
        let signature = board_signature(&board(&["F.Cu"]));
        book.add(&signature, waiver("copper.spacing", None));
        book.boards
            .insert("video".to_owned(), vec![waiver("copper.spacing", None)]);
        book.forget(&signature, "video");
        assert!(book.resolve(&signature, "video").is_empty());
    }

    #[test]
    fn a_missing_book_is_empty() {
        let missing = std::env::temp_dir().join(format!(
            "etcharion-waivers-missing-{}.json",
            std::process::id()
        ));
        let book = WaiverBook::load_from(Some(&missing));
        assert!(book.signatures.is_empty() && book.boards.is_empty());
    }

    #[test]
    fn two_bulk_waivers_of_one_rule_on_different_layers_survive_a_restart() {
        let mut book = WaiverBook::default();
        let signature = board_signature(&board(&["F.Cu", "B.Cu"]));
        book.add(&signature, bulk("mask.expansion", Some("F.Mask"), "shop"));
        book.add(&signature, bulk("mask.expansion", Some("B.Mask"), "shop"));
        // The same rule twice is two decisions, not a duplicate.
        book.add(&signature, bulk("mask.expansion", Some("F.Mask"), "other"));
        let text = serde_json::to_string(&book).expect("the book serialises");
        let mut back: WaiverBook = serde_json::from_str(&text).expect("the book reads back");
        let waivers = back.resolve(&signature, "video");
        assert_eq!(waivers.len(), 3, "both layers and both profiles are kept");
        assert_eq!(
            waivers
                .iter()
                .filter(|waiver| waiver.layer.as_deref() == Some("F.Mask"))
                .count(),
            2
        );
        assert_eq!(waivers[0].count_at_time, Some(216));
        assert_eq!(waivers[0].created, Some(1_700_000_000));
    }

    #[test]
    fn a_bulk_waiver_of_one_layer_can_be_forgotten_alone() {
        let mut book = WaiverBook::default();
        let signature = board_signature(&board(&["F.Cu"]));
        book.add(&signature, bulk("mask.expansion", Some("F.Mask"), "shop"));
        book.add(&signature, bulk("mask.expansion", Some("B.Mask"), "shop"));
        book.forget_rule(&signature, "mask.expansion", Some("F.Mask"), Some("shop"));
        let waivers = book.resolve(&signature, "video");
        assert_eq!(waivers.len(), 1, "un-waiving one layer keeps the other");
        assert_eq!(waivers[0].layer.as_deref(), Some("B.Mask"));
    }

    #[test]
    fn a_file_with_old_single_finding_waivers_still_loads() {
        // Written before `profile`, `created` and `count_at_time` existed.
        let old = r#"{
            "signatures": {
                "abc": [{
                    "rule": "copper.spacing",
                    "layer": "F.Cu",
                    "position_mm": [1.0, 2.0],
                    "reason": "accepted"
                }]
            }
        }"#;
        let mut book: WaiverBook = serde_json::from_str(old).expect("an old book reads");
        let waivers = book.resolve("abc", "video");
        assert_eq!(waivers.len(), 1);
        assert_eq!(waivers[0].profile, None, "an old waiver has no profile");
        assert_eq!(waivers[0].position_mm, Some([1.0, 2.0]));
        assert_eq!(waivers[0].created, None);
    }
}
