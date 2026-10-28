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

use etcharion_excellon::{is_excellon, parse as parse_drill};
use etcharion_gerber::{is_gerber, parse};
use etcharion_i18n::Localizer;
use etcharion_model::Board;
use etcharion_project::SourceFile;
use etcharion_render::{GpuPreference, ProbeOptions, list_adapters, run_probe};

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
        Some("bench") => bench(&args[1..]),
        Some("pick") => pick(&args[1..]),
        Some("project") => project(&args[1..]),
        Some("edit") => edit(&args[1..]),
        Some("export") => export(&args[1..]),
        Some("boolean") => boolean(&args[1..]),
        Some("pour") => pour(&args[1..]),
        Some("dfm") => dfm(&args[1..]),
        Some("panel") => panel(&args[1..]),
        Some("stackup") => stackup(&args[1..]),
        Some("film") => film(&args[1..]),
        Some("netlist") => netlist(&args[1..]),
        Some("library") => library(&args[1..]),
        Some("build") => build(&args[1..]),
        Some("netlist-compare") => netlist_compare(&args[1..]),
        Some("diff") => diff(&args[1..]),
        Some("parts") => parts(&args[1..]),
        Some("info") => info(&args[1..]),
        Some("debris") => debris(&args[1..]),
        Some("accept") => accept(&args[1..]),
        Some("batch") => batch(&args[1..]),
        Some("testpoints") => testpoints(&args[1..]),
        Some("export-3d") => export_3d(&args[1..]),
        Some("export-fab") => export_with(&args[1..], "gerber"),
        Some("export-odb") => export_with(&args[1..], "odb"),
        Some("export-ipc2581") => export_with(&args[1..], "ipc2581"),
        Some("parse") => parse_files(&args[1..]),
        Some("native") => native(&args[1..]),
        Some("schema") => schema(&args[1..]),
        Some("stencil") => stencil_cli(&args[1..]),
        Some("check-nets") => check_nets(&args[1..]),
        Some("subtract") => boolean_between(&args[1..], etcharion_geom::BooleanOp::Subtract),
        Some("intersect") => boolean_between(&args[1..], etcharion_geom::BooleanOp::Intersect),
        Some("union") => boolean(&args[1..]),
        Some("extract-netlist") => netlist(&args[1..]),
        Some("compare-netlist") => netlist_compare(&args[1..]),
        Some("bom") => bom(&args[1..]),
        Some("positions") => positions(&args[1..]),
        Some("version") => {
            println!("etcharion {}", env!("CARGO_PKG_VERSION"));
            0
        }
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
    println!("  bench <path> [options] render offscreen and report throughput");
    println!("  pick <path> [options]  build the pick index and hit one point");
    println!("  edit <path> [options]            hit an object, edit it, save a project");
    println!("  export <path> -o <dir>           write every layer as Gerber or Excellon");
    println!("    --format gerber|odb|ipc2581     choose the output format");
    println!("  boolean <path> [options]         union a layer's rings and report the result");
    println!("  pour <path> --layer N -o <file>  pour a layer into regions and write it");
    println!("  dfm <path> [options]             run design-for-manufacturing checks");
    println!("    --no-net-aware                 skip the connectivity pass");
    println!("    --waivers <file>               accept matching findings");
    println!("  panel <path> [options]           array a board into a panel and write it");
    println!("  stackup <path>                   build and validate the physical stackup");
    println!("  film <path> [options]            compensate copper for etching and film shrinkage");
    println!("  netlist <path>                   extract connectivity from copper geometry");
    println!("  library <path> [--collect]       list or fill the project library");
    println!("  build <path> --recipe <file>     run automation steps from a JSON recipe");
    println!("  netlist-compare <board> <ipc356> compare geometry nets against a test netlist");
    println!("  diff <before> <after> [--json]   compare two revisions of a board");
    println!("  parts <path> [--json]            list placed components and their nets");
    println!("  info <path> [--json] [--nets]    summarize layers, objects and bounds");
    println!("  debris <path> [--json]           report zero-length, duplicate and stray objects");
    println!("  accept <path> [--profile <id>]   release gate over DFM findings");
    println!("  batch <root> --recipe <file>     run one recipe on every board directory");
    println!("  testpoints <path> [--min mm] [--csv file] [--json]  list probe candidates");
    println!("  export-3d <path> -o <file> [--format obj|stl]  extrude the board solid");
    println!("  bom <path> [-o file.csv]         list the bill of materials");
    println!("  positions <path> [-o file.csv]   export pick-and-place positions");
    println!("  export-fab|export-odb|export-ipc2581 <path> -o <dir>  export aliases");
    println!("  parse <path>                     report parsed primitives per file");
    println!("  native <path>                    scan raw commands and hashes");
    println!("  schema [dfm|info|diff|job]       print a JSON schema");
    println!("  stencil <path> [--expansion mm] [--thickness mm]  generate paste and report");
    println!("  check-nets <path> [--json] [--strict]  connectivity health");
    println!("  subtract <subject> <cutter> [--json]   boolean subtract between boards");
    println!("  intersect <subject> <cutter> [--json]  boolean intersect between boards");
    println!("  version                          print the build version");
    println!("  project write <path> -o <file>   save a .etcharion archive");
    println!("  project read <file>              open a .etcharion archive");
    println!();
    println!("gpu-probe options:");
    println!("  --gpu <preference>    discrete | integrated | software | index:N");
    println!("  --frames <n>          frames to measure before exiting (default 120)");
    println!("  --size <w>x<h>        window size (default 1280x720)");
    println!("  --list                enumerate adapters and exit");
    println!();
    println!("view options:");
    println!("  --gpu <preference>    discrete | integrated | software | index:N");
    println!("  --lang <code>         interface language (en, ru)");
    println!("  --frames <n>          close after n frames and print a summary");
    println!("  --no-vsync            disable vertical sync, for measurement");
    println!("  --labels              show D-code labels at startup");
    println!("  --zoom <factor>       start zoomed relative to fit");
    println!();
    println!("bench options:");
    println!("  --gpu <preference>    discrete | integrated | software | index:N");
    println!("  --frames <n>          measured frames (default 200)");
    println!("  --size <w>x<h>        render target size (default 1920x1080)");
    println!("  --all-layers          draw documentation layers as well");
    println!();
    println!("panel options:");
    println!("  --columns <n> --rows <m>         array size (default 2x2)");
    println!("  --gap <mm>                       gap between boards (default 3.0)");
    println!("  --rail <mm>                      rail width, 0 disables (default 5.0)");
    println!("  --fiducial <mm>                  fiducial diameter, 0 disables (default 1.0)");
    println!("  --no-v-score                     skip V-score seams");
    println!("  -o <dir>                         write Gerber and Excellon members");
    println!();
    println!("dfm options:");
    println!("  --profile <id>        jlcpcb | rezonit (default jlcpcb)");
    println!("  --json / --markdown   report format (default markdown)");
    println!("  -o <file>             write the report to a file");
    println!();
    println!("boolean options:");
    println!("  --layer <n>           layer index (default: first copper layer)");
    println!();
    println!("edit options:");
    println!("  --x <mm> --y <mm>     point to hit (default: board centre)");
    println!("  --rotate <deg>        rotate the hit object around its centre");
    println!("  --nudge <mm>          move the hit object along x");
    println!("  --width <mm>          set the hit object's stroke width");
    println!("  -o <file>             write the result as a project archive");
    println!();
    println!("pick options:");
    println!("  --x <mm> --y <mm>     point to hit (default: board centre)");
    println!("  --tolerance <mm>      search radius (default 0.05)");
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

