//! DFM profiles saved beside the layout.
//!
//! Nothing ships with the engine: a profile exists only after a user creates
//! one from a fabricator's table or from an empty form. The file is the same
//! shape as a profile passed to the CLI, so a profile can be shared as JSON
//! without a converter.

use etcharion_dfm::Profile;
use serde::{Deserialize, Serialize};

/// Every custom DFM profile.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ProfileBook {
    /// Profiles in the order they were saved.
    #[serde(default)]
    pub(crate) profiles: Vec<Profile>,
    /// What happened to a file one of whose entries could not be read.
    #[serde(skip)]
    pub(crate) load_note: Option<crate::layout_io::LayoutLoadNote>,
}

impl ProfileBook {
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
        let (profiles, load_note) =
            crate::layout_io::salvage(path, "profiles", |profile: &Profile| {
                profile.validate().is_ok()
            });
        Self {
            profiles,
            load_note,
        }
    }

    /// Writes the book and reports a failure to the caller.
    ///
    /// The text goes to a temporary beside the file and is renamed over it, so
    /// a refused or short write leaves every profile on disk untouched.
    pub(crate) fn save(&self) -> Result<(), String> {
        let Some(path) = path() else {
            return Ok(());
        };
        self.save_to(&path)
    }

    /// The write of [`Self::save`], for a chosen destination.
    fn save_to(&self, path: &std::path::Path) -> Result<(), String> {
        crate::layout_io::write_json(path, self)
    }

    /// One profile by identifier.
    #[must_use]
    pub(crate) fn get(&self, id: &str) -> Option<Profile> {
        self.profiles
            .iter()
            .find(|profile| profile.id == id)
            .cloned()
    }

    /// Saves a profile, replacing one with the same identifier.
    pub(crate) fn put(&mut self, profile: Profile) -> Result<(), String> {
        self.record(profile);
        self.save()
    }

    /// Removes a profile by identifier.
    pub(crate) fn remove(&mut self, id: &str) -> Result<(), String> {
        self.profiles.retain(|profile| profile.id != id);
        self.save()
    }

    /// The next free `custom-N` identifier.
    #[must_use]
    pub(crate) fn next_id(&self) -> String {
        let mut number = 1;
        loop {
            let id = format!("custom-{number}");
            if self.get(&id).is_none() {
                return id;
            }
            number += 1;
        }
    }

    fn record(&mut self, profile: Profile) {
        match self
            .profiles
            .iter_mut()
            .find(|existing| existing.id == profile.id)
        {
            Some(existing) => *existing = profile,
            None => self.profiles.push(profile),
        }
    }
}

fn path() -> Option<std::path::PathBuf> {
    etcharion_dfm::store::path()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(id: &str) -> Profile {
        let mut profile = Profile::empty(id, id);
        profile.trace_width_nm = 150_000;
        profile
    }

    #[test]
    fn an_empty_document_is_an_empty_book() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dfm-profiles.json");
        std::fs::write(&path, "{}").unwrap();

        let book = ProfileBook::load_from(Some(&path));

        assert!(book.profiles.is_empty());
        assert!(
            book.load_note.is_none(),
            "an empty book was quarantined instead of read"
        );
        assert!(path.exists(), "the empty book was moved aside");
    }

    #[test]
    fn the_same_identifier_replaces_in_place() {
        let mut book = ProfileBook::default();
        book.record(profile("custom-1"));
        let mut changed = profile("custom-1");
        changed.name = "shop".to_owned();
        book.record(changed);
        assert_eq!(book.profiles.len(), 1);
        assert_eq!(book.profiles[0].name, "shop");
    }

    #[test]
    fn identifiers_do_not_collide() {
        let mut book = ProfileBook::default();
        book.record(profile("custom-1"));
        book.record(profile("custom-2"));
        assert_eq!(book.next_id(), "custom-3");
    }

    #[test]
    fn a_saved_class_survives_the_book() {
        let mut book = ProfileBook::default();
        let mut profile = profile("custom-1");
        profile.ipc_class = 3;
        book.record(profile);
        let text = serde_json::to_string(&book).expect("serialise");
        let back: ProfileBook = serde_json::from_str(&text).expect("deserialise");
        assert_eq!(back.profiles[0].ipc_class, 3);
    }

    #[test]
    fn deleting_leaves_no_profile() {
        let mut book = ProfileBook::default();
        book.record(profile("custom-1"));
        book.remove("custom-1").expect("the book writes");
        assert!(book.get("custom-1").is_none());
        assert!(book.profiles.is_empty());
    }

    #[test]
    fn a_missing_book_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.json");
        let book = ProfileBook::load_from(Some(&missing));
        assert!(book.profiles.is_empty());
    }

    #[test]
    fn a_broken_entry_keeps_the_readable_profiles_and_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dfm-profiles.json");
        let value = serde_json::json!({
            "profiles": [
                serde_json::to_value(profile("custom-1")).unwrap(),
                { "id": 5 }
            ]
        });
        std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();

        let book = ProfileBook::load_from(Some(&path));

        assert_eq!(book.profiles.len(), 1, "the readable profile was lost");
        assert_eq!(book.profiles[0].id, "custom-1");
        let note = book.load_note.expect("the loss is reported");
        assert!(note.moved, "the unreadable file was not set aside");
        assert!(note.kept.exists(), "the original file is gone");
        assert!(
            std::fs::read_to_string(&note.kept)
                .unwrap()
                .contains("custom-1")
        );
    }

    #[test]
    fn an_oversized_book_is_set_aside_without_being_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dfm-profiles.json");
        std::fs::write(&path, " ".repeat(2 * 1024 * 1024)).unwrap();

        let book = ProfileBook::load_from(Some(&path));

        assert!(book.profiles.is_empty());
        let note = book.load_note.expect("the oversized book is reported");
        assert!(note.moved, "the oversized file was not set aside");
        assert_ne!(note.kept, path);
        assert!(!path.exists());
    }

    #[test]
    fn a_refused_write_keeps_the_old_profiles() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dfm-profiles.json");
        let mut book = ProfileBook::default();
        book.record(profile("custom-1"));
        book.save_to(&path).expect("the folder is writable");
        let before = std::fs::read_to_string(&path).unwrap();

        std::fs::create_dir(path.with_extension("json.tmp")).unwrap();
        book.record(profile("custom-2"));
        book.save_to(&path)
            .expect_err("the temporary cannot be written");

        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        let back = ProfileBook::load_from(Some(&path));
        assert!(back.get("custom-1").is_some());
        assert!(
            back.get("custom-2").is_none(),
            "the new profile reached disk"
        );
    }
}
