//! Etcharion application entry point.
//!
//! Two modes exist at 0.0.1: the build banner, and `gpu-probe`, which proves
//! that the application can select the discrete Vulkan device and present on it
//! without XWayland.
//!
//! The GUI itself lands with the viewer in the same stage.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use etcharion_i18n::Localizer;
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
    println!();
    println!("gpu-probe options:");
    println!("  --gpu <preference>    discrete | integrated | software | index:N");
    println!("  --frames <n>          frames to measure before exiting (default 120)");
    println!("  --size <w>x<h>        window size (default 1280x720)");
    println!("  --list                enumerate adapters and exit");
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
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--frames needs a value");
                    return 2;
                };
                match value.parse::<u32>() {
                    Ok(frames) if frames > 0 => options.frames = frames,
                    _ => {
                        eprintln!("--frames expects a positive integer, got `{value}`");
                        return 2;
                    }
                }
                index += 2;
            }
            "--size" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--size needs a value");
                    return 2;
                };
                let Some((width, height)) = value.split_once('x') else {
                    eprintln!("--size expects WxH, got `{value}`");
                    return 2;
                };
                let (Ok(width), Ok(height)) = (width.parse::<u32>(), height.parse::<u32>()) else {
                    eprintln!("--size expects WxH, got `{value}`");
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
