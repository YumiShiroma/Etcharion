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

pub(crate) fn view(args: &[String]) -> i32 {
    let mut preference = GpuPreference::default();
    let mut language = std::env::var("ETCHARION_LANG").unwrap_or_else(|_| "en".to_owned());
    let mut exit_after = None;
    let mut vsync = true;
    let mut zoom = 1.0f32;
    let mut labels = false;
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
                    Ok(parsed) => preference = parsed,
                    Err(message) => {
                        eprintln!("{message}");
                        return 2;
                    }
                }
                index += 2;
            }
            "--lang" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--lang needs a value");
                    return 2;
                };
                language = value.clone();
                index += 2;
            }
            "--frames" => {
                let Some(frames) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--frames expects a positive integer");
                    return 2;
                };
                exit_after = Some(frames);
                index += 2;
            }
            "--no-vsync" => {
                vsync = false;
                index += 1;
            }
            "--labels" => {
                labels = true;
                index += 1;
            }
            "--zoom" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--zoom expects a factor");
                    return 2;
                };
                zoom = value;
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

    let open: etcharion_ui::OpenHook = std::sync::Arc::new(|paths: &[std::path::PathBuf]| {
        let loaded = crate::cli::load_many(paths)?;
        Ok(etcharion_ui::OpenedBoard {
            board: loaded.board,
            name: loaded.board_name,
            sources: loaded.sources,
        })
    });
    let export = export_hook();
    let print = print_hook();
    match etcharion_ui::run(
        loaded.board,
        etcharion_ui::ViewOptions {
            preference,
            title: format!("Etcharion — {}", loaded.board_name),
            language,
            vsync,
            exit_after,
            zoom,
            labels,
            sources: loaded.sources,
            path: Some(path.clone()),
        },
        open,
        export,
        print,
    ) {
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
         path: &std::path::Path|
         -> Result<usize, String> {
            match format {
                etcharion_ui::ExportFormat::Gerber => {
                    crate::cli::export::write_selected(board, path, "etcharion", layers)
                }
                etcharion_ui::ExportFormat::Odb => etcharion_odbpp::write(board, path)
                    .map(|()| board.layers.len())
                    .map_err(|error| error.to_string()),
                etcharion_ui::ExportFormat::Ipc => etcharion_ipc2581::write(board, path)
                    .map(|()| 1)
                    .map_err(|error| error.to_string()),
                etcharion_ui::ExportFormat::Dxf => crate::dxf::write_dxf(board, layers, path),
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
                    crate::cli::export::write_selected(board, path, "etcharion", &drills)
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
                    return 2;
                };
                x = Some(value);
                index += 2;
            }
            "--y" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--y expects millimetres");
                    return 2;
                };
                y = Some(value);
                index += 2;
            }
            "--tolerance" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--tolerance expects millimetres");
                    return 2;
                };
                tolerance_mm = value;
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
        eprintln!("pick needs a file or directory");
        return 2;
    };

    let loaded = match load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let started = std::time::Instant::now();
    let index = etcharion_render::PickIndex::build(&loaded.board);
    let elapsed = started.elapsed();

    let bounds = loaded
        .board
        .bounds()
        .unwrap_or_else(|| etcharion_model::BBox::from_point(etcharion_model::Point::ORIGIN));
    let centre = [bounds.centre().x.get(), bounds.centre().y.get()];
    let px = x.map_or(centre[0], |value| (value * 1_000_000.0) as i64);
    let py = y.map_or(centre[1], |value| (value * 1_000_000.0) as i64);
    let point =
        etcharion_model::Point::new(etcharion_model::Nm::new(px), etcharion_model::Nm::new(py));
    let visible = vec![true; loaded.board.layers.len()];
    let tolerance = (tolerance_mm * 1_000_000.0) as i64;

    println!(
        "index: {} objects in {:.0} ms",
        index.len(),
        elapsed.as_secs_f64() * 1_000.0
    );
    println!(
        "point: {:.3}, {:.3} mm (tolerance {:.3} mm)",
        px as f64 / 1_000_000.0,
        py as f64 / 1_000_000.0,
        tolerance_mm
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

    match index.pick(&loaded.board, point, tolerance, &visible) {
        Some(hit) => {
            let layer = &loaded.board.layers[hit.layer];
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
        None => {
            println!("hit: nothing");
            1
        }
    }
}

pub(crate) fn edit(args: &[String]) -> i32 {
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
                    return 2;
                };
                x = Some(value);
                index += 2;
            }
            "--y" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--y expects millimetres");
                    return 2;
                };
                y = Some(value);
                index += 2;
            }
            "--rotate" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--rotate expects degrees");
                    return 2;
                };
                rotate_deg = value;
                index += 2;
            }
            "--nudge" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--nudge expects millimetres");
                    return 2;
                };
                nudge_mm = value;
                index += 2;
            }
            "--width" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--width expects millimetres");
                    return 2;
                };
                width_mm = Some(value);
                index += 2;
            }
            "-o" | "--output" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("-o needs a value");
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
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }

    let Some(path) = path else {
        eprintln!("edit needs a file or directory");
        return 2;
    };

    let mut loaded = match load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let index = etcharion_render::PickIndex::build(&loaded.board);
    let bounds = loaded
        .board
        .bounds()
        .unwrap_or_else(|| etcharion_model::BBox::from_point(etcharion_model::Point::ORIGIN));
    let centre = [bounds.centre().x.get(), bounds.centre().y.get()];
    let px = x.map_or(centre[0], |value| (value * 1_000_000.0) as i64);
    let py = y.map_or(centre[1], |value| (value * 1_000_000.0) as i64);
    let point =
        etcharion_model::Point::new(etcharion_model::Nm::new(px), etcharion_model::Nm::new(py));
    let visible = vec![true; loaded.board.layers.len()];

    let hit = match index.pick(&loaded.board, point, 50_000, &visible) {
        Some(hit) => hit,
        None => {
            // Headless runs need a deterministic target when the caller has no
            // idea where the copper is; the first flash is as good as any.
            let bounds = loaded.board.bounds().unwrap_or_else(|| {
                etcharion_model::BBox::from_point(etcharion_model::Point::ORIGIN)
            });
            let fallback = index.query(
                &loaded.board,
                bounds.min(),
                bounds.max(),
                &visible,
                Some(etcharion_model::ObjectKind::Flash),
                1,
            );
            match fallback.first() {
                Some(hit) => {
                    println!(
                        "no object at {:.3}, {:.3} mm; using the first flash",
                        px as f64 / 1e6,
                        py as f64 / 1e6
                    );
                    *hit
                }
                None => {
                    eprintln!(
                        "edit: nothing at {:.3}, {:.3} mm",
                        px as f64 / 1e6,
                        py as f64 / 1e6
                    );
                    return 1;
                }
            }
        }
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

    if rotate_deg != 0.0
        && etcharion_ops::rotate(
            &mut loaded.board,
            &mut history,
            hit.layer,
            &[hit.object],
            pivot,
            rotate_deg,
        )
        .is_err()
    {
        eprintln!("edit: rotate failed");
        return 1;
    }
    if nudge_mm != 0.0
        && etcharion_ops::translate(
            &mut loaded.board,
            &mut history,
            hit.layer,
            &[hit.object],
            etcharion_model::Nm::new((nudge_mm * 1_000_000.0) as i64),
            etcharion_model::Nm::ZERO,
        )
        .is_err()
    {
        eprintln!("edit: move failed");
        return 1;
    }
    if let Some(width) = width_mm
        && etcharion_ops::set_width(
            &mut loaded.board,
            &mut history,
            hit.layer,
            &[hit.object],
            etcharion_model::Nm::new((width * 1_000_000.0) as i64),
        )
        .is_err()
    {
        eprintln!("edit: width change failed");
        return 1;
    }

    let after = loaded.board.layers[hit.layer]
        .object_points(&loaded.board.layers[hit.layer].objects[hit.object])
        .to_vec();
    println!(
        "edited: {} points before, {} after",
        before.len(),
        after.len()
    );

    let undone = history.undo(&mut loaded.board).is_some();
    let restored = loaded.board.layers[hit.layer]
        .object_points(&loaded.board.layers[hit.layer].objects[hit.object])
        .to_vec();
    let redo_ok = history.redo(&mut loaded.board).is_some();
    println!(
        "history: undo={undone} restores={} redo={redo_ok} depth={}",
        restored == before,
        history.depth()
    );

    if let Some(output) = output {
        match etcharion_project::write_board(
            &output,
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
