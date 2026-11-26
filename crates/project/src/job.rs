//! Automation recipes.
//!
//! A recipe is a JSON list of steps applied to one board in order. The point is
//! CI and batch runs: the same steps a person clicks must be expressible as a
//! file, and a failure in one step must stop the run unless the caller asks
//! otherwise.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::naming::{sanitize, unique};
use etcharion_model::{Board, LayerKind};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// One step of a recipe.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum Step {
    /// Run design-for-manufacturing checks.
    Dfm {
        /// Profile id.
        #[serde(default = "default_profile")]
        profile: String,
    },
    /// Union a layer's copper into regions.
    Pour {
        /// Layer index.
        layer: usize,
    },
    /// Array the board into a panel.
    Panel {
        /// Columns.
        columns: u32,
        /// Rows.
        rows: u32,
    },
    /// Extract connectivity.
    Netlist,
    /// Write every layer as Gerber or Excellon.
    Export {
        /// Destination directory.
        dir: PathBuf,
    },
}

fn default_profile() -> String {
    String::new()
}

/// A recipe.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Recipe {
    /// Steps, in order.
    pub steps: Vec<Step>,
}

/// What one step did.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StepResult {
    /// Step name.
    pub op: String,
    /// Whether it succeeded.
    pub ok: bool,
    /// Short human line.
    pub detail: String,
}

/// The whole run.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct JobReport {
    /// Per-step results.
    pub steps: Vec<StepResult>,
    /// True when every step succeeded.
    pub passed: bool,
}

/// A recipe failure.
#[derive(Debug, Error)]
pub enum JobError {
    /// The recipe file could not be read.
    #[error("cannot read the recipe: {0}")]
    Read(String),
    /// The recipe is malformed.
    #[error("cannot parse the recipe: {0}")]
    Parse(String),
    /// Writing an export failed.
    #[error("cannot write to {path}: {source}")]
    Io {
        /// Destination.
        path: String,
        /// Underlying error.
        source: std::io::Error,
    },
}

/// Reads a recipe.
///
/// # Errors
///
/// Returns [`JobError`] when the file cannot be read or parsed.
pub fn read_recipe(path: &Path) -> Result<Recipe, JobError> {
    let text = etcharion_model::json::read_text(path)
        .map_err(|error| JobError::Read(error.to_string()))?;
    etcharion_model::json::from_str(&text).map_err(|error| JobError::Parse(error.to_string()))
}

/// Runs a recipe, stopping at the first failure.
///
/// # Errors
///
/// Returns [`JobError`] only for export I/O; rule failures are reported in the
/// result so a batch run can finish.
pub fn run(board: &mut Board, recipe: &Recipe, dry_run: bool) -> Result<JobReport, JobError> {
    let mut report = JobReport {
        passed: true,
        ..JobReport::default()
    };

    for step in &recipe.steps {
        let result = if dry_run {
            dry_step(board, step)
        } else {
            run_step(board, step)?
        };
        report.passed &= result.ok;
        report.steps.push(result);
        if !report.passed {
            break;
        }
    }

    Ok(report)
}

/// Validates one step without running it.
///
/// A dry run must catch the mistakes the real run would: an unknown DFM
/// profile, a layer index that is not on the board, a panel grid above the cap.
/// It resolves those against the board in front and writes nothing; a step whose
/// only failures are in the data it would produce is reported as ready.
fn dry_step(board: &Board, step: &Step) -> StepResult {
    let (ok, detail) = match step {
        Step::Dfm { profile } => match read_profile(profile) {
            Ok(_) => (true, format!("profile {profile} found")),
            Err(error) => (false, error),
        },
        Step::Pour { layer } => match board.layers.get(*layer) {
            Some(_) => (true, format!("layer {layer} found")),
            None => (false, etcharion_ops::EditError::NoLayer(*layer).to_string()),
        },
        Step::Panel { columns, rows } => {
            let cells = u64::from(*columns) * u64::from(*rows);
            if *columns == 0 || *rows == 0 {
                (
                    false,
                    "a panel needs a positive column and row count".to_owned(),
                )
            } else if cells > etcharion_ops::MAX_PANEL_CELLS {
                (
                    false,
                    format!(
                        "panel grid of {cells} cells is above the limit of {}",
                        etcharion_ops::MAX_PANEL_CELLS
                    ),
                )
            } else {
                (true, format!("{cells} cells fit the limit"))
            }
        }
        Step::Netlist => (true, "would extract connectivity".to_owned()),
        Step::Export { dir } => (
            true,
            format!(
                "would write {} files to {}",
                board.layers.len(),
                dir.display()
            ),
        ),
    };
    StepResult {
        op: step_name(step).to_owned(),
        ok,
        detail,
    }
}

