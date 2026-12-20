//! Reading and writing `layout.json`, and what happens to a file we cannot use.
//!
//! The document and its shape stay in [`crate::layout`]; this module owns the
//! filesystem edge so a broken file can be kept beside the defaults instead of
//! being overwritten, and so an explicit save can report a failure.

use std::path::{Path, PathBuf};

use crate::layout::{Layout, config_path, remember};

/// Why a saved settings file was set aside instead of read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayoutLoadReason {
    /// The file could not be parsed or failed validation.
    Broken,
    /// The file was written by an older revision and cannot be migrated.
    OldVersion(u32),
}

/// What happened to a settings file this session could not use.
///
/// It is not part of the document: `serde` skips it, and it exists so the
/// window can say where the old file went instead of silently starting over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LayoutLoadNote {
    /// Where the unusable file was put, or the original path when it could not
    /// be moved and was therefore left untouched.
    pub(crate) kept: PathBuf,
    /// Whether the file really moved aside. A file that did not move must not
    /// be overwritten by the defaults.
    pub(crate) moved: bool,
    /// Why the file was set aside.
    pub(crate) reason: LayoutLoadReason,
}

impl LayoutLoadNote {
    /// The sentence the status line and the Preferences window show.
    pub(crate) fn text(&self, localizer: &crate::Localizer) -> String {
        let path = self.kept.display().to_string();
        match (self.reason, self.moved) {
            (LayoutLoadReason::Broken, true) => {
                localizer.tr_args("prefs-layout-broken", &[("path", path)])
            }
            (LayoutLoadReason::Broken, false) => {
                localizer.tr_args("prefs-layout-keep-failed", &[("path", path)])
            }
            (LayoutLoadReason::OldVersion(version), true) => localizer.tr_args(
                "prefs-layout-old-version",
                &[("version", version.to_string()), ("path", path)],
            ),
            (LayoutLoadReason::OldVersion(version), false) => localizer.tr_args(
                "prefs-layout-version-keep-failed",
                &[("version", version.to_string()), ("path", path)],
            ),
        }
    }
}

impl Layout {
    /// Loads the saved layout with `origin` recorded as the newest path.
    ///
    /// The board the command line opened belongs in the same list as the ones
    /// opened from the interface; a private folder is never recorded, and a
    /// stale entry under one is dropped as the file is read.
    pub(crate) fn load_for(
        origin: Option<&std::path::Path>,
        privacy: &crate::privacy::Privacy,
    ) -> Self {
        let mut layout = Self::load_from(config_path().as_deref(), privacy);
        if let Some(path) = origin
            && privacy.may_remember(path)
        {
            remember(
                &mut layout.recent,
                &path.display().to_string(),
                layout.recent_count,
            );
        }
        layout
    }

    /// Reads the layout, falling back to defaults for a missing or broken file.
    #[must_use]
    pub fn load() -> Self {
        Self::load_from(
            config_path().as_deref(),
            &crate::privacy::Privacy::from_env(false),
        )
    }

    /// Writes the layout to `path` and reports a failure to the caller.
    ///
    /// The text is written beside the file and renamed over it, so a full disk
    /// or a refused permission leaves the previous settings intact instead of
    /// truncating them. Every private folder is removed first.
    ///
    /// One generation is kept beside the file as `layout.json.prev`: a save
    /// that writes defaults by mistake — a failed read, a reset taken by a
    /// stray click — can then be undone by hand instead of retyping every
    /// panel. A save that cannot replace the file puts the kept copy back, so
    /// a settings file never disappears because a write failed.
    pub(crate) fn save_to(&self, path: &Path) -> Result<(), String> {
        let Some(parent) = path.parent() else {
            return Err(format!("`{}` has no folder", path.display()));
        };
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
        let text = self
            .to_json(&crate::privacy::Privacy::from_env(false))
            .ok_or_else(|| "the settings could not be serialised".to_owned())?;
        let temporary = path.with_extension("json.tmp");
        std::fs::write(&temporary, text)
            .map_err(|error| format!("{}: {error}", temporary.display()))?;
        let kept = previous_path(path);
        let had_current = std::fs::rename(path, &kept).is_ok();
        if let Err(error) = std::fs::rename(&temporary, path) {
            let _ = std::fs::remove_file(&temporary);
            if had_current {
                let _ = std::fs::rename(&kept, path);
            }
            return Err(format!("{}: {error}", path.display()));
        }
        Ok(())
    }
}

/// Where the one kept previous settings file lives, beside `path`.
pub(crate) fn previous_path(path: &Path) -> PathBuf {
    path.with_extension("json.prev")
}

/// Writes an automatic change and moves `persisted` only when it worked.
///
/// A refused write leaves `persisted` at the copy the file still holds, so the
/// caller can report the failure and try again on the next edit instead of
/// pretending the change is on disk. A machine with no configuration folder
/// has nothing to write and is treated as saved.
pub(crate) fn save_automatically(
    layout: &Layout,
    persisted: &mut Layout,
    path: Option<&Path>,
) -> Result<(), String> {
    let Some(path) = path else {
        *persisted = layout.clone();
        return Ok(());
    };
    layout.save_to(path)?;
    *persisted = layout.clone();
    Ok(())
}

/// How long a layout change must stand still before it is written.
pub(crate) const LAYOUT_SETTLE: f64 = 0.4;

/// Whether a dirty layout has settled long enough to write.
///
/// `last_write` is the instant of the last observed change (or the write that
/// ended it), in the frame context's seconds. A further change moves it, so
/// the deadline moves with the edit; an unchanged dirty layout reaches it
/// exactly once.
pub(crate) fn due(now: f64, last_write: f64, dirty: bool) -> bool {
    dirty && now - last_write >= LAYOUT_SETTLE
}

