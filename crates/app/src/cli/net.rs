//! Connectivity and DFM commands.

use super::*;
use std::path::PathBuf;

pub(crate) fn netlist(args: &[String]) -> i32 {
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

pub(crate) fn netlist_compare(args: &[String]) -> i32 {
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
    for names in comparison.merged.iter().take(10) {
        println!("  merged nets: {names}");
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

/// What the DFM command was asked for.
struct DfmArgs {
    path: PathBuf,
    output: Option<PathBuf>,
    profile_id: String,
    json: bool,
    net_aware: bool,
    waivers_path: Option<PathBuf>,
    netlist_path: Option<PathBuf>,
}

fn parse_dfm_args(args: &[String]) -> Result<DfmArgs, i32> {
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut profile_id = String::new();
    let mut json = false;
    let mut net_aware = true;
    let mut waivers_path: Option<PathBuf> = None;
    let mut netlist_path: Option<PathBuf> = None;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--profile" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--profile needs a value");
                    return Err(2);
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
            "--netlist" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--netlist needs a path");
                    return Err(2);
                };
                netlist_path = Some(PathBuf::from(value));
                index += 2;
            }
            "--waivers" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--waivers needs a path");
                    return Err(2);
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
        eprintln!("dfm needs a file or directory");
        return Err(2);
    };
    Ok(DfmArgs {
        path,
        output,
        profile_id,
        json,
        net_aware,
        waivers_path,
        netlist_path,
    })
}

/// The report as JSON or as Markdown, without printing anything.
fn dfm_text(report: &etcharion_dfm::Report, json: bool) -> Result<String, String> {
    if json {
        report.to_json().map_err(|error| error.to_string())
    } else {
        Ok(report.to_markdown())
    }
}

/// Runs the rules with the connectivity the file states, or with the
/// extractor's when it states none.
///
/// The source travels with the map so the report can say `Nets: 368 extracted`
/// or `Nets: 233 imported` and the engine can refuse to call an extracted
/// junction a short. A file that names its copper wins; a file that does not is
/// still checked by geometry, with the source marked as a guess.
pub(crate) fn run_dfm(
    board: &etcharion_model::Board,
    profile: &etcharion_dfm::Profile,
) -> etcharion_dfm::Report {
    run_dfm_with_note(board, profile, None)
}

/// The same run, carrying what an IPC-D-356 import measured into the report.
pub(crate) fn run_dfm_with_note(
    board: &etcharion_model::Board,
    profile: &etcharion_dfm::Profile,
    note: Option<&etcharion_dfm::NetlistReport>,
) -> etcharion_dfm::Report {
    if let Some(imported) = etcharion_dfm::imported_nets(board) {
        return etcharion_dfm::run_with_netlist(board, profile, Some(imported.nets()), note);
    }
    let netlist = etcharion_netlist::extract(board);
    let nets = netlist.net_map();
    etcharion_dfm::run_with_netlist(
        board,
        profile,
        Some(etcharion_dfm::Nets {
            map: &nets,
            source: netlist.source,
        }),
        note,
    )
}

/// Writes the report to a file, or prints it, then the one-line summary.
fn emit_dfm(
    text: &str,
    report: &etcharion_dfm::Report,
    profile_id: &str,
    elapsed_ms: f64,
    output: Option<&std::path::Path>,
) -> i32 {
    if let Some(output) = output {
        if let Err(error) = std::fs::write(output, text) {
            eprintln!("dfm: cannot write {}: {error}", output.display());
            return 1;
        }
        println!(
            "{profile_id}: {} findings in {elapsed_ms:.0} ms -> {}",
            report.findings.len(),
            output.display()
        );
    } else {
        println!("{text}");
        eprintln!(
            "{profile_id}: {} findings, {} waived, in {elapsed_ms:.0} ms",
            report.findings.len(),
            report.waived_count(),
        );
    }
    i32::from(report.count(etcharion_dfm::Severity::Error) > 0)
}

pub(crate) fn dfm(args: &[String]) -> i32 {
    let args = match parse_dfm_args(args) {
        Ok(args) => args,
        Err(code) => return code,
    };
    if args.profile_id.is_empty() {
        eprintln!(
            "dfm needs --profile <file>; a profile comes from the app's profile store or from a JSON file passed with --profile"
        );
        return 2;
    }
    let profile = match super::load_profile(&args.profile_id) {
        Ok(profile) => profile,
        Err(error) => {
            eprintln!("dfm: {error}");
            return 2;
        }
    };
    let loaded = match load(&args.path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let found = if args.net_aware {
        match super::netlist_file::find(&args.path, args.netlist_path.as_deref()) {
            Ok(found) => found,
            Err(message) => {
                eprintln!("dfm: {message}");
                return 1;
            }
        }
    } else {
        None
    };
    let mut board = loaded.board;
    let note = found
        .as_ref()
        .map(|found| super::netlist_file::import(&mut board, found));

    let started = std::time::Instant::now();
    let mut report = if args.net_aware {
        run_dfm_with_note(&board, &profile, note.as_ref())
    } else {
        etcharion_dfm::run_with_nets(&board, &profile, None)
    };
    if let Some(path) = &args.waivers_path {
        let waivers = match read_waivers(path) {
            Ok(waivers) => waivers,
            Err(message) => {
                eprintln!("dfm: {message}");
                return 1;
            }
        };
        report.apply_waivers(&waivers);
    }
    let elapsed_ms = started.elapsed().as_secs_f64() * 1_000.0;

    let text = match dfm_text(&report, args.json) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("dfm: {error}");
            return 1;
        }
    };
    emit_dfm(
        &text,
        &report,
        &args.profile_id,
        elapsed_ms,
        args.output.as_deref(),
    )
}

pub(crate) fn accept(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut profile_id = String::new();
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
    if profile_id.is_empty() {
        eprintln!(
            "accept needs --profile <file>; a profile comes from the app's profile store or from a JSON file passed with --profile"
        );
        return 2;
    }
    let profile = match super::load_profile(&profile_id) {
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
        .any(|layer| layer.kind() == etcharion_model::LayerKind::Outline);
    let started = std::time::Instant::now();
    let mut report = run_dfm(&loaded.board, &profile);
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
