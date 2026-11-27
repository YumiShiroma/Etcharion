//! Keeping private jobs out of everything the interface remembers.
//!
//! A folder named in `ETCHARION_PRIVATE_ROOTS` is invisible to the recent lists,
//! the browser history, the startup log and the layout file: a path equal to or
//! under one of its entries is dropped rather than shown. Comparison is by path
//! component, never by string prefix, so a sibling that merely shares a prefix
//! stays. The check is a convenience for the person at the window, not a
//! security boundary; file system permissions decide who may read a folder.

use std::path::{Path, PathBuf};

/// The environment variable that lists private folders.
pub(crate) const PRIVATE_ROOTS: &str = "ETCHARION_PRIVATE_ROOTS";

/// The text that stands in for a path the interface may not show.
pub(crate) const PRIVATE_JOB: &str = "a private job";

/// What this session may remember and what it must hide.
#[derive(Clone, Debug, Default)]
pub(crate) struct Privacy {
    /// The user asked for a session that records nothing.
    no_recent: bool,
    /// The private folders, each in the form given and canonicalised where it
    /// exists, so a symlinked path and its target are both covered.
    roots: Vec<PathBuf>,
}

impl Privacy {
    /// Reads the environment and keeps the session's own choice.
    pub(crate) fn from_env(no_recent: bool) -> Self {
        let roots = std::env::var_os(PRIVATE_ROOTS)
            .map(|value| roots_from(&value.to_string_lossy()))
            .unwrap_or_default();
        Self::new(no_recent, roots)
    }

    /// Builds the rule from an explicit folder list, for tests and callers that
    /// already hold the folders.
    pub(crate) fn new(no_recent: bool, roots: Vec<PathBuf>) -> Self {
        let mut kept = Vec::new();
        for root in roots {
            if let Ok(canonical) = root.canonicalize() {
                kept.push(canonical);
            }
            kept.push(root);
        }
        Self {
            no_recent,
            roots: kept,
        }
    }

    /// Whether this session writes new entries to the recent lists.
    pub(crate) fn records(&self) -> bool {
        !self.no_recent
    }

    /// Whether `path` is one of the private folders or sits under one.
    pub(crate) fn covers(&self, path: &Path) -> bool {
        let canonical = path.canonicalize().ok();
        self.roots.iter().any(|root| {
            path.strip_prefix(root).is_ok()
                || canonical
                    .as_deref()
                    .is_some_and(|canonical| canonical.strip_prefix(root).is_ok())
        })
    }

    /// Whether this path may enter a recent list.
    pub(crate) fn may_remember(&self, path: &Path) -> bool {
        self.records() && !self.covers(path)
    }

    /// The path as the status line may show it.
    pub(crate) fn display_path(&self, path: &Path, private: &str) -> String {
        if self.covers(path) {
            private.to_owned()
        } else {
            path.display().to_string()
        }
    }

    /// Replaces every private folder in `text` with the neutral phrase.
    ///
    /// A log line may carry a path inside an error message; replacing the
    /// folders here keeps that path out of the file without changing what the
    /// message says about the failure.
    pub(crate) fn redact(&self, text: &str) -> String {
        let mut redacted = text.to_owned();
        let mut roots = self
            .roots
            .iter()
            .map(|root| root.to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        roots.sort_by_key(|root| std::cmp::Reverse(root.len()));
        for root in roots {
            if !root.is_empty() {
                redacted = replace_bounded(&redacted, &root, PRIVATE_JOB);
            }
        }
        redacted
    }

    /// A copy of `layout` with every path this session must not persist gone.
    ///
    /// The lists keep their order and their count; only the entries that name a
    /// private folder disappear. The folder preferences are cleared rather than
    /// left pointing into one.
    pub(crate) fn scrub_layout(&self, layout: &crate::layout::Layout) -> crate::layout::Layout {
        let mut layout = layout.clone();
        layout.recent.retain(|entry| !self.covers(Path::new(entry)));
        layout
            .import_folders
            .retain(|entry| !self.covers(Path::new(entry)));
        if !layout.project_folder.is_empty() && self.covers(Path::new(&layout.project_folder)) {
            layout.project_folder.clear();
        }
        if !layout.export_folder.is_empty() && self.covers(Path::new(&layout.export_folder)) {
            layout.export_folder.clear();
        }
        layout
    }
}

/// The folder list from the environment: `:` on Unix, `;` on Windows, and both
/// separators on Unix. A semicolon is always a separator; a colon would split a
/// Windows drive letter from its path, so it is not one there.
fn roots_from(value: &str) -> Vec<PathBuf> {
    #[cfg(windows)]
    let separators = [';'];
    #[cfg(not(windows))]
    let separators = [':', ';'];
    value
        .split(separators)
        .map(str::trim)
        .filter(|root| !root.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// Replaces `from` with `to` only where it starts a path component.
///
/// A plain `str::replace` would turn `/a/b` into `/a/bc` inside `/a/bc/job`,
/// which leaks the rest of the sibling; the character after the match must be a
/// separator or the end, and the one before it must not continue a component.
fn replace_bounded(text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find(from) {
        let before = rest[..index].chars().next_back();
        let after = rest[index + from.len()..].chars().next();
        let starts = before.is_none_or(|character| !continues_component(character));
        let ends = after.is_none_or(|character| character == '/' || character == '\\');
        out.push_str(&rest[..index]);
        if starts && ends {
            out.push_str(to);
        } else {
            out.push_str(from);
        }
        rest = &rest[index + from.len()..];
    }
    out.push_str(rest);
    out
}

/// Whether `character` would make the match part of a longer name.
fn continues_component(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '/' | '\\' | '.' | '-' | '_')
}

#[cfg(test)]
#[path = "privacy_tests.rs"]
mod tests;
