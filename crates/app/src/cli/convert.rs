//! Conversion and geometry commands.

use super::*;
use std::path::PathBuf;

pub(crate) fn export(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut format = String::from("gerber");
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
            "--format" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--format needs a value");
                    return 2;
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
        return 2;
    };

    let loaded = match load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    if let Err(error) = std::fs::create_dir_all(&output) {
        eprintln!("export: cannot create {}: {error}", output.display());
        return 1;
    }

    match format.as_str() {
        "odb" | "odbpp" => {
            return match etcharion_odbpp::write(&loaded.board, &output) {
                Ok(()) => {
                    println!("wrote an ODB++ job to {}", output.display());
                    0
                }
                Err(error) => {
                    eprintln!("export: {error}");
                    1
                }
            };
        }
        "ipc2581" | "ipc" => {
            let target = output.join("board.xml");
            return match etcharion_ipc2581::write(&loaded.board, &target) {
                Ok(()) => {
                    println!("wrote {}", target.display());
                    0
                }
                Err(error) => {
                    eprintln!("export: {error}");
                    1
                }
            };
        }
        _ => {}
    }

    let software = format!("Etcharion,{}", env!("CARGO_PKG_VERSION"));
    let mut written = 0;

    for layer in &loaded.board.layers {
        let drill = layer.kind == etcharion_model::LayerKind::Drill;
        let text = if drill {
            etcharion_excellon::excellon_text(layer)
        } else {
            etcharion_gerber::gerber_text(layer, &software)
        };
        let extension = if drill { "drl" } else { "gbr" };
        let target = output.join(std::path::Path::new(&layer.name).with_extension(extension));
        if let Err(error) = std::fs::write(&target, text) {
            eprintln!("export: cannot write {}: {error}", target.display());
            return 1;
        }
        written += 1;
    }

    println!("wrote {written} files to {}", output.display());
    0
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
            .position(|layer| layer.kind == etcharion_model::LayerKind::Copper)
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

    println!("layer: {} ({:?})", layer.name, layer.kind);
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
            bounds.width().get() as f64 / 1e6,
            bounds.height().get() as f64 / 1e6
        );
    }
    0
}

pub(crate) fn boolean_between(args: &[String], op: etcharion_geom::BooleanOp) -> i32 {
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
                    return 2;
                };
                subject_layer = Some(value);
                index += 2;
            }
            "--cutter-layer" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--cutter-layer expects an index");
                    return 2;
                };
                cutter_layer = Some(value);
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
        eprintln!("expected <subject> <cutter>");
        return 2;
    }
    let subject = match load(std::path::Path::new(&paths[0])) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let cutter = match load(std::path::Path::new(&paths[1])) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let pick = |board: &etcharion_model::Board, requested: Option<usize>| {
        requested
            .or_else(|| {
                board
                    .layers
                    .iter()
                    .position(|layer| layer.kind == etcharion_model::LayerKind::Copper)
            })
            .or_else(|| board.layers.iter().position(|layer| !layer.is_empty()))
    };
    let (Some(subject_index), Some(cutter_index)) = (
        pick(&subject.board, subject_layer),
        pick(&cutter.board, cutter_layer),
    ) else {
        eprintln!("no copper layer to operate on");
        return 1;
    };
    let Some(subject_layer_ref) = subject.board.layers.get(subject_index) else {
        eprintln!("no subject layer {subject_index}");
        return 1;
    };
    let Some(cutter_layer_ref) = cutter.board.layers.get(cutter_index) else {
        eprintln!("no cutter layer {cutter_index}");
        return 1;
    };
    let subject_rings = subject_layer_ref
        .objects
        .iter()
        .flat_map(|object| etcharion_ops::object_rings(subject_layer_ref, object))
        .collect::<Vec<_>>();
    let cutter_rings = cutter_layer_ref
        .objects
        .iter()
        .flat_map(|object| etcharion_ops::object_rings(cutter_layer_ref, object))
        .collect::<Vec<_>>();

    let started = std::time::Instant::now();
    let compounds = match etcharion_geom::boolean::boolean(&subject_rings, &cutter_rings, op) {
        Ok(compounds) => compounds,
        Err(error) => {
            eprintln!("boolean: {error}");
            return 1;
        }
    };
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
    let bounds = etcharion_geom::boolean::bounds(&compounds).map(|bounds| {
        [
            bounds.min().x.get() as f64 / 1e6,
            bounds.min().y.get() as f64 / 1e6,
            bounds.max().x.get() as f64 / 1e6,
            bounds.max().y.get() as f64 / 1e6,
        ]
    });

    if json {
        let value = serde_json::json!({
            "operation": format!("{op:?}").to_lowercase(),
            "subject_rings": subject_rings.len(),
            "cutter_rings": cutter_rings.len(),
            "compounds": compounds.len(),
            "area_mm2": area as f64 / 1e12,
            "bbox_mm": bounds,
            "elapsed_ms": started.elapsed().as_secs_f64() * 1_000.0,
        });
        match serde_json::to_string_pretty(&value) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("boolean: {error}");
                return 1;
            }
        }
    } else {
        println!(
            "{op:?}: {} subject rings, {} cutter rings -> {} compounds, {:.3} mm2 in {:.0} ms",
            subject_rings.len(),
            cutter_rings.len(),
            compounds.len(),
            area as f64 / 1e12,
            started.elapsed().as_secs_f64() * 1_000.0
        );
        if let Some([min_x, min_y, max_x, max_y]) = bounds {
            println!("  bounds: {:.3} × {:.3} mm", max_x - min_x, max_y - min_y);
        }
    }
    0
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
            .position(|layer| layer.kind == etcharion_model::LayerKind::Copper)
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

