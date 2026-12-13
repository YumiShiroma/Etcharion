//! The `panel` command: array a board, summarise it, and write the layers.

use super::*;
use crate::cli::export::write_layers;
use etcharion_model::Nm;
use etcharion_ops::{
    Bridge, Cell, ExtraCut, FrameAttachment, InnerRails, PanelSpec, PanelSummary, RailSides,
};
use std::path::PathBuf;

struct Settings {
    path: PathBuf,
    output: Option<PathBuf>,
    /// Where the handling report goes; `-` prints it instead.
    report: Option<PathBuf>,
    /// Whether the handling rules run at all.
    check: bool,
    spec: PanelSpec,
}

pub(crate) fn panel(args: &[String]) -> i32 {
    let settings = match parse_args(args) {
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

    let started = std::time::Instant::now();
    let (board, summary) = match etcharion_ops::panelize(&loaded.board, &settings.spec) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("panel: {error}");
            return 1;
        }
    };
    // A report on stdout is the whole of stdout: a summary line in front of it
    // would make the JSON unparsable.
    let to_stdout = settings
        .report
        .as_deref()
        .is_some_and(|path| path.as_os_str() == "-");
    if !to_stdout {
        report(summary, &settings.spec, started.elapsed());
    }

    // The handling rules look at the array, not the artwork, so they run on the
    // source and the specification: the panel is not built twice for a check.
    if settings.check {
        let code = panel_check(&loaded.board, &settings);
        if code != 0 {
            return code;
        }
    }

    if let Some(output) = settings.output {
        if let Err(error) = std::fs::create_dir_all(&output) {
            eprintln!("panel: cannot create {}: {error}", output.display());
            return 1;
        }
        let software = format!("Etcharion,{}", env!("CARGO_PKG_VERSION"));
        match write_layers(&board, &output, &software) {
            Ok(written) => println!("wrote {written} layers to {}", output.display()),
            Err(error) => {
                eprintln!("panel: {error}");
                return 1;
            }
        }
    }

    0
}

