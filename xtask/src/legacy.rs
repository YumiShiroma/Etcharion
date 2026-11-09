//! The legacy corpus: exports, `info` and `dfm` against the Python draft.
//!
//! This is a regression, not a source of truth; ADR 0007 explains why.
//!
//! The corpus is committed, so this runs on machines without Python. Only
//! `--regen` touches the oracle, and never inside its repository.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::workspace_root;

/// Compares every fixture's exported files with the committed oracle output.
///
/// The corpus is flat by design: one directory per fixture with `input/` and
/// `export/`. Byte identity is the contract for Gerber and Excellon, so the
/// comparison is a byte comparison with the first difference reported.
pub(crate) fn legacy(regen: bool) -> Result<(), String> {
    let root = workspace_root();
    let corpus = root.join("tests/legacy");
    if !corpus.is_dir() {
        return Err(format!(
            "legacy: no corpus at {}; create tests/legacy/<name>/input",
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
        return Err("legacy: the corpus is empty".to_owned());
    }

    if regen {
        return regenerate(&root, &fixtures);
    }

    let app = root.join("target/debug/etcharion-app");
    if !app.exists() {
        return Err("legacy: build the app first: cargo build -p etcharion-app".to_owned());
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
        Err(format!("legacy: {failures} file(s) differ"))
    } else {
        println!(
            "legacy: {} fixtures, {files} files byte-identical",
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

    let report_failures = compare_info_report(app, &input, fixture, name)?
        + compare_dfm_report(app, &input, fixture, name)?
        + compare_panel_reports(app, &input, fixture, name)?
        + compare_diff_reports(app, &input, fixture, name)?;
    let actual = scratch.join(name);
    let _ = std::fs::remove_dir_all(&actual);
    std::fs::create_dir_all(&actual).map_err(|error| error.to_string())?;

    let status = Command::new(app)
        .arg("export")
        .arg(&input)
        .arg("-o")
        .arg(&actual)
        .status()
        .map_err(|error| format!("legacy: cannot run the app: {error}"))?;
    if !status.success() {
        println!("{name}: export failed");
        let _ = std::fs::remove_dir_all(&actual);
        return Ok((0, report_failures + 1));
    }

    let mut compared = 0;
    let mut bad = 0;
    let mut by_shape = 0;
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
        match compare_file(app, &file, &candidate, name, file_name) {
            Verdict::Same => {}
            Verdict::SameShape => by_shape += 1,
            Verdict::Differs => bad += 1,
        }
    }

    if bad == 0 {
        if by_shape == 0 {
            println!("{name}: {compared}/{compared} files byte-identical");
        } else {
            println!(
                "{name}: {compared}/{compared} identical, {by_shape} by shape (arcs are written as arcs)"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&actual);
    Ok((compared, bad + report_failures))
}

/// Rewrites `export/` for every fixture using the Python oracle.
/// What happened to one exported file.
enum Verdict {
    /// The bytes are the same.
    Same,
    /// The bytes differ but the artwork does not.
    SameShape,
    /// The file is missing, unreadable or draws something else.
    Differs,
}

/// Compares one exported file with its expectation.
///
/// An arc is written as `G02`/`G03` here and as chords by the reference
/// (ADR 0011), so a file that draws one is compared by the shape it draws.
fn compare_file(
    app: &Path,
    expected: &Path,
    candidate: &Path,
    name: &str,
    file_name: &std::ffi::OsStr,
) -> Verdict {
    let (Ok(left), Ok(right)) = (std::fs::read(expected), std::fs::read(candidate)) else {
        match std::fs::read(candidate) {
            Ok(_) => println!("{name}: cannot read expected {}", expected.display()),
            Err(_) => println!("{name}: {} is missing", file_name.to_string_lossy()),
        }
        return Verdict::Differs;
    };
    if left == right {
        return Verdict::Same;
    }
    if has_arc(&left) || has_arc(&right) {
        match same_artwork(app, expected, candidate) {
            Ok(true) => return Verdict::SameShape,
            Ok(false) => {
                println!(
                    "{name}: {} draws another shape",
                    file_name.to_string_lossy()
                );
                return Verdict::Differs;
            }
            Err(message) => {
                println!("{name}: {message}");
                return Verdict::Differs;
            }
        }
    }
    let at = left
        .iter()
        .zip(right.iter())
        .position(|(first, second)| first != second)
        .unwrap_or_else(|| left.len().min(right.len()));
    println!(
        "{name}: {} differs at byte {at} ({} vs {} bytes)",
        file_name.to_string_lossy(),
        left.len(),
        right.len()
    );
    Verdict::Differs
}

/// Whether a Gerber file draws a circular interpolation.
fn has_arc(bytes: &[u8]) -> bool {
    bytes
        .windows(4)
        .any(|window| window == b"G02*" || window == b"G03*")
}

/// Asks the application whether two artwork files draw the same shape.
fn same_artwork(app: &Path, left: &Path, right: &Path) -> Result<bool, String> {
    let output = Command::new(app)
        .arg("compare-artwork")
        .arg(left)
        .arg(right)
        .output()
        .map_err(|error| format!("legacy: cannot run compare-artwork: {error}"))?;
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| "legacy: compare-artwork printed no verdict".to_owned())?;
    Ok(value["equal"].as_bool().unwrap_or(false))
}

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
    .map_err(|error| format!("legacy: {}: {error}", expected_path.display()))?;

    let output = Command::new(app)
        .arg("info")
        .arg(input)
        .arg("--json")
        .output()
        .map_err(|error| format!("legacy: cannot run info: {error}"))?;
    if !output.status.success() {
        println!("{name}: info report failed");
        return Ok(1);
    }
    let actual: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("legacy: {name}: info is not JSON: {error}"))?;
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

/// Runs `dfm --json` on both sides and returns the number of differences.
///
/// Like `info`, the two reports are shaped differently on purpose: this port
/// keeps one row per object where it has to point at the object, the reference
/// engine groups per layer. The projection is per rule — how many rows, the
/// worst measurement and the limit it broke — because that is the outcome a
/// shop acts on. Layer names and messages are this port's own and are not
/// compared.
fn compare_dfm_report(
    app: &Path,
    input: &Path,
    fixture: &Path,
    name: &str,
) -> Result<usize, String> {
    let expected_path = fixture.join("report/dfm.json");
    if !expected_path.is_file() {
        return Ok(0);
    }
    let expected: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(&expected_path).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("legacy: {}: {error}", expected_path.display()))?;

    let output = Command::new(app)
        .arg("dfm")
        .arg(input)
        .arg("--json")
        .output()
        .map_err(|error| format!("legacy: cannot run dfm: {error}"))?;
    // `dfm` exits 1 when it finds an error, which is a finding, not a failure:
    // the report on stdout is what is being compared.
    let actual: serde_json::Value = match serde_json::from_slice(&output.stdout) {
        Ok(value) => value,
        Err(error) => {
            println!("{name}: dfm report failed: {error}");
            return Ok(1);
        }
    };
    let mut actual = project_dfm(&actual);
    drop_unmeasured(&expected, &mut actual);
    let differences = compare_facts(&expected, &actual);
    if differences.is_empty() {
        println!("{name}: dfm report matches");
        Ok(0)
    } else {
        for difference in &differences {
            println!("{name}: dfm report: {difference}");
        }
        Ok(differences.len())
    }
}

/// The revision cases a fixture carries: `report/diff-self.json` compares the
/// fixture with itself and `report/diff-<fixture>.json` with another fixture.
///
/// A diff needs two boards, and the corpus has one directory per board, so the
/// file names the other side instead of duplicating the input.
fn compare_diff_reports(
    app: &Path,
    input: &Path,
    fixture: &Path,
    name: &str,
) -> Result<usize, String> {
    let mut differences = 0;
    for (file, other_input) in diff_cases(fixture) {
        let expected_path = fixture.join("report").join(&file);
        let expected: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(&expected_path).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("legacy: {}: {error}", expected_path.display()))?;
        let output = Command::new(app)
            .arg("diff")
            .arg(input)
            .arg(&other_input)
            .arg("--json")
            .output()
            .map_err(|error| format!("legacy: cannot run diff: {error}"))?;
        let actual: serde_json::Value = match serde_json::from_slice(&output.stdout) {
            Ok(value) => value,
            Err(_) => {
                println!("{name}: diff report {file} was not written");
                differences += 1;
                continue;
            }
        };
        let found = compare_facts(&expected, &project_diff(&actual));
        if found.is_empty() {
            println!("{name}: diff report {file} matches");
        } else {
            for difference in &found {
                println!("{name}: diff report {file}: {difference}");
            }
            differences += found.len();
        }
    }
    Ok(differences)
}

/// The diff cases in a fixture's `report` folder, with the board each compares
/// against.
fn diff_cases(fixture: &Path) -> Vec<(String, std::path::PathBuf)> {
    let Ok(entries) = std::fs::read_dir(fixture.join("report")) else {
        return Vec::new();
    };
    let mut cases = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let file = entry.file_name().to_string_lossy().into_owned();
            let other = file.strip_prefix("diff-")?.strip_suffix(".json")?;
            let input = if other == "self" {
                fixture.join("input")
            } else {
                fixture.parent()?.join(other).join("input")
            };
            input.is_dir().then_some((file, input))
        })
        .collect::<Vec<_>>();
    cases.sort();
    cases
}