pub(crate) fn panel(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut spec = etcharion_ops::PanelSpec::default();
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--columns" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--columns expects a number");
                    return 2;
                };
                spec.columns = value;
                index += 2;
            }
            "--rows" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--rows expects a number");
                    return 2;
                };
                spec.rows = value;
                index += 2;
            }
            "--gap" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--gap expects millimetres");
                    return 2;
                };
                spec.gap_mm = value;
                index += 2;
            }
            "--rail" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--rail expects millimetres");
                    return 2;
                };
                spec.rail_mm = value;
                index += 2;
            }
            "--fiducial" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--fiducial expects millimetres");
                    return 2;
                };
                spec.fiducial_mm = value;
                index += 2;
            }
            "--no-v-score" => {
                spec.v_score = false;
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
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }

    let Some(path) = path else {
        eprintln!("panel needs a file or directory");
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
    let (board, summary) = match etcharion_ops::panelize(&loaded.board, &spec) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("panel: {error}");
            return 1;
        }
    };
    let elapsed = started.elapsed();

    println!(
        "panel: {} instances, {} fiducials, {} seams, {:.2} x {:.2} mm in {:.0} ms",
        summary.instances,
        summary.fiducials,
        summary.seams,
        summary.width_nm as f64 / 1e6,
        summary.height_nm as f64 / 1e6,
        elapsed.as_secs_f64() * 1_000.0
    );

    let profile = etcharion_dfm::Profile::built_in("jlcpcb").ok();
    if let Some(profile) = profile {
        let report = etcharion_dfm::run(&board, &profile);
        println!(
            "panel DFM: {} findings ({} errors)",
            report.findings.len(),
            report.count(etcharion_dfm::Severity::Error)
        );
        for finding in report
            .findings
            .iter()
            .filter(|finding| finding.severity == etcharion_dfm::Severity::Error)
            .take(5)
        {
            println!(
                "  {} on {}: {:.4} / {:.4} mm",
                finding.rule,
                if finding.layer.is_empty() {
                    "board"
                } else {
                    &finding.layer
                },
                finding.measured_nm as f64 / 1e6,
                finding.limit_nm as f64 / 1e6
            );
        }
    }

    if let Some(output) = output {
        if let Err(error) = std::fs::create_dir_all(&output) {
            eprintln!("panel: cannot create {}: {error}", output.display());
            return 1;
        }
        let software = format!("Etcharion,{}", env!("CARGO_PKG_VERSION"));
        for layer in &board.layers {
            let drill = layer.kind == etcharion_model::LayerKind::Drill;
            let text = if drill {
                etcharion_excellon::excellon_text(layer)
            } else {
                etcharion_gerber::gerber_text(layer, &software)
            };
            let extension = if drill { "drl" } else { "gbr" };
            let target = output.join(std::path::Path::new(&layer.name).with_extension(extension));
            if let Err(error) = std::fs::write(&target, text) {
                eprintln!("panel: cannot write {}: {error}", target.display());
                return 1;
            }
        }
        println!(
            "wrote {} layers to {}",
            board.layers.len(),
            output.display()
        );
    }

    0
}

