//! Repository tasks, invoked as `cargo xtask <task>`.
//!
//! `check-arch` enforces the crate graph from `AGENTS.md` against
//! `cargo metadata`. `i18n-check` keeps every locale on the same key set.
//! `parity` and `bench` are placeholders until the parity corpus exists.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The allowed dependency edges. A crate may depend on a subset of its row;
/// the row is a ceiling, not a target.
const RULES: &[(&str, &[&str])] = &[
    ("etcharion-model", &[]),
    ("etcharion-geom", &["etcharion-model"]),
    ("etcharion-gerber", &["etcharion-model", "etcharion-geom"]),
    ("etcharion-excellon", &["etcharion-model", "etcharion-geom"]),
    ("etcharion-odbpp", &["etcharion-model", "etcharion-geom"]),
    ("etcharion-ipc2581", &["etcharion-model", "etcharion-geom"]),
    ("etcharion-columnar", &["etcharion-model"]),
    (
        "etcharion-ops",
        &[
            "etcharion-model",
            "etcharion-geom",
            "etcharion-columnar",
            "etcharion-gerber",
            "etcharion-excellon",
            "etcharion-odbpp",
            "etcharion-ipc2581",
        ],
    ),
    (
        "etcharion-dfm",
        &[
            "etcharion-model",
            "etcharion-geom",
            "etcharion-columnar",
            "etcharion-ops",
        ],
    ),
    (
        "etcharion-netlist",
        &[
            "etcharion-model",
            "etcharion-geom",
            "etcharion-columnar",
            "etcharion-ops",
        ],
    ),
    (
        "etcharion-diff",
        &[
            "etcharion-model",
            "etcharion-geom",
            "etcharion-columnar",
            "etcharion-ops",
        ],
    ),
    (
        "etcharion-project",
        &[
            "etcharion-model",
            "etcharion-geom",
            "etcharion-columnar",
            "etcharion-gerber",
            "etcharion-excellon",
            "etcharion-odbpp",
            "etcharion-ipc2581",
            "etcharion-ops",
            "etcharion-dfm",
            "etcharion-netlist",
            "etcharion-diff",
        ],
    ),
    (
        "etcharion-render",
        &["etcharion-model", "etcharion-geom", "etcharion-columnar"],
    ),
    ("etcharion-i18n", &[]),
    (
        "etcharion-ui",
        &[
            "etcharion-model",
            "etcharion-geom",
            "etcharion-columnar",
            "etcharion-ops",
            "etcharion-dfm",
            "etcharion-netlist",
            "etcharion-diff",
            "etcharion-project",
            "etcharion-render",
            "etcharion-i18n",
        ],
    ),
    (
        "etcharion-cli",
        &[
            "etcharion-model",
            "etcharion-geom",
            "etcharion-columnar",
            "etcharion-ops",
            "etcharion-dfm",
            "etcharion-netlist",
            "etcharion-diff",
            "etcharion-project",
        ],
    ),
    (
        "etcharion-app",
        &[
            "etcharion-model",
            "etcharion-geom",
            "etcharion-columnar",
            "etcharion-gerber",
            "etcharion-excellon",
            "etcharion-odbpp",
            "etcharion-ipc2581",
            "etcharion-ops",
            "etcharion-dfm",
            "etcharion-netlist",
            "etcharion-diff",
            "etcharion-project",
            "etcharion-render",
            "etcharion-ui",
            "etcharion-cli",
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

    let result = match task.as_str() {
        "check-arch" => check_arch(),
        "i18n-check" => i18n_check(),
        "parity" | "bench" => Err(format!(
            "xtask: `{task}` is not wired up yet; it lands with the parity corpus at 0.0.3"
        )),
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

fn print_help() {
    println!("cargo xtask <task>");
    println!();
    println!("  check-arch    verify the crate graph against AGENTS.md");
    println!("  i18n-check    verify every locale has the same message keys");
    println!("  parity        regenerate and compare the parity corpus (0.0.3)");
    println!("  bench         run the performance budgets (0.0.3)");
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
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
        println!(
            "i18n-check: {} locales, {total} keys, key sets agree",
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
