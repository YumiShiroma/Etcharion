//! Etcharion application entry point.
//!
//! At 0.0.1 there are three modes: the build banner, `gpu-probe`, which proves
//! that the application can select the discrete Vulkan device, and `view`, which
//! parses a Gerber set and draws it.
//!
//! The egui shell and the project loader arrive with the next stage.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::path::{Path, PathBuf};

use etcharion_gerber::{is_gerber, parse};
use etcharion_i18n::Localizer;
use etcharion_model::Board;
use etcharion_render::{
    GpuPreference, ProbeOptions, ViewerOptions, list_adapters, run_probe, run_viewer,
};

fn main() {
    let requested = std::env::var("ETCHARION_LANG").unwrap_or_else(|_| "en".to_owned());
    let localizer = match Localizer::new(&requested) {
        Ok(localizer) => localizer,
        Err(error) => {
            eprintln!("etcharion: {error}");
            std::process::exit(1);
        }
    };

    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("gpu-probe") => gpu_probe(&args[1..]),
        Some("view") => view(&args[1..]),
        Some("--help" | "-h") => {
            usage();
            0
        }
        Some(other) => {
            eprintln!("etcharion: unknown command `{other}`");
            usage();
            2
        }
        None => {
            banner(&localizer);
            0
        }
    };

    std::process::exit(code);
}

fn banner(localizer: &Localizer) {
    println!(
        "{} {}",
        localizer.tr("app-title"),
        env!("CARGO_PKG_VERSION")
    );
    println!("{}", localizer.tr("app-subtitle"));
    println!("{} {}", localizer.tr("status-ready"), localizer.language());
}

fn usage() {
    println!("etcharion [command]");
    println!();
    println!("  (none)                print the build banner");
    println!("  gpu-probe [options]   enumerate adapters and present frames");
    println!("  view <path> [options] open a Gerber file or directory");
    println!();
    println!("gpu-probe options:");
    println!("  --gpu <preference>    discrete | integrated | software | index:N");
    println!("  --frames <n>          frames to measure before exiting (default 120)");
    println!("  --size <w>x<h>        window size (default 1280x720)");
    println!("  --list                enumerate adapters and exit");
    println!();
    println!("view options:");
    println!("  --gpu <preference>    discrete | integrated | software | index:N");
    println!("  --frames <n>          exit after n frames and print the summary");
    println!("  --vsync               enable vertical sync");
    println!("  --size <w>x<h>        window size (default 1600x900)");
    println!("  --show-documentation  draw mechanical and unclassified layers too");
}

fn gpu_probe(args: &[String]) -> i32 {
    let mut options = ProbeOptions::default();
    let mut list_only = false;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--list" => {
                list_only = true;
                index += 1;
            }
            "--gpu" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--gpu needs a value");
                    return 2;
                };
                match value.parse::<GpuPreference>() {
                    Ok(preference) => options.preference = preference,
                    Err(message) => {
                        eprintln!("{message}");
                        return 2;
                    }
                }
                index += 2;
            }
            "--frames" => {
                let Some(frames) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--frames expects a positive integer");
                    return 2;
                };
                options.frames = frames;
                index += 2;
            }
            "--size" => {
                let Some((width, height)) =
                    args.get(index + 1).and_then(|value| value.split_once('x'))
                else {
                    eprintln!("--size expects WxH");
                    return 2;
                };
                let (Ok(width), Ok(height)) = (width.parse::<u32>(), height.parse::<u32>()) else {
                    eprintln!("--size expects WxH");
                    return 2;
                };
                if width == 0 || height == 0 {
                    eprintln!("--size needs non-zero dimensions");
                    return 2;
                }
                options.width = width;
                options.height = height;
                index += 2;
            }
            other => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
        }
    }

    println!("adapters visible to the loader:");
    for choice in list_adapters() {
        println!("  {}", choice.describe());
    }

    if list_only {
        return 0;
    }

    println!("requesting: {}", options.preference);

    match run_probe(options) {
        Ok(report) => {
            println!();
            println!("{}", report.summary());
            0
        }
        Err(error) => {
            eprintln!("gpu-probe: {error}");
            1
        }
    }
}

fn view(args: &[String]) -> i32 {
    let mut options = ViewerOptions::default();
    let mut path: Option<PathBuf> = None;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--gpu" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--gpu needs a value");
                    return 2;
                };
                match value.parse::<GpuPreference>() {
                    Ok(preference) => options.preference = preference,
                    Err(message) => {
                        eprintln!("{message}");
                        return 2;
                    }
                }
                index += 2;
            }
            "--frames" => {
                let Some(frames) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--frames expects a positive integer");
                    return 2;
                };
                options.frames = Some(frames);
                index += 2;
            }
            "--vsync" => {
                options.vsync = true;
                index += 1;
            }
            "--show-documentation" => {
                options.hide_documentation = false;
                index += 1;
            }
            "--size" => {
                let Some((width, height)) =
                    args.get(index + 1).and_then(|value| value.split_once('x'))
                else {
                    eprintln!("--size expects WxH");
                    return 2;
                };
                let (Ok(width), Ok(height)) = (width.parse::<u32>(), height.parse::<u32>()) else {
                    eprintln!("--size expects WxH");
                    return 2;
                };
                options.width = width;
                options.height = height;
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
        eprintln!("view needs a file or directory");
        return 2;
    };

    let loaded = match load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    println!("{}", loaded.summary);
    options.title = format!("Etcharion — {}", loaded.board_name);

    match run_viewer(loaded.board, options) {
        Ok(report) => {
            println!();
            println!("{}", report.summary());
            0
        }
        Err(error) => {
            eprintln!("view: {error}");
            1
        }
    }
}

struct Loaded {
    board: Board,
    board_name: String,
    summary: String,
}

fn load(path: &Path) -> Result<Loaded, String> {
    let mut files = Vec::new();
    if path.is_dir() {
        let entries = std::fs::read_dir(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        for entry in entries {
            let entry = entry.map_err(|error| format!("cannot read directory: {error}"))?;
            let file = entry.path();
            if file.is_file()
                && let Some(name) = file.file_name().and_then(|name| name.to_str())
                && is_gerber(name)
            {
                files.push(file);
            }
        }
        files.sort();
    } else {
        files.push(path.to_path_buf());
    }

    if files.is_empty() {
        return Err(format!("no Gerber files in {}", path.display()));
    }

    let mut board = Board::new();
    let mut unknown_macros = 0usize;
    let mut unsupported = 0usize;

    for file in &files {
        let bytes = std::fs::read(file)
            .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("layer");
        match parse(name, &bytes) {
            Ok(parsed) => {
                unknown_macros += parsed.stats.unknown_macros;
                unsupported += parsed.stats.unsupported_commands;
                println!(
                    "  {:<48} {:>9} objects  {:>4} apertures{}",
                    parsed.layer.name,
                    parsed.layer.len(),
                    parsed.stats.apertures,
                    if parsed.stats.clear_objects > 0 {
                        format!("  {} clear", parsed.stats.clear_objects)
                    } else {
                        String::new()
                    }
                );
                board.push(parsed.layer);
            }
            Err(error) => eprintln!("  {}: {error}", file.display()),
        }
    }

    let summary = format!(
        "\n{} layers, {} objects, {} unknown macros, {} unsupported commands",
        board.layers.len(),
        board.object_count(),
        unknown_macros,
        unsupported,
    );

    let board_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("board")
        .to_owned();

    Ok(Loaded {
        board,
        board_name,
        summary,
    })
}
