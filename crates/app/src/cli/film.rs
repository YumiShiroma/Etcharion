//! `film`: the etch and film compensation pass.
//!
//! The numbers come from the stackup unless a flag overrides them, so the
//! command stays useful without a fabricator's process sheet: copper thickness
//! divided by the etch factor is the published starting value.

use etcharion_model::Nm;
use std::path::Path;
use std::time::Instant;

use etcharion_ops::{Datum, FilmSpec, FilmSummary};

pub(crate) fn film(args: &[String]) -> i32 {
    let Some((path, spec)) = parse(args) else {
        return 2;
    };

    let mut loaded = match super::load(Path::new(&path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let started = Instant::now();
    let summary = match etcharion_ops::compensate(&mut loaded.board, &spec) {
        Ok(summary) => summary,
        Err(error) => {
            eprintln!("film: {error}");
            return 1;
        }
    };
    report(&summary, &spec, started.elapsed());
    0
}

/// Reads the flags: every value flag takes one word, the rest is the path.
///
/// Returns `None` after printing the reason, so the caller only has to return
/// the usage exit code.
fn parse(args: &[String]) -> Option<(String, FilmSpec)> {
    let mut path: Option<String> = None;
    let mut spec = FilmSpec::default();
    let mut index = 0;

    while index < args.len() {
        let flag = args[index].as_str();
        if !matches!(
            flag,
            "--offset"
                | "--per-side"
                | "--scale"
                | "--scale-x"
                | "--scale-y"
                | "--etch-factor"
                | "--plating"
                | "--datum"
        ) {
            path = Some(flag.to_owned());
            index += 1;
            continue;
        }
        let Some(value) = args.get(index + 1) else {
            eprintln!("{flag} expects a value");
            return None;
        };
        let millimetres = |value: &str| {
            value
                .parse::<f64>()
                .ok()
                .map(|mm| (mm * 1e6).round() as i64)
        };
        let number = |value: &str| value.parse::<f64>().ok();
        match flag {
            // The growth in millimetres per side; it wins over the stackup,
            // which is the number a fabricator quotes.
            "--offset" | "--per-side" => match millimetres(value) {
                Some(nm) => spec.per_side_nm = Some(nm),
                None => {
                    eprintln!("{flag} expects millimetres");
                    return None;
                }
            },
            "--scale" => match number(value) {
                Some(scale) => {
                    let ppm = ((scale - 1.0) * 1e6).round() as i64;
                    spec.scale_x_ppm = ppm;
                    spec.scale_y_ppm = ppm;
                }
                None => {
                    eprintln!("--scale expects a factor");
                    return None;
                }
            },
            "--scale-x" | "--scale-y" => match value.parse::<i64>() {
                Ok(ppm) if flag == "--scale-x" => spec.scale_x_ppm = ppm,
                Ok(ppm) => spec.scale_y_ppm = ppm,
                Err(_) => {
                    eprintln!("{flag} expects parts per million");
                    return None;
                }
            },
            "--etch-factor" => match number(value) {
                Some(factor) => spec.etch_factor = factor,
                None => {
                    eprintln!("--etch-factor expects a number");
                    return None;
                }
            },
            "--plating" => match millimetres(value) {
                Some(nm) => spec.plating_nm = nm,
                None => {
                    eprintln!("--plating expects millimetres");
                    return None;
                }
            },
            _ => match value.as_str() {
                "origin" => spec.datum = Datum::Origin,
                "board" => spec.datum = Datum::BoardCentre,
                other => {
                    eprintln!("--datum expects origin or board, not {other}");
                    return None;
                }
            },
        }
        index += 2;
    }

    let Some(path) = path else {
        eprintln!("film needs a file or directory");
        return None;
    };
    Some((path, spec))
}

fn report(summary: &FilmSummary, spec: &FilmSpec, elapsed: std::time::Duration) {
    println!(
        "film: {} layers, {} objects, {} apertures in {:.0} ms",
        summary.layers,
        summary.objects,
        summary.apertures,
        elapsed.as_secs_f64() * 1_000.0
    );
    for (name, growth) in &summary.per_side {
        println!("  {name}: {:.1} um per side", *growth as f64 / 1_000.0);
    }
    if spec.scale_x_ppm != 0 || spec.scale_y_ppm != 0 {
        println!(
            "scale {} ppm x, {} ppm y about {:?}",
            spec.scale_x_ppm, spec.scale_y_ppm, spec.datum
        );
    }
    if summary.regions_grown > 0 {
        println!("{} regions grown", summary.regions_grown);
    }
    if summary.regions_not_grown > 0 {
        println!("{} regions left as drawn", summary.regions_not_grown);
    }
    if summary.clear_shrunk > 0 {
        println!("{} clear features shrunk", summary.clear_shrunk);
    }
    if summary.clear_removed > 0 {
        println!("{} clear features closed up", summary.clear_removed);
    }
    if summary.clear_kept > 0 {
        println!("{} clear flashes left alone", summary.clear_kept);
    }
    for (shape, count) in &summary.skipped {
        println!("{count} {shape} apertures not grown");
    }
    if let (Some(before), Some(after)) = (summary.bounds_before, summary.bounds_after) {
        println!(
            "bounds {:.3} x {:.3} mm -> {:.3} x {:.3} mm",
            Nm::new(before[2] - before[0]).to_mm(),
            Nm::new(before[3] - before[1]).to_mm(),
            Nm::new(after[2] - after[0]).to_mm(),
            Nm::new(after[3] - after[1]).to_mm()
        );
    }
}

/// One `--film-*` flag of the release command.
///
/// Returns whether the value was read; the release command prints the reason
/// and exits with the usage code when it was not.
pub(crate) fn film_release_flag(flag: &str, value: &str, spec: &mut FilmSpec) -> bool {
    let millimetres = value
        .parse::<f64>()
        .ok()
        .map(|mm| (mm * 1e6).round() as i64);
    match flag {
        "--film-per-side" => millimetres.is_some_and(|nm| {
            spec.per_side_nm = Some(nm);
            true
        }),
        "--film-plating" => millimetres.is_some_and(|nm| {
            spec.plating_nm = nm;
            true
        }),
        "--film-scale" => value.parse::<f64>().is_ok_and(|scale| {
            let ppm = ((scale - 1.0) * 1e6).round() as i64;
            spec.scale_x_ppm = ppm;
            spec.scale_y_ppm = ppm;
            true
        }),
        "--film-scale-x" => value.parse::<i64>().is_ok_and(|ppm| {
            spec.scale_x_ppm = ppm;
            true
        }),
        "--film-scale-y" => value.parse::<i64>().is_ok_and(|ppm| {
            spec.scale_y_ppm = ppm;
            true
        }),
        "--film-etch-factor" => value.parse::<f64>().is_ok_and(|factor| {
            spec.etch_factor = factor;
            true
        }),
        _ => match value {
            "origin" => {
                spec.datum = Datum::Origin;
                true
            }
            "board" => {
                spec.datum = Datum::BoardCentre;
                true
            }
            _ => false,
        },
    }
}
