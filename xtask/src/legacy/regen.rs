//! Writing the corpus from the oracle, only under `--regen`.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::reports::{
    PANEL_CASES, diff_cases, project_dfm, project_diff, project_info, project_panel,
};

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

pub(super) fn regenerate(root: &Path, fixtures: &[PathBuf]) -> Result<(), String> {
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
