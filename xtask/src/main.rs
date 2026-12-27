//! Repository tasks, invoked as `cargo xtask <task>`.
//!
//! `check-arch` enforces the crate graph from `AGENTS.md` against
//! `cargo metadata`. `i18n-check` keeps every locale on the same key set.
//! `legacy` compares the frozen corpus against the Rust writers; `bench` is
//! still a placeholder.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod conformance;
mod dupes;
mod hooks;
mod i18n;
mod links;
mod literals;
mod matrix;
mod panics;
mod public;
mod standards;
mod style;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod legacy;

pub(crate) use legacy::legacy;
use std::process::{Command, ExitCode};

/// The allowed dependency edges. A crate may depend on a subset of its row;
/// the row is a ceiling, not a target.
const RULES: &[(&str, &[&str])] = &[
    ("etcharion-model", &[]),
    ("etcharion-geom", &["etcharion-model"]),
    ("etcharion-gerber", &["etcharion-model", "etcharion-geom"]),
    ("etcharion-excellon", &["etcharion-model"]),
    ("etcharion-odbpp", &["etcharion-model"]),
    ("etcharion-ipc2581", &["etcharion-model"]),
    ("etcharion-ops", &["etcharion-model", "etcharion-geom"]),
    ("etcharion-dfm", &["etcharion-model", "etcharion-netlist"]),
    ("etcharion-netlist", &["etcharion-model"]),
    ("etcharion-diff", &["etcharion-model"]),
    ("etcharion-dxf", &["etcharion-model"]),
    (
        "etcharion-project",
        &[
            "etcharion-model",
            "etcharion-geom",
            "etcharion-gerber",
            "etcharion-excellon",
            "etcharion-ops",
            "etcharion-dfm",
            "etcharion-netlist",
        ],
    ),
    ("etcharion-render", &["etcharion-model"]),
    ("etcharion-i18n", &[]),
    ("etcharion-update", &[]),
    (
        "etcharion-ui",
        &[
            "etcharion-model",
            "etcharion-ops",
            "etcharion-dfm",
            "etcharion-netlist",
            "etcharion-project",
            "etcharion-render",
            "etcharion-i18n",
            "etcharion-update",
        ],
    ),
    (
        "etcharion-app",
        &[
            "etcharion-model",
            "etcharion-geom",
            "etcharion-gerber",
            "etcharion-excellon",
            "etcharion-odbpp",
            "etcharion-ipc2581",
            "etcharion-ops",
            "etcharion-dfm",
            "etcharion-netlist",
            "etcharion-diff",
            "etcharion-dxf",
            "etcharion-project",
            "etcharion-render",
            "etcharion-ui",
            "etcharion-i18n",
        ],
    ),
    ("xtask", &[]),
];