/// The revision facts both implementations must agree on.
///
/// Layer names are not among them: this port keeps the file name, the reference
/// keeps the stem without its extension, and a label is not a fact about the
/// copper. A layer that exists on both sides but changed is left out as well:
/// the two engines describe that case with different detail, so the projection
/// compares whole layers appearing and disappearing.
pub(crate) fn project_diff(value: &serde_json::Value) -> serde_json::Value {
    let mut rows = Vec::new();
    if let Some(layers) = value["layers"].as_array() {
        for layer in layers {
            if layer["kind"].as_str() == Some("drill") {
                continue;
            }
            let before = layer["before"].as_u64().unwrap_or(0);
            let after = layer["after"].as_u64().unwrap_or(0);
            let change = match (before, after) {
                (0, after) if after > 0 => "added",
                (before, 0) if before > 0 => "removed",
                _ => continue,
            };
            rows.push(serde_json::json!({"change": change, "objects": if change == "removed" { before } else { after }}));
        }
    } else if let Some(entries) = value["entries"].as_array() {
        for entry in entries {
            if entry["category"].as_str() != Some("layer") {
                continue;
            }
            let Some(change) = entry["change"].as_str() else {
                continue;
            };
            if change != "added" && change != "removed" {
                continue;
            }
            // The reference states the count inside its detail lines.
            let objects = entry["details"].as_array().and_then(|details| {
                details.iter().find_map(|line| {
                    line.as_str()?
                        .strip_prefix("objects ")?
                        .trim()
                        .parse::<u64>()
                        .ok()
                })
            });
            rows.push(serde_json::json!({"change": change, "objects": objects}));
        }
    }
    rows.sort_by(|left, right| {
        left["change"]
            .as_str()
            .cmp(&right["change"].as_str())
            .then(left["objects"].as_u64().cmp(&right["objects"].as_u64()))
    });
    serde_json::json!({ "layers": rows })
}

