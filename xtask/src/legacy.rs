//! The legacy corpus: exports, `info` and `dfm` against the Python draft.
//!
//! This is a regression, not a source of truth; ADR 0007 explains why.
//!
//! The corpus is committed, so this runs on machines without Python. Only
//! `--regen` touches the oracle, and never inside its repository.

use std::path::Path;
use std::process::Command;

use crate::workspace_root;

mod files;
mod regen;
mod reports;

use files::{Verdict, compare_file};
use regen::regenerate;
use reports::{
    compare_dfm_report, compare_diff_reports, compare_info_report, compare_panel_reports,
};

pub(crate) use reports::{compare_facts, drop_unmeasured, project_dfm, project_info};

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