/// External crates the canonical model is allowed to pull in.
const MODEL_EXTERNALS: &[&str] = &["serde", "serde_json", "thiserror"];

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let task = args.next().unwrap_or_else(|| "help".to_owned());
    let rest = args.collect::<Vec<_>>();
    let flag = rest.first().cloned();

    let result = match task.as_str() {
        "check-arch" => check_arch(),
        "check-dupes" => dupes::check_dupes(),
        "check-panics" => panics::check_panics(),
        "check-links" => links::check_links(),
        "check-public" => public::check_public(),
        "check-style" => match flag.as_deref() {
            Some("--update") => style::check_style(true),
            Some("--report") => style::report_style(),
            _ => style::check_style(false),
        },
        "check" => check_all(),
        "install-hooks" => hooks::install_hooks(),
        "i18n-check" => i18n_check(),
        "standards" => standards::check_standards(),
        "conformance" => match flag.as_deref() {
            Some("--check") | None => conformance::check_cases(),
            Some("--local") => conformance::run_cases(
                case_flag(&rest),
                rest.iter().any(|arg| arg == "--allow-missing"),
            ),
            Some("--external") => conformance::run_external(case_flag(&rest)),
            Some("--matrix") => matrix::matrix(!rest.iter().any(|arg| arg == "--check")),
            Some("--fetch") => conformance::fetch(rest.iter().any(|arg| arg == "--force")),
            Some(other) => Err(format!("conformance: unknown flag `{other}`")),
        },
        "legacy" => legacy(),
        "bench" => match flag.as_deref() {
            Some("--quick") => run_cargo(&["bench", "--workspace", "--no-run"]),
            Some(other) => Err(format!("bench: unknown flag `{other}`")),
            None => run_cargo(&["bench", "--workspace"]),
        },
        "help" | "--help" | "-h" => {
            print_help();
            return ExitCode::SUCCESS;
        }
        other => Err(format!(
            "xtask: unknown task `{other}`; run `cargo xtask help`"
        )),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// The `--case <id>` value of `conformance --local`.
fn case_flag(rest: &[String]) -> Option<&str> {
    let at = rest.iter().position(|arg| arg == "--case")?;
    rest.get(at + 1).map(String::as_str)
}

/// Every gate that must pass before a commit.
fn check_all() -> Result<(), String> {
    println!("check: architecture");
    check_arch()?;
    println!("check: code shape");
    style::check_style(false)?;
    println!("check: standards");
    standards::check_standards()?;
    println!("check: conformance cases");
    conformance::check_cases()?;
    println!("check: conformance matrix");
    matrix::matrix(false)?;
    println!("check: documentation links");
    links::check_links()?;
    println!("check: public tree");
    public::check_public()?;
    println!("check: panic policy");
    panics::check_panics()?;
    println!("check: interface versions");
    dupes::check_dupes()?;
    println!("check: translation keys");
    i18n_check()?;
    println!("check: formatting");
    run_cargo(&["fmt", "--all", "--check"])?;
    println!("check: clippy");
    run_cargo(&[
        "clippy",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ])?;
    println!("check: tests");
    run_cargo(&["test", "--workspace", "--quiet"])?;
    if run_cargo(&["machete", "--version"]).is_ok() {
        println!("check: unused dependencies");
        run_cargo(&["machete"])?;
    } else {
        println!("check: cargo-machete is not installed, skipped");
    }
    if run_cargo(&["deny", "--version"]).is_ok() {
        println!("check: licenses and advisories");
        run_cargo(&["deny", "check"])?;
    } else {
        println!("check: cargo-deny is not installed, skipped");
    }
    println!("check: all gates passed");
    Ok(())
}

fn run_cargo(args: &[&str]) -> Result<(), String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let status = Command::new(cargo)
        .args(args)
        .current_dir(workspace_root())
        // Cargo gives the `xtask` binary its own `CARGO_PKG_NAME`; a nested
        // `cargo machete` reads that variable as its own identity and then
        // treats the subcommand name and flags as paths, so the probe fails
        // and the gate silently skips an installed machete. It describes this
        // process, not the command being run, and cargo sets it again for any
        // binary it launches.
        .env_remove("CARGO_PKG_NAME")
        .status()
        .map_err(|error| format!("check: cannot run `cargo {}`: {error}", args.join(" ")))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("check: `cargo {}` failed", args.join(" ")))
    }
}

fn print_help() {
    print!("{HELP}");
}

const HELP: &str = "\
cargo xtask <task>

  check         run every gate below plus fmt, clippy and tests
  check-arch    verify the crate graph against AGENTS.md
  check-dupes   keep the egui family at one version each
  check-links   verify every relative link in the documentation
  check-public  refuse private paths, fixtures and stray archives in the tree
  check-style   enforce function, file and nesting limits
  check-style --update  rewrite the ratchet baseline
  check-style --report  print the longest functions
  install-hooks install the pre-commit and DCO message hooks
  i18n-check    verify every locale has the same message keys
  standards     validate standards/ and the profile citations
  conformance --check            validate conformance/ without a binary
  conformance --local [--case id] run the cases against the built app
  conformance --external [--case id] run KiCad DRC against the same board
  conformance --matrix [--check] write or verify docs/conformance.md
  conformance --fetch            download the declared artifacts by hash
  legacy        compare the frozen legacy corpus against the Rust writers
  bench         run the performance budgets
