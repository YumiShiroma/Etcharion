//! Conversion and geometry commands.

use super::*;
use crate::cli::export::{board_at, write_layers, write_selected_at};
use etcharion_model::Nm;
use std::path::PathBuf;

/// The formats `export --format` writes, one writer each.
#[derive(Clone, Copy)]
enum Format {
    Gerber,
    Odb,
    Ipc,
    NcDrill,
    Dxf,
}

struct ExportSettings {
    path: PathBuf,
    output: PathBuf,
    format: Format,
}

fn parse_format(value: &str) -> Option<Format> {
    match value {
        "gerber" => Some(Format::Gerber),
        "odb" | "odbpp" => Some(Format::Odb),
        "ipc2581" | "ipc" => Some(Format::Ipc),
        "ncdrill" => Some(Format::NcDrill),
        "dxf" => Some(Format::Dxf),
        _ => None,
    }
}

fn parse_export_args(args: &[String]) -> Result<ExportSettings, i32> {
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut format = String::from("gerber");
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("-o needs a value");
                    return Err(2);
                };
                output = Some(PathBuf::from(value));
                index += 2;
            }
            "--format" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--format needs a value");
                    return Err(2);
                };
                format = value.clone();
                index += 2;
            }
            other => {
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }

    let (Some(path), Some(output)) = (path, output) else {
        eprintln!("export needs a source path and -o <dir>");
        return Err(2);
    };
    let Some(format) = parse_format(&format) else {
        eprintln!("export: unknown format `{format}`; use gerber, odb, ipc2581, ncdrill or dxf");
        return Err(2);
    };
    Ok(ExportSettings {
        path,
        output,
        format,
    })
}

pub(crate) fn export(args: &[String]) -> i32 {
    let settings = match parse_export_args(args) {
        Ok(settings) => settings,
        Err(code) => return code,
    };
    let loaded = match load(&settings.path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    match write_export(&loaded, &settings) {
        Ok(note) => {
            println!("{note}");
            0
        }
        Err(error) => {
            eprintln!("export: {error}");
            1
        }
    }
}

fn write_export(loaded: &Loaded, settings: &ExportSettings) -> Result<String, String> {
    let output = &settings.output;
    if let Err(error) = std::fs::create_dir_all(output) {
        return Err(format!("cannot create {}: {error}", output.display()));
    }
    let software = format!("Etcharion,{}", env!("CARGO_PKG_VERSION"));
    let board = &loaded.board;
    match settings.format {
        Format::Gerber => write_layers(board, output, &software)
            .map(|written| format!("wrote {written} files to {}", output.display())),
        Format::Odb => {
            let moved = board_at(board, board.origins.space());
            etcharion_odbpp::write(&moved, output)
                .map(|()| format!("wrote an ODB++ job to {}", output.display()))
                .map_err(|error| error.to_string())
        }
        Format::Ipc => {
            let target = output.join("board.xml");
            let moved = board_at(board, board.origins.space());
            etcharion_ipc2581::write(&moved, &target)
                .map(|_| format!("wrote {}", target.display()))
                .map_err(|error| error.to_string())
        }
        Format::NcDrill => {
            let drills = board
                .layers
                .iter()
                .enumerate()
                .filter(|(_, layer)| layer.kind() == etcharion_model::LayerKind::Drill)
                .map(|(index, _)| index)
                .collect::<Vec<_>>();
            if drills.is_empty() {
                return Err("no drill layers on this board".to_owned());
            }
            write_selected_at(
                board,
                output,
                &software,
                &drills,
                None,
                Some(board.origins.space()),
            )
            .map(|written| format!("wrote {written} drill files to {}", output.display()))
        }
        Format::Dxf => {
            let all = (0..board.layers.len()).collect::<Vec<_>>();
            let stem = etcharion_project::naming::sanitize(&loaded.board_name);
            let stem = if stem.is_empty() {
                "board".to_owned()
            } else {
                stem
            };
            let target = output.join(format!("{stem}.dxf"));
            let moved = board_at(board, board.origins.space());
            crate::dxf::write_dxf_with(&moved, &all, &target, None, etcharion_ui::ExportUnits::Mm)
                .map(|layers| format!("wrote one DXF ({layers} layers) to {}", target.display()))
        }
    }
}

pub(crate) fn export_with(args: &[String], format: &str) -> i32 {
    let mut forwarded = args.to_vec();
    forwarded.push("--format".to_owned());
    forwarded.push(format.to_owned());
    export(&forwarded)
}

pub(crate) fn export_3d(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut output: Option<PathBuf> = None;
    let mut format: Option<String> = None;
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
            "--format" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--format needs a value");
                    return 2;
                };
                format = Some(value.clone());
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
        eprintln!("export-3d needs a board and -o <file>");
        return 2;
    };
    let format = format.unwrap_or_else(|| {
        output
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("obj")
            .to_ascii_lowercase()
    });
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    match etcharion_project::export3d::write(&output, &format, &loaded.board) {
        Ok(mesh) => {
            println!(
                "wrote {} vertices, {} triangles to {}",
                mesh.vertices.len(),
                mesh.triangles.len(),
                output.display()
            );
            0
        }
        Err(error) => {
            eprintln!("export-3d: {error}");
            1
        }
    }
}

