//! The `project` command: write, read, share and recover `.etchio` files.

use super::*;
use std::path::{Path, PathBuf};

pub(crate) fn project(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("write") => project_write(&args[1..]),
        Some("read") => project_read(&args[1..]),
        Some("share") => project_share(&args[1..]),
        Some("recovery") => project_recovery(&args[1..]),
        _ => {
            eprintln!(
                "project needs `write <path> -o <file> [--unprotected]`, `read <file>`, `share <file> -o <file> (--password-file <file> | --plain)` or `recovery <status|set|clear> [--password-file <file>]`"
            );
            2
        }
    }
}

/// Builds the source records a fresh board needs before it is archived.
fn sources_for(loaded: &Loaded) -> Vec<etcharion_project::SourceFile> {
    let mut sources = loaded.sources.clone();
    if sources.is_empty() {
        let software = format!("Etcharion,{}", env!("CARGO_PKG_VERSION"));
        for (index, layer) in loaded.board.layers.iter().enumerate() {
            let (extension, bytes) = if layer.kind() == etcharion_model::LayerKind::Drill {
                ("drl", etcharion_excellon::excellon_text(layer).into_bytes())
            } else {
                (
                    layer_extension(layer.kind(), layer.side),
                    etcharion_gerber::writer::gerber_text(layer, &software).into_bytes(),
                )
            };
            sources.push(etcharion_project::SourceFile {
                member: format!("sources/{index}.{extension}"),
                name: layer.name.clone(),
                kind: layer.kind(),
                side: layer.side,
                bytes,
            });
        }
    }
    sources
}

/// How a CLI write protects the archive.
enum WriteMode<'a> {
    /// Normal encrypted save with the installation key and any recovery slot.
    Normal,
    /// Password-only shared copy.
    Shared(&'a str),
    /// Plain legacy v6 ZIP without encryption.
    Unprotected,
}

/// Writes a loaded board with the chosen protection.
fn write_loaded(output: &Path, loaded: &Loaded, mode: WriteMode<'_>) -> Result<usize, String> {
    let sources = sources_for(loaded);
    let extras = etcharion_project::Extras {
        panel: loaded.panel_spec.as_ref(),
        film: loaded.film.as_ref(),
    };
    let panel = loaded
        .panel
        .as_ref()
        .map(|panel| etcharion_project::PanelWrite {
            board: &panel.board,
            summary: panel.summary,
            metrics: panel.metrics,
        });
    let documents = etcharion_project::WriteDocuments {
        extras,
        panel,
        stencil: loaded.stencil.as_ref(),
    };
    let result = match mode {
        WriteMode::Shared(password) => etcharion_project::write_board_with_documents_shared(
            output,
            &loaded.board_name,
            &sources,
            &loaded.board,
            documents,
            password,
        ),
        WriteMode::Unprotected => etcharion_project::write_board_with_documents_unprotected(
            output,
            &loaded.board_name,
            &sources,
            &loaded.board,
            documents,
        ),
        WriteMode::Normal => etcharion_project::write_board_with_documents(
            output,
            &loaded.board_name,
            &sources,
            &loaded.board,
            extras,
            panel,
            loaded.stencil.as_ref(),
        ),
    };
    result.map_err(|error| error.to_string())?;
    Ok(sources.len())
}

pub(crate) fn project_write(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut unprotected = false;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("-o needs a value");
                    return 2;
                };
                output = Some(PathBuf::from(value));
                index += 2;
            }
            "--unprotected" => {
                unprotected = true;
                index += 1;
            }
            other => {
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }

    let (Some(path), Some(output)) = (path, output) else {
        eprintln!("project write needs a source path and -o <file>");
        return 2;
    };

    let loaded = match load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let mode = if unprotected {
        WriteMode::Unprotected
    } else {
        WriteMode::Normal
    };
    match write_loaded(&output, &loaded, mode) {
        Ok(sources) => {
            let kind = if unprotected { "unprotected " } else { "" };
            println!(
                "wrote {kind}{} ({sources} sources, {} objects)",
                output.display(),
                loaded.board.object_count()
            );
            0
        }
        Err(error) => {
            eprintln!("project write: {error}");
            1
        }
    }
}

