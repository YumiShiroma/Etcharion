//! The isolated update checker: one request, one small cache file, then exit.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut cache_path: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--cache" => {
                let Some(value) = args.next() else {
                    return ExitCode::from(2);
                };
                cache_path = Some(PathBuf::from(value));
            }
            "--version" | "-V" => {
                println!("etcharion-update-check {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            _ => return ExitCode::from(2),
        }
    }
    let Some(path) = cache_path.or_else(etcharion_update::cache_path) else {
        return ExitCode::FAILURE;
    };
    match etcharion_update::fetch_latest()
        .and_then(|cache| etcharion_update::write_cache(&path, &cache).map_err(Into::into))
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("etcharion-update-check: {error}");
            ExitCode::FAILURE
        }
    }
}
