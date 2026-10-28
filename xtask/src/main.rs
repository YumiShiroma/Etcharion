//! Repository tasks, invoked as `cargo xtask <task>`.
//!
//! `check-arch` enforces the crate graph from `AGENTS.md` against
//! `cargo metadata`. `i18n-check` keeps every locale on the same key set.
//! `parity` compares the committed corpus against the Rust writers; `bench` is
//! still a placeholder.

mod dupes;
mod hooks;
mod literals;
mod style;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The allowed dependency edges. A crate may depend on a subset of its row;
/// the row is a ceiling, not a target.
const RULES: &[(&str, &[&str])] = &[
    ("etcharion-model", &[]),
    ("etcharion-geom", &["etcharion-model"]),
    ("etcharion-gerber", &["etcharion-model"]),
    ("etcharion-excellon", &["etcharion-model"]),
    ("etcharion-odbpp", &["etcharion-model"]),
    ("etcharion-ipc2581", &["etcharion-model"]),
    ("etcharion-ops", &["etcharion-model", "etcharion-geom"]),
    ("etcharion-dfm", &["etcharion-model"]),
    ("etcharion-netlist", &["etcharion-model"]),
    ("etcharion-diff", &["etcharion-model"]),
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
    let flag = args.next();

    let result = match task.as_str() {
        "check-arch" => check_arch(),
        "check-dupes" => dupes::check_dupes(),
        "check-style" => match flag.as_deref() {
            Some("--update") => style::check_style(true),
            Some("--report") => style::report_style(),
            _ => style::check_style(false),
        },
        "check" => check_all(),
        "install-hooks" => hooks::install_hooks(),
        "i18n-check" => i18n_check(),
        "parity" => parity(flag.as_deref() == Some("--regen")),
        "bench" => Err("xtask: `bench` is not wired up yet".to_owned()),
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

/// Every gate that must pass before a commit.
fn check_all() -> Result<(), String> {
    println!("check: architecture");
    check_arch()?;
    println!("check: code shape");
    style::check_style(false)?;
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
        .status()
        .map_err(|error| format!("check: cannot run `cargo {}`: {error}", args.join(" ")))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("check: `cargo {}` failed", args.join(" ")))
    }
}

fn print_help() {
    println!("cargo xtask <task>");
    println!();
    println!("  check         run every gate below plus fmt, clippy and tests");
    println!("  check-arch    verify the crate graph against AGENTS.md");
    println!("  check-dupes   keep the egui family at one version each");
    println!("  check-style   enforce function, file and nesting limits");
    println!("  check-style --update  rewrite the ratchet baseline");
    println!("  check-style --report  print the longest functions");
    println!("  install-hooks install the pre-commit and DCO message hooks");
    println!("  i18n-check    verify every locale has the same message keys");
    println!("  parity        compare the parity corpus against the Rust writers");
    println!("  parity --regen  regenerate the corpus with the Python oracle");
    println!("  bench         run the performance budgets");
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Compares every fixture's exported files with the committed oracle output.
///
/// The corpus is flat by design: one directory per fixture with `input/` and
/// `export/`. Byte identity is the contract for Gerber and Excellon, so the
/// comparison is a byte comparison with the first difference reported.
fn parity(regen: bool) -> Result<(), String> {
    let root = workspace_root();
    let corpus = root.join("tests/parity");
    if !corpus.is_dir() {
        return Err(format!(
            "parity: no corpus at {}; create tests/parity/<name>/input",
            corpus.display()
        ));
    }

    let mut fixtures = Vec::new();
    for entry in std::fs::read_dir(&corpus).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        if entry.path().is_dir() {
            fixtures.push(entry.path());
        }
    }
    fixtures.sort();
    if fixtures.is_empty() {
        return Err("parity: the corpus is empty".to_owned());
    }

    if regen {
        return regenerate(&root, &fixtures);
    }

    let app = root.join("target/debug/etcharion-app");
    if !app.exists() {
        return Err("parity: build the app first: cargo build -p etcharion-app".to_owned());
    }

    let scratch = std::env::temp_dir().join("etcharion-parity");
    let mut files = 0;
    let mut failures = 0;

    for fixture in &fixtures {
        let name = fixture
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("fixture");
        let (compared, bad) = compare_fixture(&app, fixture, name, &scratch)?;
        files += compared;
        failures += bad;
    }

    let _ = std::fs::remove_dir_all(&scratch);
    if failures > 0 {
        Err(format!("parity: {failures} file(s) differ"))
    } else {
        println!(
            "parity: {} fixtures, {files} files byte-identical",
            fixtures.len()
        );
        Ok(())
    }
}

