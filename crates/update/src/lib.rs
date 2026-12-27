//! The optional update checker and the tiny cache it leaves for the interface.
//!
//! The main application never opens a network connection. A separate
//! `etcharion-update-check` binary makes one request to the public GitHub
//! releases list through the system `curl` and writes a small JSON cache; the
//! interface only reads that cache and never executes anything it announces.
//! The cache, the version comparison and the fixed release URL live here so the
//! helper and the interface agree on one format.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod cache;
mod fetch;
mod version;

pub use cache::{
    CHECK_INTERVAL_SECS, CacheError, RELEASES_URL, UpdateCache, cache_path, is_due, now_unix,
    read_cache, write_cache,
};
pub use fetch::{API_URL, FetchError, fetch_latest, fetch_latest_with, parse_releases};
pub use version::{is_newer_version, normalize_version};
