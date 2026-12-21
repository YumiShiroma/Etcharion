//! The installation key that wraps the random file key of a v7 project.
//!
//! A project key is 32 random bytes kept beside the application settings:
//! `%APPDATA%\etcharion\project.key` on Windows and
//! `$XDG_CONFIG_HOME/etcharion/project.key` (or `~/.config/etcharion/project.key`)
//! elsewhere. The file is created with owner-only permissions (`0600` on Unix)
//! and is deliberately outside every project folder, so a copied `.etchio`
//! file alone does not contain the key that opens it. Losing or replacing this
//! file makes existing v7 projects unreadable; copying it to another
//! installation lets that installation open the same projects.

use std::io::Write;
use std::path::{Path, PathBuf};

const KEY_LEN: usize = 32;

/// The path of the installation's project key.
pub(crate) fn default_path() -> Result<PathBuf, String> {
    config_base()
        .map(|base| base.join("etcharion").join("project.key"))
        .ok_or_else(|| "cannot locate the Etcharion configuration folder".to_owned())
}

/// Reads the installation key; fails when the file is missing or damaged.
pub(crate) fn load() -> Result<[u8; 32], String> {
    let path = default_path()?;
    let bytes = std::fs::read(&path).map_err(|error| {
        let suffix = if error.kind() == std::io::ErrorKind::NotFound {
            "; this project was encrypted with another Etcharion installation"
        } else {
            ""
        };
        format!("cannot read {}: {error}{suffix}", path.display())
    })?;
    key_from_bytes(&path, &bytes)
}

/// Reads the installation key, creating and saving a fresh one when absent.
pub(crate) fn load_or_create() -> Result<[u8; 32], String> {
    let path = default_path()?;
    load_or_create_at(&path)
}

fn load_at(path: &Path) -> Result<[u8; 32], String> {
    let bytes =
        std::fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    key_from_bytes(path, &bytes)
}

fn key_from_bytes(path: &Path, bytes: &[u8]) -> Result<[u8; 32], String> {
    if bytes.len() != KEY_LEN {
        return Err(format!(
            "{} is not a valid project key ({} bytes instead of {KEY_LEN})",
            path.display(),
            bytes.len()
        ));
    }
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(bytes);
    Ok(key)
}

fn load_or_create_at(path: &Path) -> Result<[u8; 32], String> {
    match std::fs::read(path) {
        Ok(bytes) => return key_from_bytes(path, &bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    let mut key = [0u8; KEY_LEN];
    getrandom::fill(&mut key).map_err(|error| format!("cannot get random bytes: {error}"))?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.open(path) {
        Ok(mut file) => {
            if let Err(error) = file.write_all(&key).and_then(|()| file.sync_all()) {
                let _ = std::fs::remove_file(path);
                return Err(format!("cannot write {}: {error}", path.display()));
            }
            Ok(key)
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => load_at(path),
        Err(error) => Err(format!("cannot create {}: {error}", path.display())),
    }
}

#[cfg(windows)]
fn config_base() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
}

#[cfg(not(windows))]
fn config_base() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
        && xdg.is_absolute()
    {
        return Some(xdg);
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|home| home.join(".config"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_created_once_and_reused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("project.key");
        let first = load_or_create_at(&path).unwrap();
        let second = load_or_create_at(&path).unwrap();
        assert_eq!(first, second);
        assert_eq!(std::fs::metadata(&path).unwrap().len(), KEY_LEN as u64);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn a_damaged_key_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.key");
        std::fs::write(&path, b"short").unwrap();
        let error = load_or_create_at(&path).unwrap_err();
        assert!(error.contains("not a valid project key"), "{error}");
    }

    #[test]
    fn a_missing_key_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing.key");
        let error = load_at(&path).unwrap_err();
        assert!(error.contains("cannot read"), "{error}");
    }
}
