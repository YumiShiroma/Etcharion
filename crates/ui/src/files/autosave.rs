//! Automatic recovery copies while a project has unsaved edits.
//!
//! The copy is an ordinary project file under the state folder, named
//! `autosave-<unix>.etchio`. The Files page lists the newest one and can open
//! it; nothing is restored automatically, so a stale copy can never replace the
//! board under the operator.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::Shell;
use crate::startup;

/// The autosave timer and the last copy the session wrote.
#[derive(Debug, Default)]
pub(crate) struct Autosave {
    /// When the last copy was written, or `None` before the first check.
    last: Option<Instant>,
    /// The copy this session wrote, if any.
    latest: Option<PathBuf>,
}

impl Shell {
    /// Writes a recovery copy when the interval has passed and the project is
    /// dirty. Runs on the frame thread: a recovery copy is the same write the
    /// resume path already does synchronously.
    pub(crate) fn poll_autosave(&mut self) {
        let minutes = self.layout.autosave_minutes;
        if minutes == 0 {
            self.files.autosave.last = None;
            return;
        }
        if !self.board_dirty() {
            return;
        }
        let interval = Duration::from_secs(u64::from(minutes) * 60);
        let now = Instant::now();
        // The first dirty frame starts the clock; the first copy is one full
        // interval later, not on the keystroke that made the project dirty.
        let Some(last) = self.files.autosave.last else {
            self.files.autosave.last = Some(now);
            return;
        };
        if now.duration_since(last) < interval {
            return;
        }
        self.files.autosave.last = Some(now);
        let Some(path) = autosave_path(crate::now_secs()) else {
            return;
        };
        if let Err(error) = self.write_recovery(&path) {
            self.saved = Some(format!("autosave: {error}"));
            return;
        }
        prune(&path, self.layout.autosave_keep);
        self.files.autosave.latest = Some(path);
        self.saved = Some(self.localizer.tr("status-autosaved"));
    }

    /// The newest automatic copy on disk, for the Files page.
    pub(crate) fn latest_autosave(&self) -> Option<PathBuf> {
        self.files.autosave.latest.clone().or_else(newest)
    }
}

/// The path of one automatic copy, if the state folder exists.
fn autosave_path(stamp: u64) -> Option<PathBuf> {
    let folder = startup::state_folder()?.join("etcharion");
    Some(folder.join(autosave_name(stamp)))
}

/// The file name an automatic copy gets.
pub(crate) fn autosave_name(stamp: u64) -> String {
    format!("autosave-{stamp}.etchio")
}

/// The newest automatic copy under the state folder.
fn newest() -> Option<PathBuf> {
    let folder = startup::state_folder()?.join("etcharion");
    copies(&folder).into_iter().next_back()
}

/// Every automatic copy under `folder`, oldest first.
fn copies(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut paths = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("autosave-") && name.ends_with(".etchio"))
        })
        .collect::<Vec<_>>();
    paths.sort();
    paths
}

/// Keeps the newest `keep` copies and removes the rest.
fn prune(written: &Path, keep: u32) {
    let Some(folder) = written.parent() else {
        return;
    };
    let mut paths = copies(folder);
    let keep = usize::try_from(keep.max(1)).unwrap_or(1);
    while paths.len() > keep {
        let oldest = paths.remove(0);
        let _ = std::fs::remove_file(oldest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_copy_is_the_last_name() {
        let dir = tempfile::tempdir().unwrap();
        for stamp in [10, 30, 20] {
            std::fs::write(dir.path().join(autosave_name(stamp)), b"x").unwrap();
        }
        let paths = copies(dir.path());
        assert_eq!(paths.len(), 3);
        assert!(paths[2].ends_with(autosave_name(30)));
    }

    #[test]
    fn pruning_keeps_the_newest_and_removes_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        for stamp in [10, 20, 30, 40] {
            std::fs::write(dir.path().join(autosave_name(stamp)), b"x").unwrap();
        }
        prune(&dir.path().join(autosave_name(40)), 2);
        let paths = copies(dir.path());
        assert_eq!(paths.len(), 2);
        assert!(paths[0].ends_with(autosave_name(30)));
        assert!(paths[1].ends_with(autosave_name(40)));
    }
}
