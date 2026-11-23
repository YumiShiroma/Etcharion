//! The entry policy every project archive is read through.
//!
//! A project is a zip somebody else may have written. Before a member is read,
//! its name is checked component by component, a symlink is refused, and the
//! archive may hold no more than [`MAX_ENTRIES`] entries. Every read is bounded
//! by the per-entry and total byte budgets, and by [`MAX_RATIO`], so a member
//! that claims to unpack to gigabytes is an error rather than an allocation.
//!
//! The last entry of a name wins. A duplicate replaces the earlier one in the
//! zip reader, so it cannot silently leave the first copy in place while the
//! manifest's path is read.

use std::collections::BTreeMap;
use std::io::{Read, Seek};
use std::path::PathBuf;

use crate::ProjectError;

/// Largest number of entries a project archive may hold.
///
/// A project this program writes holds one member per layer, drill and source
/// plus the manifest and the side-car; a few hundred is a large board. 4 096
/// leaves room for an archive written by another tool and still refuses one
/// whose only purpose is to make the reader loop.
pub(crate) const MAX_ENTRIES: usize = 4_096;

/// Largest uncompressed member, in bytes.
///
/// A 256 MiB Gerber file is already far beyond the largest board this program
/// has seen; the cap is per entry so one hostile member cannot exhaust memory
/// while the others stay small.
pub(crate) const MAX_ENTRY_BYTES: u64 = 256 * 1024 * 1024;

/// Largest uncompressed total, in bytes, for one archive.
///
/// One gigabyte covers a project with every layer at the per-entry cap several
/// times over, while a zip bomb stops long before memory or the disk does.
pub(crate) const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;

/// Largest decompression ratio, uncompressed over compressed, for one entry.
///
/// Gerber text compresses at roughly ten to thirty times; real archives do not
/// approach 200:1, while a bomb of zeros inflates thousands of times.
pub(crate) const MAX_RATIO: u64 = 200;

/// The last index of every distinct entry name, and the bytes read so far.
pub(crate) struct Guard {
    last: BTreeMap<String, usize>,
    consumed: u64,
}

/// A ZIP read through the entry policy, for callers outside the project format.
///
/// The icon pack is not a project, but it is a zip from a user and deserves the
/// same refusal rules. Rather than a second unzip with its own caps, this wraps
/// the same [`Guard`] the project reader uses, so the entry count, byte budgets,
/// ratio and name rules cannot drift apart.
pub struct Archive<R: Read + Seek> {
    inner: zip::ZipArchive<R>,
    guard: Guard,
}

impl<R: Read + Seek> Archive<R> {
    /// Opens the archive and checks every entry name and type.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Archive`] when the zip is broken, holds more than
    /// [`MAX_ENTRIES`] entries, or names an entry that is a symlink, absolute or
    /// outside the archive root.
    pub fn open(reader: R) -> Result<Self, ProjectError> {
        let mut inner = zip::ZipArchive::new(reader)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
        let guard = Guard::new(&mut inner)?;
        Ok(Self { inner, guard })
    }

    /// Every member name that survived the entry checks, in name order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.guard.last.keys().map(String::as_str)
    }

    /// Reads one member, or `None` when the archive has no entry of that name.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Archive`] when the member exceeds a limit or its
    /// bytes do not match the size it declares.
    pub fn read(&mut self, name: &str) -> Result<Option<Vec<u8>>, ProjectError> {
        self.guard.read(&mut self.inner, name)
    }
}

impl Guard {
    /// Checks every entry's name and type, and records the last of each name.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Archive`] when the archive is over the entry cap,
    /// contains a symlink, or contains a name that is absolute or leaves the
    /// archive root.
    pub(crate) fn new<R: Read + Seek>(
        archive: &mut zip::ZipArchive<R>,
    ) -> Result<Self, ProjectError> {
        if archive.len() > MAX_ENTRIES {
            return Err(ProjectError::Archive(format!(
                "the archive holds {} entries; the limit is {MAX_ENTRIES}",
                archive.len()
            )));
        }
        let mut last = BTreeMap::new();
        for index in 0..archive.len() {
            let entry = archive
                .by_index(index)
                .map_err(|error| ProjectError::Archive(error.to_string()))?;
            let name = entry
                .name()
                .map_err(|error| ProjectError::Archive(error.to_string()))?
                .to_string();
            if entry.is_symlink() {
                return Err(refused(&name, "a symlink entry"));
            }
            relative_path(&name).map_err(|why| refused(&name, why))?;
            if !entry.is_dir() {
                last.insert(name, index);
            }
        }
        Ok(Self { last, consumed: 0 })
    }