fn build(args: &[String]) -> i32 {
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

fn library(args: &[String]) -> i32 {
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

fn netlist_compare(args: &[String]) -> i32 {
    let mut scale_nm = 25_400i64;
    let mut positional = Vec::new();
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--scale" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--scale expects nanometres per unit");
                    return 2;
                };
                scale_nm = value;
                index += 2;
            }
            other => {
                positional.push(other.to_owned());
                index += 1;
            }
        }
    }

    let [board_path, netlist_path] = positional.as_slice() else {
        eprintln!("netlist-compare needs a board and an IPC-D-356 file");
        return 2;
    };

    let loaded = match load(std::path::Path::new(board_path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let text = match std::fs::read_to_string(netlist_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("netlist-compare: cannot read {netlist_path}: {error}");
            return 1;
        }
    };

    let started = std::time::Instant::now();
    let netlist = etcharion_netlist::extract(&loaded.board);
    let records = etcharion_netlist::parse_ipc356(&text, scale_nm);
    let comparison = etcharion_netlist::compare(&loaded.board, &netlist, &records);
    let elapsed = started.elapsed();

    println!(
        "records: {} in {} groups; extracted nets: {}",
        records.len(),
        comparison.groups,
        netlist.nets.len()
    );
    println!(
        "consistent groups: {} / {}; unmatched records: {}",
        comparison.consistent, comparison.groups, comparison.unmatched
    );
    for name in comparison.split.iter().take(10) {
        println!("  split net: {name}");
    }
    println!(
        "{} in {:.0} ms",
        if comparison.is_consistent() {
            "consistent"
        } else {
            "differs"
        },
        elapsed.as_secs_f64() * 1_000.0
    );

    if comparison.is_consistent() { 0 } else { 1 }
}

fn netlist(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("netlist needs a file or directory");
        return 2;
    };

    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let started = std::time::Instant::now();
    let netlist = etcharion_netlist::extract(&loaded.board);
    let elapsed = started.elapsed();

    println!(
        "nets: {} ({} objects connected) in {:.0} ms",
        netlist.nets.len(),
        netlist.connected_objects(),
        elapsed.as_secs_f64() * 1_000.0
    );
    for net in netlist.nets.iter().take(10) {
        println!("  net {}: {} objects", net.id, net.objects.len());
    }
    if netlist.nets.len() > 10 {
        println!("  ... and {} more", netlist.nets.len() - 10);
    }

    0
}