/// The panel cases a fixture carries: `report/panel.json` for the default
/// array and `report/panel-no-rails.json` for the same board without rails.
///
/// The second case exists because the first one is clean on both fixtures: a
/// corpus that only agrees on "nothing to report" would not notice a rule that
/// never fires.
const PANEL_CASES: [(&str, &[&str]); 2] = [
    ("panel.json", &[]),
    ("panel-no-rails.json", &["--rails", "none"]),
];

fn compare_panel_reports(
    app: &Path,
    input: &Path,
    fixture: &Path,
    name: &str,
) -> Result<usize, String> {
    let mut differences = 0;
    for (file, extra) in PANEL_CASES {
        let expected_path = fixture.join("report").join(file);
        if !expected_path.is_file() {
            continue;
        }
        let expected: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(&expected_path).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("legacy: {}: {error}", expected_path.display()))?;
        let actual_path = std::env::temp_dir().join(format!("etcharion-panel-{name}-{file}"));
        let output = Command::new(app)
            .arg("panel")
            .arg(input)
            .arg("--check")
            .arg("--report")
            .arg(&actual_path)
            .args(extra)
            .output()
            .map_err(|error| format!("legacy: cannot run panel: {error}"))?;
        // `panel` exits 1 when the handling rules find an error, which is a
        // finding, not a broken run: the report on disk is what is compared.
        let actual: serde_json::Value = match std::fs::read_to_string(&actual_path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
        {
            Some(value) => value,
            None => {
                println!("{name}: panel report {file} was not written");
                differences += 1;
                let _ = std::fs::remove_file(&actual_path);
                continue;
            }
        };
        let _ = std::fs::remove_file(&actual_path);
        let found = compare_facts(&expected, &project_panel(&actual));
        if found.is_empty() {
            println!("{name}: panel report {file} matches");
        } else {
            for difference in &found {
                println!("{name}: panel report {file}: {difference}");
            }
            differences += found.len();
        }
        let _ = output;
    }
    Ok(differences)
}