pub(crate) fn boolean(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut layer_index: Option<usize> = None;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--layer" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--layer expects an index");
                    return 2;
                };
                layer_index = Some(value);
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
        eprintln!("boolean needs a file or directory");
        return 2;
    };

    let loaded = match load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let layer_index = layer_index.unwrap_or_else(|| {
        loaded
            .board
            .layers
            .iter()
            .position(|layer| layer.kind() == etcharion_model::LayerKind::Copper)
            .unwrap_or(0)
    });

    let Some(layer) = loaded.board.layers.get(layer_index) else {
        eprintln!("boolean: no layer {layer_index}");
        return 1;
    };

    let started = std::time::Instant::now();
    let rings = layer
        .objects
        .iter()
        .flat_map(|object| etcharion_ops::object_rings(layer, object))
        .collect::<Vec<_>>();
    let source_rings = rings.len();

    let compounds = match etcharion_geom::boolean::union_all(&rings) {
        Ok(compounds) => compounds,
        Err(error) => {
            eprintln!("boolean: {error}");
            return 1;
        }
    };
    let elapsed = started.elapsed();

    let area: i128 = compounds
        .iter()
        .map(|compound| {
            etcharion_geom::boolean::area(&compound.outer)
                - compound
                    .holes
                    .iter()
                    .map(|hole| etcharion_geom::boolean::area(hole))
                    .sum::<i128>()
        })
        .sum();
    let holes: usize = compounds.iter().map(|compound| compound.holes.len()).sum();

    println!("layer: {} ({:?})", layer.name, layer.kind());
    println!("rings in: {source_rings}");
    println!("compounds out: {} ({holes} holes)", compounds.len());
    println!(
        "area: {:.3} mm2 in {:.0} ms",
        area as f64 / 1e12,
        elapsed.as_secs_f64() * 1_000.0
    );
    if let Some(bounds) = etcharion_geom::boolean::bounds(&compounds) {
        println!(
            "bounds: {:.3} x {:.3} mm",
            bounds.width().to_mm(),
            bounds.height().to_mm()
        );
    }
    0
}

/// What the boolean command was asked for.
struct BooleanArgs {
    paths: Vec<String>,
    json: bool,
    subject_layer: Option<usize>,
    cutter_layer: Option<usize>,
}