    /// Reads one member, or `None` when the archive has no entry of that name.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Archive`] when the member exceeds the per-entry,
    /// total or ratio limit, or when it decompresses past the size it declares.
    pub(crate) fn read<R: Read + Seek>(
        &mut self,
        archive: &mut zip::ZipArchive<R>,
        name: &str,
    ) -> Result<Option<Vec<u8>>, ProjectError> {
        let Some(&index) = self.last.get(name) else {
            return Ok(None);
        };
        let entry = archive
            .by_index(index)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
        let declared = entry.size();
        let compressed = entry.compressed_size();
        if declared > MAX_ENTRY_BYTES {
            return Err(refused(
                name,
                &format!(
                    "uncompressed size {declared} exceeds the {MAX_ENTRY_BYTES}-byte entry limit"
                ),
            ));
        }
        if self.consumed.saturating_add(declared) > MAX_TOTAL_BYTES {
            return Err(refused(
                name,
                &format!("the archive would exceed the {MAX_TOTAL_BYTES}-byte total limit"),
            ));
        }
        if ratio_exceeded(declared, compressed) {
            return Err(refused(
                name,
                &format!(
                    "decompresses {declared} bytes from {compressed}; the {MAX_RATIO}x ratio limit is exceeded"
                ),
            ));
        }
        let remaining = MAX_TOTAL_BYTES.saturating_sub(self.consumed);
        let limit = declared.min(MAX_ENTRY_BYTES).min(remaining);
        let mut bytes = Vec::new();
        entry
            .take(limit.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|error| ProjectError::Archive(error.to_string()))?;
        let written = bytes.len() as u64;
        if written > limit {
            return Err(refused(
                name,
                &format!("inflates past the {limit}-byte limit"),
            ));
        }
        if written < declared {
            return Err(refused(
                name,
                &format!("declares {declared} bytes but the member yielded {written}"),
            ));
        }
        if ratio_exceeded(written, compressed) {
            return Err(refused(
                name,
                &format!("the {MAX_RATIO}x ratio limit is exceeded"),
            ));
        }
        self.consumed += written;
        Ok(Some(bytes))
    }
}

/// Turns an entry name into a path relative to the archive root.
///
/// The check is component-wise and treats both `/` and `\` as separators, so a
/// name written for Windows cannot carry a `..` past a Unix check. A parent
/// component, a root, a drive letter, a colon, an empty name and a NUL are
/// refused; the result is rebuilt from the accepted components.
fn relative_path(name: &str) -> Result<PathBuf, &'static str> {
    if name.is_empty() || name.contains('\0') {
        return Err("an empty or NUL-containing name");
    }
    if name.starts_with('/') || name.starts_with('\\') {
        return Err("an absolute path");
    }
    let mut path = PathBuf::new();
    for part in name.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err("a parent-directory component");
        }
        if part.contains(':') {
            return Err("a colon (drive letter or alternate stream)");
        }
        path.push(part);
    }
    if path.as_os_str().is_empty() {
        return Err("an empty name");
    }
    Ok(path)
}

/// The error for one refused entry, naming the entry and the rule.
fn refused(name: &str, why: &str) -> ProjectError {
    ProjectError::Archive(format!("entry `{name}` refused: {why}"))
}

/// Whether `uncompressed` bytes from `compressed` bytes exceed [`MAX_RATIO`].
fn ratio_exceeded(uncompressed: u64, compressed: u64) -> bool {
    uncompressed > 0 && uncompressed > compressed.max(1).saturating_mul(MAX_RATIO)
}
