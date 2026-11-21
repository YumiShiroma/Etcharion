//! DFM profiles saved beside the layout.
//!
//! The built-ins ship with the engine; a board shop that wants its own limits
//! keeps a copy here. The file is the same shape as one built-in profile, so a
//! profile can be shared as JSON without a converter.

use etcharion_dfm::Profile;
use serde::{Deserialize, Serialize};

/// Every custom DFM profile.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ProfileBook {
    /// Profiles in the order they were saved.
    pub(crate) profiles: Vec<Profile>,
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
        let Ok(book) = etcharion_model::json::read::<Self>(path) else {
            return Self::default();
        };
        if book
            .profiles
            .iter()
            .any(|profile| profile.validate().is_err())
        {
            return Self::default();
        }
        book
    }

    /// Writes the book, ignoring failures for the same reason as the layout.
    pub(crate) fn save(&self) {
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

    /// One profile by identifier.
    #[must_use]
    pub(crate) fn get(&self, id: &str) -> Option<Profile> {
        self.profiles
            .iter()
            .find(|profile| profile.id == id)
            .cloned()
    }

    /// Saves a profile, replacing one with the same identifier.
    pub(crate) fn put(&mut self, profile: Profile) {
        self.record(profile);
        self.save();
    }

    /// Removes a profile by identifier.
    pub(crate) fn remove(&mut self, id: &str) {
        self.profiles.retain(|profile| profile.id != id);
        self.save();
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
    crate::layout::config_path().map(|path| path.with_file_name("dfm-profiles.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(id: &str) -> Profile {
        let mut profile = Profile::built_in("jlcpcb").expect("built-in");
        profile.id = id.to_owned();
        profile.name = id.to_owned();
        profile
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
    fn a_missing_book_is_empty() {
        let missing = std::env::temp_dir().join(format!(
            "etcharion-profiles-missing-{}.json",
            std::process::id()
        ));
        let book = ProfileBook::load_from(Some(&missing));
        assert!(book.profiles.is_empty());
    }
}