fn film(args: &[String]) -> i32 {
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

fn reference_key(reference: &str) -> (String, u64, String) {
    let split = reference
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(reference.len());
    let (prefix, rest) = reference.split_at(split);
    let digits = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    (
        prefix.to_ascii_lowercase(),
        rest[..digits].parse().unwrap_or(0),
        rest[digits..].to_ascii_lowercase(),
    )
}

fn csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

fn positions(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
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
                path = Some(other);
                index += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("positions needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let mut components = loaded.board.components.clone();
    components.sort_by(|left, right| {
        reference_key(&left.reference).cmp(&reference_key(&right.reference))
    });
    if components.is_empty() {
        eprintln!("positions: the board has no components");
        return 1;
    }

    let mut csv = String::from("Ref,Value,Footprint,Side,X_mm,Y_mm,Rotation,Pins,Connected\n");
    for component in &components {
        csv.push_str(&format!(
            "{},{},{},{:?},{:.4},{:.4},{:.1},{},{}\n",
            csv_field(&component.reference),
            csv_field(&component.value),
            csv_field(&component.footprint),
            component.side,
            component.position.x.get() as f64 / 1e6,
            component.position.y.get() as f64 / 1e6,
            component.rotation.get(),
            component.pins.len(),
            component.connected_pins()
        ));
    }

    if let Some(path) = output {
        if let Err(error) = std::fs::write(&path, &csv) {
            eprintln!("positions: cannot write {}: {error}", path.display());
            return 1;
        }
        println!("wrote {} positions to {}", components.len(), path.display());
        return 0;
    }

    println!(
        "{:<10} {:<18} {:<7} {:>10} {:>10} {:>7}",
        "REF", "VALUE", "SIDE", "X MM", "Y MM", "ROT"
    );
    for component in &components {
        println!(
            "{:<10} {:<18} {:<7} {:>10.3} {:>10.3} {:>7.1}",
            component.reference,
            component.value,
            format!("{:?}", component.side),
            component.position.x.get() as f64 / 1e6,
            component.position.y.get() as f64 / 1e6,
            component.rotation.get()
        );
    }
    println!("{} positions", components.len());
    0
}

fn bom(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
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
                path = Some(other);
                index += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("bom needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let mut components = loaded.board.components.clone();
    components.sort_by(|left, right| {
        reference_key(&left.reference).cmp(&reference_key(&right.reference))
    });

    let mut csv = String::from("Reference,Value,Footprint,Side,LCSC,MPN,Pins,Connected\n");
    for component in &components {
        let lcsc = component
            .properties
            .get("LCSC_Part")
            .map_or("", String::as_str);
        let mpn = component.properties.get("MPN").map_or("", String::as_str);
        csv.push_str(&format!(
            "{},{},{},{:?},{},{},{},{}\n",
            csv_field(&component.reference),
            csv_field(&component.value),
            csv_field(&component.footprint),
            component.side,
            csv_field(lcsc),
            csv_field(mpn),
            component.pins.len(),
            component.connected_pins()
        ));
    }

    if let Some(path) = output {
        if let Err(error) = std::fs::write(&path, &csv) {
            eprintln!("bom: cannot write {}: {error}", path.display());
            return 1;
        }
        println!(
            "wrote {} components to {}",
            components.len(),
            path.display()
        );
        return 0;
    }

    println!(
        "{:<10} {:<18} {:<30} {:<7} {:>5} {:>5}  LCSC",
        "REF", "VALUE", "FOOTPRINT", "SIDE", "PINS", "NETS"
    );
    for component in &components {
        println!(
            "{:<10} {:<18} {:<30} {:<7} {:>5} {:>5}  {}",
            component.reference,
            component.value,
            component.footprint,
            format!("{:?}", component.side),
            component.pins.len(),
            component.connected_pins(),
            component
                .properties
                .get("LCSC_Part")
                .map_or("—", String::as_str)
        );
    }
    println!("{} components", components.len());
    0
}

fn testpoints(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut minimum_mm = etcharion_netlist::testpoints::DEFAULT_MINIMUM_MM;
    let mut csv: Option<PathBuf> = None;
    let mut json = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--min" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--min expects millimetres");
                    return 2;
                };
                minimum_mm = value;
                index += 2;
            }
            "--csv" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--csv needs a path");
                    return 2;
                };
                csv = Some(PathBuf::from(value));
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
        eprintln!("testpoints needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let mut points =
        etcharion_netlist::testpoints::select(&loaded.board, (minimum_mm * 1e6) as i64);
    let netlist = etcharion_netlist::extract(&loaded.board);
    let nets = netlist.net_map();
    for point in &mut points {
        point.net = nets.get(&(point.layer_index, point.object)).copied();
    }

    if let Some(path) = csv {
        let mut text = String::from("x_mm,y_mm,diameter_mm,layer,net\n");
        for point in &points {
            text.push_str(&format!(
                "{:.4},{:.4},{:.4},{},{}\n",
                point.position[0] as f64 / 1e6,
                point.position[1] as f64 / 1e6,
                point.diameter_nm as f64 / 1e6,
                point.layer,
                point.net.map_or_else(String::new, |net| net.to_string())
            ));
        }
        if let Err(error) = std::fs::write(&path, text) {
            eprintln!("testpoints: cannot write {}: {error}", path.display());
            return 1;
        }
        println!("wrote {} points to {}", points.len(), path.display());
        return 0;
    }

    if json {
        let values = points
            .iter()
            .map(|point| {
                serde_json::json!({
                    "x_mm": point.position[0] as f64 / 1e6,
                    "y_mm": point.position[1] as f64 / 1e6,
                    "diameter_mm": point.diameter_nm as f64 / 1e6,
                    "layer": point.layer,
                    "net": point.net,
                })
            })
            .collect::<Vec<_>>();
        match serde_json::to_string_pretty(&values) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("testpoints: {error}");
                return 1;
            }
        }
        return 0;
    }

    println!(
        "{} probe candidates at {:.2} mm or larger",
        points.len(),
        minimum_mm
    );
    for point in points.iter().take(20) {
        println!(
            "  {:.3}, {:.3} mm  {:.3} mm  {:<16} net {}",
            point.position[0] as f64 / 1e6,
            point.position[1] as f64 / 1e6,
            point.diameter_nm as f64 / 1e6,
            point.layer,
            point
                .net
                .map_or_else(|| "—".to_owned(), |net| net.to_string())
        );
    }
    if points.len() > 20 {
        println!("  ... {} more", points.len() - 20);
    }
    0
}

