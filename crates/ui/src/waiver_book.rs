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
    /// The file this load had to set aside, reported once by the caller.
    #[serde(skip)]
    load_note: Option<crate::layout_io::LayoutLoadNote>,
    /// A file that exists and could not be moved aside: saving must not write
    /// over it, so every write is refused until the file is dealt with.
    #[serde(skip)]
    blocked: bool,
}

impl WaiverBook {
    /// Reads the book, falling back to empty for a missing or broken file.
    #[must_use]
    pub(crate) fn load() -> Self {
        Self::load_from(path().as_deref())
    }

    /// Reads the book at `path`, or empty when it is absent or refused.
    ///
    /// A file that is there but unusable is moved aside first, so the next save
    /// writes a fresh book instead of overwriting decisions this session could
    /// not read. One that cannot be moved blocks saving rather than losing it.
    /// A single bad waiver drops only itself: the readable ones stay, and the
    /// original file is kept beside the new book with its note.
    fn load_from(path: Option<&std::path::Path>) -> Self {
        let Some(path) = path else {
            return Self::default();
        };
        let Ok(text) = etcharion_model::json::read_text(path) else {
            return Self::keep(path);
        };
        let Ok(value) = etcharion_model::json::from_str::<serde_json::Value>(&text) else {
            return Self::keep(path);
        };
        let (boards, boards_damaged) = salvage_entries(value.get("boards"));
        let (signatures, signatures_damaged) = salvage_entries(value.get("signatures"));
        if !(boards_damaged || signatures_damaged) {
            return Self {
                boards,
                signatures,
                ..Self::default()
            };
        }
        let mut book = Self {
            boards,
            signatures,
            ..Self::default()
        };
        if let Some(note) = crate::layout_io::keep_unusable(path) {
            book.blocked = !note.moved;
            book.load_note = Some(note);
        }
        book
    }

    /// Starts empty and puts an unusable file aside, never overwriting it.
    fn keep(path: &std::path::Path) -> Self {
        match crate::layout_io::keep_unusable(path) {
            Some(note) => Self {
                blocked: !note.moved,
                load_note: Some(note),
                ..Self::default()
            },
            None => Self::default(),
        }
    }
    /// The status-line sentence for a book this load could not read.
    pub(crate) fn note_text(&self, localizer: &crate::Localizer) -> Option<String> {
        let note = self.load_note.as_ref()?;
        let path = note.kept.display().to_string();
        let key = if note.moved {
            "status-waivers-kept"
        } else {
            "status-waivers-keep-failed"
        };
        Some(localizer.tr_args(key, &[("path", path)]))
    }

    /// Waivers for one board, adopting an old name-keyed entry if that is all
    /// the file has.
    ///
    /// The answer is returned even when persisting an adopted entry failed:
    /// the session still knows what the old book said, and the caller names the
    /// refused write.
    pub(crate) fn resolve(
        &mut self,
        signature: &str,
        name: &str,
    ) -> (Vec<Waiver>, Result<(), String>) {
        if let Some(waivers) = self.signatures.get(signature) {
            return (waivers.clone(), Ok(()));
        }
        let Some(old) = self.boards.get(name).cloned() else {
            return (Vec::new(), Ok(()));
        };
        self.signatures.insert(signature.to_owned(), old.clone());
        let write = self.save();
        (old, write)
    }

    /// Adds a waiver and writes the book.
    pub(crate) fn record(&mut self, signature: &str, waiver: Waiver) -> Result<(), String> {
        self.add(signature, waiver);
        self.save()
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
    ) -> Result<(), String> {
        if let Some(entry) = self.signatures.get_mut(signature) {
            entry.retain(|waiver| {
                !(waiver.position_mm.is_none()
                    && waiver.rule == rule
                    && waiver.layer.as_deref() == layer
                    && waiver.profile.as_deref() == profile)
            });
        }
        self.save()
    }

    /// Forgets every waiver of one board and writes the book.
    pub(crate) fn clear_board(&mut self, signature: &str, name: &str) -> Result<(), String> {
        self.forget(signature, name);
        self.save()
    }

    /// Forgets every waiver of one board, in memory only.
    pub(crate) fn forget(&mut self, signature: &str, name: &str) {
        self.signatures.remove(signature);
        self.boards.remove(name);
    }

    /// Writes the book and reports a failure to the caller.
    ///
    /// The text goes to a temporary beside the file and is renamed over it, so
    /// a refused or short write leaves every waiver on disk untouched. A book
    /// that was read from a file which could not be set aside refuses to write
    /// rather than replace it.
    fn save(&self) -> Result<(), String> {
        let Some(path) = path() else {
            return Ok(());
        };
        if self.blocked {
            return Err(format!(
                "{}: the old book could not be read or set aside",
                path.display()
            ));
        }
        self.save_to(&path)
    }

    /// The write of [`Self::save`], for a chosen destination.
    fn save_to(&self, path: &std::path::Path) -> Result<(), String> {
        crate::layout_io::write_json(path, self)
    }
}