/// The panel facts both implementations must agree on.
///
/// The measured distance is not among them: this port places the field of
/// images at the panel edge, while the reference insets it by a tenth of a
/// millimetre, so the same finding carries a different number on each side. The
/// rule, its severity, how many places it found and the limit it broke are the
/// facts a shop acts on.
pub(crate) fn project_panel(value: &serde_json::Value) -> serde_json::Value {
    let empty = Vec::new();
    let rows = value
        .get("violations")
        .or_else(|| value.get("findings"))
        .and_then(serde_json::Value::as_array)
        .unwrap_or(&empty);
    let mut rules: BTreeMap<String, (String, usize, Option<f64>)> = BTreeMap::new();
    for row in rows {
        let rule = row["rule"].as_str().unwrap_or_default().to_owned();
        let severity = row["severity"].as_str().unwrap_or_default().to_owned();
        let limit = row
            .get("limit_mm")
            .and_then(serde_json::Value::as_f64)
            .or_else(|| {
                row.get("limit_nm")
                    .and_then(serde_json::Value::as_f64)
                    .map(|value| value / 1e6)
            });
        let entry = rules.entry(rule).or_insert((severity, 0, limit));
        entry.1 += 1;
    }
    let rules = rules
        .into_iter()
        .map(|(rule, (severity, rows, limit))| {
            serde_json::json!({
                "rule": rule,
                "severity": severity,
                "rows": rows,
                "limit_mm": limit.map(|number| (number * 1_000.0).round() / 1_000.0),
            })
        })
        .collect::<Vec<_>>();
    serde_json::json!({ "rules": rules })
}

/// Clears a measurement the reference engine did not record.
///
/// The oracle leaves `value_mm` null for a few rules that do measure something
/// here — `board.size` is one. Comparing a number against "not recorded" would
/// fail on a difference no shop acts on, so the fact is dropped on both sides
/// and the rule is compared on its rows and severity.
pub(crate) fn drop_unmeasured(expected: &serde_json::Value, actual: &mut serde_json::Value) {
    let Some(rows) = expected["rules"].as_array() else {
        return;
    };
    let unmeasured = rows
        .iter()
        .filter(|row| row["worst_mm"].is_null())
        .filter_map(|row| row["rule"].as_str().map(str::to_owned))
        .collect::<Vec<_>>();
    let Some(actual_rows) = actual["rules"].as_array_mut() else {
        return;
    };
    for row in actual_rows {
        let Some(rule) = row["rule"].as_str() else {
            continue;
        };
        if unmeasured.iter().any(|name| name == rule) {
            row["worst_mm"] = serde_json::Value::Null;
        }
    }
}