fn export_with(args: &[String], format: &str) -> i32 {
    let mut forwarded = args.to_vec();
    forwarded.push("--format".to_owned());
    forwarded.push(format.to_owned());
    export(&forwarded)
}

fn source_files(path: &std::path::Path) -> Result<Vec<PathBuf>, String> {
    if path.is_file() {
        return Ok(vec![path.to_path_buf()]);
    }
    let mut files = std::fs::read_dir(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|file| {
            file.is_file()
                && file
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        etcharion_gerber::is_gerber(name) || etcharion_excellon::is_excellon(name)
                    })
        })
        .collect::<Vec<_>>();
    files.sort();
    if files.is_empty() {
        return Err(format!("no Gerber or Excellon files in {}", path.display()));
    }
    Ok(files)
}

fn stencil_cli(args: &[String]) -> i32 {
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

fn check_nets(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut json = false;
    let mut strict = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--strict" => strict = true,
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => path = Some(other),
        }
    }
    let Some(path) = path else {
        eprintln!("check-nets needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let netlist = etcharion_netlist::extract(&loaded.board);
    let nets = netlist.net_map();
    let mut unconnected = Vec::new();
    let mut copper_objects = 0;
    for (layer_index, layer) in loaded.board.layers.iter().enumerate() {
        if layer.kind != etcharion_model::LayerKind::Copper {
            continue;
        }
        for (object_index, _) in layer.objects.iter().enumerate() {
            copper_objects += 1;
            if !nets.contains_key(&(layer_index, object_index)) {
                let point = layer
                    .objects
                    .get(object_index)
                    .and_then(|object| layer.object_points(object).first())
                    .copied();
                unconnected.push(serde_json::json!({
                    "layer": layer.name,
                    "object": object_index,
                    "position_mm": point.map(|point| [
                        point.x.get() as f64 / 1e6,
                        point.y.get() as f64 / 1e6
                    ])
                }));
            }
        }
    }
    let single = netlist
        .nets
        .iter()
        .filter(|net| net.objects.len() == 1)
        .count();
    let drills = loaded
        .board
        .layers
        .iter()
        .filter(|layer| layer.kind == etcharion_model::LayerKind::Drill)
        .map(|layer| layer.objects.len())
        .sum::<usize>();

    if json {
        let value = serde_json::json!({
            "nets": netlist.nets.len(),
            "connected_objects": netlist.connected_objects(),
            "copper_objects": copper_objects,
            "unconnected": unconnected.len(),
            "single_object_nets": single,
            "drills": drills,
            "examples": unconnected.iter().take(50).collect::<Vec<_>>(),
        });
        match serde_json::to_string_pretty(&value) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("check-nets: {error}");
                return 1;
            }
        }
    } else {
        println!(
            "nets: {}, connected objects: {}/{}, single-object nets: {}",
            netlist.nets.len(),
            netlist.connected_objects(),
            copper_objects,
            single
        );
        println!(
            "unconnected copper: {}, drills: {}",
            unconnected.len(),
            drills
        );
        for example in unconnected.iter().take(10) {
            println!("  {example}");
        }
    }
    if strict && !unconnected.is_empty() {
        1
    } else {
        0
    }
}

