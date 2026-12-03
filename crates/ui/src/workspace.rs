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
    #[serde(default)]
    pub(crate) workspaces: Vec<Workspace>,
    /// What happened to a file one of whose entries could not be read.
    #[serde(skip)]
    pub(crate) load_note: Option<crate::layout_io::LayoutLoadNote>,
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
        let (workspaces, load_note) =
            crate::layout_io::salvage(path, "workspaces", |_workspace| true);
        Self {
            workspaces,
            load_note,
        }
    }

    /// Writes the book and reports a failure to the caller.
    ///
    /// The text goes to a temporary beside the file and is renamed over it, so
    /// a refused or short write leaves every workspace on disk untouched. Each
    /// stored layout is scrubbed first: a workspace does not own the recent
    /// list or the folder preferences, but an old book may still carry them.
    pub(crate) fn save(&self) -> Result<(), String> {
        let Some(path) = path() else {
            return Ok(());
        };
        self.save_to(&path)
    }

    /// The write of [`Self::save`], for a chosen destination.
    fn save_to(&self, path: &std::path::Path) -> Result<(), String> {
        self.save_to_with(path, &crate::privacy::Privacy::from_env(false))
    }

    /// The write with the session's private-folder rule made explicit.
    fn save_to_with(
        &self,
        path: &std::path::Path,
        privacy: &crate::privacy::Privacy,
    ) -> Result<(), String> {
        let mut scrubbed = self.clone();
        for workspace in &mut scrubbed.workspaces {
            workspace.layout = privacy.scrub_layout(&workspace.layout);
        }
        crate::layout_io::write_json(path, &scrubbed)
    }

    /// Saves the current state under a name, replacing a workspace with that
    /// name and keeping the list order otherwise.
    pub(crate) fn put(
        &mut self,
        name: &str,
        layout: Layout,
        mode: Mode,
        theme: Theme,
    ) -> Result<(), String> {
        self.record(name, layout, mode, theme);
        self.save()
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
    pub(crate) fn remove(&mut self, name: &str) -> Result<(), String> {
        self.workspaces.retain(|workspace| workspace.name != name);
        self.save()
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::layout::config_path().map(|path| path.with_file_name("workspaces.json"))
}

/// Applies only the panel geometry a workspace owns.
///
/// A workspace is a place to work, not a second settings file: it stores the
/// side stacks, the window rectangles and the panel camera, while language,
/// recent paths, folders, shortcuts and the stencil frame stay the session's.
pub(crate) fn apply_geometry(layout: &mut Layout, workspace: &Layout) {
    layout.left.width = workspace.left.width;
    layout.left.collapsed = workspace.left.collapsed;
    layout.right.width = workspace.right.width;
    layout.right.collapsed = workspace.right.collapsed;
    layout.windows = workspace.windows.clone();
    layout.panel_camera = workspace.panel_camera;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_document_is_an_empty_book() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("workspaces.json");
        std::fs::write(&path, "{}").unwrap();

        let book = WorkspaceBook::load_from(Some(&path));

        assert!(book.workspaces.is_empty());
        assert!(
            book.load_note.is_none(),
            "an empty book was quarantined instead of read"
        );
        assert!(path.exists(), "the empty book was moved aside");
    }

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
    fn applying_a_workspace_keeps_the_settings_it_does_not_own() {
        let mut current = Layout {
            language: "ru".to_owned(),
            recent: vec!["/work/board.etchio".to_owned()],
            ..Layout::default()
        };
        let mut saved = Layout {
            language: "en".to_owned(),
            recent: vec!["/elsewhere/board.etchio".to_owned()],
            panel_camera: Some([1.0, 2.0, 3.0]),
            ..Layout::default()
        };
        saved.left.width = 511.0;
        saved.left.collapsed = true;
        saved.right.width = 377.0;
        saved
            .windows
            .insert("dfm".to_owned(), [1.0, 2.0, 300.0, 400.0]);

        apply_geometry(&mut current, &saved);

        assert_eq!(current.language, "ru", "the language was overwritten");
        assert_eq!(
            current.recent,
            vec!["/work/board.etchio"],
            "the recent list was overwritten"
        );
        assert_eq!(current.left.width, 511.0);
        assert!(current.left.collapsed);
        assert_eq!(current.right.width, 377.0);
        assert_eq!(current.windows.get("dfm"), Some(&[1.0, 2.0, 300.0, 400.0]));
        assert_eq!(current.panel_camera, Some([1.0, 2.0, 3.0]));
    }

    #[test]
    fn a_saved_workspace_carries_no_home_path() {
        let home = std::env::var("HOME").expect("the test has a home folder");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("workspaces.json");
        let layout = Layout {
            recent: vec![format!("{home}/board.etchio")],
            import_folders: vec![format!("{home}/imports")],
            project_folder: format!("{home}/projects"),
            export_folder: format!("{home}/exports"),
            ..Layout::default()
        };
        let mut book = WorkspaceBook::default();
        book.record("private", layout, Mode::Cam, Theme::Dark);
        let privacy = crate::privacy::Privacy::new(false, vec![home.clone().into()]);

        book.save_to_with(&path, &privacy)
            .expect("the folder is writable");

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains(&home),
            "a home path reached the book: {text}"
        );
    }

    #[test]
    fn a_missing_book_stays_empty() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.json");
        let book = WorkspaceBook::load_from(Some(&missing));
        assert!(book.workspaces.is_empty());
    }

    #[test]
    fn a_broken_entry_keeps_the_readable_workspaces_and_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("workspaces.json");
        let mut book = WorkspaceBook::default();
        book.record("cam", Layout::default(), Mode::Cam, Theme::Dark);
        let mut value = serde_json::to_value(&book).unwrap();
        value["workspaces"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({ "name": 5 }));
        std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();

        let loaded = WorkspaceBook::load_from(Some(&path));

        assert_eq!(
            loaded.workspaces.len(),
            1,
            "the readable workspace was lost"
        );
        assert_eq!(loaded.workspaces[0].name, "cam");
        let note = loaded.load_note.expect("the loss is reported");
        assert!(note.moved, "the unreadable file was not set aside");
        assert!(std::fs::read_to_string(&note.kept).unwrap().contains("cam"));
    }

    #[test]
    fn a_refused_write_keeps_the_old_workspaces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("workspaces.json");
        let mut book = WorkspaceBook::default();
        book.record("cam", Layout::default(), Mode::Cam, Theme::Dark);
        book.save_to(&path).expect("the folder is writable");
        let before = std::fs::read_to_string(&path).unwrap();

        std::fs::create_dir(path.with_extension("json.tmp")).unwrap();
        book.record("dfm", Layout::default(), Mode::Dfm, Theme::Light);
        book.save_to(&path)
            .expect_err("the temporary cannot be written");

        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        let back = WorkspaceBook::load_from(Some(&path));
        assert_eq!(back.workspaces.len(), 1);
        assert_eq!(back.workspaces[0].name, "cam");
    }
}
