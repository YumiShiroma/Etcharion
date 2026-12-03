//! The user's DFM profile book, beside the layout.
//!
//! The window writes `dfm-profiles.json`; the CLI reads the same file so an
//! identifier or name saved there resolves without a path. A file is the
//! explicit fallback when the store has no such entry.

use std::path::{Path, PathBuf};

use crate::Profile;

/// The profile book the window writes, or `None` when the OS names no config
/// folder.
#[must_use]
pub fn path() -> Option<PathBuf> {
    Some(config_base()?.join("etcharion").join("dfm-profiles.json"))
}

/// One profile from the store at `path`, by identifier or by name.
///
/// # Errors
///
/// Returns a sentence naming the store when the file cannot be read or holds
/// no entry with that identifier or name. An entry that exists but does not
/// validate is refused with its own reason.
pub fn find_in(path: &Path, key: &str) -> Result<Profile, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(no_profile(path, key));
        }
        Err(error) => {
            return Err(format!(
                "cannot read the profile store at {}: {error}",
                path.display()
            ));
        }
    };
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|error| {
        format!(
            "cannot read the profile store at {}: {error}",
            path.display()
        )
    })?;
    let profiles = value
        .get("profiles")
        .and_then(serde_json::Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    for entry in profiles {
        let Ok(profile) = serde_json::from_value::<Profile>(entry.clone()) else {
            continue;
        };
        if profile.id != key && profile.name != key {
            continue;
        }
        profile
            .validate()
            .map_err(|error| format!("profile `{key}` in {}: {error}", path.display()))?;
        return Ok(profile);
    }
    Err(no_profile(path, key))
}

/// The one profile whose identifier or name is `key`.
///
/// # Errors
///
/// Returns a sentence naming the store, or the missing config folder, when it
/// cannot resolve the key.
pub fn find(key: &str) -> Result<Profile, String> {
    let Some(path) = path() else {
        return Err(format!(
            "no profile `{key}`: the app's profile store could not be located; pass a JSON file with --profile"
        ));
    };
    find_in(&path, key)
}

fn no_profile(path: &Path, key: &str) -> String {
    format!(
        "no profile `{key}` in the profile store at {}; pass a store id or name, or a JSON file with --profile",
        path.display()
    )
}

#[cfg(not(windows))]
fn config_base() -> Option<PathBuf> {
    match std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
        Some(dir) if dir.is_absolute() => Some(dir),
        _ => std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")),
    }
}

#[cfg(windows)]
fn config_base() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
}