fn boolean_between(args: &[String], op: etcharion_geom::BooleanOp) -> i32 {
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

fn parse_files(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("parse needs a file or directory");
        return 2;
    };
    let files = match source_files(std::path::Path::new(path)) {
        Ok(files) => files,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    for file in files {
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("layer");
        let bytes = match std::fs::read(&file) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("{name}: {error}");
                continue;
            }
        };
        if etcharion_excellon::is_excellon(name) {
            match parse_drill(name, &bytes) {
                Ok(parsed) => println!(
                    "{name}: drill, {} objects, {} tools, {} hits, {} slots",
                    parsed.layer.len(),
                    parsed.stats.tools,
                    parsed.stats.hits,
                    parsed.stats.slots
                ),
                Err(error) => println!("{name}: {error}"),
            }
        } else {
            match etcharion_gerber::parse(name, &bytes) {
                Ok(parsed) => {
                    let bounds = parsed.layer.bounds().map_or_else(
                        || "—".to_owned(),
                        |bounds| {
                            format!(
                                "{:.3} × {:.3} mm",
                                bounds.width().get() as f64 / 1e6,
                                bounds.height().get() as f64 / 1e6
                            )
                        },
                    );
                    println!(
                        "{name}: {} objects, {} apertures, {bounds}, {} unknown macros, {} unsupported",
                        parsed.stats.objects,
                        parsed.stats.apertures,
                        parsed.stats.unknown_macros,
                        parsed.stats.unsupported_commands
                    );
                }
                Err(error) => println!("{name}: {error}"),
            }
        }
    }
    0
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn native(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("native needs a file or directory");
        return 2;
    };
    let files = match source_files(std::path::Path::new(path)) {
        Ok(files) => files,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    for file in files {
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file");
        let bytes = match std::fs::read(&file) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("{name}: {error}");
                continue;
            }
        };
        let mut counts = [0usize; 4];
        for line in bytes.split(|byte| *byte == b'\n') {
            let first = line.iter().find(|byte| !byte.is_ascii_whitespace());
            match first {
                Some(b'G') | Some(b'g') => counts[0] += 1,
                Some(b'D') | Some(b'd') => counts[1] += 1,
                Some(b'M') | Some(b'm') => counts[2] += 1,
                Some(b'X') | Some(b'x') => counts[3] += 1,
                _ => {}
            }
        }
        println!(
            "{name}: {} bytes, G {}, D {}, M {}, X {}, hash {:016x}",
            bytes.len(),
            counts[0],
            counts[1],
            counts[2],
            counts[3],
            fnv1a(&bytes)
        );
    }
    0
}

fn schema(args: &[String]) -> i32 {
    let kind = args.first().map_or("dfm", String::as_str);
    let value = match kind {
        "dfm" => serde_json::json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$id": "https://etcharion.dev/schema/dfm.schema.json",
            "title": "DFM report",
            "type": "object",
            "required": ["profile", "findings"],
            "properties": {
                "profile": {"type": "string"},
                "findings": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "required": ["rule", "severity", "layer", "measured_nm", "limit_nm", "position_nm", "message"],
                        "properties": {
                            "rule": {"type": "string"},
                            "severity": {"enum": ["info", "warning", "error"]},
                            "layer": {"type": "string"},
                            "measured_nm": {"type": "integer"},
                            "limit_nm": {"type": "integer"},
                            "position_nm": {"type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2},
                            "message": {"type": "string"}
                        }
                    }
                },
                "waived": {"type": "array", "items": {"type": "object"}}
            }
        }),
        "info" => serde_json::json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$id": "https://etcharion.dev/schema/info.schema.json",
            "title": "Board summary",
            "type": "object",
            "required": ["title", "layer_count", "object_count"],
            "properties": {
                "title": {"type": "string"},
                "layer_count": {"type": "integer"},
                "object_count": {"type": "integer"},
                "component_count": {"type": "integer"},
                "layers": {"type": "array", "items": {"type": "object"}}
            }
        }),
        "diff" => serde_json::json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$id": "https://etcharion.dev/schema/diff.schema.json",
            "title": "Board revision diff",
            "type": "object",
            "required": ["summary", "layers"],
            "properties": {
                "summary": {"type": "object"},
                "layers": {"type": "array", "items": {"type": "object"}}
            }
        }),
        "job" => serde_json::json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$id": "https://etcharion.dev/schema/job.schema.json",
            "title": "Recipe run report",
            "type": "object",
            "required": ["steps", "passed"],
            "properties": {
                "steps": {"type": "array", "items": {"type": "object"}},
                "passed": {"type": "boolean"}
            }
        }),
        other => {
            eprintln!("schema: unknown report `{other}`; use dfm, info, diff or job");
            return 2;
        }
    };
    match serde_json::to_string_pretty(&value) {
        Ok(text) => println!("{text}"),
        Err(error) => {
            eprintln!("schema: {error}");
            return 1;
        }
    }
    0
}

