//! The `panel` command: array a board, summarise it, and write the layers.

use super::*;
use crate::cli::export::write_layers;
use etcharion_ops::{FrameAttachment, PanelSpec, PanelSummary, RailSides};
use std::path::PathBuf;

struct Settings {
    path: PathBuf,
    output: Option<PathBuf>,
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
    report(summary, started.elapsed());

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
    let mut spec = PanelSpec::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--columns" => {
                spec.columns = count(args, index, "--columns")?;
                index += 2;
            }
            "--rows" => {
                spec.rows = count(args, index, "--rows")?;
                index += 2;
            }
            "--gap" => {
                spec.gap_mm = number(args, index, "--gap")?;
                index += 2;
            }
            "--rail" => {
                spec.rail_mm = number(args, index, "--rail")?;
                index += 2;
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
                index += 2;
            }
            "--fiducial" => {
                spec.fiducial_mm = number(args, index, "--fiducial")?;
                index += 2;
            }
            "--fiducial-mask" => {
                spec.fiducial_mask_mm = number(args, index, "--fiducial-mask")?;
                index += 2;
            }
            "--fiducial-margin" => {
                spec.fiducial_margin_mm = number(args, index, "--fiducial-margin")?;
                index += 2;
            }
            "--tabs" | "--no-v-score" => {
                spec.attachment = FrameAttachment::Tabs;
                index += 1;
            }
            "--tab" => {
                spec.tab_mm = number(args, index, "--tab")?;
                index += 2;
            }
            "--tabs-per-edge" => {
                spec.tabs_per_edge = count(args, index, "--tabs-per-edge")?;
                index += 2;
            }
            "--mouse-bite" => {
                spec.mouse_bite_mm = number(args, index, "--mouse-bite")?;
                index += 2;
            }
            "--tab-holes" => {
                spec.tab_holes = count(args, index, "--tab-holes")?;
                index += 2;
            }
            "--rotation" => {
                spec.rotation_deg = number(args, index, "--rotation")?;
                index += 2;
            }
            "--bad" => {
                spec.bad_instances = text(args, index, "--bad")?
                    .split(',')
                    .map(|item| item.trim().parse().map_err(|_| 2))
                    .collect::<Result<Vec<usize>, i32>>()?;
                index += 2;
            }
            "--vent" => {
                spec.vent_mm = number(args, index, "--vent")?;
                index += 2;
            }
            "--vents-per-rail" => {
                spec.vents_per_rail = count(args, index, "--vents-per-rail")?;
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
    Ok(Settings { path, output, spec })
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

fn report(summary: PanelSummary, elapsed: std::time::Duration) {
    println!(
        "panel: {} instances, {} fiducials, {} seams, {} tabs, {} bites, {} vents, {} marked, {:.2} x {:.2} mm in {:.0} ms",
        summary.instances,
        summary.fiducials,
        summary.seams,
        summary.tabs,
        summary.mouse_bites,
        summary.vents,
        summary.marked,
        summary.width_nm as f64 / 1e6,
        summary.height_nm as f64 / 1e6,
        elapsed.as_secs_f64() * 1_000.0
    );
}
