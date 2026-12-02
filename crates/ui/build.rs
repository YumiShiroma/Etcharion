//! The build channel, fixed while the crate is compiled.
//!
//! The version rule in `AGENTS.md` says the workspace version stays `0.0.1`
//! until the owner names a release. That is the same fact as "this is a
//! development build", so the interface crate reads it once and publishes it as
//! `ETCHARION_CHANNEL`: developer-only surfaces (the camera HUD and its Help
//! entry) are compiled into a day's build and stay out of a release, whatever
//! the environment says at run time.

use std::path::{Path, PathBuf};

fn main() {
    let root = workspace_root();
    println!(
        "cargo:rerun-if-changed={}",
        root.join("Cargo.toml").display()
    );
    let channel = if version(&root) == "0.0.1" {
        "dev"
    } else {
        "release"
    };
    println!("cargo:rustc-env=ETCHARION_CHANNEL={channel}");
}

/// The workspace root, two levels above the interface crate.
fn workspace_root() -> PathBuf {
    // Cargo always sets this; a build script without it still has to run.
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_owned());
    Path::new(&manifest).join("../..")
}

/// The `[workspace.package] version`, or the placeholder when it cannot be read.
fn version(root: &Path) -> String {
    let Ok(text) = std::fs::read_to_string(root.join("Cargo.toml")) else {
        return "0.0.1".to_owned();
    };
    let mut in_package = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[workspace.package]";
            continue;
        }
        if in_package && let Some(value) = line.strip_prefix("version =") {
            return value.trim().trim_matches('"').to_owned();
        }
    }
    "0.0.1".to_owned()
}