/// One recipe step, which may change the board or write files.
fn run_step(board: &mut Board, step: &Step) -> Result<StepResult, JobError> {
    match step {
        Step::Dfm { profile } => Ok(dfm_step(board, profile)),
        Step::Pour { layer } => Ok(pour_step(board, *layer)),
        Step::Panel { columns, rows } => Ok(panel_step(board, *columns, *rows)),
        Step::Netlist => Ok(netlist_step(board)),
        Step::Export { dir } => export_step(board, dir),
    }
}

fn dfm_step(board: &Board, profile: &str) -> StepResult {
    let (ok, detail) = match read_profile(profile) {
        Ok(profile) => {
            let report = etcharion_dfm::run(board, &profile);
            let errors = report.count(etcharion_dfm::Severity::Error);
            (
                errors == 0,
                format!("{} findings, {errors} errors", report.findings.len()),
            )
        }
        Err(error) => (false, error.to_string()),
    };
    StepResult {
        op: "dfm".to_owned(),
        ok,
        detail,
    }
}

/// Reads the profile a recipe names by path.
///
/// Recipes have the same two sources as the CLI: a JSON file on disk or the
/// app's profile store, which a recipe names by the file it saved. There is no
/// identifier table to fall back on.
fn read_profile(path: &str) -> Result<etcharion_dfm::Profile, String> {
    if path.is_empty() {
        return Err(
            "a profile comes from the app's profile store or from a JSON file passed with --profile"
                .to_owned(),
        );
    }
    etcharion_dfm::Profile::read(Path::new(path)).map_err(|error| error.to_string())
}

fn pour_step(board: &mut Board, layer: usize) -> StepResult {
    let mut history = etcharion_ops::History::new(4);
    match etcharion_ops::pour_layer(board, &mut history, layer) {
        Ok(summary) => StepResult {
            op: "pour".to_owned(),
            ok: true,
            detail: format!("{} regions, {} holes", summary.compounds, summary.holes),
        },
        Err(error) => StepResult {
            op: "pour".to_owned(),
            ok: false,
            detail: error.to_string(),
        },
    }
}

fn panel_step(board: &mut Board, columns: u32, rows: u32) -> StepResult {
    let spec = etcharion_ops::PanelSpec {
        columns,
        rows,
        ..etcharion_ops::PanelSpec::default()
    };
    match etcharion_ops::panelize(board, &spec) {
        Ok((panel, summary)) => {
            let layers = panel.layers.len();
            *board = panel;
            StepResult {
                op: "panel".to_owned(),
                ok: true,
                detail: format!("{} instances, {layers} layers", summary.instances),
            }
        }
        Err(error) => StepResult {
            op: "panel".to_owned(),
            ok: false,
            detail: error.to_string(),
        },
    }
}

fn netlist_step(board: &Board) -> StepResult {
    let netlist = etcharion_netlist::extract(board);
    StepResult {
        op: "netlist".to_owned(),
        ok: true,
        detail: format!("{} nets", netlist.nets.len()),
    }
}