/// One rule's outcome, across every layer and every row.
///
/// `worst_mm` is the smallest measurement — the narrowest gap, the thinnest
/// stroke — rounded to a thousandth of a millimetre, or null when the rule
/// measures nothing. `limit_mm` is the limit that measurement broke.
pub(crate) fn project_dfm(value: &serde_json::Value) -> serde_json::Value {
    let empty = Vec::new();
    let rows = value
        .get("violations")
        .or_else(|| value.get("findings"))
        .and_then(serde_json::Value::as_array)
        .unwrap_or(&empty);
    let mut rules: BTreeMap<String, (String, i64, Option<f64>, Option<f64>)> = BTreeMap::new();
    for row in rows {
        let rule = row["rule"].as_str().unwrap_or_default().to_owned();
        let severity = row["severity"].as_str().unwrap_or_default().to_owned();
        // The reference engine reports millimetres, this port nanometres.
        // The reference report names the fields in millimetres, this port in
        // nanometres. A null is a missing measurement, not a missing field, so
        // the presence of the key decides which pair to read.
        let (value_mm, limit_mm) = if row.get("value_mm").is_some() {
            (row["value_mm"].as_f64(), row["limit_mm"].as_f64())
        } else {
            (
                row.get("measured_nm")
                    .and_then(serde_json::Value::as_f64)
                    .map(|value| value / 1e6),
                row.get("limit_nm")
                    .and_then(serde_json::Value::as_f64)
                    .map(|value| value / 1e6),
            )
        };
        // This port writes zero for "nothing measured" where the reference
        // writes null; the projection keeps the reference's spelling.
        let (value_mm, limit_mm) = match (value_mm, limit_mm) {
            (Some(value), Some(limit)) if value == 0.0 && limit == 0.0 => (None, None),
            other => other,
        };
        let entry = rules.entry(rule).or_insert((severity, 0, None, limit_mm));
        entry.1 += 1;
        if let Some(value) = value_mm {
            entry.2 = Some(entry.2.map_or(value, |current: f64| current.min(value)));
        }
    }
    let rules = rules
        .into_iter()
        .map(|(rule, (severity, rows, worst, limit))| {
            let round =
                |value: Option<f64>| value.map(|number| (number * 1_000.0).round() / 1_000.0);
            serde_json::json!({
                "rule": rule,
                "severity": severity,
                "rows": rows,
                "worst_mm": round(worst),
                "limit_mm": round(limit),
            })
        })
        .collect::<Vec<_>>();
    serde_json::json!({ "rules": rules })
}