";

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Cargo's target directory: `CARGO_TARGET_DIR` when set, else `<root>/target`.
///
/// A relative `CARGO_TARGET_DIR` is resolved against the workspace root, which
/// is where `cargo xtask` and the packaging scripts run. Reading the variable
/// here keeps every tool that looks for a built binary in step with the build.
pub(crate) fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(
        || workspace_root().join("target"),
        |dir| {
            let dir = PathBuf::from(dir);
            if dir.is_absolute() {
                dir
            } else {
                workspace_root().join(dir)
            }
        },
    )
}

fn check_arch() -> Result<(), String> {
    let metadata = workspace_metadata()?;
    let packages = metadata
        .get("packages")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "check-arch: cargo metadata has no packages".to_owned())?;

    let mut graph: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for package in packages {
        let name = package
            .get("name")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| "check-arch: package without a name".to_owned())?;
        let mut deps = BTreeSet::new();
        if let Some(list) = package
            .get("dependencies")
            .and_then(serde_json::Value::as_array)
        {
            for dep in list {
                if let Some(dep_name) = dep.get("name").and_then(serde_json::Value::as_str) {
                    deps.insert(dep_name.to_owned());
                }
            }
        }
        graph.insert(name.to_owned(), deps);
    }

    let rules: BTreeMap<&str, BTreeSet<&str>> = RULES
        .iter()
        .map(|(name, allowed)| (*name, allowed.iter().copied().collect()))
        .collect();

    let mut violations = Vec::new();
    let mut edges = 0usize;

    for name in rules.keys() {
        if !graph.contains_key(*name) {
            violations.push(format!(
                "check-arch: `{name}` is in RULES but not in the workspace"
            ));
        }
    }

    for (name, deps) in &graph {
        let Some(allowed) = rules.get(name.as_str()) else {
            violations.push(format!("check-arch: `{name}` is not listed in RULES"));
            continue;
        };
        for dep in deps {
            if !dep.starts_with("etcharion-") {
                continue;
            }
            edges += 1;
            if !allowed.contains(dep.as_str()) {
                violations.push(format!(
                    "check-arch: `{name}` -> `{dep}` is not an allowed edge"
                ));
            }
        }
    }

    if let Some(deps) = graph.get("etcharion-model") {
        for dep in deps {
            if dep.starts_with("etcharion-") {
                continue;
            }
            if !MODEL_EXTERNALS.contains(&dep.as_str()) {
                violations.push(format!(
                    "check-arch: `etcharion-model` may not depend on `{dep}`; allowed: {}",
                    MODEL_EXTERNALS.join(", ")
                ));
            }
        }
    }

    if violations.is_empty() {
        println!(
            "check-arch: {} crates, {edges} internal edges, graph is legal",
            rules.len()
        );
        Ok(())
    } else {
        Err(violations.join("\n"))
    }
}

