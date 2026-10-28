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

    let mut failed = 0;
    for board_path in &boards {
        let name = board_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("board");
        let mut loaded = match load(board_path) {
            Ok(loaded) => loaded,
            Err(message) => {
                println!("{name}: failed ({message})");
                failed += 1;
                continue;
            }
        };
        match etcharion_project::run_recipe(&mut loaded.board, &recipe, false) {
            Ok(report) => {
                println!(
                    "{name}: {} ({} steps)",
                    if report.passed { "passed" } else { "failed" },
                    report.steps.len()
                );
                if !report.passed {
                    for step in report.steps.iter().filter(|step| !step.ok) {
                        println!("  {}: {}", step.op, step.detail);
                    }
                    failed += 1;
                }
            }
            Err(error) => {
                println!("{name}: failed ({error})");
                failed += 1;
            }
        }
    }
    println!(
        "batch: {}/{} boards passed",
        boards.len() - failed,
        boards.len()
    );
    if failed > 0 { 1 } else { 0 }
}