/// The facts compared between the two implementations.
///
/// The two JSON documents are shaped differently on purpose — this port has its
/// own report schema — so the comparison is a projection: counts, bounds and the
/// per-layer object counts. Field names, source paths and layer naming are not
/// compared.
pub(crate) fn project_info(value: &serde_json::Value) -> serde_json::Value {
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
pub(crate) fn compare_facts(
    expected: &serde_json::Value,
    actual: &serde_json::Value,
) -> Vec<String> {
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

/// Rewrites the revision cases from the oracle's `diff`.
fn regenerate_diffs(
    python: &Path,
    oracle: &Path,
    input: &Path,
    fixture: &Path,
) -> Result<(), String> {
    for (file, other_input) in diff_cases(fixture) {
        let output = Command::new(python)
            .current_dir(oracle)
            .args(["-m", "etcharion.cli.main", "diff"])
            .arg(input)
            .arg(&other_input)
            .arg("--json")
            .output()
            .map_err(|error| format!("legacy: cannot run the oracle: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "legacy: the oracle diff failed on {}",
                input.display()
            ));
        }
        let value: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|error| format!("legacy: oracle diff is not JSON: {error}"))?;
        let text = serde_json::to_string_pretty(&project_diff(&value))
            .map_err(|error| error.to_string())?;
        std::fs::write(fixture.join("report").join(&file), text + "\n")
            .map_err(|error| error.to_string())?;
    }
    Ok(())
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
            "legacy: oracle not found at {}; set ETCHARION_ORACLE",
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
            .map_err(|error| format!("legacy: cannot run the oracle: {error}"))?;
        if !status.success() {
            return Err(format!("legacy: the oracle failed on {}", input.display()));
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
            .map_err(|error| format!("legacy: cannot run the oracle: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "legacy: the oracle info failed on {}",
                input.display()
            ));
        }
        let value: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|error| format!("legacy: oracle info is not JSON: {error}"))?;
        let text = serde_json::to_string_pretty(&project_info(&value))
            .map_err(|error| error.to_string())?;
        std::fs::write(report.join("info.json"), text + "\n").map_err(|error| error.to_string())?;

        let output = Command::new(&python)
            .current_dir(&oracle)
            .args(["-m", "etcharion.cli.main", "dfm"])
            .arg(&input)
            .arg("--json")
            .output()
            .map_err(|error| format!("legacy: cannot run the oracle: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "legacy: the oracle dfm failed on {}",
                input.display()
            ));
        }
        let value: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|error| format!("legacy: oracle dfm is not JSON: {error}"))?;
        let text = serde_json::to_string_pretty(&project_dfm(&value))
            .map_err(|error| error.to_string())?;
        std::fs::write(report.join("dfm.json"), text + "\n").map_err(|error| error.to_string())?;

        for (file, extra) in PANEL_CASES {
            let output_path = std::env::temp_dir().join(format!("etcharion-panel-regen-{file}"));
            let status = Command::new(&python)
                .current_dir(&oracle)
                .args(["-m", "etcharion.cli.main", "panel"])
                .arg(&input)
                .arg("-o")
                .arg(output_path.with_extension("tgz"))
                .args(extra)
                .arg("--report")
                .arg(&output_path)
                .status()
                .map_err(|error| format!("legacy: cannot run the oracle: {error}"))?;
            if !status.success() {
                return Err(format!(
                    "legacy: the oracle panel failed on {}",
                    input.display()
                ));
            }
            let value: serde_json::Value = serde_json::from_str(
                &std::fs::read_to_string(&output_path).map_err(|error| error.to_string())?,
            )
            .map_err(|error| format!("legacy: oracle panel is not JSON: {error}"))?;
            let text = serde_json::to_string_pretty(&project_panel(&value))
                .map_err(|error| error.to_string())?;
            std::fs::write(report.join(file), text + "\n").map_err(|error| error.to_string())?;
            let _ = std::fs::remove_file(&output_path);
        }

        regenerate_diffs(&python, &oracle, &input, fixture)?;
        println!("{}: regenerated", fixture.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_dfm_projection_reduces_layers_to_rules() {
        let oracle = json!({
            "violations": [
                {"rule": "silkscreen.min_width", "severity": "warning", "value_mm": 0.08, "limit_mm": 0.15},
                {"rule": "silkscreen.min_width", "severity": "warning", "value_mm": 0.12, "limit_mm": 0.15},
                {"rule": "board.size", "severity": "error", "value_mm": null, "limit_mm": 5.0}
            ]
        });
        let projection = project_dfm(&oracle);
        let rules = projection["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 2, "one row per rule");
        assert_eq!(rules[0]["rule"], "board.size");
        assert_eq!(rules[0]["rows"], 1);
        assert!(rules[0]["worst_mm"].is_null());
        assert_eq!(rules[1]["rule"], "silkscreen.min_width");
        assert_eq!(rules[1]["rows"], 2);
        assert_eq!(rules[1]["worst_mm"], json!(0.08), "the worst of the rules");
    }

    #[test]
    fn a_dfm_projection_reads_nanometres_from_this_port() {
        let ours = json!({
            "findings": [
                {"rule": "drill.hole_to_hole", "severity": "error", "count": 12,
                 "measured_nm": 202493, "limit_nm": 450000}
            ]
        });
        let projection = project_dfm(&ours);
        assert_eq!(projection["rules"][0]["worst_mm"], json!(0.202));
        assert_eq!(projection["rules"][0]["limit_mm"], json!(0.45));
    }

    #[test]
    fn a_measurement_the_reference_left_out_is_not_compared() {
        let expected = json!({"rules": [{"rule": "board.size", "worst_mm": null}]});
        let mut actual = json!({"rules": [{"rule": "board.size", "worst_mm": 1.0}]});
        drop_unmeasured(&expected, &mut actual);
        assert!(actual["rules"][0]["worst_mm"].is_null());
    }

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
