//! Etcharion application entry point and command dispatch.
//!
//! The command implementations live in `cli/`, grouped by the work they do:
//! inspection, conversion, automation, connectivity and rendering. This file
//! only resolves the command name and reports the exit code.
//!
//! The GUI opens on a bare launch and on the `view` command; the rest is
//! headless.
//!
//! The Windows subsystem attribute is conditional on the build profile: a
//! release binary is a window program, so Windows does not open a console
//! before the interface, while a debug binary stays a console program so
//! `cargo run` and the headless commands keep printing to the terminal.
//! `windows_subsystem` has no effect on other platforms.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod cli;
mod drawing;
mod dxf;
mod print;

use etcharion_i18n::Localizer;

/// What the first word of the command line asks the application to do.
#[derive(Debug, PartialEq, Eq)]
enum Command<'a> {
    /// Open the interface. The arguments are the view options, or `None` for a
    /// bare launch, which opens on an empty scene with no board.
    Ui(Option<&'a [String]>),
    /// Print the build version and stop.
    Version,
    /// Print the usage and stop.
    Help,
    /// Run the headless command with this name.
    Run(&'a str),
}

/// Resolves the command line to what it asks for, touching nothing.
///
/// The decision is a function so that "a bare launch opens the window" is a
/// test, not something only a compiled binary can show.
fn command_of(args: &[String]) -> Command<'_> {
    match args.first().map(String::as_str) {
        None => Command::Ui(None),
        Some("view") => Command::Ui(Some(&args[1..])),
        Some("version" | "--version" | "-V") => Command::Version,
        Some("--help" | "-h") => Command::Help,
        Some(name) if looks_like_path(name) => Command::Ui(Some(args)),
        Some(name) => Command::Run(name),
    }
}

/// Whether the first word names a path the desktop file association passed.
///
/// File managers and installers call `Etcharion <path>` (Windows `"%1"`), not
/// `Etcharion view <path>`. An existing file or folder, anything with a path
/// separator or a leading dot, and a project name with the `.etchio` extension
/// open the interface; a plain unknown word stays an unknown command.
fn looks_like_path(argument: &str) -> bool {
    let path = std::path::Path::new(argument);
    path.exists()
        || argument.contains(['/', '\\'])
        || argument.starts_with('.')
        || path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("etchio"))
}

