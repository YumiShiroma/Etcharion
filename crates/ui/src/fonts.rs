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

/// Arrows, operators and geometric shapes, which neither Ubuntu nor Hack carry.
///
/// The help text says `Файл → Открыть`, the palette footer points `↑` and `↓`,
/// the oversize hint reads `−0.05`, and all of those used to draw as boxes: the
/// built-in faces have no arrow or minus glyph. This subset of Noto Sans Mono
/// fills those blocks and nothing else.
const PLANE: &[u8] = include_bytes!("../assets/SymbolsPlane-Regular.ttf");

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

/// An arrow leaving a box, for a link that opens in the browser.
pub(crate) const ICON_EXTERNAL: &str = "\u{f08e}";

/// A heart, for the support link.
pub(crate) const ICON_HEART: &str = "\u{f004}";

/// A pair of overlapping plates, for a button that copies a value.
pub(crate) const ICON_COPY: &str = "\u{f24d}";

/// A closed padlock, for a locked layer.
pub(crate) const ICON_LOCK: &str = "\u{f023}";

/// An open padlock, for an unlocked layer.
pub(crate) const ICON_UNLOCK: &str = "\u{f09c}";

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
    add_faces(ctx);
}

/// Replaces every font with the defaults and adds the bundled faces again.
///
/// Used by the recovery path: a driver reset can leave the egui atlas texture
/// describing glyphs the new device never received. Replacing the definitions
/// makes egui lay the atlas out from scratch and send a full texture delta, so
/// the interface cannot keep drawing from a stale atlas.
///
/// The faces are inserted into the [`egui::FontDefinitions`] directly rather
/// than through [`egui::Context::add_font`]: `set_fonts` is applied at the
/// start of the next pass, while `add_font` reads the definitions still in
/// force and would see the old names and skip the insert.
pub(crate) fn rebuild(ctx: &egui::Context) {
    ctx.set_fonts(definitions());
}

/// The default definitions plus both bundled faces at the end of the two
/// families the interface uses.
fn definitions() -> egui::FontDefinitions {
    let mut definitions = egui::FontDefinitions::default();
    for (name, data) in [("SymbolsNerdFont", SYMBOLS), ("SymbolsPlane", PLANE)] {
        definitions.font_data.insert(
            name.to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(data)),
        );
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            definitions
                .families
                .entry(family)
                .or_default()
                .push(name.to_owned());
        }
    }
    definitions
}

fn add_faces(ctx: &egui::Context) {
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
    ctx.add_font(FontInsert {
        name: "SymbolsPlane".to_owned(),
        data: egui::FontData::from_static(PLANE),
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
    fn a_rebuilt_atlas_still_carries_both_icon_faces() {
        // `rebuild` replaces the definitions; a typo that dropped a face would
        // show a box for every icon only after a suspend, which is the worst
        // moment to discover it.
        let definitions = definitions();
        assert!(definitions.font_data.contains_key("SymbolsNerdFont"));
        assert!(definitions.font_data.contains_key("SymbolsPlane"));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            let names = &definitions.families[&family];
            assert!(names.iter().any(|name| name == "SymbolsNerdFont"));
            assert!(names.iter().any(|name| name == "SymbolsPlane"));
        }
    }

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
            ICON_EXTERNAL,
            ICON_HEART,
            ICON_COPY,
            ICON_LOCK,
            ICON_UNLOCK,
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

#[cfg(test)]
mod coverage {
    use super::*;
    use ab_glyph::Font as _;

    /// Every face the interface can fall back to, in the order egui tries them.
    fn faces() -> Vec<ab_glyph::FontVec> {
        [
            epaint_default_fonts::UBUNTU_LIGHT,
            epaint_default_fonts::HACK_REGULAR,
            epaint_default_fonts::NOTO_EMOJI_REGULAR,
            epaint_default_fonts::EMOJI_ICON,
            SYMBOLS,
            PLANE,
        ]
        .iter()
        .filter_map(|bytes| ab_glyph::FontVec::try_from_vec(bytes.to_vec()).ok())
        .collect()
    }

    fn draws(faces: &[ab_glyph::FontVec], character: char) -> bool {
        faces.iter().any(|face| face.glyph_id(character).0 != 0)
    }

    /// One value per line of a Fluent file, comments and attributes dropped.
    fn values(text: &str) -> Vec<&str> {
        text.lines()
            .filter_map(|line| {
                let (key, value) = line.split_once(" = ")?;
                let key = key.trim();
                let plain = !key.is_empty()
                    && !key.starts_with('#')
                    && key.chars().all(|character| {
                        character.is_ascii_lowercase()
                            || character == '-'
                            || character.is_ascii_digit()
                    });
                if plain { Some(value) } else { None }
            })
            .collect()
    }

    /// The bug this test exists for: `Файл → Открыть` drew a box between the
    /// words, and so did every other arrow and the minus in `−0.05`, because
    /// neither built-in face has those glyphs and nothing checked.
    #[test]
    fn every_character_the_locales_use_can_be_drawn() {
        let faces = faces();
        let mut missing: Vec<(char, String)> = Vec::new();
        for text in [
            include_str!("../../i18n/locales/en/etcharion.ftl"),
            include_str!("../../i18n/locales/ru/etcharion.ftl"),
        ] {
            for value in values(text) {
                for character in value.chars() {
                    if character.is_whitespace() || draws(&faces, character) {
                        continue;
                    }
                    let entry = (character, value.to_owned());
                    if !missing.contains(&entry) {
                        missing.push(entry);
                    }
                }
            }
        }
        assert!(missing.is_empty(), "characters with no glyph: {missing:?}");
    }

    #[test]
    fn the_plane_carries_the_symbols_the_interface_quotes() {
        let faces = faces();
        for character in [
            '→', '←', '↑', '↓', '−', '·', '×', 'Δ', '≤', '≥', '…', '№', '‹', '›',
        ] {
            assert!(
                draws(&faces, character),
                "U+{:04X} would draw as a box",
                u32::from(character)
            );
        }
    }

    #[test]
    fn the_copy_button_uses_the_icon_face() {
        let code = crate::fonts::ICON_COPY.chars().next().unwrap();
        assert!(('\u{f000}'..='\u{f2ff}').contains(&code));
    }
    #[test]
    fn the_lock_icons_are_in_the_bundled_font() {
        let faces = faces();
        for icon in [ICON_LOCK, ICON_UNLOCK] {
            let character = icon.chars().next().expect("an icon is one character");
            assert!(
                draws(&faces, character),
                "U+{:04X} is not in the bundled faces",
                u32::from(character)
            );
        }
    }
}
