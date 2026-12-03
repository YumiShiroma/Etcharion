//! The `library` command: report, export and import.

use super::*;
use std::path::PathBuf;

/// The `library` command: report, export and import.
pub(crate) fn library(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("export") => library_export(&args[1..]),
        Some("import") => library_import(&args[1..]),
        _ => library_report(args),
    }
}

fn library_report(args: &[String]) -> i32 {
    let collect = args.iter().any(|argument| argument == "--collect");

    let Some(path) = args.iter().find(|argument| !argument.starts_with("--")) else {
        eprintln!("library needs a file or directory");
        return 2;
    };

    let mut loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    if collect {
        let added = etcharion_ops::collect_apertures(&mut loaded.board);
        println!("collected {added} aperture items");
    }

    let library = &loaded.board.library;
    println!(
        "library: {} items ({} apertures, {} parts, {} stencils, {} symbols)",
        library.len(),
        library
            .by_kind(etcharion_model::LibraryKind::Aperture)
            .len(),
        library.by_kind(etcharion_model::LibraryKind::Part).len(),
        library.by_kind(etcharion_model::LibraryKind::Stencil).len(),
        library.by_kind(etcharion_model::LibraryKind::Symbol).len()
    );
    for item in library.items.iter().take(12) {
        println!("  {:<10?} {}", item.kind, item.name);
    }
    if library.len() > 12 {
        println!("  ... and {} more", library.len() - 12);
    }

    0
}

fn library_import(args: &[String]) -> i32 {
    let mut paths = Vec::new();
    let mut output: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("-o needs a path");
                    return 2;
                };
                output = Some(PathBuf::from(value));
                index += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => {
                paths.push(other.to_owned());
                index += 1;
            }
        }
    }
    if paths.len() != 2 {
        eprintln!("library import needs <board> <library.json> -o <board.etchio>");
        return 2;
    }
    let loaded = match load(std::path::Path::new(&paths[0])) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let text = match etcharion_model::json::read_text(std::path::Path::new(&paths[1])) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("library import: {error}");
            return 1;
        }
    };
    let library = match etcharion_model::Library::from_package(&text) {
        Ok(library) => library,
        Err(error) => {
            eprintln!("library import: {error}");
            return 1;
        }
    };
    let mut board = loaded.board;
    let mut history = etcharion_ops::History::new(100);
    let imported = etcharion_ops::import_library(&mut board, &mut history, library.items);
    println!("imported {imported} items ({} total)", board.library.len());
    match output {
        Some(output) => {
            match etcharion_project::write_board_with(
                &output,
                &loaded.board_name,
                &loaded.sources,
                &board,
                etcharion_project::Extras {
                    panel: loaded.panel_spec.as_ref(),
                    film: loaded.film.as_ref(),
                },
            ) {
                Ok(()) => {
                    println!("wrote {}", output.display());
                    0
                }
                Err(error) => {
                    eprintln!("library import: {error}");
                    1
                }
            }
        }
        None => 0,
    }
}

fn library_export(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut output: Option<PathBuf> = None;
    let collect = args.iter().any(|argument| argument == "--collect");
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--collect" => index += 1,
            "-o" | "--output" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("-o needs a path");
                    return 2;
                };
                output = Some(PathBuf::from(value));
                index += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => {
                path = Some(other);
                index += 1;
            }
        }
    }
    let (Some(path), Some(output)) = (path, output) else {
        eprintln!("library export needs <board> -o <file.json>");
        return 2;
    };
    let mut loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    if collect {
        let added = etcharion_ops::collect_apertures(&mut loaded.board);
        println!("collected {added} aperture items");
    }
    let text = match loaded.board.library.to_package() {
        Ok(text) => text,
        Err(error) => {
            eprintln!("library export: {error}");
            return 1;
        }
    };
    if let Err(error) = std::fs::write(&output, text) {
        eprintln!("library export: cannot write {}: {error}", output.display());
        return 1;
    }
    println!(
        "exported {} items to {}",
        loaded.board.library.len(),
        output.display()
    );
    0
}