fn parse_boolean_args(args: &[String]) -> Result<BooleanArgs, i32> {
    let mut paths = Vec::new();
    let mut json = false;
    let mut subject_layer: Option<usize> = None;
    let mut cutter_layer: Option<usize> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            "--subject-layer" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--subject-layer expects an index");
                    return Err(2);
                };
                subject_layer = Some(value);
                index += 2;
            }
            "--cutter-layer" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--cutter-layer expects an index");
                    return Err(2);
                };
                cutter_layer = Some(value);
                index += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return Err(2);
            }
            other => {
                paths.push(other.to_owned());
                index += 1;
            }
        }
    }
    if paths.len() != 2 {
        eprintln!("expected <subject> <cutter>");
        return Err(2);
    }
    Ok(BooleanArgs {
        paths,
        json,
        subject_layer,
        cutter_layer,
    })
}

/// The requested layer, else the first copper one, else the first non-empty.
fn pick_layer(board: &etcharion_model::Board, requested: Option<usize>) -> Option<usize> {
    requested
        .or_else(|| {
            board
                .layers
                .iter()
                .position(|layer| layer.kind() == etcharion_model::LayerKind::Copper)
        })
        .or_else(|| board.layers.iter().position(|layer| !layer.is_empty()))
}

/// The two boards and the layer each operation reads.
fn load_boolean_sides(
    paths: &[String],
    subject_layer: Option<usize>,
    cutter_layer: Option<usize>,
) -> Result<(Loaded, usize, Loaded, usize), i32> {
    let subject = match load(std::path::Path::new(&paths[0])) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return Err(1);
        }
    };
    let cutter = match load(std::path::Path::new(&paths[1])) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return Err(1);
        }
    };
    let (Some(subject_index), Some(cutter_index)) = (
        pick_layer(&subject.board, subject_layer),
        pick_layer(&cutter.board, cutter_layer),
    ) else {
        eprintln!("no copper layer to operate on");
        return Err(1);
    };
    if subject.board.layers.get(subject_index).is_none() {
        eprintln!("no subject layer {subject_index}");
        return Err(1);
    }
    if cutter.board.layers.get(cutter_index).is_none() {
        eprintln!("no cutter layer {cutter_index}");
        return Err(1);
    }
    Ok((subject, subject_index, cutter, cutter_index))
}

/// Every outline of a layer, object by object.
fn layer_rings(layer: &etcharion_model::Layer) -> Vec<Vec<etcharion_model::Point>> {
    layer
        .objects
        .iter()
        .flat_map(|object| etcharion_ops::object_rings(layer, object))
        .collect()
}

/// Signed area of a compound set, holes subtracted.
fn compound_area(compounds: &[etcharion_geom::boolean::Compound]) -> i128 {
    compounds
        .iter()
        .map(|compound| {
            etcharion_geom::boolean::area(&compound.outer)
                - compound
                    .holes
                    .iter()
                    .map(|hole| etcharion_geom::boolean::area(hole))
                    .sum::<i128>()
        })
        .sum()
}

/// Everything the boolean report states, measured once.
struct BooleanReport {
    subject_rings: usize,
    cutter_rings: usize,
    compounds: Vec<etcharion_geom::boolean::Compound>,
    area: i128,
    bounds: Option<[f64; 4]>,
    elapsed_ms: f64,
}

/// Prints the result as JSON or as one line and its bounds.
fn print_boolean_report(json: bool, op: etcharion_geom::BooleanOp, report: &BooleanReport) -> i32 {
    let BooleanReport {
        subject_rings,
        cutter_rings,
        compounds,
        area,
        bounds,
        elapsed_ms,
    } = report;
    if json {
        let value = serde_json::json!({
            "operation": format!("{op:?}").to_lowercase(),
            "subject_rings": subject_rings,
            "cutter_rings": cutter_rings,
            "compounds": compounds.len(),
            "area_mm2": *area as f64 / 1e12,
            "bbox_mm": bounds,
            "elapsed_ms": elapsed_ms,
        });
        return match serde_json::to_string_pretty(&value) {
            Ok(text) => {
                println!("{text}");
                0
            }
            Err(error) => {
                eprintln!("boolean: {error}");
                1
            }
        };
    }
    println!(
        "{op:?}: {subject_rings} subject rings, {cutter_rings} cutter rings -> {} compounds, {:.3} mm2 in {elapsed_ms:.0} ms",
        compounds.len(),
        *area as f64 / 1e12,
    );
    if let Some([min_x, min_y, max_x, max_y]) = bounds {
        println!("  bounds: {:.3} × {:.3} mm", max_x - min_x, max_y - min_y);
    }
    0
}

