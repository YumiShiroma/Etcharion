//! Paths taken from an ODB++ matrix.
//!
//! The matrix is file data: `STEP` and `LAYER` names select a directory under
//! the job, they do not get to leave it. A name is one path component, and a
//! resolved member must stay under the canonical job root, so neither `..` nor
//! a symlink can turn a layer lookup into a read elsewhere.

use std::path::{Path, PathBuf};

use crate::OdbError;

/// Rejects a matrix name that is not one path component.
///
/// A name with a slash, a backslash, a drive colon or a NUL is not a layer
/// identifier; `.` and `..` are directory entries, and an empty name names
/// nothing. Everything else is looked up verbatim, because ODB++ names carry
/// dots, plus signs and spaces that are legitimate in a directory name.
pub(crate) fn matrix_component(name: &str) -> Result<(), OdbError> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name
            .chars()
            .any(|character| matches!(character, '/' | '\\' | '\0' | ':'))
        || Path::new(name).is_absolute()
    {
        return Err(OdbError::Escape(name.to_owned()));
    }
    Ok(())
}

/// Returns `path` when it exists only if it resolves inside `root`.
///
/// A missing member is returned unchanged: the caller decides whether absence
/// is an error or an optional file. A symlink that points outside the job is an
/// error instead of a read, and the error names the matrix member that led
/// there.
pub(crate) fn under_root(root: &Path, path: PathBuf, member: &str) -> Result<PathBuf, OdbError> {
    if !path.exists() {
        return Ok(path);
    }
    let resolved = path.canonicalize().map_err(|source| OdbError::Io {
        path: path.display().to_string(),
        source,
    })?;
    if !resolved.starts_with(root) {
        return Err(OdbError::Escape(member.to_owned()));
    }
    Ok(resolved)
}