fn parse_args(args: &[String]) -> Result<Settings, i32> {
    let mut path = None;
    let mut output = None;
    let mut report = None;
    let mut check = false;
    let mut spec = PanelSpec::default();
    let mut index = 0;
    while index < args.len() {
        // The array's numbers are one table; the dialog's switches are the few
        // arms left below.
        if let Some(next) = spec_flag(args, index, &mut spec)? {
            index = next;
            continue;
        }
        match args[index].as_str() {
            "--check" => {
                check = true;
                index += 1;
            }
            "--report" => {
                report = Some(PathBuf::from(text(args, index, "--report")?));
                check = true;
                index += 2;
            }
            "-o" | "--output" => {
                output = Some(PathBuf::from(text(args, index, "-o")?));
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
        eprintln!("panel needs a file or directory");
        return Err(2);
    };
    Ok(Settings {
        path,
        output,
        report,
        check,
        spec,
    })
}

/// One array option, or `None` when the argument is not one of them.
///
/// Returns the index after the option and its value.
fn spec_flag(args: &[String], index: usize, spec: &mut PanelSpec) -> Result<Option<usize>, i32> {
    if let Some(next) = rail_flag(args, index, spec)? {
        return Ok(Some(next));
    }
    let next = match args[index].as_str() {
        "--columns" => {
            spec.columns = count(args, index, "--columns")?;
            index + 2
        }
        "--rows" => {
            spec.rows = count(args, index, "--rows")?;
            index + 2
        }
        "--gap" => {
            spec.gap_mm = number(args, index, "--gap")?;
            index + 2
        }
        "--fiducial" => {
            spec.fiducial_mm = number(args, index, "--fiducial")?;
            index + 2
        }
        "--fiducial-mask" => {
            spec.fiducial_mask_mm = number(args, index, "--fiducial-mask")?;
            index + 2
        }
        "--fiducial-margin" => {
            spec.fiducial_margin_mm = number(args, index, "--fiducial-margin")?;
            index + 2
        }
        "--tabs" => {
            spec.attachment = FrameAttachment::Tabs;
            index + 1
        }
        "--tab" => {
            spec.tab_mm = number(args, index, "--tab")?;
            index + 2
        }
        "--tabs-per-edge" => {
            spec.tabs_per_edge = count(args, index, "--tabs-per-edge")?;
            index + 2
        }
        "--mouse-bite" => {
            spec.mouse_bite_mm = number(args, index, "--mouse-bite")?;
            index + 2
        }
        "--tab-holes" => {
            spec.tab_holes = count(args, index, "--tab-holes")?;
            index + 2
        }
        "--rotation" => {
            spec.rotation_deg = number(args, index, "--rotation")?;
            index + 2
        }
        "--bad" => {
            spec.bad_instances = text(args, index, "--bad")?
                .split(',')
                .map(|item| item.trim().parse().map_err(|_| 2))
                .collect::<Result<Vec<usize>, i32>>()?;
            index + 2
        }
        "--vent" => {
            spec.vent_mm = number(args, index, "--vent")?;
            index + 2
        }
        "--vents-per-rail" => {
            spec.vents_per_rail = count(args, index, "--vents-per-rail")?;
            index + 2
        }
        "--bridge" => {
            push_bridge(spec, args, index, Cell::All)?;
            index + 2
        }
        "--bridge-cell" => {
            let cell = Cell::Index(count(args, index, "--bridge-cell")?);
            push_bridge(spec, args, index + 1, cell)?;
            index + 3
        }
        "--cut" => {
            push_cut(spec, args, index, Cell::All)?;
            index + 2
        }
        "--cut-cell" => {
            let cell = Cell::Index(count(args, index, "--cut-cell")?);
            push_cut(spec, args, index + 1, cell)?;
            index + 3
        }
        _ => return Ok(None),
    };
    Ok(Some(next))
}

/// The rail options: the outer sides and the rails between the boards.
///
/// They are one table because a rail is a rail: which sides carry the outer
/// frame, how wide it is, and which directions get a strip between the boards.
fn rail_flag(args: &[String], index: usize, spec: &mut PanelSpec) -> Result<Option<usize>, i32> {
    let next = match args[index].as_str() {
        "--rail" => {
            spec.rail_mm = number(args, index, "--rail")?;
            index + 2
        }
        "--rails" => {
            spec.rails = match text(args, index, "--rails")? {
                "all" => RailSides::All,
                "sides" | "left-right" => RailSides::LeftRight,
                "ends" | "top-bottom" => RailSides::TopBottom,
                "none" => RailSides::None,
                other => {
                    eprintln!("--rails expects all, sides, ends or none, not `{other}`");
                    return Err(2);
                }
            };
            index + 2
        }
        "--inner-rails" => {
            spec.inner_rails = match text(args, index, "--inner-rails")? {
                "none" => InnerRails::None,
                "columns" => InnerRails::Columns,
                "rows" => InnerRails::Rows,
                "cross" => InnerRails::Cross,
                other => {
                    eprintln!("--inner-rails expects none, columns, rows or cross, not `{other}`");
                    return Err(2);
                }
            };
            index + 2
        }
        "--inner-rail" => {
            spec.inner_rail_mm = number(args, index, "--inner-rail")?;
            index + 2
        }
        _ => return Ok(None),
    };
    Ok(Some(next))
}

/// Appends one `--bridge` value, `X,Y,LENGTH` in placed cell millimetres.
fn push_bridge(spec: &mut PanelSpec, args: &[String], index: usize, cell: Cell) -> Result<(), i32> {
    let value = text(args, index, "--bridge")?;
    let parts = value
        .split(',')
        .map(|part| part.trim().parse::<f64>())
        .collect::<Result<Vec<f64>, _>>()
        .map_err(|_| {
            eprintln!("--bridge expects X,Y,LENGTH in millimetres");
            2
        })?;
    let [x, y, length] = parts.as_slice() else {
        eprintln!("--bridge expects X,Y,LENGTH in millimetres");
        return Err(2);
    };
    spec.bridges.push(Bridge {
        cell,
        at: [*x, *y],
        length_mm: *length,
    });
    Ok(())
}

/// Appends one `--cut` value, `X,Y,W,H` in placed cell millimetres.
fn push_cut(spec: &mut PanelSpec, args: &[String], index: usize, cell: Cell) -> Result<(), i32> {
    let value = text(args, index, "--cut")?;
    let parts = value
        .split(',')
        .map(|part| part.trim().parse::<f64>())
        .collect::<Result<Vec<f64>, _>>()
        .map_err(|_| {
            eprintln!("--cut expects X,Y,W,H in millimetres");
            2
        })?;
    let [x, y, width, height] = parts.as_slice() else {
        eprintln!("--cut expects X,Y,W,H in millimetres");
        return Err(2);
    };
    spec.extra_cuts.push(ExtraCut {
        cell,
        closed: true,
        points: vec![
            [*x, *y],
            [x + width, *y],
            [x + width, y + height],
            [*x, y + height],
        ],
    });
    Ok(())
}

fn text<'a>(args: &'a [String], index: usize, flag: &str) -> Result<&'a str, i32> {
    args.get(index + 1).map(String::as_str).ok_or_else(|| {
        eprintln!("{flag} needs a value");
        2
    })
}

fn number(args: &[String], index: usize, flag: &str) -> Result<f64, i32> {
    text(args, index, flag)?.parse().map_err(|_| {
        eprintln!("{flag} expects a number");
        2
    })
}