fn main() {
    // Windows GUI launches have no console. The log is opened before anything
    // can fail, and the panic hook writes and flushes before the default hook.
    etcharion_ui::startup::begin(env!("CARGO_PKG_VERSION"));
    etcharion_ui::startup::install_panic_hook();
    let requested = cli::offered_language();
    etcharion_ui::startup::note(&format!("locale: requested {requested:?}"));
    let localizer = match Localizer::new(&requested) {
        Ok(localizer) => localizer,
        Err(error) => {
            etcharion_ui::startup::message("locale", &error.to_string());
            eprintln!("etcharion: {error}");
            std::process::exit(1);
        }
    };

    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match command_of(&args) {
        Command::Ui(Some(options)) => cli::view(options),
        // The banner names the build and the language, and the window follows
        // it: a launch with no path used to print three lines and exit, which
        // left no way to reach the interface without knowing a board.
        Command::Ui(None) => {
            banner(&localizer);
            cli::view(&[])
        }
        Command::Version => {
            println!("etcharion {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Command::Help => {
            usage();
            0
        }
        Command::Run(name) => run(name, &args[1..]),
    };

    std::process::exit(code);
}

/// Runs a headless command by name, with the arguments that follow it.
fn run(name: &str, args: &[String]) -> i32 {
    match name {
        "gpu-probe" => cli::gpu_probe(args),
        "bench" => cli::bench(args),
        "shot" => cli::shot(args),
        "pick" => cli::pick(args),
        "project" => cli::project(args),
        "edit" => cli::edit(args),
        "export" => cli::export(args),
        "boolean" => cli::boolean(args),
        "pour" => cli::pour(args),
        "dfm" => cli::dfm(args),
        "panel" => cli::panel(args),
        "release" => cli::release(args),
        "stackup" => cli::stackup(args),
        "film" => cli::film(args),
        "netlist" => cli::netlist(args),
        "library" => cli::library(args),
        "build" => cli::build(args),
        "netlist-compare" => cli::netlist_compare(args),
        "diff" => cli::diff(args),
        "parts" => cli::parts(args),
        "info" => cli::info(args),
        "debris" => cli::debris(args),
        "accept" => cli::accept(args),
        "assembly" => cli::assembly(args),
        "compare-artwork" => cli::compare_artwork(args),
        "batch" => cli::batch(args),
        "testpoints" => cli::testpoints(args),
        "export-3d" => cli::export_3d(args),
        "export-fab" => cli::export_with(args, "gerber"),
        "export-odb" => cli::export_with(args, "odb"),
        "export-ipc2581" => cli::export_with(args, "ipc2581"),
        "parse" => cli::parse_files(args),
        "glyphs" => cli::glyphs(args),
        "native" => cli::native(args),
        "schema" => cli::schema(args),
        "stencil" => cli::stencil_cli(args),
        "check-nets" => cli::check_nets(args),
        "subtract" => cli::boolean_between(args, etcharion_geom::BooleanOp::Subtract),
        "intersect" => cli::boolean_between(args, etcharion_geom::BooleanOp::Intersect),
        "union" => cli::boolean(args),
        "extract-netlist" => cli::netlist(args),
        "compare-netlist" => cli::netlist_compare(args),
        "bom" => cli::bom(args),
        "positions" => cli::positions(args),
        "settings-install" => cli::settings_install(),
        other => {
            eprintln!("etcharion: unknown command `{other}`");
            usage();
            2
        }
    }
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
    println!("  (none)                open the interface with no board");
    println!("  view [path] [options] open a Gerber file or directory, or start empty");
    println!("  pick <path> [options]  build the pick index and hit one point");
    println!("  edit <path> [options]            hit an object, edit it, save a project");
    println!(
        "  export <path> -o <dir> [--format gerber|odb|ipc2581|ncdrill|dxf]  write artwork, a package, drill or DXF"
    );
    println!(
        "    --units mm|mil · --gerber-names as-is|protel · --gerber-precision 4:4|4:5|4:6 · --no-x2-attributes · --drill-zeros decimal|leading|trailing · --drill-files separate|single · --drill-slots routed|g85 · --dxf-units mm|mil"
    );
    println!("  boolean <path> [options]         union a layer's rings and report the result");
    println!("  pour <path> --layer N -o <file>  pour a layer into regions and write it");
    println!("  dfm <path> [options]             run design-for-manufacturing checks");
    println!("    --no-net-aware                 skip the connectivity pass");
    println!("    --netlist <file>               name pads from an IPC-D-356A netlist");
    println!("    --waivers <file>               accept matching findings");
    println!("  panel <path> [options]           array a board into a panel and write it");
    println!("  release <path> -o <dir|zip>      write a fabrication package");
    println!(
        "  stackup <path>                   build and validate the physical stackup\n  film <path> [options]            compensate copper for etching and film shrinkage"
    );
    println!(
        "  netlist <path>                   extract connectivity from copper geometry\n  library <path> [--collect]       list or fill the project library\n  library export <path> [--collect] -o <file.json>   write a library package\n  library import <path> <file.json> -o <out.etchio>  merge and save"
    );
    println!("  build <path> --recipe <file>     run automation steps from a JSON recipe");
    println!("  netlist-compare <board> <ipc356> compare geometry nets against a test netlist");
    println!("  diff <before> <after> [--json]   compare two revisions of a board");
    println!(
        "  parts <path> [--json] [--frames]  list placed components, their nets or their frames"
    );
    println!(
        "  info <path> [--json] [--nets] [--netlist <file>]  summarize layers, objects and bounds"
    );
    println!("  debris <path> [--json]           report zero-length, duplicate and stray objects");
    println!("  accept <path> [--profile <id>]   release gate over DFM findings");
    println!("  batch <root> --recipe <file> [--jobs N]  run one recipe on every board directory");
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
    println!("  version, --version, -V           print the build version");
    println!("  project write <path> -o <file>   save an encrypted .etchio project");
    println!("  project read|share <file> ...    read an .etchio project or save a password copy");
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
    println!("  --no-recent           remember no path in the recent lists or layout");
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
    println!("  --profile <id|file>   a store id or name, or a JSON file (required)");
    println!("  --netlist <file>      IPC-D-356A file; one beside the folder is used otherwise");
    println!("  --json / --markdown   report format (default markdown)");
    println!("  -o <file>             write the report to a file");
    println!();
    println!("boolean options:");
    println!("  --layer <n>           layer index (default: first copper layer)");
    println!();
    println!("edit options:");
    println!("  --x <mm> --y <mm>     point to hit (default: board centre)");
    println!("  --rotate <deg>        rotate the hit object around the Space origin");
    println!("  --nudge <mm>          move the hit object along x");
    println!("  --width <mm>          set the hit object's stroke width");
    println!("  -o <file>             write the result as a project archive");
    println!();
    println!("pick options:");
    println!("  --x <mm> --y <mm>     point to hit (default: board centre)");
    println!("  --tolerance <mm>      search radius (default 0.05)");
}

#[cfg(test)]
mod tests {
    use super::{Command, command_of};

    #[test]
    fn a_file_association_path_opens_the_interface_with_that_path() {
        // The desktop association passes the clicked path directly, as `view <path>`.
        let absolute = vec!["/tmp/sample/board.etchio".to_owned()];
        assert_eq!(
            command_of(&absolute),
            Command::Ui(Some(absolute.as_slice()))
        );
        let relative = vec!["board.etchio".to_owned()];
        assert_eq!(
            command_of(&relative),
            Command::Ui(Some(relative.as_slice()))
        );
        let folder = vec!["/tmp/sample-job".to_owned()];
        assert_eq!(command_of(&folder), Command::Ui(Some(folder.as_slice())));
        let options = vec!["board.etchio".to_owned(), "--no-recent".to_owned()];
        assert_eq!(command_of(&options), Command::Ui(Some(options.as_slice())));
        // A plain unknown word is still an unknown command.
        assert_eq!(
            command_of(&["frobnicate".to_owned()]),
            Command::Run("frobnicate")
        );
    }
}