/// Reads one map of waiver lists, keeping every waiver that validates.
///
/// A malformed entry fails only itself: a bad number in one waiver must not
/// throw away the decisions filed beside it. The `damaged` flag tells the
/// loader to keep the original file, so the entry this session could not read
/// is still there to be repaired by hand.
fn salvage_entries(value: Option<&serde_json::Value>) -> (BTreeMap<String, Vec<Waiver>>, bool) {
    let Some(value) = value else {
        return (BTreeMap::new(), false);
    };
    let Some(map) = value.as_object() else {
        return (BTreeMap::new(), true);
    };
    let mut damaged = false;
    let mut entries = BTreeMap::new();
    for (board, list) in map {
        let Some(list) = list.as_array() else {
            damaged = true;
            continue;
        };
        let mut valid = Vec::new();
        for waiver in list {
            match etcharion_model::json::from_value::<Waiver>(waiver) {
                Ok(waiver) if waiver.validate().is_ok() => valid.push(waiver),
                _ => damaged = true,
            }
        }
        if !valid.is_empty() {
            entries.insert(board.clone(), valid);
        }
    }
    (entries, damaged)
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
        assert_eq!(book.resolve(&signature, "video").0.len(), 2);
        assert!(book.resolve("other", "video").0.is_empty());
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
        let waivers = book.resolve(&signature, "video").0;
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
        assert!(book.resolve(&signature, "video").0.is_empty());
    }

    #[test]
    fn a_missing_book_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.json");
        let book = WaiverBook::load_from(Some(&missing));
        assert!(book.signatures.is_empty() && book.boards.is_empty());
    }

    #[test]
    fn an_unreadable_book_is_set_aside_instead_of_read_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dfm-waivers.json");
        let broken = "waivers stopped halfway";
        std::fs::write(&path, broken).unwrap();

        let book = WaiverBook::load_from(Some(&path));

        assert!(book.signatures.is_empty(), "the book starts empty");
        assert!(
            !path.exists(),
            "the broken book is still where a save lands"
        );
        let note = book.load_note.as_ref().expect("the old file is named");
        assert!(note.moved, "the old file was not moved");
        assert!(note.kept.exists(), "the old waivers are gone");
        assert_eq!(std::fs::read_to_string(&note.kept).unwrap(), broken);
        let localizer = crate::test_support::english();
        let text = book.note_text(&localizer).expect("the load is reported");
        assert!(text.contains("waiver book"), "{text}");
    }

    #[test]
    fn one_bad_waiver_keeps_the_others_and_the_stamped_copy() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dfm-waivers.json");
        let text = r#"{
            "signatures": {
                "abc": [
                    {"rule": "copper.spacing", "layer": "F.Cu", "position_mm": [1.0, 2.0], "reason": "accepted"},
                    {"rule": "copper.spacing", "layer": "F.Cu", "position_mm": [1e30, 2.0], "reason": "accepted"}
                ]
            },
            "boards": {
                "video": [
                    {"rule": "mask.expansion", "position_mm": null, "reason": "accepted"}
                ]
            }
        }"#;
        std::fs::write(&path, text).unwrap();

        let book = WaiverBook::load_from(Some(&path));

        assert_eq!(
            book.signatures["abc"].len(),
            1,
            "one bad waiver emptied the board"
        );
        assert_eq!(book.signatures["abc"][0].position_mm, Some([1.0, 2.0]));
        assert_eq!(
            book.boards["video"].len(),
            1,
            "the other list was dropped too"
        );
        assert!(
            !path.exists(),
            "the damaged book is still where a save lands"
        );
        let note = book.load_note.as_ref().expect("the old file is named");
        assert!(note.moved, "the old file was not moved");
        assert!(note.kept.exists(), "the unreadable waiver is gone");
        assert_eq!(std::fs::read_to_string(&note.kept).unwrap(), text);
    }

    #[test]
    fn a_refused_write_keeps_the_old_waivers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dfm-waivers.json");
        let signature = board_signature(&board(&["F.Cu"]));
        let mut book = WaiverBook::default();
        book.add(&signature, waiver("copper.spacing", None));
        book.save_to(&path).expect("the folder is writable");
        let before = std::fs::read_to_string(&path).unwrap();

        // A folder where the temporary file goes refuses the write while the
        // book beside it stays exactly as it was.
        std::fs::create_dir(path.with_extension("json.tmp")).unwrap();
        book.add(&signature, waiver("mask.expansion", None));
        book.save_to(&path)
            .expect_err("the temporary cannot be written");

        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            before,
            "a refused write changed the saved waivers"
        );
        let back = WaiverBook::load_from(Some(&path));
        assert_eq!(back.signatures[&signature].len(), 1);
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
        let waivers = back.resolve(&signature, "video").0;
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
        book.forget_rule(&signature, "mask.expansion", Some("F.Mask"), Some("shop"))
            .expect("the book writes");
        let waivers = book.resolve(&signature, "video").0;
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
        let waivers = book.resolve("abc", "video").0;
        assert_eq!(waivers.len(), 1);
        assert_eq!(waivers[0].profile, None, "an old waiver has no profile");
        assert_eq!(waivers[0].position_mm, Some([1.0, 2.0]));
        assert_eq!(waivers[0].created, None);
    }
}