fn export_3d(args: &[String]) -> i32 {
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

fn info(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut json = false;
    let mut nets = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--nets" => nets = true,
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => path = Some(other),
        }
    }
    let Some(path) = path else {
        eprintln!("info needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let drill_count: usize = loaded
        .board
        .layers
        .iter()
        .filter(|layer| layer.kind == etcharion_model::LayerKind::Drill)
        .map(|layer| layer.objects.len())
        .sum();
    let bbox = loaded.board.bounds();
    let bbox_mm = bbox.map(|bbox| {
        [
            bbox.min().x.get() as f64 / 1e6,
            bbox.min().y.get() as f64 / 1e6,
            bbox.max().x.get() as f64 / 1e6,
            bbox.max().y.get() as f64 / 1e6,
        ]
    });
    let net_count = if nets {
        Some(etcharion_netlist::extract(&loaded.board).nets.len())
    } else {
        None
    };

    if json {
        let layers = loaded
            .board
            .layers
            .iter()
            .map(|layer| {
                let bounds = layer.bounds().map(|bbox| {
                    [
                        bbox.min().x.get() as f64 / 1e6,
                        bbox.min().y.get() as f64 / 1e6,
                        bbox.max().x.get() as f64 / 1e6,
                        bbox.max().y.get() as f64 / 1e6,
                    ]
                });
                serde_json::json!({
                    "name": layer.name,
                    "kind": format!("{:?}", layer.kind).to_lowercase(),
                    "side": format!("{:?}", layer.side).to_lowercase(),
                    "objects": layer.objects.len(),
                    "bbox_mm": bounds,
                })
            })
            .collect::<Vec<_>>();
        let value = serde_json::json!({
            "title": loaded.board_name,
            "layer_count": loaded.board.layers.len(),
            "object_count": loaded.board.object_count(),
            "drill_count": drill_count,
            "component_count": loaded.board.component_count(),
            "net_count": net_count,
            "bbox_mm": bbox_mm,
            "stackup_thickness_mm": loaded.board.stackup.total_thickness().get() as f64 / 1e6,
            "layers": layers,
        });
        match serde_json::to_string_pretty(&value) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("info: {error}");
                return 1;
            }
        }
        return 0;
    }

    println!("{}", loaded.board_name);
    println!("  layers: {}", loaded.board.layers.len());
    println!("  objects: {}", loaded.board.object_count());
    println!("  drills: {drill_count}");
    println!("  components: {}", loaded.board.component_count());
    if let Some(nets) = net_count {
        println!("  nets: {nets}");
    }
    if let Some([min_x, min_y, max_x, max_y]) = bbox_mm {
        println!("  bounds: {:.3} x {:.3} mm", max_x - min_x, max_y - min_y);
    }
    println!(
        "  stackup: {:.3} mm",
        loaded.board.stackup.total_thickness().get() as f64 / 1e6
    );
    for layer in &loaded.board.layers {
        println!(
            "  {:<32} {:>8}  {:?} {:?}",
            layer.name,
            layer.objects.len(),
            layer.kind,
            layer.side
        );
    }
    0
}

fn debris(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => path = Some(other),
        }
    }
    let Some(path) = path else {
        eprintln!("debris needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let report = etcharion_diff::debris::scan(&loaded.board);

    if json {
        match serde_json::to_string_pretty(&report) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("debris: {error}");
                return 1;
            }
        }
        return 0;
    }

    println!(
        "debris: {} zero-length, {} duplicate groups, {} missing apertures",
        report.zero_length.len(),
        report.duplicates.len(),
        report.missing_aperture.len()
    );
    for item in report.zero_length.iter().take(20) {
        println!(
            "  zero-length  {:<24} {}  {:.3}, {:.3} mm",
            item.layer,
            item.kind,
            item.position[0] as f64 / 1e6,
            item.position[1] as f64 / 1e6
        );
    }
    for group in report.duplicates.iter().take(20) {
        println!(
            "  duplicate    {:<24} {} x{}  {:.3}, {:.3} mm",
            group.layer,
            group.kind,
            group.count,
            group.position[0] as f64 / 1e6,
            group.position[1] as f64 / 1e6
        );
    }
    for item in report.missing_aperture.iter().take(20) {
        println!(
            "  no aperture  {:<24} {}  {:.3}, {:.3} mm",
            item.layer,
            item.kind,
            item.position[0] as f64 / 1e6,
            item.position[1] as f64 / 1e6
        );
    }
    if report.total() > 60 {
        println!("  ... {} more", report.total() - 60);
    }
    0
}

fn accept(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut profile_id = String::from("jlcpcb");
    let mut fail_on = String::from("error");
    let mut waivers_path: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--profile" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--profile needs a value");
                    return 2;
                };
                profile_id = value.clone();
                index += 2;
            }
            "--fail-on" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--fail-on needs a value");
                    return 2;
                };
                fail_on = value.clone();
                index += 2;
            }
            "--waivers" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--waivers needs a path");
                    return 2;
                };
                waivers_path = Some(PathBuf::from(value));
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
        eprintln!("accept needs a file or directory");
        return 2;
    };
    let profile = match etcharion_dfm::Profile::built_in(&profile_id) {
        Ok(profile) => profile,
        Err(error) => {
            eprintln!("accept: {error}");
            return 2;
        }
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let has_outline = loaded
        .board
        .layers
        .iter()
        .any(|layer| layer.kind == etcharion_model::LayerKind::Outline);
    let started = std::time::Instant::now();
    let nets = etcharion_netlist::extract(&loaded.board).net_map();
    let mut report = etcharion_dfm::run_with_nets(&loaded.board, &profile, Some(&nets));
    if let Some(path) = waivers_path {
        let waivers = match read_waivers(&path) {
            Ok(waivers) => waivers,
            Err(message) => {
                eprintln!("accept: {message}");
                return 1;
            }
        };
        report.apply_waivers(&waivers);
    }
    let errors = report.count(etcharion_dfm::Severity::Error);
    let warnings = report.count(etcharion_dfm::Severity::Warning);
    let hold = !has_outline
        || match fail_on.as_str() {
            "never" => false,
            "warning" => warnings + errors > 0,
            _ => errors > 0,
        };

    println!(
        "accept: {} / {} in {:.0} ms",
        loaded.board_name,
        profile.id,
        started.elapsed().as_secs_f64() * 1_000.0
    );
    println!(
        "  outline: {}",
        if has_outline { "present" } else { "missing" }
    );
    println!(
        "  findings: {errors} errors, {warnings} warnings, {} waived",
        report.waived_count()
    );
    println!("  gate: {}", if hold { "HOLD" } else { "RELEASE" });
    if hold { 1 } else { 0 }
}

