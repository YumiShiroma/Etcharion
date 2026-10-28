//! Duplicate versions of the interface stack.
//!
//! `cargo tree --duplicates` only prints; it exits 0 whether or not it finds
//! anything, so the CI step that ran it enforced nothing. The old rule said
//! "all egui crates are strictly one version" and was decorative.
//!
//! This task keeps the rule narrow on purpose. The whole graph has unavoidable
//! duplicates pulled in by `winit` and `accesskit` (`syn 2`/`syn 3`,
//! `thiserror 1`/`2`, two `calloop`), and failing on those would block upgrades
//! we do not control. The egui family is different: it is the interface, we
//! choose its version, and two copies would mean two incompatible widget trees.

use std::collections::BTreeMap;
use std::process::Command;

/// Crates that must agree on one version.
const FAMILY: [&str; 9] = [
    "egui",
    "eframe",
    "epaint",
    "ecolor",
    "emath",
    "egui-wgpu",
    "egui-winit",
    "egui_extras",
    "egui_kittest",
];

/// Runs `cargo xtask check-dupes`.
pub(crate) fn check_dupes() -> Result<(), String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = Command::new(cargo)
        .args(["tree", "--duplicates", "--workspace"])
        .current_dir(super::workspace_root())
        .output()
        .map_err(|error| format!("check-dupes: cannot run cargo tree: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "check-dupes: cargo tree failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let duplicates = family_duplicates(&text);
    if duplicates.is_empty() {
        println!("check-dupes: the egui family is at one version each");
        Ok(())
    } else {
        Err(duplicates
            .into_iter()
            .map(|line| {
                format!(
                    "check-dupes: {line} appears more than once; pin the family to a single version"
                )
            })
            .collect::<Vec<_>>()
            .join("\n"))
    }
}

/// Finds family crates with more than one version in `cargo tree` output.
fn family_duplicates(text: &str) -> Vec<String> {
    let mut versions: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for line in text.lines() {
        // Package headers start at column zero; tree entries are indented.
        if line.starts_with(' ') || line.starts_with('│') || line.starts_with('├') {
            continue;
        }
        let Some((name, version)) = line.split_once(" v") else {
            continue;
        };
        if FAMILY.contains(&name) {
            let version = version.split_whitespace().next().unwrap_or_default();
            let entry = versions.entry(name).or_default();
            if !entry.contains(&version) {
                entry.push(version);
            }
        }
    }
    versions
        .into_iter()
        .filter(|(_, found)| found.len() > 1)
        .map(|(name, found)| format!("{name} ({})", found.join(", ")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_version_per_crate_is_quiet() {
        let text = "egui v0.36.2\n└── eframe v0.36.2\ncalloop v0.13.0\ncalloop v0.14.5\n";
        assert!(family_duplicates(text).is_empty());
    }

    #[test]
    fn two_egui_versions_are_reported() {
        let text = "egui v0.36.2\n├── eframe v0.36.2\negui v0.37.0\n";
        assert_eq!(family_duplicates(text), vec!["egui (0.36.2, 0.37.0)"]);
    }

    #[test]
    fn unrelated_duplicates_are_ignored() {
        let text = "syn v2.0.119\nsyn v3.0.9\nthiserror v1.0.69\nthiserror v2.0.21\n";
        assert!(family_duplicates(text).is_empty());
    }
}
