//! GPU probe, viewer and headless bench.

use super::*;
use etcharion_render::{GpuPreference, ProbeOptions, list_adapters, run_probe};
use std::path::PathBuf;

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

/// What the view command was asked for.
struct ViewArgs {
    path: PathBuf,
    preference: GpuPreference,
    language: String,
    vsync: bool,
    exit_after: Option<u32>,
    zoom: f32,
    labels: bool,
}

/// Reads the view command's options.
fn parse_view_args(args: &[String]) -> Result<ViewArgs, i32> {
    let mut parsed = ViewArgs {
        path: PathBuf::new(),
        preference: GpuPreference::default(),
        language: std::env::var("ETCHARION_LANG").unwrap_or_else(|_| "en".to_owned()),
        vsync: true,
        exit_after: None,
        zoom: 1.0,
        labels: false,
    };
    let mut path = None;
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        let value = || args.get(index + 1);
        match argument {
            "--gpu" => {
                let Some(value) = value() else {
                    eprintln!("--gpu needs a value");
                    return Err(2);
                };
                parsed.preference = value.parse::<GpuPreference>().map_err(|message| {
                    eprintln!("{message}");
                    2
                })?;
                index += 2;
            }
            "--lang" => {
                let Some(value) = value() else {
                    eprintln!("--lang needs a value");
                    return Err(2);
                };
                parsed.language = value.clone();
                index += 2;
            }
            "--frames" => {
                let Some(frames) = value().and_then(|value| value.parse().ok()) else {
                    eprintln!("--frames expects a positive integer");
                    return Err(2);
                };
                parsed.exit_after = Some(frames);
                index += 2;
            }
            "--no-vsync" => {
                parsed.vsync = false;
                index += 1;
            }
            "--labels" => {
                parsed.labels = true;
                index += 1;
            }
            "--zoom" => {
                let Some(zoom) = value().and_then(|value| value.parse().ok()) else {
                    eprintln!("--zoom expects a factor");
                    return Err(2);
                };
                parsed.zoom = zoom;
                index += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return Err(2);
            }
            other => {
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("view needs a file or directory");
        return Err(2);
    };
    parsed.path = path;
    Ok(parsed)
}

pub(crate) fn view(args: &[String]) -> i32 {
    let parsed = match parse_view_args(args) {
        Ok(parsed) => parsed,
        Err(code) => return code,
    };
    // A window that waits two minutes for a board is the block the interface
    // rule forbids. The board is loaded after the window is up, unless this run
    // exits after a fixed number of frames, where the loaded board is the point.
    let deferred = parsed.exit_after.is_none();
    let startup = match startup(&parsed.path, deferred) {
        Ok(startup) => startup,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let open: etcharion_ui::OpenHook = std::sync::Arc::new(
        |paths: &[std::path::PathBuf],
         open: Option<(std::sync::Arc<etcharion_model::Board>, String)>| {
            let mut loaded = crate::cli::load_many(paths)?;
            if let Some((board, name)) = open {
                loaded = crate::cli::merge_into((*board).clone(), name, loaded);
            }
            Ok(etcharion_ui::OpenedBoard {
                board: loaded.board,
                name: loaded.board_name,
                sources: loaded.sources,
                panel_spec: loaded.panel_spec,
                film: loaded.film,
            })
        },
    );
    let (board, name, sources) = match startup {
        Startup::Now(loaded) => (loaded.board, loaded.board_name, loaded.sources),
        Startup::Later => (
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
        sources,
        path: Some(parsed.path.clone()),
        open: if deferred {
            vec![parsed.path]
        } else {
            Vec::new()
        },
    };
    if deferred {
        options.title = "Etcharion".to_owned();
    }
    match etcharion_ui::run(board, options, open, export_hook(), print_hook()) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("view: {message}");
            1
        }
    }
}

/// Writes a board in the format the export dialog chose, through the writers
/// the application owns.
fn export_hook() -> etcharion_ui::ExportHook {
    std::sync::Arc::new(
        |board: &etcharion_model::Board,
         layers: &[usize],
         format: etcharion_ui::ExportFormat,
         path: &std::path::Path,
         progress: &etcharion_ui::Progress|
         -> Result<usize, String> {
            match format {
                etcharion_ui::ExportFormat::Gerber => crate::cli::export::write_selected_with(
                    board,
                    path,
                    "etcharion",
                    layers,
                    Some(progress),
                ),
                etcharion_ui::ExportFormat::Odb => {
                    if progress.cancelled() {
                        return Err("cancelled".to_owned());
                    }
                    etcharion_odbpp::write(board, path)
                        .map(|()| {
                            progress.advance();
                            board.layers.len()
                        })
                        .map_err(|error| error.to_string())
                }
                etcharion_ui::ExportFormat::Ipc => {
                    if progress.cancelled() {
                        return Err("cancelled".to_owned());
                    }
                    etcharion_ipc2581::write(board, path)
                        .map(|()| {
                            progress.advance();
                            1
                        })
                        .map_err(|error| error.to_string())
                }
                etcharion_ui::ExportFormat::Dxf => {
                    crate::dxf::write_dxf_with(board, layers, path, Some(progress))
                }
                etcharion_ui::ExportFormat::NcDrill => {
                    let drills = layers
                        .iter()
                        .copied()
                        .filter(|index| {
                            board.layers.get(*index).is_some_and(|layer| {
                                layer.kind() == etcharion_model::LayerKind::Drill
                            })
                        })
                        .collect::<Vec<_>>();
                    if drills.is_empty() {
                        return Err("no drill layers on this board".to_owned());
                    }
                    crate::cli::export::write_selected_with(
                        board,
                        path,
                        "etcharion",
                        &drills,
                        Some(progress),
                    )
                }
            }
        },
    )
}

/// Writes the selected layers as a PDF through the application's plotter.
fn print_hook() -> etcharion_ui::PrintHook {
    std::sync::Arc::new(
        |board: &etcharion_model::Board, options: &etcharion_ui::PrintOptions| {
            let ours = crate::print::PrintOptions {
                layers: options.layers.clone(),
                colour: options.colour,
                placement: options.placement,
                landscape: options.landscape,
                scale: options.scale,
                separate: options.separate,
                rotate: options.rotate,
                mirror: options.mirror,
                tile: options.tile,
                path: options.path.clone(),
                printer: options.printer,
            };
            crate::print::write_pdf(board, &ours)
        },
    )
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

/// What the pick command was asked for.
struct PickArgs {
    x: Option<f64>,
    y: Option<f64>,
    tolerance_mm: f64,
    path: PathBuf,
}

fn parse_pick_args(args: &[String]) -> Result<PickArgs, i32> {
    let mut x: Option<f64> = None;
    let mut y: Option<f64> = None;
    let mut tolerance_mm = 0.05f64;
    let mut path: Option<PathBuf> = None;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--x" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--x expects millimetres");
                    return Err(2);
                };
                x = Some(value);
                index += 2;
            }
            "--y" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--y expects millimetres");
                    return Err(2);
                };
                y = Some(value);
                index += 2;
            }
            "--tolerance" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--tolerance expects millimetres");
                    return Err(2);
                };
                tolerance_mm = value;
                index += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return Err(2);
            }
            other => {
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }

    let Some(path) = path else {
        eprintln!("pick needs a file or directory");
        return Err(2);
    };
    Ok(PickArgs {
        x,
        y,
        tolerance_mm,
        path,
    })
}

