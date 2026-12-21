//! GPU probe, viewer and headless bench.

use super::*;
use etcharion_model::Nm;
use etcharion_render::{GpuPreference, ProbeOptions, list_adapters, run_probe};
use std::path::PathBuf;

mod edit;
mod pick;
mod view;

use edit::{apply_edits, edit_target, parse_edit_args, report_history};
use pick::{parse_pick_args, pick_point, print_pick_hit};
use view::{Startup, export_hook, parse_view_args, print_hook, startup};

pub(crate) fn gpu_probe(args: &[String]) -> i32 {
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

pub(crate) fn view(args: &[String]) -> i32 {
    let parsed = match parse_view_args(args) {
        Ok(parsed) => parsed,
        Err(code) => {
            etcharion_ui::startup::note(&format!("view: argument error, exit {code}"));
            return code;
        }
    };
    etcharion_ui::startup::note("view: arguments parsed");
    // A window that waits two minutes for a board is the block the interface
    // rule forbids. The board is loaded after the window is up, unless this run
    // exits after a fixed number of frames, where the loaded board is the point.
    let deferred = parsed.path.is_some() && parsed.exit_after.is_none();
    let startup = match startup(parsed.path.as_deref(), deferred) {
        Ok(startup) => startup,
        Err(message) => {
            etcharion_ui::startup::message("view: startup", &message);
            eprintln!("{message}");
            return 1;
        }
    };
    let open: etcharion_ui::OpenHook = std::sync::Arc::new(
        |paths: &[std::path::PathBuf],
         open: Option<etcharion_ui::OpenBase>,
         password: Option<&str>| {
            let mut loaded = match crate::cli::load_many_with_password(paths, password) {
                Ok(loaded) => loaded,
                Err(error) if error == etcharion_ui::PASSWORD_REQUIRED_MESSAGE => {
                    return Err(etcharion_ui::OpenError::PasswordRequired);
                }
                Err(error) if error == etcharion_ui::WRONG_PASSWORD_MESSAGE => {
                    return Err(etcharion_ui::OpenError::WrongPassword);
                }
                Err(error) => {
                    etcharion_ui::startup::message("view: load", &error);
                    return Err(etcharion_ui::OpenError::Message(error));
                }
            };
            if let Some(base) = open {
                loaded = crate::cli::merge_into((*base.board).clone(), base.name, loaded);
                // The derived documents are not part of the source the import
                // rewrites; they travel with the job unchanged.
                loaded.panel_spec = base.panel_spec;
                loaded.panel = base.panel;
                loaded.stencil = base.stencil.map(|stencil| (*stencil).clone());
            }
            Ok(etcharion_ui::OpenedBoard {
                board: loaded.board,
                name: loaded.board_name,
                sources: loaded.sources,
                panel_spec: loaded.panel_spec,
                panel: loaded.panel,
                film: loaded.film,
                stencil: loaded.stencil,
            })
        },
    );
    let (board, name, sources) = match startup {
        Startup::Now(loaded) => (loaded.board, loaded.board_name, loaded.sources),
        Startup::Later | Startup::Empty => (
            etcharion_model::Board::new(),
            "board".to_owned(),
            Vec::new(),
        ),
    };
    let mut options = etcharion_ui::ViewOptions {
        preference: parsed.preference,
        title: format!("Etcharion — {name}"),
        language: parsed.language,
        vsync: parsed.vsync,
        exit_after: parsed.exit_after,
        zoom: parsed.zoom,
        labels: parsed.labels,
        no_recent: parsed.no_recent,
        commit: env!("ETCHARION_GIT"),
        built: env!("ETCHARION_BUILT"),
        version: env!("ETCHARION_VERSION"),
        sources,
        path: parsed.path.clone(),
        open: match (&parsed.path, deferred) {
            (Some(path), true) => vec![path.clone()],
            _ => Vec::new(),
        },
    };
    // The window is the whole identity when no board names it: a bare launch
    // and a deferred load both title it plainly.
    if options.path.is_none() || deferred {
        options.title = "Etcharion".to_owned();
    }
    match etcharion_ui::run(board, options, open, export_hook(), print_hook()) {
        Ok(()) => {
            etcharion_ui::startup::note("view: window closed");
            0
        }
        Err(message) => {
            etcharion_ui::startup::message("view", &message);
            eprintln!("view: {message}");
            1
        }
    }
}

/// Renders a board once and writes it as a PPM, for looking at without a window.
pub(crate) fn shot(args: &[String]) -> i32 {
    let mut options = etcharion_render::SnapshotOptions::default();
    let mut path: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut add: Vec<PathBuf> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--add" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--add needs a path");
                    return 2;
                };
                add.push(PathBuf::from(value));
                index += 2;
            }
            "--gpu" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--gpu needs a value");
                    return 2;
                };
                match value.parse::<GpuPreference>() {
                    Ok(parsed) => options.preference = parsed,
                    Err(message) => {
                        eprintln!("{message}");
                        return 2;
                    }
                }
                index += 2;
            }
            "--size" => {
                let Some((width, height)) = args
                    .get(index + 1)
                    .and_then(|value| value.split_once('x'))
                    .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
                else {
                    eprintln!("--size expects WxH");
                    return 2;
                };
                options.width = width;
                options.height = height;
                index += 2;
            }
            "--only" => {
                let Some(layer) = args.get(index + 1) else {
                    eprintln!("--only needs a layer index or name");
                    return 2;
                };
                options.only = Some(layer.clone());
                index += 2;
            }
            "--bounds" => {
                let Some(values) = args.get(index + 1).and_then(|value| {
                    let parts = value
                        .split(',')
                        .map(str::parse::<f32>)
                        .collect::<Result<Vec<_>, _>>()
                        .ok()?;
                    (parts.len() == 4).then(|| [parts[0], parts[1], parts[2], parts[3]])
                }) else {
                    eprintln!("--bounds expects x0,y0,x1,y1");
                    return 2;
                };
                options.bounds = Some(values);
                index += 2;
            }
            "--out" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--out needs a path");
                    return 2;
                };
                out = Some(PathBuf::from(value));
                index += 2;
            }
            other => {
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("shot needs a board path");
        return 2;
    };
    let loaded = match crate::cli::load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    // `--add` merges further exports into the picture, which is how two
    // formats of one design are compared in a single frame.
    let mut loaded = loaded;
    for extra in add {
        match crate::cli::load_many(std::slice::from_ref(&extra)) {
            Ok(extra) => {
                let name = loaded.board_name.clone();
                loaded = crate::cli::merge_into(loaded.board, name, extra);
            }
            Err(message) => {
                eprintln!("{message}");
                return 1;
            }
        }
    }
    let out = out.unwrap_or_else(|| PathBuf::from("shot.ppm"));
    match etcharion_render::run_snapshot(&loaded.board, options, &out) {
        Ok(()) => {
            println!("wrote {}", out.display());
            0
        }
        Err(error) => {
            eprintln!("shot: {error}");
            1
        }
    }
}

