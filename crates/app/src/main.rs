//! Etcharion application entry point.
//!
//! The GUI lands at 0.0.1. Until then the binary reports its build and loads the
//! localisation bundle, so a broken `.ftl` resource fails on the first run
//! instead of on the first dialog.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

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

    println!(
        "{} {}",
        localizer.tr("app-title"),
        env!("CARGO_PKG_VERSION")
    );
    println!("{}", localizer.tr("app-subtitle"));
    println!("{} {}", localizer.tr("status-ready"), localizer.language());
}
