//! `check-public`: the tree carries no private path, fixture or stray blob.
//!
//! A public repository is not only the code its authors meant to publish. A
//! commit can carry a planning page, a mockup, a home directory in a test
//! string or a customer board beside a fixture, and neither the compiler nor
//! the link checker can see it. This gate reads the tracked file list, rejects
//! the path families that must stay private, scans text for absolute home and
//! scratch paths, and keeps tracked archives and oversized files to an explicit
//! allowlist.

use std::path::Path;
use std::process::Command;

use crate::workspace_root;

/// Tracked files above this size are refused: documentation is text.
const MAX_BYTES: u64 = 1_048_576;

/// Path prefixes or components that are never part of the public tree.
const FORBIDDEN_PATHS: &[&str] = &["docs/ops.md", "fixtures-private/", "planning/", "mockups/"];

/// A file name carrying this suffix is an internal note.
const FORBIDDEN_SUFFIX: &str = ".internal.md";

/// Archives that are allowed to stay tracked, all synthetic fuzz seeds.
const ARCHIVE_ALLOW: &[&str] = &["fuzz/seeds/odbpp/job.zip"];

/// Extensions that need a place on the allowlist.
const ARCHIVE_EXTENSIONS: &[&str] = &[".zip", ".pdf", ".7z", ".tar", ".tgz", ".gz"];

/// Files whose own text is the pattern list, not a leak.
const CONTENT_ALLOW: &[&str] = &["xtask/src/public.rs"];

/// Absolute paths that are synthetic in tests and safe to quote.
const SYNTHETIC_HOME: &[&str] = &["/home/ann", "/home/user", "/home/...", "/home/…", "/home/<"];

/// Runs the public-tree check over every tracked file.
pub(crate) fn check_public() -> Result<(), String> {
    let root = workspace_root();
    let files = tracked(&root)?;
    let mut problems = Vec::new();
    for relative in &files {
        if let Some(reason) = forbidden_path(relative) {
            problems.push(format!("check-public: `{relative}` is {reason}"));
            continue;
        }
        if let Some(reason) = forbidden_archive(relative) {
            problems.push(format!("check-public: `{relative}` is {reason}"));
        }
        let path = root.join(relative);
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if meta.len() > MAX_BYTES {
            problems.push(format!(
                "check-public: `{relative}` is {} bytes, above the {} byte limit",
                meta.len(),
                MAX_BYTES
            ));
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if CONTENT_ALLOW.contains(&relative.as_str()) {
            continue;
        }
        for (number, line) in text.lines().enumerate() {
            if let Some(found) = private_path(line) {
                problems.push(format!(
                    "check-public: {relative}:{} carries `{found}`",
                    number + 1
                ));
            }
        }
    }

    if !problems.is_empty() {
        for problem in &problems {
            eprintln!("{problem}");
        }
        return Err(format!("check-public: {} problem(s)", problems.len()));
    }
    println!(
        "check-public: {} tracked files, no private path or stray archive",
        files.len()
    );
    Ok(())
}

/// Every tracked path, relative to the workspace root.
fn tracked(root: &Path) -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .map_err(|error| format!("check-public: cannot run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "check-public: `git ls-files` failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
        .map(|entry| String::from_utf8_lossy(entry).into_owned())
        .collect())
}

/// Why a path may not be public, if it may not.
fn forbidden_path(relative: &str) -> Option<&'static str> {
    if FORBIDDEN_PATHS
        .iter()
        .any(|prefix| relative == *prefix || relative.starts_with(prefix))
        || relative.split('/').any(|part| {
            FORBIDDEN_PATHS
                .iter()
                .any(|prefix| prefix.ends_with('/') && format!("{part}/") == *prefix)
        })
        || relative.ends_with(FORBIDDEN_SUFFIX)
    {
        return Some("a private planning or mockup path");
    }
    None
}

/// Why an archive is not on the allowlist, if it is not.
fn forbidden_archive(relative: &str) -> Option<&'static str> {
    let lower = relative.to_ascii_lowercase();
    if ARCHIVE_EXTENSIONS
        .iter()
        .any(|extension| lower.ends_with(extension))
        && !ARCHIVE_ALLOW.contains(&relative)
    {
        return Some("an archive without an allowlist entry");
    }
    None
}

/// The first absolute private path on a line, if there is one.
fn private_path(line: &str) -> Option<&'static str> {
    if line.contains("/Users/") {
        return Some("/Users/");
    }
    let scratch = ["/tmp/", "opencode"].concat();
    if line.contains(&scratch) {
        return Some("a scratch path");
    }
    if line.contains("/home/") && !SYNTHETIC_HOME.iter().any(|home| line.contains(home)) {
        return Some("/home/");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_synthetic_test_home_is_allowed() {
        assert_eq!(private_path("let home = Path::new(\"/home/ann\");"), None);
        assert_eq!(private_path("`opened /home/.../board.pcb`"), None);
    }

    #[test]
    fn a_real_home_and_the_scratch_directory_are_refused() {
        let home = ["/home/", "alice", "/boards"].concat();
        assert_eq!(private_path(&home), Some("/home/"));
        let scratch = ["/tmp/", "opencode", "/log"].concat();
        assert_eq!(private_path(&scratch), Some("a scratch path"));
        assert_eq!(private_path("C:\\Users\\alice"), None);
    }

    #[test]
    fn private_path_families_are_refused_at_any_depth() {
        assert!(forbidden_path("docs/ops.md").is_some());
        assert!(forbidden_path("fixtures-private/board.gbr").is_some());
        assert!(forbidden_path("design/mockups/window.html").is_some());
        assert!(forbidden_path("notes/release.internal.md").is_some());
        assert!(forbidden_path("docs/roadmap.md").is_none());
        assert!(forbidden_path("design/logo/README.md").is_none());
    }

    #[test]
    fn only_the_fuzz_seed_archive_passes() {
        assert!(forbidden_archive("fuzz/seeds/odbpp/job.zip").is_none());
        assert!(forbidden_archive("docs/standard.pdf").is_some());
        assert!(forbidden_archive("crates/ui/tests/snapshots/mode.png").is_none());
    }
}
