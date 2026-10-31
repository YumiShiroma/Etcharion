//! System font fallbacks.
//!
//! egui ships Ubuntu and Hack, which have no glyphs in the Nerd Font
//! private-use area. Loading Symbols Nerd Font as the last fallback makes the
//! icon range usable without changing the face of the interface.

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui;

/// Set when a Nerd Font was loaded.
static NERD: AtomicBool = AtomicBool::new(false);

/// The Font Awesome arrow, or an empty string when no Nerd Font is installed.
pub(crate) fn arrow_up() -> &'static str {
    if NERD.load(Ordering::Relaxed) {
        "\u{f062}"
    } else {
        ""
    }
}

/// Adds a Nerd Font after the built-in families.
pub(crate) fn install(ctx: &egui::Context) {
    let Some(path) = nerd_font() else {
        return;
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };
    let name = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("nerd")
        .to_owned();
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    NERD.store(true, Ordering::Relaxed);
    ctx.add_font(FontInsert {
        name,
        data: egui::FontData::from_owned(bytes),
        families: vec![
            InsertFontFamily {
                family: egui::FontFamily::Proportional,
                priority: FontPriority::Lowest,
            },
            InsertFontFamily {
                family: egui::FontFamily::Monospace,
                priority: FontPriority::Lowest,
            },
        ],
    });
}

/// The first Nerd Font on this system, if any.
fn nerd_font() -> Option<std::path::PathBuf> {
    const CANDIDATES: &[&str] = &[
        "/usr/share/fonts/TTF/SymbolsNerdFont-Regular.ttf",
        "/usr/share/fonts/TTF/SymbolsNerdFontMono-Regular.ttf",
        "/usr/share/fonts/TTF/MesloLGLDZNerdFont-Regular.ttf",
        "/usr/share/fonts/OTF/SymbolsNerdFont-Regular.otf",
    ];
    for candidate in CANDIDATES {
        let path = std::path::PathBuf::from(candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    let home = std::env::var_os("HOME")?;
    let path =
        std::path::PathBuf::from(home).join(".local/share/fonts/SymbolsNerdFont-Regular.ttf");
    path.is_file().then_some(path)
}