/// What the end of a frame did with a layout change.
pub(crate) enum Settle {
    /// The layout matches the file, or a refused copy is waiting for an edit.
    Clean,
    /// The change has not stood still long enough; wait this many seconds.
    Waiting(f64),
    /// The write landed and `persisted` is the new copy.
    Written,
    /// The write was refused; the caller reports it and keeps the retry.
    Refused(String),
}

/// Saves a changed layout once it has settled, or says how long to wait.
///
/// A drag changes a field on every frame; writing each one would rewrite
/// `layout.json` many times a second. The change is held until it has stood
/// still for [`LAYOUT_SETTLE`], and a refused write keeps the existing retry:
/// `unsaved` names the refused copy, so no frame tries again until the layout
/// moves.
pub(crate) fn save_when_settled(
    layout: &Layout,
    persisted: &mut Layout,
    unsaved: &Option<Layout>,
    settle: &mut Option<(Layout, f64)>,
    now: f64,
) -> Settle {
    if layout == persisted || unsaved.as_ref() == Some(layout) {
        *settle = None;
        return Settle::Clean;
    }
    let at = match settle.as_ref().filter(|(seen, _)| seen == layout) {
        Some((_, at)) => *at,
        None => {
            *settle = Some((layout.clone(), now));
            now
        }
    };
    if !due(now, at, true) {
        return Settle::Waiting((LAYOUT_SETTLE - (now - at)).max(0.0));
    }
    let path = config_path();
    match save_automatically(layout, persisted, path.as_deref()) {
        Ok(()) => {
            *settle = None;
            Settle::Written
        }
        Err(error) => {
            *settle = None;
            Settle::Refused(error)
        }
    }
}

/// Writes a JSON book through a temporary file and renames it into place.
///
/// A full disk or a refused permission therefore leaves the previous book
/// intact instead of truncating every entry, and the caller learns that the
/// write failed. The temporary is removed when the rename fails.
pub(crate) fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let Some(parent) = path.parent() else {
        return Err(format!("`{}` has no folder", path.display()));
    };
    std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    let text = serde_json::to_string_pretty(value)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, text)
        .map_err(|error| format!("{}: {error}", temporary.display()))?;
    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("{}: {error}", path.display()));
    }
    Ok(())
}

/// Moves a book this session cannot read aside instead of reading it as empty.
///
/// Returns nothing when the file was already absent. A file that exists but
/// could not be moved is returned with `moved = false`: the caller must not
/// write over it, or the book would be lost for good.
pub(crate) fn keep_unusable(path: &Path) -> Option<LayoutLoadNote> {
    if !path.exists() {
        return None;
    }
    let (note, _moved) = set_aside(path, "broken", LayoutLoadReason::Broken);
    Some(note)
}

/// Reads a book's entries one at a time, keeping every readable entry.
///
/// A struct read fails whole when one entry is malformed, and the next save
/// then replaces the book with the survivors. Here a bad entry is dropped, the
/// original file is set aside so nothing is silently overwritten, and the note
/// names the copy. A missing file is an empty book with no note.
pub(crate) fn salvage<T: serde::de::DeserializeOwned>(
    path: &Path,
    key: &str,
    valid: impl Fn(&T) -> bool,
) -> (Vec<T>, Option<LayoutLoadNote>) {
    if !path.exists() {
        return (Vec::new(), None);
    }
    let Ok(text) = etcharion_model::json::read_text(path) else {
        return (Vec::new(), keep_unusable(path));
    };
    let mut damaged = false;
    let mut entries = Vec::new();
    match etcharion_model::json::from_str::<serde_json::Value>(&text) {
        Ok(serde_json::Value::Object(object)) => match object.get(key) {
            Some(serde_json::Value::Array(array)) => {
                for entry in array {
                    match etcharion_model::json::from_value::<T>(entry) {
                        Ok(entry) if valid(&entry) => entries.push(entry),
                        _ => damaged = true,
                    }
                }
            }
            // A book whose list is absent is an empty book, not a damaged one:
            // `{}` is what a store writes before its first entry.
            None => {}
            Some(_) => damaged = true,
        },
        _ => damaged = true,
    }
    let note = if damaged { keep_unusable(path) } else { None };
    (entries, note)
}

/// Moves an unusable settings file aside, never overwriting it.
///
/// The first name is `layout.json.<suffix>-<unix-seconds>`; a second file with
/// the same name in the same second gets `-1`, `-2`, and so on. A failed rename
/// returns the original path with `moved = false`, and the caller must then
/// leave the file untouched.
pub(crate) fn set_aside(
    path: &Path,
    suffix: &str,
    reason: LayoutLoadReason,
) -> (LayoutLoadNote, bool) {
    let stamp = crate::now_secs();
    let name = path.file_name().map_or_else(
        || "layout.json".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let mut candidate = path.with_file_name(format!("{name}.{suffix}-{stamp}"));
    let mut counter = 1;
    while candidate.exists() {
        candidate = path.with_file_name(format!("{name}.{suffix}-{stamp}-{counter}"));
        counter += 1;
    }
    match std::fs::rename(path, &candidate) {
        Ok(()) => (
            LayoutLoadNote {
                kept: candidate,
                moved: true,
                reason,
            },
            true,
        ),
        Err(_) => (
            LayoutLoadNote {
                kept: path.to_path_buf(),
                moved: false,
                reason,
            },
            false,
        ),
    }
}
