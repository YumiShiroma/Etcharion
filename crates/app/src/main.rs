//! Etcharion application entry point and command dispatch.
//!
//! The command implementations live in `cli/`, grouped by the work they do:
//! inspection, conversion, automation, connectivity and rendering. This file
//! only resolves the command name and reports the exit code.
//!
//! The GUI is the `view` command; the rest is headless.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod cli;
mod drawing;
mod dxf;
mod print;

use etcharion_i18n::Localizer;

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
        Some("gpu-probe") => cli::gpu_probe(&args[1..]),
        Some("view") => cli::view(&args[1..]),
        Some("bench") => cli::bench(&args[1..]),
        Some("shot") => cli::shot(&args[1..]),
        Some("pick") => cli::pick(&args[1..]),
        Some("project") => cli::project(&args[1..]),
        Some("edit") => cli::edit(&args[1..]),
        Some("export") => cli::export(&args[1..]),
        Some("boolean") => cli::boolean(&args[1..]),
        Some("pour") => cli::pour(&args[1..]),
        Some("dfm") => cli::dfm(&args[1..]),
        Some("panel") => cli::panel(&args[1..]),
        Some("release") => cli::release(&args[1..]),
        Some("stackup") => cli::stackup(&args[1..]),
        Some("film") => cli::film(&args[1..]),
        Some("netlist") => cli::netlist(&args[1..]),
        Some("library") => cli::library(&args[1..]),
        Some("build") => cli::build(&args[1..]),
        Some("netlist-compare") => cli::netlist_compare(&args[1..]),
        Some("diff") => cli::diff(&args[1..]),
        Some("parts") => cli::parts(&args[1..]),
        Some("info") => cli::info(&args[1..]),
        Some("debris") => cli::debris(&args[1..]),
        Some("accept") => cli::accept(&args[1..]),
        Some("assembly") => cli::assembly(&args[1..]),
        Some("compare-artwork") => cli::compare_artwork(&args[1..]),
        Some("batch") => cli::batch(&args[1..]),
        Some("testpoints") => cli::testpoints(&args[1..]),
        Some("export-3d") => cli::export_3d(&args[1..]),
        Some("export-fab") => cli::export_with(&args[1..], "gerber"),
        Some("export-odb") => cli::export_with(&args[1..], "odb"),
        Some("export-ipc2581") => cli::export_with(&args[1..], "ipc2581"),
        Some("parse") => cli::parse_files(&args[1..]),
        Some("texts") => cli::texts(&args[1..]),
        Some("glyphs") => cli::glyphs(&args[1..]),
        Some("native") => cli::native(&args[1..]),
        Some("schema") => cli::schema(&args[1..]),
        Some("stencil") => cli::stencil_cli(&args[1..]),
        Some("check-nets") => cli::check_nets(&args[1..]),
        Some("subtract") => cli::boolean_between(&args[1..], etcharion_geom::BooleanOp::Subtract),
        Some("intersect") => cli::boolean_between(&args[1..], etcharion_geom::BooleanOp::Intersect),
        Some("union") => cli::boolean(&args[1..]),
        Some("extract-netlist") => cli::netlist(&args[1..]),
        Some("compare-netlist") => cli::netlist_compare(&args[1..]),
        Some("bom") => cli::bom(&args[1..]),
        Some("positions") => cli::positions(&args[1..]),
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
    println!("  release <path> -o <dir|zip>      write a fabrication package");
    println!("  stackup <path>                   build and validate the physical stackup");
    println!("  film <path> [options]            compensate copper for etching and film shrinkage");
    println!("  netlist <path>                   extract connectivity from copper geometry");
    println!("  library <path> [--collect]       list or fill the project library");
    println!("  library export <path> [--collect] -o <file.json>   write a library package");
    println!("  library import <path> <file.json> -o <out.etchio>  merge and save");
    println!("  build <path> --recipe <file>     run automation steps from a JSON recipe");
    println!("  netlist-compare <board> <ipc356> compare geometry nets against a test netlist");
    println!("  diff <before> <after> [--json]   compare two revisions of a board");
    println!("  parts <path> [--json]            list placed components and their nets");
    println!("  info <path> [--json] [--nets]    summarize layers, objects and bounds");
    println!("  debris <path> [--json]           report zero-length, duplicate and stray objects");
    println!("  accept <path> [--profile <id>]   release gate over DFM findings");
    println!("  batch <root> --recipe <file>     run one recipe on every board directory");
    println!(
        "  assembly <path> -o <file.pdf>   an assembly drawing: frame, parts, notes
  testpoints <path> [--min mm] [--csv file] [--ipc356 file] [--json]
                list probe candidates; --ipc356 writes a test netlist"
    );
    println!("  export-3d <path> -o <file> [--format obj|stl]  extrude the board solid");
    println!("  bom <path> [-o file.csv]         list the bill of materials");
    println!("  positions <path> [-o file.csv]   export pick-and-place positions");
    println!("  export-fab|export-odb|export-ipc2581 <path> -o <dir>  export aliases");
    println!("  parse <path>                     report parsed primitives per file");
    println!("  native <path>                    scan raw commands and hashes");
    println!("  schema [kind]                    print a JSON schema (default dfm; see README)");
    println!(
        "  stencil <path> [--expansion mm] [--thickness mm] [-o dir]  generate paste; write it with -o"
    );
    println!("  check-nets <path> [--json] [--strict]  connectivity health");
    println!("  subtract <subject> <cutter> [--json]   boolean subtract between boards");
    println!("  intersect <subject> <cutter> [--json]  boolean intersect between boards");
    println!("  version                          print the build version");
    println!("  project write <path> -o <file>   save an .etchio archive");
    println!("  project read <file>              open an .etchio archive");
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
    println!("  --rails all|sides|ends|none      which sides carry a rail (default all)");
    println!("  --fiducial <mm>                  fiducial diameter, 0 disables (default 1.0)");
    println!("  --fiducial-mask <mm>             mask opening over a fiducial (default 3.0)");
    println!(
        "  --fiducial-margin <mm>           fiducial distance from the field sides (default 5.0)"
    );
    println!("  --tabs                           rout the border and hold it with tabs");
    println!("  --tab <mm> --tabs-per-edge <n>   bridge tabs; zero tabs disables");
    println!("  --tab-holes 0|3|5                holes in each tab row (default 5)");
    println!("  --mouse-bite <mm>                hole diameter through each tab");
    println!("  --rotation <deg>                 rotate instances; a multiple of 90");
    println!("  --bad <i,j>                      mark instances as bad");
    println!("  --vent <mm> --vents-per-rail <n> vent holes in the rails");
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