fn batch(args: &[String]) -> i32 {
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

fn parts(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => path = Some(other),
        }
    }
    let Some(path) = path else {
        eprintln!("parts needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    if json {
        match serde_json::to_string_pretty(&loaded.board.components) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("parts: {error}");
                return 1;
            }
        }
        return 0;
    }

    if loaded.board.components.is_empty() {
        println!("no placed components");
        return 0;
    }
    println!(
        "{} components on the {}",
        loaded.board.components.len(),
        loaded.board_name
    );
    for component in &loaded.board.components {
        println!(
            "  {:<10} {:<18} {:<28} {:?}  {:.3}, {:.3} mm  {}/{} pins",
            component.reference,
            component.value,
            component.footprint,
            component.side,
            component.position.x.get() as f64 / 1e6,
            component.position.y.get() as f64 / 1e6,
            component.connected_pins(),
            component.pins.len()
        );
    }
    0
}

fn diff(args: &[String]) -> i32 {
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

fn stackup(args: &[String]) -> i32 {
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

fn panel(args: &[String]) -> i32 {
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

fn read_waivers(path: &std::path::Path) -> Result<Vec<etcharion_dfm::Waiver>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("invalid waivers: {error}"))?;
    let array = value
        .as_array()
        .cloned()
        .or_else(|| {
            value
                .get("waivers")
                .and_then(serde_json::Value::as_array)
                .cloned()
        })
        .ok_or_else(|| "waivers must be a list or an object with `waivers`".to_owned())?;
    serde_json::from_value(serde_json::Value::Array(array))
        .map_err(|error| format!("invalid waiver: {error}"))
}

fn dfm(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut profile_id = String::from("jlcpcb");
    let mut json = false;
    let mut net_aware = true;
    let mut waivers_path: Option<PathBuf> = None;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--profile" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--profile needs a value");
                    return 2;
                };
                profile_id = value.clone();
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--no-net-aware" => {
                net_aware = false;
                index += 1;
            }
            "--waivers" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--waivers needs a path");
                    return 2;
                };
                waivers_path = Some(PathBuf::from(value));
                index += 2;
            }
            "--markdown" => {
                json = false;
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
        eprintln!("dfm needs a file or directory");
        return 2;
    };

    let profile = match etcharion_dfm::Profile::built_in(&profile_id) {
        Ok(profile) => profile,
        Err(error) => {
            eprintln!("dfm: {error}");
            return 2;
        }
    };

    let loaded = match load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let started = std::time::Instant::now();
    let nets = if net_aware {
        Some(etcharion_netlist::extract(&loaded.board).net_map())
    } else {
        None
    };
    let mut report = etcharion_dfm::run_with_nets(&loaded.board, &profile, nets.as_ref());
    if let Some(path) = waivers_path {
        let waivers = match read_waivers(&path) {
            Ok(waivers) => waivers,
            Err(message) => {
                eprintln!("dfm: {message}");
                return 1;
            }
        };
        report.apply_waivers(&waivers);
    }
    let elapsed = started.elapsed();

    let text = if json {
        match report.to_json() {
            Ok(text) => text,
            Err(error) => {
                eprintln!("dfm: {error}");
                return 1;
            }
        }
    } else {
        report.to_markdown()
    };

    match output {
        Some(output) => {
            if let Err(error) = std::fs::write(&output, &text) {
                eprintln!("dfm: cannot write {}: {error}", output.display());
                return 1;
            }
            println!(
                "{}: {} findings in {:.0} ms -> {}",
                profile_id,
                report.findings.len(),
                elapsed.as_secs_f64() * 1_000.0,
                output.display()
            );
        }
        None => {
            println!("{text}");
            eprintln!(
                "{}: {} findings, {} waived, in {:.0} ms",
                profile_id,
                report.findings.len(),
                report.waived_count(),
                elapsed.as_secs_f64() * 1_000.0
            );
        }
    }

    if report.count(etcharion_dfm::Severity::Error) > 0 {
        1
    } else {
        0
    }
}