fn export_step(board: &Board, dir: &Path) -> Result<StepResult, JobError> {
    std::fs::create_dir_all(dir).map_err(|source| JobError::Io {
        path: dir.display().to_string(),
        source,
    })?;
    let software = "Etcharion,recipe";
    let mut written = 0;
    let mut used = BTreeSet::new();
    for layer in &board.layers {
        let drill = layer.kind() == LayerKind::Drill;
        let text = if drill {
            etcharion_excellon::excellon_text(layer)
        } else {
            etcharion_gerber::gerber_text(layer, software)
        };
        let extension = if drill { "drl" } else { "gbr" };
        let safe = sanitize(&layer.name);
        let named = Path::new(&safe).with_extension(extension);
        let name = unique(named.to_string_lossy().into_owned(), &mut used);
        let target = dir.join(name);
        std::fs::write(&target, text).map_err(|source| JobError::Io {
            path: target.display().to_string(),
            source,
        })?;
        written += 1;
    }
    Ok(StepResult {
        op: "export".to_owned(),
        ok: true,
        detail: format!("{written} files"),
    })
}

fn step_name(step: &Step) -> &'static str {
    match step {
        Step::Dfm { .. } => "dfm",
        Step::Pour { .. } => "pour",
        Step::Panel { .. } => "panel",
        Step::Netlist => "netlist",
        Step::Export { .. } => "export",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Layer, LayerSide, Nm, ObjectKind, Point};

    fn board() -> Board {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        // Large enough to clear the profile's minimum board size.
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(500_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(20_000_000), Nm::new(0)),
                Point::new(Nm::new(20_000_000), Nm::new(20_000_000)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn a_recipe_round_trips_through_json() {
        let text = r#"{"steps":[{"op":"dfm","profile":"rezonit"},{"op":"netlist"}]}"#;
        let recipe: Recipe = serde_json::from_str(text).unwrap();
        assert_eq!(recipe.steps.len(), 2);
    }

    #[test]
    fn a_clean_board_passes_its_recipe() {
        let mut board = board();
        let recipe = Recipe {
            steps: vec![
                Step::Netlist,
                Step::Dfm {
                    profile: concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/../../conformance/profiles/jlcpcb.json"
                    )
                    .to_owned(),
                },
            ],
        };
        let report = run(&mut board, &recipe, false).unwrap();
        assert!(report.passed);
        assert_eq!(report.steps.len(), 2);
    }

    #[test]
    fn a_failing_step_stops_the_run() {
        let mut board = board();
        let recipe = Recipe {
            steps: vec![
                Step::Dfm {
                    profile: "does-not-exist".to_owned(),
                },
                Step::Netlist,
            ],
        };
        let report = run(&mut board, &recipe, false).unwrap();
        assert!(!report.passed);
        assert_eq!(report.steps.len(), 1);
    }

    #[test]
    fn a_dry_run_touches_nothing() {
        let mut board = board();
        let before = board.object_count();
        let recipe = Recipe {
            steps: vec![Step::Pour { layer: 0 }],
        };
        let report = run(&mut board, &recipe, true).unwrap();
        assert!(report.passed);
        assert_eq!(board.object_count(), before);
    }

    #[test]
    fn a_dry_run_refuses_what_the_real_run_would_refuse() {
        let mut board = board();
        let recipe = Recipe {
            steps: vec![
                Step::Dfm {
                    profile: "nope".to_owned(),
                },
                Step::Pour { layer: 99 },
                Step::Panel {
                    columns: 65_536,
                    rows: 65_536,
                },
            ],
        };
        let report = run(&mut board, &recipe, true).unwrap();
        assert!(!report.passed);
        assert_eq!(report.steps.len(), 1);
        assert_eq!(report.steps[0].op, "dfm");

        let recipe = Recipe {
            steps: vec![Step::Pour { layer: 99 }],
        };
        let report = run(&mut board, &recipe, true).unwrap();
        assert!(!report.passed);
        assert!(report.steps[0].detail.contains("99"));

        let recipe = Recipe {
            steps: vec![Step::Panel {
                columns: 65_536,
                rows: 65_536,
            }],
        };
        let before = board.object_count();
        let report = run(&mut board, &recipe, true).unwrap();
        assert!(!report.passed);
        assert_eq!(
            board.object_count(),
            before,
            "validation left the board alone"
        );
    }
}
