//! Recipe runners.

use super::*;
use std::path::PathBuf;

pub(crate) fn build(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut recipe: Option<PathBuf> = None;
    let mut dry_run = false;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--recipe" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--recipe needs a value");
                    return 2;
                };
                recipe = Some(PathBuf::from(value));
                index += 2;
            }
            "--dry-run" => {
                dry_run = true;
                index += 1;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => {
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }

    let (Some(path), Some(recipe_path)) = (path, recipe) else {
        eprintln!("build needs a board and --recipe <file>");
        return 2;
    };

    let recipe = match etcharion_project::read_recipe(&recipe_path) {
        Ok(recipe) => recipe,
        Err(error) => {
            eprintln!("build: {error}");
            return 1;
        }
    };

    let mut loaded = match load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let started = std::time::Instant::now();
    let report = match etcharion_project::run_recipe(&mut loaded.board, &recipe, dry_run) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("build: {error}");
            return 1;
        }
    };

    for step in &report.steps {
        println!(
            "  {} {:<8} {}",
            if step.ok { "ok  " } else { "fail" },
            step.op,
            step.detail
        );
    }
    println!(
        "{} in {:.0} ms",
        if report.passed { "passed" } else { "failed" },
        started.elapsed().as_secs_f64() * 1_000.0
    );

    if report.passed { 0 } else { 1 }
}

pub(crate) fn batch(args: &[String]) -> i32 {
    let mut root: Option<&str> = None;
    let mut recipe: Option<PathBuf> = None;
    let mut jobs: Option<usize> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--recipe" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--recipe needs a value");
                    return 2;
                };
                recipe = Some(PathBuf::from(value));
                index += 2;
            }
            "--jobs" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--jobs needs a value");
                    return 2;
                };
                match value.parse::<usize>() {
                    Ok(count) if count > 0 => jobs = Some(count),
                    _ => {
                        eprintln!("--jobs must be a positive number");
                        return 2;
                    }
                }
                index += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => {
                root = Some(other);
                index += 1;
            }
        }
    }
    let (Some(root), Some(recipe_path)) = (root, recipe) else {
        eprintln!("batch needs a root directory and --recipe <file>");
        return 2;
    };
    let recipe = match etcharion_project::read_recipe(&recipe_path) {
        Ok(recipe) => recipe,
        Err(error) => {
            eprintln!("batch: {error}");
            return 1;
        }
    };
    let mut boards = Vec::new();
    match std::fs::read_dir(root) {
        Ok(entries) => {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    boards.push(entry.path());
                }
            }
        }
        Err(error) => {
            eprintln!("batch: cannot read {root}: {error}");
            return 1;
        }
    }
    boards.sort();
    if boards.is_empty() {
        eprintln!("batch: no board directories under {root}");
        return 1;
    }

    let workers = jobs.unwrap_or_else(|| {
        std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
    });
    let outcomes = side_by_side_jobs(&boards, workers, |board_path| {
        run_batch_board(board_path, &recipe)
    });
    let failed = outcomes.iter().filter(|outcome| !outcome.passed).count();
    for outcome in &outcomes {
        for line in &outcome.lines {
            println!("{line}");
        }
    }
    println!(
        "batch: {}/{} boards passed",
        boards.len() - failed,
        boards.len()
    );
    if failed > 0 { 1 } else { 0 }
}

/// What one board of a batch printed and whether its recipe passed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct BatchOutcome {
    lines: Vec<String>,
    passed: bool,
}

/// Loads and runs one board of a batch, collecting its lines so parallel workers
/// can print them in sorted board order afterwards.
fn run_batch_board(
    board_path: &std::path::Path,
    recipe: &etcharion_project::Recipe,
) -> BatchOutcome {
    let name = board_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("board");
    let mut loaded = match load(board_path) {
        Ok(loaded) => loaded,
        Err(message) => {
            return BatchOutcome {
                lines: vec![format!("{name}: failed ({message})")],
                passed: false,
            };
        }
    };
    match etcharion_project::run_recipe(&mut loaded.board, recipe, false) {
        Ok(report) => {
            let mut lines = vec![format!(
                "{name}: {} ({} steps)",
                if report.passed { "passed" } else { "failed" },
                report.steps.len()
            )];
            if !report.passed {
                lines.extend(
                    report
                        .steps
                        .iter()
                        .filter(|step| !step.ok)
                        .map(|step| format!("  {}: {}", step.op, step.detail)),
                );
            }
            BatchOutcome {
                lines,
                passed: report.passed,
            }
        }
        Err(error) => BatchOutcome {
            lines: vec![format!("{name}: failed ({error})")],
            passed: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_project::{Recipe, Step};

    fn write_board(root: &std::path::Path, name: &str) -> std::path::PathBuf {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("board.gtl"),
            "%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\nX1000000Y1000000D03*\nM02*\n",
        )
        .unwrap();
        dir
    }

    #[test]
    fn parallel_batch_keeps_sorted_board_order() {
        let root = tempfile::tempdir().unwrap();
        let boards = vec![
            write_board(root.path(), "alpha"),
            write_board(root.path(), "beta"),
            write_board(root.path(), "gamma"),
        ];
        let recipe = Recipe {
            steps: vec![Step::Netlist],
        };
        let one = side_by_side_jobs(&boards, 1, |path| run_batch_board(path, &recipe));
        let many = side_by_side_jobs(&boards, 3, |path| run_batch_board(path, &recipe));
        assert_eq!(one, many);
        assert!(one.iter().all(|outcome| outcome.passed));
        assert!(one[0].lines[0].starts_with("alpha: passed (1 steps)"));
        assert!(one[2].lines[0].starts_with("gamma: passed (1 steps)"));
    }

    #[test]
    fn a_failed_board_does_not_hide_successful_neighbours() {
        let root = tempfile::tempdir().unwrap();
        let good = write_board(root.path(), "good");
        let bad = root.path().join("bad");
        std::fs::create_dir_all(&bad).unwrap();
        let recipe = Recipe {
            steps: vec![Step::Netlist],
        };
        let boards = vec![good, bad];
        let outcomes = side_by_side_jobs(&boards, 2, |path| run_batch_board(path, &recipe));
        assert!(outcomes[0].passed, "{:?}", outcomes[0]);
        assert!(!outcomes[1].passed, "{:?}", outcomes[1]);
        assert!(outcomes[1].lines[0].starts_with("bad: failed"));
    }
}