/// The point the command probes: the flags, or the board centre.
fn pick_point(
    board: &etcharion_model::Board,
    x: Option<f64>,
    y: Option<f64>,
) -> etcharion_model::Point {
    let bounds = board
        .bounds()
        .unwrap_or_else(|| etcharion_model::BBox::from_point(etcharion_model::Point::ORIGIN));
    let centre = [bounds.centre().x.get(), bounds.centre().y.get()];
    let px = x.map_or(centre[0], |value| (value * 1_000_000.0) as i64);
    let py = y.map_or(centre[1], |value| (value * 1_000_000.0) as i64);
    etcharion_model::Point::new(etcharion_model::Nm::new(px), etcharion_model::Nm::new(py))
}

/// Prints the hit and returns the exit code: 0 found, 1 nothing.
fn print_pick_hit(board: &etcharion_model::Board, hit: Option<etcharion_render::Hit>) -> i32 {
    let Some(hit) = hit else {
        println!("hit: nothing");
        return 1;
    };
    let layer = &board.layers[hit.layer];
    let object = &layer.objects[hit.object];
    let bounds = layer.object_bounds_geometry(object);
    println!(
        "hit: layer {} ({:?}), object {} ({:?}), D{}, {:.3} x {:.3} mm",
        layer.name,
        layer.kind(),
        hit.object,
        object.kind,
        object.aperture,
        bounds.map_or(0.0, |b| b.width().get() as f64 / 1_000_000.0),
        bounds.map_or(0.0, |b| b.height().get() as f64 / 1_000_000.0),
    );
    0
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
        px as f64 / 1_000_000.0,
        py as f64 / 1_000_000.0,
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

/// What the edit command was asked for.
struct EditArgs {
    x: Option<f64>,
    y: Option<f64>,
    rotate_deg: f64,
    nudge_mm: f64,
    width_mm: Option<f64>,
    output: Option<PathBuf>,
    path: PathBuf,
}

fn parse_edit_args(args: &[String]) -> Result<EditArgs, i32> {
    let mut x: Option<f64> = None;
    let mut y: Option<f64> = None;
    let mut rotate_deg = 0.0f64;
    let mut nudge_mm = 0.0f64;
    let mut width_mm: Option<f64> = None;
    let mut output: Option<PathBuf> = None;
    let mut path: Option<PathBuf> = None;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--x" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--x expects millimetres");
                    return Err(2);
                };
                x = Some(value);
                index += 2;
            }
            "--y" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--y expects millimetres");
                    return Err(2);
                };
                y = Some(value);
                index += 2;
            }
            "--rotate" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--rotate expects degrees");
                    return Err(2);
                };
                rotate_deg = value;
                index += 2;
            }
            "--nudge" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--nudge expects millimetres");
                    return Err(2);
                };
                nudge_mm = value;
                index += 2;
            }
            "--width" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--width expects millimetres");
                    return Err(2);
                };
                width_mm = Some(value);
                index += 2;
            }
            "-o" | "--output" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("-o needs a value");
                    return Err(2);
                };
                output = Some(PathBuf::from(value));
                index += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return Err(2);
            }
            other => {
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }

    let Some(path) = path else {
        eprintln!("edit needs a file or directory");
        return Err(2);
    };
    Ok(EditArgs {
        x,
        y,
        rotate_deg,
        nudge_mm,
        width_mm,
        output,
        path,
    })
}