pub(crate) fn bench(args: &[String]) -> i32 {
    let mut options = etcharion_render::BenchOptions::default();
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
                    Ok(parsed) => options.preference = parsed,
                    Err(message) => {
                        eprintln!("{message}");
                        return 2;
                    }
                }
                index += 2;
            }
            "--frames" => {
                let Some(parsed) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--frames expects a positive integer");
                    return 2;
                };
                options.frames = parsed;
                index += 2;
            }
            "--size" => {
                let Some((w, h)) = args.get(index + 1).and_then(|value| value.split_once('x'))
                else {
                    eprintln!("--size expects WxH");
                    return 2;
                };
                let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) else {
                    eprintln!("--size expects WxH");
                    return 2;
                };
                options.width = w;
                options.height = h;
                index += 2;
            }
            "--all-layers" => {
                options.all_layers = true;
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

    let Some(path) = path else {
        eprintln!("bench needs a file or directory");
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

    match etcharion_render::run_bench(&loaded.board, options) {
        Ok(report) => {
            println!();
            println!("{}", report.summary());
            0
        }
        Err(error) => {
            eprintln!("bench: {error}");
            1
        }
    }
}

pub(crate) fn pick(args: &[String]) -> i32 {
    let args = match parse_pick_args(args) {
        Ok(args) => args,
        Err(code) => return code,
    };

    let loaded = match load(&args.path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let started = std::time::Instant::now();
    let index = etcharion_render::PickIndex::build(&loaded.board);
    let elapsed = started.elapsed();

    let point = pick_point(&loaded.board, args.x, args.y);
    let px = point.x.get();
    let py = point.y.get();
    let tolerance = (args.tolerance_mm * 1_000_000.0) as i64;
    let visible = vec![true; loaded.board.layers.len()];

    println!(
        "index: {} objects in {:.0} ms",
        index.len(),
        elapsed.as_secs_f64() * 1_000.0
    );
    println!(
        "point: {:.3}, {:.3} mm (tolerance {:.3} mm)",
        Nm::new(px).to_mm(),
        Nm::new(py).to_mm(),
        args.tolerance_mm
    );

    let iterations = 50u32;
    let started = std::time::Instant::now();
    let mut hits = 0u32;
    for _ in 0..iterations {
        if index
            .pick(&loaded.board, point, tolerance, &visible)
            .is_some()
        {
            hits += 1;
        }
    }
    let per_pick = started.elapsed().as_secs_f64() * 1_000.0 / f64::from(iterations);
    println!("pick: {hits}/{iterations} hits, {per_pick:.3} ms each");

    let hit = index.pick(&loaded.board, point, tolerance, &visible);
    print_pick_hit(&loaded.board, hit)
}

pub(crate) fn edit(args: &[String]) -> i32 {
    let args = match parse_edit_args(args) {
        Ok(args) => args,
        Err(code) => return code,
    };

    let mut loaded = match load(&args.path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let index = etcharion_render::PickIndex::build(&loaded.board);
    let point = pick_point(&loaded.board, args.x, args.y);
    let visible = vec![true; loaded.board.layers.len()];
    let Some(hit) = edit_target(&index, &loaded.board, point, &visible) else {
        return 1;
    };

    let layer = &loaded.board.layers[hit.layer];
    let object = &layer.objects[hit.object];
    let datum = loaded.board.origins.space();
    println!(
        "hit: {} object {} ({:?}), datum {:.3}, {:.3} mm",
        layer.name,
        hit.object,
        object.kind,
        datum.x.to_mm(),
        datum.y.to_mm()
    );

    let mut history = etcharion_ops::History::new(100);
    let before = layer.object_points(object).to_vec();

    if let Err(message) = apply_edits(&mut loaded.board, &mut history, &hit, &args) {
        eprintln!("edit: {message}");
        return 1;
    }

    report_history(&mut loaded.board, &mut history, &hit, &before);

    if let Some(output) = &args.output {
        match etcharion_project::write_board_with(
            output,
            &loaded.board_name,
            &loaded.sources,
            &loaded.board,
            etcharion_project::Extras {
                panel: loaded.panel_spec.as_ref(),
                film: loaded.film.as_ref(),
            },
        ) {
            Ok(()) => println!("wrote {}", output.display()),
            Err(error) => {
                eprintln!("edit: {error}");
                return 1;
            }
        }
    }

    0
}