/// Exports one fixture and compares it with the corpus.
///
/// Returns `(files compared, failures)`. Report failures count too, but do not
/// stop the export comparison.
fn compare_fixture(
    app: &Path,
    fixture: &Path,
    name: &str,
    scratch: &Path,
) -> Result<(usize, usize), String> {
    let input = fixture.join("input");
    let expected = fixture.join("export");
    if !input.is_dir() || !expected.is_dir() {
        println!("{name}: skipped, needs input/ and export/");
        return Ok((0, 0));
    }

    let report_failures = compare_info_report(app, &input, fixture, name)?;
    let actual = scratch.join(name);
    let _ = std::fs::remove_dir_all(&actual);
    std::fs::create_dir_all(&actual).map_err(|error| error.to_string())?;

    let status = Command::new(app)
        .arg("export")
        .arg(&input)
        .arg("-o")
        .arg(&actual)
        .status()
        .map_err(|error| format!("parity: cannot run the app: {error}"))?;
    if !status.success() {
        println!("{name}: export failed");
        let _ = std::fs::remove_dir_all(&actual);
        return Ok((0, report_failures + 1));
    }

    let mut compared = 0;
    let mut bad = 0;
    let mut expected_files = std::fs::read_dir(&expected)
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    expected_files.sort();

    for file in expected_files {
        let Some(file_name) = file.file_name() else {
            continue;
        };
        let candidate = actual.join(file_name);
        compared += 1;
        match (std::fs::read(&file), std::fs::read(&candidate)) {
            (Ok(left), Ok(right)) if left == right => {}
            (Ok(left), Ok(right)) => {
                bad += 1;
                let at = left
                    .iter()
                    .zip(right.iter())
                    .position(|(a, b)| a != b)
                    .unwrap_or_else(|| left.len().min(right.len()));
                println!(
                    "{name}: {} differs at byte {at} ({} vs {} bytes)",
                    file_name.to_string_lossy(),
                    left.len(),
                    right.len()
                );
            }
            (Ok(_), Err(_)) => {
                bad += 1;
                println!("{name}: {} is missing", file_name.to_string_lossy());
            }
            (Err(error), _) => {
                bad += 1;
                println!("{name}: cannot read expected {}: {error}", file.display());
            }
        }
    }

    if bad == 0 {
        println!("{name}: {compared}/{compared} files byte-identical");
    }
    let _ = std::fs::remove_dir_all(&actual);
    Ok((compared, bad + report_failures))
}

/// Rewrites `export/` for every fixture using the Python oracle.
/// Runs `info --json` on both sides and returns the number of differences.
///
/// Returns zero when the fixture has no report slice.
fn compare_info_report(
    app: &Path,
    input: &Path,
    fixture: &Path,
    name: &str,
) -> Result<usize, String> {
    let expected_path = fixture.join("report/info.json");
    if !expected_path.is_file() {
        return Ok(0);
    }
    let expected: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(&expected_path).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("parity: {}: {error}", expected_path.display()))?;

    let output = Command::new(app)
        .arg("info")
        .arg(input)
        .arg("--json")
        .output()
        .map_err(|error| format!("parity: cannot run info: {error}"))?;
    if !output.status.success() {
        println!("{name}: info report failed");
        return Ok(1);
    }
    let actual: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("parity: {name}: info is not JSON: {error}"))?;
    // The committed file is already a projection.
    let differences = compare_facts(&expected, &project_info(&actual));
    if differences.is_empty() {
        println!("{name}: info report matches");
        Ok(0)
    } else {
        for difference in &differences {
            println!("{name}: info report: {difference}");
        }
        Ok(differences.len())
    }
}

