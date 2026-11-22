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
        emit("unknown", "unknown");
        return;
    };
    println!(
        "cargo:rerun-if-changed={}",
        root.join(".git/HEAD").display()
    );
    let commit =
        git(&root, &["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "unknown".to_owned());
    let built = git(&root, &["log", "-1", "--format=%cs"]).unwrap_or_else(|| "unknown".to_owned());
    emit(&commit, &built);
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

/// Publishes both values to `env!` in the application crate.
fn emit(commit: &str, built: &str) {
    println!("cargo:rustc-env=ETCHARION_GIT={commit}");
    println!("cargo:rustc-env=ETCHARION_BUILT={built}");
}