fn count<T: std::str::FromStr>(args: &[String], index: usize, flag: &str) -> Result<T, i32> {
    text(args, index, flag)?.parse().map_err(|_| {
        eprintln!("{flag} expects a number");
        2
    })
}

/// The array as the handling rules see it, built from the specification.
///
/// The panel command and the release gate ask the same question, so they build
/// the same layout: a second copy would drift the day one of them learns a rule.
pub(crate) fn handling_layout(
    board: &etcharion_model::Board,
    spec: &PanelSpec,
) -> Result<etcharion_dfm::panel::Layout, String> {
    let cells =
        etcharion_ops::panel::panel_cells(board, spec).map_err(|error| error.to_string())?;
    let metrics =
        etcharion_ops::panel::measure_panel(board, spec).map_err(|error| error.to_string())?;
    let vscore = matches!(
        spec.attachment,
        FrameAttachment::VCut | FrameAttachment::Mixed
    );
    Ok(etcharion_dfm::panel::Layout {
        panel: etcharion_dfm::panel::outline(metrics.panel_w_nm, metrics.panel_h_nm),
        cells,
        rail_mm: if spec.rails == RailSides::None {
            0.0
        } else {
            spec.rail_mm
        },
        rails: spec.rails != RailSides::None,
        tab_mm: spec.tab_mm,
        tabs: matches!(
            spec.attachment,
            FrameAttachment::Tabs | FrameAttachment::Mixed
        ),
        // The seam width follows the attachment: a scored array cuts one, and
        // the specification has no field for it yet.
        vscore_mm: if vscore { 0.2 } else { 0.0 },
        mouse_bite_mm: spec.mouse_bite_mm,
        // A mark goes on a rail; no rail, no mark, so nothing to count.
        fiducials_enabled: spec.fiducial_mm > 0.0 && spec.rails != RailSides::None,
        fiducials: fiducial_centres(spec, &metrics),
        bad: spec.bad_instances.len(),
    })
}

/// Runs the handling rules over an array.
pub(crate) fn handling_report(
    board: &etcharion_model::Board,
    spec: &PanelSpec,
) -> Result<etcharion_dfm::Report, String> {
    let layout = handling_layout(board, spec)?;
    Ok(etcharion_dfm::panel::check(
        &layout,
        &etcharion_dfm::panel::Limits::default(),
    ))
}

/// Runs the handling rules and writes or prints their report.
fn panel_check(board: &etcharion_model::Board, settings: &Settings) -> i32 {
    let report = match handling_report(board, &settings.spec) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("panel: {error}");
            return 1;
        }
    };
    let text = match serde_json::to_string_pretty(&report) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("panel: {error}");
            return 1;
        }
    };
    match settings.report.as_deref().map(std::path::Path::to_path_buf) {
        Some(path) if path.as_os_str() == "-" => println!("{text}"),
        Some(path) => {
            if let Err(error) = std::fs::write(&path, format!("{text}\n")) {
                eprintln!("panel: cannot write {}: {error}", path.display());
                return 1;
            }
            println!(
                "panel: {} finding(s) -> {}",
                report.findings.len(),
                path.display()
            );
        }
        None => {
            println!(
                "panel: {} finding(s), {} error(s)",
                report.findings.len(),
                report.count(etcharion_dfm::Severity::Error)
            );
        }
    }
    i32::from(report.count(etcharion_dfm::Severity::Error) > 0)
}

/// The fiducial centres the specification places.
fn fiducial_centres(
    spec: &PanelSpec,
    metrics: &etcharion_ops::PanelMetrics,
) -> Vec<etcharion_model::Point> {
    etcharion_ops::panel::fiducial_points(spec, metrics.panel_w_nm, metrics.panel_h_nm)
}

fn report(summary: PanelSummary, spec: &PanelSpec, elapsed: std::time::Duration) {
    let inner = if spec.inner_rails.enabled() {
        spec.inner_rail_mm
            .clamp(0.0, etcharion_ops::MAX_INNER_RAIL_MM)
    } else {
        0.0
    };
    println!(
        "panel: {} instances, {} fiducials ({} pads), {} V-cuts, {} bridges, {} skipped, {} cuts, {} rings, {} tabs ({} skipped), {} bites, {} vents, {} marked, rail {:.2} mm, inner rail {:.2} mm, {:.2} x {:.2} mm in {:.0} ms",
        summary.instances,
        summary.fiducials,
        summary.fiducial_pads,
        summary.seams,
        summary.bridges,
        summary.bridges_skipped,
        summary.extra_cuts,
        summary.rings,
        summary.tabs,
        summary.tabs_skipped,
        summary.mouse_bites,
        summary.vents,
        summary.marked,
        spec.rail_mm,
        inner,
        Nm::new(summary.width_nm).to_mm(),
        Nm::new(summary.height_nm).to_mm(),
        elapsed.as_secs_f64() * 1_000.0
    );
}
