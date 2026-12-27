//! One fixed GitHub releases request through the system `curl`.
//!
//! The helper carries no TLS implementation of its own: the operating system's
//! `curl` performs the HTTPS request, with a hard timeout and a response-size
//! cap, while this module only validates and parses the public release list.

use std::ffi::OsStr;
use std::process::Command;

use thiserror::Error;

use crate::cache::{RELEASES_URL, UpdateCache, allowed_release_url, now_unix};
use crate::version::{is_newer_version, normalize_version};

/// The fixed releases list endpoint. No user, machine or board data is added
/// to the URL or to the request headers.
pub const API_URL: &str = "https://api.github.com/repos/YumiShiroma/Etcharion/releases?per_page=20";
/// The constant User-Agent header GitHub requires.
pub(crate) const USER_AGENT: &str = "Etcharion-update-check";
/// Largest response body accepted from `curl`, in bytes.
const MAX_RESPONSE_BYTES: usize = 256 * 1024;

/// A failure while fetching or parsing the release list.
#[derive(Debug, Error)]
pub enum FetchError {
    /// The system `curl` could not be started.
    #[error("cannot run `curl`: {0}")]
    Spawn(String),
    /// `curl` could not complete the request.
    #[error("`curl` failed: {0}")]
    Curl(String),
    /// The response was not a usable release list.
    #[error("the release list is invalid")]
    Invalid,
    /// The response carried no release version this build understands.
    #[error("no published release was found")]
    NoRelease,
    /// The local cache could not be written.
    #[error("{0}")]
    Cache(#[from] crate::cache::CacheError),
}

/// Fetches the newest published release with the system `curl`.
///
/// # Errors
///
/// Returns [`FetchError`] when `curl` is unavailable or fails, when the response
/// is malformed, or when no release carries a version this build understands.
pub fn fetch_latest() -> Result<UpdateCache, FetchError> {
    let curl = std::env::var_os("ETCHARION_CURL").unwrap_or_else(|| "curl".into());
    fetch_latest_with(&curl, API_URL)
}

/// Fetches one releases list with an explicit program and URL, for tests.
///
/// # Errors
///
/// Returns [`FetchError`] for a failed command, an oversized or malformed
/// response, or a response without a valid release.
pub fn fetch_latest_with(program: &OsStr, url: &str) -> Result<UpdateCache, FetchError> {
    let output = Command::new(program)
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--connect-timeout",
            "4",
            "--max-time",
            "8",
            "--proto",
            "=https",
            "--tlsv1.2",
            "--max-filesize",
            "262144",
            "--user-agent",
            USER_AGENT,
            "--header",
            "Accept: application/vnd.github+json",
            "--header",
            "X-GitHub-Api-Version: 2022-11-28",
            url,
        ])
        .output()
        .map_err(|error| FetchError::Spawn(error.to_string()))?;
    if !output.status.success() {
        return Err(FetchError::Curl(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    if output.stdout.len() > MAX_RESPONSE_BYTES {
        return Err(FetchError::Invalid);
    }
    let body = String::from_utf8_lossy(&output.stdout);
    parse_releases(&body, now_unix()).ok_or(FetchError::NoRelease)
}

/// Parses the GitHub releases array and returns the newest valid release.
///
/// Drafts are ignored; prereleases are included because the project's
/// date-stamped releases are published from the same list. A release URL outside
/// this repository's release pages falls back to the fixed latest page.
#[must_use]
pub fn parse_releases(body: &str, now: u64) -> Option<UpdateCache> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let releases = value.as_array()?;
    let mut best: Option<(String, String)> = None;
    for item in releases {
        if item.get("draft").and_then(serde_json::Value::as_bool) == Some(true) {
            continue;
        }
        let Some(tag) = item.get("tag_name").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let Some(version) = normalize_version(tag) else {
            continue;
        };
        let response_url = item
            .get("html_url")
            .and_then(serde_json::Value::as_str)
            .filter(|url| allowed_release_url(url))
            .unwrap_or(RELEASES_URL)
            .to_owned();
        let newer = best
            .as_ref()
            .is_none_or(|(current, _)| is_newer_version(&version, current));
        if newer {
            best = Some((version, response_url));
        }
    }
    let (latest_version, release_url) = best?;
    Some(UpdateCache {
        checked_at: now,
        latest_version,
        release_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[
        {"tag_name":"v0.1.1-2512","draft":false,"html_url":"https://github.com/YumiShiroma/Etcharion/releases/tag/v0.1.1-2512"},
        {"tag_name":"v0.1.2-0101","draft":false,"html_url":"https://github.com/YumiShiroma/Etcharion/releases/tag/v0.1.2-0101"},
        {"tag_name":"v9.9.9-0101","draft":true,"html_url":"https://github.com/YumiShiroma/Etcharion/releases/tag/v9.9.9-0101"}
    ]"#;

    #[test]
    fn the_newest_published_release_wins_and_drafts_are_ignored() {
        let cache = parse_releases(SAMPLE, 42).expect("a release");
        assert_eq!(cache.checked_at, 42);
        assert_eq!(cache.latest_version, "0.1.2-0101");
        assert!(cache.release_url.ends_with("/tag/v0.1.2-0101"));
    }

    #[test]
    fn a_foreign_release_url_falls_back_to_the_fixed_page() {
        let body = r#"[{"tag_name":"v0.2.0","draft":false,"html_url":"https://evil.example/x"}]"#;
        let cache = parse_releases(body, 1).expect("a release");
        assert_eq!(cache.release_url, RELEASES_URL);
    }

    #[test]
    fn malformed_or_empty_responses_are_refused() {
        assert!(parse_releases("not json", 1).is_none());
        assert!(parse_releases("{}", 1).is_none());
        assert!(parse_releases("[]", 1).is_none());
        assert!(parse_releases(r#"[{"tag_name":"latest"}]"#, 1).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn the_helper_command_reads_json_from_the_configured_program() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("fake-curl");
        std::fs::write(&script, format!("#!/bin/sh\ncat <<'EOF'\n{SAMPLE}\nEOF\n")).unwrap();
        let mut permissions = std::fs::metadata(&script).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&script, permissions).unwrap();
        let cache = fetch_latest_with(script.as_os_str(), "https://example.invalid")
            .expect("the fixture prints a release list");
        assert_eq!(cache.latest_version, "0.1.2-0101");
    }
}
