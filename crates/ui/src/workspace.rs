//! Named workspaces: a layout, a mode and a theme under one name.
//!
//! A layout alone is not a workspace. Coming back to "panelization" means the
//! left stack open wide, Panelize mode and the same theme, not just the same
//! rectangle. The book is stored next to `layout.json` and written whenever it
//! changes, because a workspace the user cannot find again is not saved.

use serde::{Deserialize, Serialize};

use crate::Theme;
use crate::layout::{Layout, Mode};

/// One saved workspace.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Workspace {
    /// Name shown in the list. Unique within the book.
    pub(crate) name: String,
    /// Panel geometry and toolbar placement.
    pub(crate) layout: Layout,
    /// Workspace mode.
    pub(crate) mode: Mode,
    /// Interface palette.
    pub(crate) theme: Theme,
}

/// Every saved workspace.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct WorkspaceBook {
    /// Workspaces in the order they were saved.
    pub(crate) workspaces: Vec<Workspace>,
}

impl WorkspaceBook {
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
        etcharion_model::json::read(path).unwrap_or_default()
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

    /// Saves the current state under a name, replacing a workspace with that
    /// name and keeping the list order otherwise.
    pub(crate) fn put(&mut self, name: &str, layout: Layout, mode: Mode, theme: Theme) {
        self.record(name, layout, mode, theme);
        self.save();
    }

    /// Updates the list without touching disk.
    fn record(&mut self, name: &str, layout: Layout, mode: Mode, theme: Theme) {
        let entry = Workspace {
            name: name.to_owned(),
            layout,
            mode,
            theme,
        };
        match self
            .workspaces
            .iter_mut()
            .find(|workspace| workspace.name == name)
        {
            Some(existing) => *existing = entry,
            None => self.workspaces.push(entry),
        }
    }

    /// Removes a workspace by name.
    pub(crate) fn remove(&mut self, name: &str) {
        self.workspaces.retain(|workspace| workspace.name != name);
        self.save();
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::layout::config_path().map(|path| path.with_file_name("workspaces.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_the_same_name_replaces_in_place() {
        let mut book = WorkspaceBook::default();
        book.record("cam", Layout::default(), Mode::Cam, Theme::Dark);
        book.record("dfm", Layout::default(), Mode::Dfm, Theme::Light);
        book.record("cam", Layout::default(), Mode::Stencil, Theme::Midnight);

        assert_eq!(book.workspaces.len(), 2);
        assert_eq!(book.workspaces[0].name, "cam");
        assert_eq!(book.workspaces[0].mode, Mode::Stencil);
        assert_eq!(book.workspaces[0].theme, Theme::Midnight);
    }

    #[test]
    fn the_book_round_trips_through_json() {
        let mut book = WorkspaceBook::default();
        book.record("panel", Layout::default(), Mode::Panelize, Theme::Dark);
        let text = serde_json::to_string(&book).unwrap();
        let back: WorkspaceBook = serde_json::from_str(&text).unwrap();
        assert_eq!(back, book);
    }

    #[test]
    fn a_missing_book_stays_empty() {
        let missing = std::env::temp_dir().join(format!(
            "etcharion-workspaces-missing-{}.json",
            std::process::id()
        ));
        let book = WorkspaceBook::load_from(Some(&missing));
        assert!(book.workspaces.is_empty());
    }
}
