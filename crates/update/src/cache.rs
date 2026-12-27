//! The small local cache the helper writes and the interface reads.
//!
//! The cache is deliberately plain JSON with three fields and no machine or
//! user identifiers. A missing, malformed or tampered cache is ignored: the
//! interface simply shows no update notice.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::version::{is_newer_version, normalize_version};

/// Minimum time between two helper checks, in seconds.
pub const CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;

/// The public page the update badge opens; no URL from the response is trusted
/// beyond this repository's release pages.
pub const RELEASES_URL: &str = "https://github.com/YumiShiroma/Etcharion/releases/latest";

/// Prefix every release link must start with.
const RELEASE_PREFIX: &str = "https://github.com/YumiShiroma/Etcharion/releases/";

/// The cache file name inside the platform cache folder.
pub(crate) const CACHE_FILE: &str = "update.json";

/// The largest cache file that will be read; anything bigger is refused.
const MAX_CACHE_BYTES: u64 = 4_096;

/// Errors while reading or writing the cache.
#[derive(Debug, Error)]
pub enum CacheError {
    /// The cache folder or file could not be written.
    #[error("cannot write {path}: {source}")]
    Io {
        /// The path that failed.
        path: String,
        /// The underlying operating-system error.
        source: std::io::Error,
    },
    /// A value in the cache failed validation.
    #[error("invalid update cache: {0}")]
    Invalid(&'static str),
    /// The cache could not be serialised.
    #[error("cannot encode the update cache: {0}")]
    Encode(String),
}

/// What the helper leaves behind for the interface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateCache {
    /// Unix second the helper finished its check.
    pub checked_at: u64,
    /// Highest published release version, without the leading `v`.
    pub latest_version: String,
    /// Release page for `latest_version`.
    pub release_url: String,
}

impl UpdateCache {
    /// Validates the fields that come from a file or a network response.
    ///
    /// # Errors
    ///
    /// Returns [`CacheError::Invalid`] when the version or URL is not in the
    /// accepted shape.
    pub fn validate(&self) -> Result<(), CacheError> {
        if normalize_version(&self.latest_version).as_deref() != Some(self.latest_version.as_str())
        {
            return Err(CacheError::Invalid("latest_version"));
        }
        if !allowed_release_url(&self.release_url) {
            return Err(CacheError::Invalid("release_url"));
        }
        Ok(())
    }

    /// Whether `latest_version` is newer than `current`.
    #[must_use]
    pub fn is_newer_than(&self, current: &str) -> bool {
        is_newer_version(&self.latest_version, current)
    }

    /// Whether another check is due at `now`.
    #[must_use]
    pub fn is_due(&self, now: u64) -> bool {
        is_due(self.checked_at, now)
    }

    /// The release page to open, falling back to the fixed latest release page.
    #[must_use]
    pub fn release_url(&self) -> &str {
        if allowed_release_url(&self.release_url) {
            &self.release_url
        } else {
            RELEASES_URL
        }
    }
}

/// Whether a check stamped `last` is due at `now`.
///
/// A clock moved behind the stamp is treated as due instead of blocking checks
/// until the clock catches up.
#[must_use]
pub fn is_due(last: u64, now: u64) -> bool {
    now < last || now - last >= CHECK_INTERVAL_SECS
}

/// The current Unix second, or zero when the clock is before the epoch.
#[must_use]
pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

/// The cache path for this platform.
///
/// `ETCHARION_UPDATE_CACHE` overrides the location for a portable install or a
/// test. On Unix the XDG cache directory is used only when it is absolute; on
/// Windows the local application-data folder is used, matching the startup log.
#[must_use]
pub fn cache_path() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("ETCHARION_UPDATE_CACHE")
        && !explicit.is_empty()
    {
        return Some(PathBuf::from(explicit));
    }
    cache_base().map(|base| base.join("etcharion").join(CACHE_FILE))
}

#[cfg(windows)]
fn cache_base() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .map(|home| home.join("AppData").join("Local"))
        })
}

#[cfg(not(windows))]
fn cache_base() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from)
        && xdg.is_absolute()
    {
        return Some(xdg);
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        return Some(home.join(".cache"));
    }
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .map(|home| home.join(".cache"))
}

/// Reads and validates the cache at `path`; any failure reads as no cache.
#[must_use]
pub fn read_cache(path: &Path) -> Option<UpdateCache> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_CACHE_BYTES {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    let cache: UpdateCache = serde_json::from_str(&text).ok()?;
    cache.validate().ok()?;
    Some(cache)
}

/// Writes `cache` atomically beside `path`.
///
/// # Errors
///
/// Returns [`CacheError::Invalid`] when the cache fails validation, or
/// [`CacheError::Io`] when the folder cannot be created, written or renamed.
pub fn write_cache(path: &Path, cache: &UpdateCache) -> Result<(), CacheError> {
    cache.validate()?;
    let Some(parent) = path.parent() else {
        return Err(CacheError::Invalid("parent"));
    };
    std::fs::create_dir_all(parent).map_err(|source| CacheError::Io {
        path: parent.display().to_string(),
        source,
    })?;
    let text = serde_json::to_string_pretty(cache)
        .map_err(|error| CacheError::Encode(error.to_string()))?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, text).map_err(|source| CacheError::Io {
        path: temporary.display().to_string(),
        source,
    })?;
    std::fs::rename(&temporary, path).map_err(|source| {
        let _ = std::fs::remove_file(&temporary);
        CacheError::Io {
            path: path.display().to_string(),
            source,
        }
    })
}

/// Whether `url` is one of this repository's release pages.
pub(crate) fn allowed_release_url(url: &str) -> bool {
    url.len() <= 512
        && url.starts_with(RELEASE_PREFIX)
        && !url.bytes().any(|byte| {
            byte <= b' ' || byte == b'"' || byte == b'<' || byte == b'>' || byte == b'\\'
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> UpdateCache {
        UpdateCache {
            checked_at: 1_000,
            latest_version: "0.1.2-0101".to_owned(),
            release_url: "https://github.com/YumiShiroma/Etcharion/releases/tag/v0.1.2-0101"
                .to_owned(),
        }
    }

    #[test]
    fn a_cache_round_trips_and_refuses_a_foreign_url() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache").join("update.json");
        let cache = sample();
        write_cache(&path, &cache).unwrap();
        assert_eq!(read_cache(&path), Some(cache));

        let mut bad = sample();
        bad.release_url = "https://example.com/releases/latest".to_owned();
        assert!(bad.validate().is_err());
        assert_eq!(bad.release_url(), RELEASES_URL);
        write_cache(&path, &bad).unwrap_err();

        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(read_cache(&path), None);
    }

    #[test]
    fn the_check_interval_is_one_day_and_a_clock_rollback_is_due() {
        assert!(!is_due(1_000, 1_000 + CHECK_INTERVAL_SECS - 1));
        assert!(is_due(1_000, 1_000 + CHECK_INTERVAL_SECS));
        assert!(is_due(2_000, 1_000));
    }
}