/// The object to edit: the pick, or the first flash when the pick misses.
///
/// Headless runs need a deterministic target when the caller has no idea where
/// the copper is; the first flash is as good as any.
fn edit_target(
    index: &etcharion_render::PickIndex,
    board: &etcharion_model::Board,
    point: etcharion_model::Point,
    visible: &[bool],
) -> Option<etcharion_render::Hit> {
    if let Some(hit) = index.pick(board, point, 50_000, visible) {
        return Some(hit);
    }
    let bounds = board
        .bounds()
        .unwrap_or_else(|| etcharion_model::BBox::from_point(etcharion_model::Point::ORIGIN));
    let fallback = index.query(
        board,
        bounds.min(),
        bounds.max(),
        visible,
        Some(etcharion_model::ObjectKind::Flash),
        1,
    );
    let hit = fallback.first().copied();
    if let Some(hit) = hit {
        println!(
            "no object at {:.3}, {:.3} mm; using the first flash",
            point.x.get() as f64 / 1e6,
            point.y.get() as f64 / 1e6
        );
        return Some(hit);
    }
    eprintln!(
        "edit: nothing at {:.3}, {:.3} mm",
        point.x.get() as f64 / 1e6,
        point.y.get() as f64 / 1e6
    );
    None
}

/// Runs the requested edits as one history step each.
fn apply_edits(
    board: &mut etcharion_model::Board,
    history: &mut etcharion_ops::History,
    hit: &etcharion_render::Hit,
    args: &EditArgs,
    pivot: etcharion_model::Point,
) -> Result<(), &'static str> {
    if args.rotate_deg != 0.0
        && etcharion_ops::rotate(
            board,
            history,
            hit.layer,
            &[hit.object],
            pivot,
            args.rotate_deg,
        )
        .is_err()
    {
        return Err("rotate failed");
    }
    if args.nudge_mm != 0.0
        && etcharion_ops::translate(
            board,
            history,
            hit.layer,
            &[hit.object],
            etcharion_model::Nm::new((args.nudge_mm * 1_000_000.0) as i64),
            etcharion_model::Nm::ZERO,
        )
        .is_err()
    {
        return Err("move failed");
    }
    if let Some(width) = args.width_mm
        && etcharion_ops::set_width(
            board,
            history,
            hit.layer,
            &[hit.object],
            etcharion_model::Nm::new((width * 1_000_000.0) as i64),
        )
        .is_err()
    {
        return Err("width change failed");
    }
    Ok(())
}