pub(crate) fn boolean_between(args: &[String], op: etcharion_geom::BooleanOp) -> i32 {
    let args = match parse_boolean_args(args) {
        Ok(args) => args,
        Err(code) => return code,
    };
    let (subject, subject_index, cutter, cutter_index) =
        match load_boolean_sides(&args.paths, args.subject_layer, args.cutter_layer) {
            Ok(sides) => sides,
            Err(code) => return code,
        };
    let subject_rings = layer_rings(&subject.board.layers[subject_index]);
    let cutter_rings = layer_rings(&cutter.board.layers[cutter_index]);

    let started = std::time::Instant::now();
    let compounds = match etcharion_geom::boolean::boolean(&subject_rings, &cutter_rings, op) {
        Ok(compounds) => compounds,
        Err(error) => {
            eprintln!("boolean: {error}");
            return 1;
        }
    };
    let area = compound_area(&compounds);
    let bounds = etcharion_geom::boolean::bounds(&compounds).map(|bounds| {
        [
            bounds.min().x.to_mm(),
            bounds.min().y.to_mm(),
            bounds.max().x.to_mm(),
            bounds.max().y.to_mm(),
        ]
    });
    print_boolean_report(
        args.json,
        op,
        &BooleanReport {
            subject_rings: subject_rings.len(),
            cutter_rings: cutter_rings.len(),
            compounds,
            area,
            bounds,
            elapsed_ms: started.elapsed().as_secs_f64() * 1_000.0,
        },
    )
}

pub(crate) fn pour(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut layer_index: Option<usize> = None;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--layer" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--layer expects an index");
                    return 2;
                };
                layer_index = Some(value);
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
        eprintln!("pour needs a file or directory");
        return 2;
    };

    let mut loaded = match load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let layer_index = layer_index.unwrap_or_else(|| {
        loaded
            .board
            .layers
            .iter()
            .position(|layer| layer.kind() == etcharion_model::LayerKind::Copper)
            .unwrap_or(0)
    });

    let mut history = etcharion_ops::History::new(10);
    let started = std::time::Instant::now();
    let summary = match etcharion_ops::pour_layer(&mut loaded.board, &mut history, layer_index) {
        Ok(summary) => summary,
        Err(error) => {
            eprintln!("pour: {error}");
            return 1;
        }
    };
    let elapsed = started.elapsed();

    println!(
        "layer {layer_index}: {} rings -> {} regions, {} holes in {:.0} ms",
        summary.sources,
        summary.compounds,
        summary.holes,
        elapsed.as_secs_f64() * 1_000.0
    );

    if let Some(output) = output {
        let layer = &loaded.board.layers[layer_index];
        let text = etcharion_gerber::gerber_text(
            layer,
            &format!("Etcharion,{}", env!("CARGO_PKG_VERSION")),
        );
        match std::fs::write(&output, text) {
            Ok(()) => println!("wrote {}", output.display()),
            Err(error) => {
                eprintln!("pour: cannot write {}: {error}", output.display());
                return 1;
            }
        }
    }

    0
}

pub(crate) fn project(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("write") => project_write(&args[1..]),
        Some("read") => project_read(&args[1..]),
        _ => {
            eprintln!("project needs `write <path> -o <file>` or `read <file>`");
            2
        }
    }
}

