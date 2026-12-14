//! Build identity for the About window.
//!
//! The short hash and the commit's date come from `git`, so the window can say
//! which source it was built from without embedding a timestamp that changes on
//! every rebuild. A source tree without git still builds: both values become
//! `unknown`, and the About window prints that.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let Some(root) = workspace_root() else {
        emit("unknown", "unknown", "unknown");
        return;
    };
    let log = root.join("docs/metrics-log.md");
    watch_git(&root);
    println!("cargo:rerun-if-changed={}", log.display());
    let commit =
        git(&root, &["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "unknown".to_owned());
    let built = git(&root, &["log", "-1", "--format=%cs"]).unwrap_or_else(|| "unknown".to_owned());
    let stage = stage(&log).unwrap_or_else(|| "unknown".to_owned());
    emit(&commit, &built, &stage);
}

/// Watches the files that move HEAD: the branch ref and a packed-refs file.
///
/// `.git/HEAD` keeps saying `ref: refs/heads/master` after a commit, so a
/// rebuild on the same branch never reran the script and the About window
/// showed the previous commit. The ref file changes on every commit. A
/// worktree or submodule puts its git directory elsewhere, and
/// `git rev-parse --git-path` resolves the real paths; without git the
/// workspace's `.git` is the best guess.
fn watch_git(root: &Path) {
    let head = git_path(root, "HEAD").unwrap_or_else(|| root.join(".git/HEAD"));
    println!("cargo:rerun-if-changed={}", head.display());
    if let Ok(text) = std::fs::read_to_string(&head)
        && let Some(reference) = text.trim().strip_prefix("ref:").map(str::trim)
        && let Some(path) = git_path(root, reference)
        && path.exists()
    {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let packed = git_path(root, "packed-refs").unwrap_or_else(|| root.join(".git/packed-refs"));
    if packed.exists() {
        println!("cargo:rerun-if-changed={}", packed.display());
    }
}

/// One path from git, absolute or resolved against the workspace root.
fn git_path(root: &Path, name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(git(root, &["rev-parse", "--git-path", name])?);
    Some(if path.is_absolute() {
        path
    } else {
        root.join(path)
    })
}

/// The repository root, two levels above the application crate.
fn workspace_root() -> Option<PathBuf> {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").ok()?;
    Some(Path::new(&manifest).join("../.."))
}

/// One `git` answer, trimmed, or `None` when git cannot give one.
fn git(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// The development stage the source carries: the last row of the log.
///
/// The product version stays `0.0.1`; the stage is the number the log counts,
/// and it is what tells one development build from another in About.
fn stage(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut last = None;
    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix("| 0.0.") else {
            continue;
        };
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if !digits.is_empty() {
            last = Some(format!("0.0.{digits}"));
        }
    }
    last
}

/// Publishes the identity to `env!` in the application crate.
///
/// The version reads as the release while the workspace version is above the
/// placeholder `0.0.1`, and as the development stage while it is not: a release
/// moves the package version, a development build leaves it alone.
fn emit(commit: &str, built: &str, stage: &str) {
    let package = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.1".to_owned());
    let version = if package != "0.0.1" {
        package
    } else if stage != "unknown" {
        stage.to_owned()
    } else {
        package
    };
    println!("cargo:rustc-env=ETCHARION_GIT={commit}");
    println!("cargo:rustc-env=ETCHARION_BUILT={built}");
    println!("cargo:rustc-env=ETCHARION_STAGE={stage}");
    println!("cargo:rustc-env=ETCHARION_VERSION={version}");
}
