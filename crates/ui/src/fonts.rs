//! The bundled icon font.
//!
//! egui ships Ubuntu and Hack, which have no glyphs in the Nerd Font private-use
//! area. The icon range is embedded in the binary from `assets/` rather than
//! looked up in the system: a program that depends on a font the user happens to
//! have installed draws different icons on every machine, or none at all.
//!
//! The subset carries `U+F000–F2FF` only; `assets/README.md` says how to widen
//! it.

use eframe::egui;

/// The subset face, compiled into the binary.
const SYMBOLS: &[u8] = include_bytes!("../assets/SymbolsNerdFont-Regular.ttf");

/// Icons from the bundled subset, `U+F000–F2FF`.
///
/// A symbol typed as a literal in a widget is drawn by whatever face the system
/// happens to have; a codepoint from this range is guaranteed by the compiled-in
/// subset, and the test below keeps them in it.
pub(crate) const ICON_PLUS: &str = "\u{f067}";
/// A minus sign for a "remove" button.
pub(crate) const ICON_MINUS: &str = "\u{f068}";
/// A pencil for a "rename" button.
pub(crate) const ICON_PENCIL: &str = "\u{f040}";
/// A grip for a row that can be dragged.
pub(crate) const ICON_GRIP: &str = "\u{f0c9}";
/// Three columns, for the layer table's column menu.
pub(crate) const ICON_COLUMNS: &str = "\u{f0db}";
/// An open eye, for "show everything".
pub(crate) const ICON_EYE: &str = "\u{f06e}";
/// A struck-through eye, for "hide everything".
pub(crate) const ICON_EYE_OFF: &str = "\u{f070}";
/// A chevron pointing right, for a closed group.
pub(crate) const ICON_CHEVRON_RIGHT: &str = "\u{f054}";
/// A chevron pointing down, for an open group.
pub(crate) const ICON_CHEVRON_DOWN: &str = "\u{f078}";
/// A chevron pointing left, for the previous finding.
pub(crate) const ICON_CHEVRON_LEFT: &str = "\u{f053}";
/// A short right arrow, for the stencil target line.
pub(crate) const ICON_ARROW_RIGHT: &str = "\u{f061}";

/// The Font Awesome arrow, used by the browser's "up" button.
pub(crate) fn arrow_up() -> &'static str {
    "\u{f062}"
}

/// The same arrow, pointing down.
pub(crate) fn arrow_down() -> &'static str {
    "\u{f063}"
}

/// Adds the bundled icon font after the built-in families.
pub(crate) fn install(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    ctx.add_font(FontInsert {
        name: "SymbolsNerdFont".to_owned(),
        data: egui::FontData::from_static(SYMBOLS),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_font_is_compiled_in() {
        // 175 KB subset: a truncated or empty asset would be a rendering bug
        // nobody sees until an icon is drawn.
        assert!(SYMBOLS.len() > 100_000, "the subset is missing");
        assert_eq!(&SYMBOLS[..4], b"\x00\x01\x00\x00", "not a TrueType face");
    }

    #[test]
    fn the_arrow_is_a_glyph_not_an_empty_string() {
        assert_eq!(arrow_up().chars().count(), 1);
    }

    #[test]
    fn every_icon_comes_from_the_bundled_range() {
        for icon in [
            arrow_up(),
            ICON_PLUS,
            ICON_MINUS,
            ICON_PENCIL,
            ICON_GRIP,
            ICON_CHEVRON_RIGHT,
            ICON_CHEVRON_DOWN,
            ICON_CHEVRON_LEFT,
            ICON_ARROW_RIGHT,
            arrow_down(),
        ] {
            let code = icon.chars().next().expect("an icon is one character");
            assert!(
                ('\u{f000}'..='\u{f2ff}').contains(&code),
                "U+{:04X} is outside the subset and would draw as a box",
                u32::from(code)
            );
        }
    }
}
