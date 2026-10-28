//! The `diff` command: two revisions, geometry, components and connectivity.

use super::*;
use std::path::PathBuf;

struct Settings {
    before: PathBuf,
    after: PathBuf,
    json: bool,
}

pub(crate) fn diff(args: &[String]) -> i32 {
    let settings = match parse_args(args) {
        Ok(settings) => settings,
        Err(code) => return code,
    };
    let before = match load(&settings.before) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let after = match load(&settings.after) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let before_nets = etcharion_netlist::extract(&before.board);
    let after_nets = etcharion_netlist::extract(&after.board);
    let report = etcharion_diff::compare_with(
        &before.board,
        &after.board,
        Some(etcharion_diff::NetStats {
            nets: before_nets.nets.len(),
            connected: before_nets.connected_objects(),
        }),
        Some(etcharion_diff::NetStats {
            nets: after_nets.nets.len(),
            connected: after_nets.connected_objects(),
        }),
    );

    if settings.json {
        match serde_json::to_string_pretty(&report) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("diff: {error}");
                return 1;
            }
        }
        return 0;
    }

    print_report(&before.board_name, &after.board_name, &report);
    0
}

fn parse_args(args: &[String]) -> Result<Settings, i32> {
    let mut paths = Vec::new();
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return Err(2);
            }
            other => paths.push(PathBuf::from(other)),
        }
    }
    if paths.len() != 2 {
        eprintln!("diff needs two paths: <before> <after>");
        return Err(2);
    }
    Ok(Settings {
        before: paths.remove(0),
        after: paths.remove(0),
        json,
    })
}

fn print_report(before_name: &str, after_name: &str, report: &etcharion_diff::BoardDiff) {
    let summary = &report.summary;
    println!("{before_name} -> {after_name}");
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
    println!(
        "components: +{} -{} ~{}",
        report.components.added.len(),
        report.components.removed.len(),
        report.components.changed.len()
    );
    for component in &report.components.changed {
        println!("  {}: {}", component.reference, component.fields.join(", "));
    }
    if let (Some(before_nets), Some(after_nets)) = (report.nets.before_nets, report.nets.after_nets)
    {
        println!(
            "nets: {before_nets} -> {after_nets} ({} -> {} connected)",
            report.nets.before_connected.unwrap_or(0),
            report.nets.after_connected.unwrap_or(0)
        );
    }
    for line in &report.nets.pins_added {
        println!("  + {line}");
    }
    for line in &report.nets.pins_removed {
        println!("  - {line}");
    }
    for line in &report.nets.pins_changed {
        println!("  ~ {line}");
    }
    for layer in &report.layers {
        let mut notes = Vec::new();
        if layer.added > 0 || layer.removed > 0 {
            notes.push(format!("+{}, -{}", layer.added, layer.removed));
        }
        if !layer.apertures_added.is_empty() {
            notes.push(format!("apertures +{}", layer.apertures_added.len()));
        }
        if !layer.apertures_removed.is_empty() {
            notes.push(format!("apertures -{}", layer.apertures_removed.len()));
        }
        if !layer.apertures_changed.is_empty() {
            notes.push(format!("apertures ~{}", layer.apertures_changed.len()));
        }
        if layer.retyped {
            notes.push("retyped".to_owned());
        }
        if layer.before_bounds != layer.after_bounds {
            notes.push("bounds".to_owned());
        }
        println!(
            "  {:<32} {:>6} -> {:>6}  {}",
            layer.name,
            layer.before,
            layer.after,
            notes.join(", ")
        );
    }
}