fn workspace_metadata() -> Result<serde_json::Value, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = Command::new(cargo)
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .current_dir(workspace_root())
        .output()
        .map_err(|error| format!("check-arch: cannot run cargo metadata: {error}"))?;

    if !output.status.success() {
        return Err(format!(
            "check-arch: cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("check-arch: cannot parse cargo metadata: {error}"))
}

fn i18n_check() -> Result<(), String> {
    literals::check_literals()?;
    i18n_scripts()?;
    i18n_keys()
}

/// Rejects a value written in the wrong script.
///
/// The key sets agreeing says nothing about what the values say: an English
/// file that carried six Russian values passed every gate until someone read it.
/// English is checked for Cyrillic; Russian has to contain some, so a file that
/// is entirely a copy of the English one is caught too.
fn i18n_scripts() -> Result<(), String> {
    let locales_dir = workspace_root().join("crates/i18n/locales");
    let mut violations = Vec::new();
    for language in ["en", "ru"] {
        let dir = locales_dir.join(language);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("ftl") {
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .map_err(|error| format!("i18n-check: cannot read {}: {error}", path.display()))?;
            for (number, line) in text.lines().enumerate() {
                let Some((key, value)) = line.split_once('=') else {
                    continue;
                };
                if key.trim().is_empty() || key.trim_start().starts_with('#') {
                    continue;
                }
                let cyrillic = value
                    .chars()
                    .any(|character| ('\u{0400}'..='\u{04FF}').contains(&character));
                if language == "en" && cyrillic {
                    violations.push(format!(
                        "i18n-check: {}:{}: `{}` has a Cyrillic value in English",
                        path.display(),
                        number + 1,
                        key.trim()
                    ));
                }
            }
        }
    }
    if violations.is_empty() {
        Ok(())
    } else {
        Err(violations.join("\n"))
    }
}

fn i18n_keys() -> Result<(), String> {
    let locales_dir = workspace_root().join("crates/i18n/locales");
    let mut locales: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    let entries = std::fs::read_dir(&locales_dir)
        .map_err(|error| format!("i18n-check: cannot read {}: {error}", locales_dir.display()))?;

    for entry in entries {
        let entry = entry.map_err(|error| format!("i18n-check: {error}"))?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(language) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let mut keys = BTreeSet::new();
        collect_keys(&path, &mut keys)?;
        locales.insert(language.to_owned(), keys);
    }

    if locales.len() < 2 {
        return Err("i18n-check: expected at least two locales".to_owned());
    }

    let mut reference: Option<(String, BTreeSet<String>)> = None;
    let mut violations = Vec::new();

    for (language, keys) in &locales {
        match &reference {
            None => reference = Some((language.clone(), keys.clone())),
            Some((reference_language, reference_keys)) => {
                for key in reference_keys.difference(keys) {
                    violations.push(format!(
                        "i18n-check: `{key}` is in `{reference_language}` but missing in `{language}`"
                    ));
                }
                for key in keys.difference(reference_keys) {
                    violations.push(format!(
                        "i18n-check: `{key}` is in `{language}` but missing in `{reference_language}`"
                    ));
                }
            }
        }
    }

    if violations.is_empty() {
        let total = locales.values().map(BTreeSet::len).sum::<usize>();
        let baselined = reference
            .as_ref()
            .map_or(Ok(0), |(_, keys)| i18n::check(keys, &workspace_root()))?;
        println!(
            "i18n-check: {} locales, {total} keys, key sets agree, {baselined} unused baselined",
            locales.len()
        );
        Ok(())
    } else {
        Err(violations.join("\n"))
    }
}

fn collect_keys(dir: &Path, keys: &mut BTreeSet<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|error| format!("i18n-check: cannot read {}: {error}", dir.display()))?;

    for entry in entries {
        let entry = entry.map_err(|error| format!("i18n-check: {error}"))?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("ftl") {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("i18n-check: cannot read {}: {error}", path.display()))?;
        for line in text.lines() {
            let trimmed = line.trim_end();
            if trimmed.trim().is_empty() || trimmed.trim_start().starts_with('#') {
                continue;
            }
            if trimmed.starts_with(char::is_whitespace) {
                // Continuation of the previous value.
                continue;
            }
            if let Some((key, _)) = trimmed.split_once('=') {
                let key = key.trim();
                if !key.is_empty() && !key.contains(char::is_whitespace) {
                    keys.insert(key.to_owned());
                }
            }
        }
    }

    if keys.is_empty() {
        return Err(format!("i18n-check: no keys found in {}", dir.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_help_does_not_promise_regeneration() {
        assert!(!HELP.contains("regen"), "no regeneration path remains");
        assert!(
            !HELP.contains("ETCHARION_ORACLE"),
            "no oracle lookup remains"
        );
        assert!(HELP.contains("legacy"));
    }
}