pub(crate) fn project_share(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut password_file: Option<PathBuf> = None;
    let mut plain = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("-o needs a value");
                    return 2;
                };
                output = Some(PathBuf::from(value));
                index += 2;
            }
            "--password-file" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--password-file needs a value");
                    return 2;
                };
                password_file = Some(PathBuf::from(value));
                index += 2;
            }
            "--plain" => {
                plain = true;
                index += 1;
            }
            other => {
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }
    let (Some(path), Some(output)) = (path, output) else {
        eprintln!("project share needs <source> -o <file> (--password-file <file> | --plain)");
        return 2;
    };
    if plain && password_file.is_some() {
        eprintln!("project share: choose --password-file or --plain, not both");
        return 2;
    }
    if !plain && password_file.is_none() {
        eprintln!("project share needs --password-file <file> or --plain");
        return 2;
    }
    let password = match password_file.as_deref() {
        Some(file) => match read_password_file(file) {
            Ok(password) => Some(password),
            Err(error) => {
                eprintln!("project share: {error}");
                return 1;
            }
        },
        None => None,
    };
    let loaded = match load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let mode = if plain {
        WriteMode::Unprotected
    } else {
        WriteMode::Shared(password.as_deref().unwrap_or_default())
    };
    match write_loaded(&output, &loaded, mode) {
        Ok(sources) => {
            let kind = if plain { "unprotected" } else { "shared" };
            println!(
                "wrote {kind} copy {} ({sources} sources, {} objects)",
                output.display(),
                loaded.board.object_count()
            );
            0
        }
        Err(error) => {
            eprintln!("project share: {error}");
            1
        }
    }
}

pub(crate) fn project_read(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut password_file: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password-file" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--password-file needs a value");
                    return 2;
                };
                password_file = Some(PathBuf::from(value));
                index += 2;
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
    let Some(path) = path else {
        eprintln!("project read needs a file");
        return 2;
    };
    let password = match password_file {
        Some(file) => match read_password_file(&file) {
            Ok(password) => Some(password),
            Err(error) => {
                eprintln!("project read: {error}");
                return 1;
            }
        },
        None => None,
    };
    let result = match password.as_deref() {
        Some(password) => etcharion_project::read_with_password(&path, password),
        None => etcharion_project::read(&path),
    };
    match result {
        Ok(project) => {
            println!("title: {}", project.title);
            println!("sources: {}", project.sources.len());
            println!(
                "layers: {}  objects: {}",
                project.board.layers.len(),
                project.board.object_count()
            );
            for layer in &project.board.layers {
                eprintln!(
                    "  {:<48} {:>9} objects  {:?} {:?}",
                    layer.name,
                    layer.len(),
                    layer.kind(),
                    layer.side
                );
            }
            0
        }
        Err(error) => {
            eprintln!("project read: {error}");
            1
        }
    }
}

/// Manages the installation's recovery password sidecar.
pub(crate) fn project_recovery(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("status") => {
            if etcharion_project::recovery_password_is_set() {
                println!("recovery password: set");
            } else {
                println!("recovery password: not set");
            }
            0
        }
        Some("set") => {
            let Some(file) = args.get(1) else {
                eprintln!("project recovery set needs `--password-file <file>`");
                return 2;
            };
            if file != "--password-file" {
                eprintln!("project recovery set needs `--password-file <file>`");
                return 2;
            }
            let Some(password_file) = args.get(2) else {
                eprintln!("--password-file needs a value");
                return 2;
            };
            let password = match read_password_file(Path::new(password_file)) {
                Ok(password) => password,
                Err(error) => {
                    eprintln!("project recovery: {error}");
                    return 1;
                }
            };
            match etcharion_project::set_recovery_password(&password) {
                Ok(()) => {
                    println!("recovery password: set");
                    0
                }
                Err(error) => {
                    eprintln!("project recovery: {error}");
                    1
                }
            }
        }
        Some("clear") => match etcharion_project::clear_recovery_password() {
            Ok(()) => {
                println!("recovery password: cleared");
                0
            }
            Err(error) => {
                eprintln!("project recovery: {error}");
                1
            }
        },
        _ => {
            eprintln!("project recovery needs `status`, `set --password-file <file>` or `clear`");
            2
        }
    }
}