/// The edited point count, then one undo and one redo as a history check.
fn report_history(
    board: &mut etcharion_model::Board,
    history: &mut etcharion_ops::History,
    hit: &etcharion_render::Hit,
    before: &[etcharion_model::Point],
) {
    let after = board.layers[hit.layer]
        .object_points(&board.layers[hit.layer].objects[hit.object])
        .to_vec();
    println!(
        "edited: {} points before, {} after",
        before.len(),
        after.len()
    );

    let undone = history.undo(board).is_some();
    let restored = board.layers[hit.layer]
        .object_points(&board.layers[hit.layer].objects[hit.object])
        .to_vec();
    let redo_ok = history.redo(board).is_some();
    println!(
        "history: undo={undone} restores={} redo={redo_ok} depth={}",
        restored == before,
        history.depth()
    );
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
    let pivot = layer
        .object_bounds(object)
        .map_or(etcharion_model::Point::ORIGIN, |bounds| bounds.centre());
    println!(
        "hit: {} object {} ({:?}), centre {:.3}, {:.3} mm",
        layer.name,
        hit.object,
        object.kind,
        pivot.x.get() as f64 / 1e6,
        pivot.y.get() as f64 / 1e6
    );

    let mut history = etcharion_ops::History::new(100);
    let before = layer.object_points(object).to_vec();

    if let Err(message) = apply_edits(&mut loaded.board, &mut history, &hit, &args, pivot) {
        eprintln!("edit: {message}");
        return 1;
    }

    report_history(&mut loaded.board, &mut history, &hit, &before);

    if let Some(output) = &args.output {
        match etcharion_project::write_board(
            output,
            &loaded.board_name,
            &loaded.sources,
            &loaded.board,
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

/// What the window opens on: a loaded board, or the promise of one.
enum Startup {
    /// Read before the window, which is what a frame-limited run needs.
    Now(Box<crate::cli::load::Loaded>),
    /// Read after the window is up, so the interface never waits.
    Later,
}

/// Reads the board now, or says the window should do it after opening.
fn startup(path: &std::path::Path, deferred: bool) -> Result<Startup, String> {
    if deferred {
        return Ok(Startup::Later);
    }
    let loaded = load(path)?;
    println!("{}", loaded.summary);
    Ok(Startup::Now(Box::new(loaded)))
}
