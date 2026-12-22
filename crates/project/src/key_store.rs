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

use crate::container::RecoveryKey;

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

/// The path of the recovery-password sidecar.
fn recovery_path() -> Result<PathBuf, String> {
    config_base()
        .map(|base| base.join("etcharion").join("recovery.key"))
        .ok_or_else(|| "cannot locate the Etcharion configuration folder".to_owned())
}

/// Whether this installation has a recovery password set.
pub(crate) fn has_recovery() -> Result<bool, String> {
    let path = recovery_path()?;
    match std::fs::read(&path) {
        Ok(bytes) => {
            RecoveryKey::from_bytes(&bytes)?;
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

/// Loads the recovery key material, when this installation has it set.
pub(crate) fn load_recovery() -> Result<Option<RecoveryKey>, String> {
    let path = recovery_path()?;
    read_recovery_at(&path)
}

/// Sets or replaces the installation's recovery password.
pub(crate) fn set_recovery_password(password: &str) -> Result<(), String> {
    let path = recovery_path()?;
    set_recovery_password_at(&path, password)
}

fn set_recovery_password_at(path: &Path, password: &str) -> Result<(), String> {
    if password.chars().count() < 8 {
        return Err("the recovery password must be at least 8 characters".to_owned());
    }
    let recovery = RecoveryKey::from_password(password)?;
    write_private_atomic(path, &recovery.to_bytes())
}

/// Forgets the installation's recovery password.
pub(crate) fn clear_recovery_password() -> Result<(), String> {
    let path = recovery_path()?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("cannot remove {}: {error}", path.display())),
    }
}

fn read_recovery_at(path: &Path) -> Result<Option<RecoveryKey>, String> {
    match std::fs::read(path) {
        Ok(bytes) => RecoveryKey::from_bytes(&bytes)
            .map(Some)
            .map_err(|error| format!("{}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

fn write_private_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    let temporary = path.with_extension("key.tmp");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&temporary)
        .map_err(|error| format!("cannot write {}: {error}", temporary.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("cannot protect {}: {error}", temporary.display()))?;
    }
    if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("cannot write {}: {error}", temporary.display()));
    }
    drop(file);
    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("cannot replace {}: {error}", path.display()));
    }
    Ok(())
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

    #[test]
    fn a_recovery_password_is_created_used_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.key");
        assert!(read_recovery_at(&path).unwrap().is_none());
        assert!(set_recovery_password_at(&path, "short").is_err());
        set_recovery_password_at(&path, "correct horse battery staple").unwrap();
        let stored = std::fs::read(&path).unwrap();
        let recovery = read_recovery_at(&path).unwrap().expect("recovery key");
        assert_eq!(recovery.to_bytes().as_slice(), stored.as_slice());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        std::fs::remove_file(&path).unwrap();
        assert!(read_recovery_at(&path).unwrap().is_none());
    }

    #[test]
    fn a_damaged_recovery_key_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recovery.key");
        std::fs::write(&path, b"not a recovery key").unwrap();
        assert!(matches!(
            read_recovery_at(&path),
            Err(message) if message.contains("recovery key")
        ));
    }
}