fn boolean(args: &[String]) -> i32 {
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

fn pour(args: &[String]) -> i32 {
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

fn export(args: &[String]) -> i32 {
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

fn edit(args: &[String]) -> i32 {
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

fn project(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("write") => project_write(&args[1..]),
        Some("read") => project_read(&args[1..]),
        _ => {
            eprintln!("project needs `write <path> -o <file>` or `read <file>`");
            2
        }
    }
}

fn layer_extension(
    kind: etcharion_model::LayerKind,
    side: etcharion_model::LayerSide,
) -> &'static str {
    use etcharion_model::{LayerKind, LayerSide};
    match (kind, side) {
        (LayerKind::Copper, LayerSide::Top) => "gtl",
        (LayerKind::Copper, LayerSide::Bottom) => "gbl",
        (LayerKind::SolderMask, LayerSide::Top) => "gts",
        (LayerKind::SolderMask, LayerSide::Bottom) => "gbs",
        (LayerKind::Silkscreen, LayerSide::Top) => "gto",
        (LayerKind::Silkscreen, LayerSide::Bottom) => "gbo",
        (LayerKind::Paste, LayerSide::Top) => "gtp",
        (LayerKind::Paste, LayerSide::Bottom) => "gbp",
        (LayerKind::Outline, _) => "gm1",
        _ => "gbr",
    }
}

fn project_write(args: &[String]) -> i32 {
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

fn project_read(args: &[String]) -> i32 {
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

fn pick(args: &[String]) -> i32 {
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
                layer.kind,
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

fn bench(args: &[String]) -> i32 {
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

fn view(args: &[String]) -> i32 {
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
        },
    ) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("view: {message}");
            1
        }
    }
}

struct Loaded {
    board: Board,
    board_name: String,
    summary: String,
    sources: Vec<SourceFile>,
}

fn load_odb(path: &Path) -> Result<Loaded, String> {
    let parsed = etcharion_odbpp::read(path).map_err(|error| format!("ODB++: {error}"))?;
    for layer in &parsed.board.layers {
        eprintln!(
            "  {:<48} {:>9} objects  {:?} {:?}",
            layer.name,
            layer.len(),
            layer.kind,
            layer.side
        );
    }
    Ok(Loaded {
        board_name: path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("job")
            .to_owned(),
        summary: format!(
            "\n{} layers, {} objects ({} pads, {} lines, {} skipped, {} unknown symbols)\n{} components, {} pins",
            parsed.stats.layers,
            parsed.board.object_count(),
            parsed.stats.pads,
            parsed.stats.lines,
            parsed.stats.skipped_features,
            parsed.stats.unknown_symbols,
            parsed.stats.components,
            parsed.stats.component_pins
        ),
        board: parsed.board,
        sources: Vec::new(),
    })
}

fn load_ipc2581(path: &Path) -> Result<Loaded, String> {
    let parsed = etcharion_ipc2581::read(path).map_err(|error| format!("IPC-2581: {error}"))?;
    for layer in &parsed.board.layers {
        eprintln!(
            "  {:<48} {:>9} objects  {:?} {:?}",
            layer.name,
            layer.len(),
            layer.kind,
            layer.side
        );
    }
    Ok(Loaded {
        board_name: path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("document")
            .to_owned(),
        summary: format!(
            "\n{} layers, {} objects ({} pads, {} traces, {} regions, {} stackup entries, {} skipped)\n{} components, {} pins",
            parsed.stats.layers,
            parsed.board.object_count(),
            parsed.stats.pads,
            parsed.stats.traces,
            parsed.stats.regions,
            parsed.stats.stackup_entries,
            parsed.stats.skipped,
            parsed.stats.components,
            parsed.stats.component_pins
        ),
        board: parsed.board,
        sources: Vec::new(),
    })
}

fn load(path: &Path) -> Result<Loaded, String> {
    if etcharion_odbpp::is_job(path) {
        return load_odb(path);
    }
    if etcharion_ipc2581::is_ipc2581(path) {
        return load_ipc2581(path);
    }

    let mut files = Vec::new();
    if path.is_dir() {
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.flatten() {
                if entry.path().is_file() && etcharion_ipc2581::is_ipc2581(&entry.path()) {
                    return load_ipc2581(&entry.path());
                }
            }
        }
        let entries = std::fs::read_dir(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        for entry in entries {
            let entry = entry.map_err(|error| format!("cannot read directory: {error}"))?;
            let file = entry.path();
            if file.is_file()
                && let Some(name) = file.file_name().and_then(|name| name.to_str())
                && (is_gerber(name) || is_excellon(name))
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
    let mut sources = Vec::new();
    let mut unknown_macros = 0usize;
    let mut unsupported = 0usize;

    for file in &files {
        let bytes = std::fs::read(file)
            .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("layer");

        if is_excellon(name) {
            match parse_drill(name, &bytes) {
                Ok(parsed) => {
                    eprintln!(
                        "  {:<48} {:>9} objects  {:>4} tools  {} hits, {} slots",
                        parsed.layer.name,
                        parsed.layer.len(),
                        parsed.stats.tools,
                        parsed.stats.hits,
                        parsed.stats.slots,
                    );
                    sources.push(SourceFile {
                        member: format!("drills/{}", parsed.layer.name),
                        name: parsed.layer.name.clone(),
                        kind: etcharion_model::LayerKind::Drill,
                        side: etcharion_model::LayerSide::None,
                        bytes,
                    });
                    board.push(parsed.layer);
                }
                Err(error) => eprintln!("  {}: {error}", file.display()),
            }
            continue;
        }

        match parse(name, &bytes) {
            Ok(parsed) => {
                unknown_macros += parsed.stats.unknown_macros;
                unsupported += parsed.stats.unsupported_commands;
                eprintln!(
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
                sources.push(SourceFile {
                    member: format!("gerbers/{}", parsed.layer.name),
                    name: parsed.layer.name.clone(),
                    kind: parsed.layer.kind,
                    side: parsed.layer.side,
                    bytes,
                });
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

    board.stackup = etcharion_model::Stackup::auto_build(&board);

    Ok(Loaded {
        board,
        board_name,
        summary,
        sources,
    })
}