pub(crate) fn project_write(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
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
    match etcharion_project::write_board_with(
        &output,
        &loaded.board_name,
        &sources,
        &loaded.board,
        etcharion_project::Extras {
            panel: loaded.panel_spec.as_ref(),
            film: loaded.film.as_ref(),
        },
    ) {
        Ok(()) => {
            println!(
                "wrote {} ({} sources, {} objects)",
                output.display(),
                sources.len(),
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

pub(crate) fn project_read(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("project read needs a file");
        return 2;
    };

    match etcharion_project::read(std::path::Path::new(path)) {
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

/// Writes the generated paste layers and returns how many files were written.
/// The datum the stencil output reads from, for the report.
///
/// The readout in Stencil mode makes the same choice: its own origin when set,
/// else the project one.
fn datum_name(board: &etcharion_model::Board) -> &'static str {
    if board.origins.stencil().is_some() {
        "stencil origin"
    } else {
        "space origin"
    }
}

pub(crate) fn write_paste(
    board: &etcharion_model::Board,
    output: &std::path::Path,
) -> Result<usize, String> {
    std::fs::create_dir_all(output)
        .map_err(|error| format!("cannot create {}: {error}", output.display()))?;
    let paste = board
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.kind() == etcharion_model::LayerKind::Paste)
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    if paste.is_empty() {
        return Err("no paste layers were generated".to_owned());
    }
    // A stencil order reads from the stencil datum when the operator set one;
    // without it the project origin is the datum, exactly as the readout shows.
    crate::cli::export::write_selected_at(
        board,
        output,
        "etcharion",
        &paste,
        None,
        Some(board.origins.stencil_or_grid()),
    )
}

pub(crate) fn stencil_cli(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut expansion_mm = 0.05_f64;
    let mut thickness_mm = 0.12_f64;
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--expansion" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--expansion expects millimetres");
                    return 2;
                };
                expansion_mm = value;
                index += 2;
            }
            "--thickness" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--thickness expects millimetres");
                    return 2;
                };
                thickness_mm = value;
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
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
                path = Some(other);
                index += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("stencil needs a file or directory");
        return 2;
    };
    let mut loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let summary = match etcharion_ops::generate_paste(
        &mut loaded.board,
        (expansion_mm * 1e6) as i64,
        (thickness_mm * 1e6) as i64,
    ) {
        Ok(summary) => summary,
        Err(error) => {
            eprintln!("stencil: {error}");
            return 1;
        }
    };
    if json {
        let value = serde_json::json!({
            "pads": summary.pads,
            "layers": summary.layers,
            "min_area_ratio": summary.min_area_ratio,
            "below_area": summary.below_area,
            "below_aspect": summary.below_aspect,
            "datum": datum_name(&loaded.board),
        });
        match serde_json::to_string_pretty(&value) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("stencil: {error}");
                return 1;
            }
        }
    } else {
        println!(
            "stencil: {} pads on {} layers, min area {:.2}, {} below area, {} below aspect, coordinates from the {}",
            summary.pads,
            summary.layers,
            summary.min_area_ratio,
            summary.below_area,
            summary.below_aspect,
            datum_name(&loaded.board)
        );
    }
    if let Some(output) = output {
        match write_paste(&loaded.board, &output) {
            Ok(written) => println!("wrote {written} paste layers to {}", output.display()),
            Err(error) => {
                eprintln!("stencil: {error}");
                return 1;
            }
        }
    }
    0
}

pub(crate) fn stackup(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("stackup needs a file or directory");
        return 2;
    };

    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let stackup = etcharion_model::Stackup::auto_build(&loaded.board);
    println!(
        "stackup: {} rows, {} copper, {:.3} mm total",
        stackup.layers.len(),
        stackup.copper_count(),
        stackup.total_thickness().to_mm()
    );
    for row in &stackup.layers {
        println!(
            "  {:<24} {:?}  {:>8.4} mm  {}",
            row.name,
            row.kind,
            Nm::new(row.thickness_nm).to_mm(),
            row.material
        );
    }

    let issues = stackup.validate(&loaded.board);
    if issues.is_empty() {
        println!("validation: clean");
        0
    } else {
        for issue in &issues {
            println!("  issue: {issue:?}");
        }
        println!("validation: {} issues", issues.len());
        1
    }
}
