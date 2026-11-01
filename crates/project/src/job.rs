//! Automation recipes.
//!
//! A recipe is a JSON list of steps applied to one board in order. The point is
//! CI and batch runs: the same steps a person clicks must be expressible as a
//! file, and a failure in one step must stop the run unless the caller asks
//! otherwise.

use std::path::{Path, PathBuf};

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
    "jlcpcb".to_owned()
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
    let text = std::fs::read_to_string(path).map_err(|error| JobError::Read(error.to_string()))?;
    serde_json::from_str(&text).map_err(|error| JobError::Parse(error.to_string()))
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
        if dry_run {
            report.steps.push(StepResult {
                op: step_name(step).to_owned(),
                ok: true,
                detail: "skipped (dry run)".to_owned(),
            });
            continue;
        }

        let result = match step {
            Step::Dfm { profile } => match etcharion_dfm::Profile::built_in(profile) {
                Ok(profile) => {
                    let report = etcharion_dfm::run(board, &profile);
                    let errors = report.count(etcharion_dfm::Severity::Error);
                    StepResult {
                        op: "dfm".to_owned(),
                        ok: errors == 0,
                        detail: format!("{} findings, {errors} errors", report.findings.len()),
                    }
                }
                Err(error) => StepResult {
                    op: "dfm".to_owned(),
                    ok: false,
                    detail: error.to_string(),
                },
            },
            Step::Pour { layer } => {
                let mut history = etcharion_ops::History::new(4);
                match etcharion_ops::pour_layer(board, &mut history, *layer) {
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
            Step::Panel { columns, rows } => {
                let spec = etcharion_ops::PanelSpec {
                    columns: *columns,
                    rows: *rows,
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
            Step::Netlist => {
                let netlist = etcharion_netlist::extract(board);
                StepResult {
                    op: "netlist".to_owned(),
                    ok: true,
                    detail: format!("{} nets", netlist.nets.len()),
                }
            }
            Step::Export { dir } => {
                std::fs::create_dir_all(dir).map_err(|source| JobError::Io {
                    path: dir.display().to_string(),
                    source,
                })?;
                let software = "Etcharion,recipe";
                let mut written = 0;
                for layer in &board.layers {
                    let drill = layer.kind() == LayerKind::Drill;
                    let text = if drill {
                        etcharion_excellon::excellon_text(layer)
                    } else {
                        etcharion_gerber::gerber_text(layer, software)
                    };
                    let extension = if drill { "drl" } else { "gbr" };
                    let target = dir.join(Path::new(&layer.name).with_extension(extension));
                    std::fs::write(&target, text).map_err(|source| JobError::Io {
                        path: target.display().to_string(),
                        source,
                    })?;
                    written += 1;
                }
                StepResult {
                    op: "export".to_owned(),
                    ok: true,
                    detail: format!("{written} files"),
                }
            }
        };

        if !result.ok {
            report.passed = false;
        }
        report.steps.push(result);
        if !report.passed {
            break;
        }
    }

    Ok(report)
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
                    profile: "jlcpcb".to_owned(),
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
}