/// The facts compared between the two implementations.
///
/// The two JSON documents are shaped differently on purpose — this port has its
/// own report schema — so the comparison is a projection: counts, bounds and the
/// per-layer object counts. Field names, source paths and layer naming are not
/// compared.
fn project_info(value: &serde_json::Value) -> serde_json::Value {
    let mut layer_objects = value["layers"]
        .as_array()
        .map(|layers| {
            layers
                .iter()
                .filter(|layer| layer["kind"].as_str() != Some("drill"))
                .map(|layer| layer["objects"].as_u64().unwrap_or(0))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    layer_objects.sort_unstable();
    let bbox = value["bbox_mm"]
        .as_array()
        .map(|values| {
            values
                .iter()
                .map(|value| {
                    let number = value.as_f64().unwrap_or(f64::NAN);
                    (number * 1_000.0).round() / 1_000.0
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    serde_json::json!({
        "title": value["title"],
        "layer_count": value["layer_count"],
        "object_count": value["object_count"],
        "drill_count": value["drill_count"],
        "bbox_mm": bbox,
        "layer_objects": layer_objects,
    })
}

/// Compares two JSON values, allowing a thousandth of a millimetre on numbers.
fn compare_facts(expected: &serde_json::Value, actual: &serde_json::Value) -> Vec<String> {
    let mut differences = Vec::new();
    compare_at("", expected, actual, &mut differences);
    differences
}

fn join_path(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}

fn compare_at(
    path: &str,
    expected: &serde_json::Value,
    actual: &serde_json::Value,
    differences: &mut Vec<String>,
) {
    match (expected, actual) {
        (serde_json::Value::Number(left), serde_json::Value::Number(right)) => {
            let left = left.as_f64().unwrap_or(f64::NAN);
            let right = right.as_f64().unwrap_or(f64::NAN);
            if (left - right).abs() > 0.001 {
                differences.push(format!("{path}: expected {left}, got {right}"));
            }
        }
        (serde_json::Value::Array(left), serde_json::Value::Array(right)) => {
            if left.len() != right.len() {
                differences.push(format!(
                    "{path}: expected {} items, got {}",
                    left.len(),
                    right.len()
                ));
                return;
            }
            for (index, (left, right)) in left.iter().zip(right).enumerate() {
                compare_at(&format!("{path}[{index}]"), left, right, differences);
            }
        }
        (serde_json::Value::Object(left), serde_json::Value::Object(right)) => {
            for (key, value) in left {
                match right.get(key) {
                    Some(other) => {
                        compare_at(&join_path(path, key), value, other, differences);
                    }
                    None => differences.push(format!("{}: missing", join_path(path, key))),
                }
            }
            for key in right.keys() {
                if !left.contains_key(key) {
                    differences.push(format!("{}: unexpected", join_path(path, key)));
                }
            }
        }
        (left, right) if left == right => {}
        (left, right) => differences.push(format!("{path}: expected {left}, got {right}")),
    }
}

fn regenerate(root: &Path, fixtures: &[PathBuf]) -> Result<(), String> {
    let oracle = std::env::var("ETCHARION_ORACLE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            root.parent().map_or_else(
                || PathBuf::from("../openCAM"),
                |parent| parent.join("openCAM"),
            )
        });
    if !oracle.is_dir() {
        return Err(format!(
            "parity: oracle not found at {}; set ETCHARION_ORACLE",
            oracle.display()
        ));
    }
    let venv = oracle.join(".venv/bin/python");
    let python = if venv.exists() {
        venv
    } else {
        PathBuf::from("python3")
    };

    for fixture in fixtures {
        let input = fixture.join("input");
        let export = fixture.join("export");
        if !input.is_dir() {
            continue;
        }
        let _ = std::fs::remove_dir_all(&export);
        std::fs::create_dir_all(&export).map_err(|error| error.to_string())?;
        let status = Command::new(&python)
            .current_dir(&oracle)
            .args(["-m", "etcharion.cli.main", "export-fab"])
            .arg(&input)
            .arg("-o")
            .arg(&export)
            .status()
            .map_err(|error| format!("parity: cannot run the oracle: {error}"))?;
        if !status.success() {
            return Err(format!("parity: the oracle failed on {}", input.display()));
        }
        let input = fixture.join("input");
        let report = fixture.join("report");
        std::fs::create_dir_all(&report).map_err(|error| error.to_string())?;
        let output = Command::new(&python)
            .current_dir(&oracle)
            .args(["-m", "etcharion.cli.main", "info"])
            .arg(&input)
            .arg("--json")
            .output()
            .map_err(|error| format!("parity: cannot run the oracle: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "parity: the oracle info failed on {}",
                input.display()
            ));
        }
        let value: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|error| format!("parity: oracle info is not JSON: {error}"))?;
        let text = serde_json::to_string_pretty(&project_info(&value))
            .map_err(|error| error.to_string())?;
        std::fs::write(report.join("info.json"), text + "\n").map_err(|error| error.to_string())?;
        println!("{}: regenerated", fixture.display());
    }
    Ok(())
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
    i18n_keys()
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_projection_keeps_counts_and_drops_identity() {
        let oracle = json!({
            "title": "input",
            "layer_count": 1,
            "object_count": 7,
            "drill_count": 3,
            "bbox_mm": [-0.5, -0.5, 38.0, 20.4],
            "layers": [
                {"kind": "copper", "objects": 7, "name": "simple", "source": "/abs/path"},
                {"kind": "drill", "objects": 3}
            ]
        });
        let projection = project_info(&oracle);
        assert_eq!(projection["layer_objects"], json!([7]));
        assert_eq!(projection["bbox_mm"], json!([-0.5, -0.5, 38.0, 20.4]));
        assert!(
            projection.get("layers").is_none(),
            "paths and names are dropped"
        );
    }

    #[test]
    fn a_thousandth_of_a_millimetre_is_tolerated() {
        let expected = json!({"bbox_mm": [-0.5, 20.4]});
        let close = json!({"bbox_mm": [-0.5004, 20.4005]});
        let off = json!({"bbox_mm": [-0.6, 20.4]});
        assert!(compare_facts(&expected, &close).is_empty());
        assert_eq!(compare_facts(&expected, &off).len(), 1);
    }

    #[test]
    fn a_missing_or_extra_key_is_reported() {
        let expected = json!({"layer_count": 1});
        let actual = json!({"object_count": 7});
        let differences = compare_facts(&expected, &actual);
        assert_eq!(differences.len(), 2);
        assert!(differences.iter().any(|line| line.contains("missing")));
        assert!(differences.iter().any(|line| line.contains("unexpected")));
    }
}