pub(crate) fn diff(args: &[String]) -> i32 {
    let mut paths = Vec::new();
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => paths.push(other.to_owned()),
        }
    }
    if paths.len() != 2 {
        eprintln!("diff needs two paths: <before> <after>");
        return 2;
    }

    let before = match load(std::path::Path::new(&paths[0])) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let after = match load(std::path::Path::new(&paths[1])) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let report = etcharion_diff::compare(&before.board, &after.board);

    if json {
        match serde_json::to_string_pretty(&report) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("diff: {error}");
                return 1;
            }
        }
        return 0;
    }

    let summary = &report.summary;
    println!("{} -> {}", before.board_name, after.board_name);
    println!(
        "layers: +{} -{} ~{}",
        summary.layers_added, summary.layers_removed, summary.layers_changed
    );
    println!(
        "objects: +{} -{}",
        summary.objects_added, summary.objects_removed
    );
    println!(
        "apertures: +{} -{} ~{}",
        summary.apertures_added, summary.apertures_removed, summary.apertures_changed
    );
    for layer in &report.layers {
        let mut flags = Vec::new();
        if layer.added > 0 {
            flags.push(format!("+{}", layer.added));
        }
        if layer.removed > 0 {
            flags.push(format!("-{}", layer.removed));
        }
        if layer.retyped {
            flags.push("retyped".to_owned());
        }
        if !layer.apertures_added.is_empty() {
            flags.push(format!("apertures +{}", layer.apertures_added.len()));
        }
        if !layer.apertures_removed.is_empty() {
            flags.push(format!("apertures -{}", layer.apertures_removed.len()));
        }
        if !layer.apertures_changed.is_empty() {
            flags.push(format!("apertures ~{}", layer.apertures_changed.len()));
        }
        if layer.before_bounds != layer.after_bounds {
            flags.push("bounds".to_owned());
        }
        println!(
            "  {:<28} {:>6} -> {:>6}  {}",
            layer.name,
            layer.before,
            layer.after,
            flags.join(", ")
        );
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
            let (extension, bytes) = if layer.kind == etcharion_model::LayerKind::Drill {
                ("drl", etcharion_excellon::excellon_text(layer).into_bytes())
            } else {
                (
                    layer_extension(layer.kind, layer.side),
                    etcharion_gerber::writer::gerber_text(layer, &software).into_bytes(),
                )
            };
            sources.push(etcharion_project::SourceFile {
                member: format!("sources/{index}.{extension}"),
                name: layer.name.clone(),
                kind: layer.kind,
                side: layer.side,
                bytes,
            });
        }
    }
    match etcharion_project::write_board(&output, &loaded.board_name, &sources, &loaded.board) {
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
                    layer.kind,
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

pub(crate) fn film(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut offset_mm = 0.0_f64;
    let mut scale = 1.0_f64;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--offset" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--offset expects millimetres");
                    return 2;
                };
                offset_mm = value;
                index += 2;
            }
            "--scale" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--scale expects a factor");
                    return 2;
                };
                scale = value;
                index += 2;
            }
            other => {
                path = Some(other);
                index += 1;
            }
        }
    }

    let Some(path) = path else {
        eprintln!("film needs a file or directory");
        return 2;
    };

    let mut loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let offset_nm = (offset_mm * 1e6) as i64;
    let started = std::time::Instant::now();
    let summary = match etcharion_ops::compensate(&mut loaded.board, offset_nm, scale) {
        Ok(summary) => summary,
        Err(error) => {
            eprintln!("film: {error}");
            return 1;
        }
    };
    let elapsed = started.elapsed();

    println!(
        "film: {} layers, {} objects, {} apertures in {:.0} ms",
        summary.layers,
        summary.objects,
        summary.apertures,
        elapsed.as_secs_f64() * 1_000.0
    );
    println!(
        "offset {:.3} mm, scale {:.6}",
        offset_nm as f64 / 1e6,
        scale
    );
    if summary.regions_not_grown > 0 {
        println!("{} regions scaled but not grown", summary.regions_not_grown);
    }
    0
}

pub(crate) fn stencil_cli(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut expansion_mm = 0.05_f64;
    let mut thickness_mm = 0.12_f64;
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
            "stencil: {} pads on {} layers, min area {:.2}, {} below area, {} below aspect",
            summary.pads,
            summary.layers,
            summary.min_area_ratio,
            summary.below_area,
            summary.below_aspect
        );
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
        stackup.total_thickness().get() as f64 / 1e6
    );
    for row in &stackup.layers {
        println!(
            "  {:<24} {:?}  {:>8.4} mm  {}",
            row.name,
            row.kind,
            row.thickness_nm as f64 / 1e6,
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

pub(crate) fn library(args: &[String]) -> i32 {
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
