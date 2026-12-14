//! Gerber reading.
//!
//! One file becomes one [`Layer`]. Classification from the file name follows
//! KiCad, Altium and PADS conventions; an unknown suffix lands in
//! [`LayerKind::Other`] rather than being guessed at.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod block;
mod commands;
mod macro_outline;
mod parser;
mod polarity;
mod scan;
mod transform;
pub mod writer;

#[path = "macro.rs"]
mod aperture_macro;

pub use aperture_macro::{Expr, MacroDef, Primitive, evaluate, parse_macro};
pub use parser::{ParseStats, Parsed, parse};
pub use writer::{DEFAULT_APERTURE_NM, Format, Precision, Units, gerber_text, gerber_text_with};

use etcharion_model::{LayerKind, LayerSide};
use thiserror::Error;

/// A failure while reading a Gerber file.
#[derive(Debug, Error)]
pub enum GerberError {
    /// The input had no bytes.
    #[error("`{0}` is empty")]
    Empty(String),
    /// A count in the file is above the limit this reader enforces.
    #[error("`{file}` asks for {value} {what}; the limit is {max}")]
    Limit {
        /// File that asked.
        file: String,
        /// What was counted.
        what: &'static str,
        /// The count the file states.
        value: u64,
        /// The largest count the reader accepts.
        max: u64,
    },
    /// A value in the file is outside the range the reader can represent.
    #[error("`{file}` has {what}, which the reader cannot represent")]
    InvalidValue {
        /// File that carried the value.
        file: String,
        /// What the value was, in words.
        what: &'static str,
    },
}

/// Most vertices one polygon aperture or one macro polygon may have.
///
/// The Gerber standard's own polygon aperture tops out in the low tens; a
/// macro outline is a pad, not a fill. 4 096 is far above either while keeping
/// a ring's allocation and its boolean union bounded.
pub(crate) const MAX_POLYGON_VERTICES: u64 = 4_096;

/// Most copies one step-and-repeat axis may ask for.
pub(crate) const MAX_REPEAT_AXIS: u32 = 1_000;

/// Most copies one step-and-repeat block may make in total.
///
/// A 1 000 × 1 000 array of one flash is a million objects, which is a
/// legitimate panel; the object budget below still stops a large block from
/// multiplying into memory the machine cannot hold.
pub(crate) const MAX_REPEAT_COPIES: u64 = 1_000_000;

/// Most objects one file may produce, before or after `SR`/`AB` amplification.
///
/// A dense real layer is tens of thousands of objects. Two million keeps a
/// 1 000 × 1 000 array of single-object cells working while refusing the
/// 2e9 objects a small file can ask for with one `%SR*%` or a flashed block.
pub(crate) const MAX_OBJECTS: u64 = 2_000_000;

/// Deepest nested arithmetic expression in an aperture macro.
pub(crate) const MAX_EXPR_DEPTH: usize = 32;

/// Most operator nodes one aperture-macro expression may build.
pub(crate) const MAX_EXPR_NODES: usize = 256;

/// The inner copper layer number of a `.g1`..`.g32` file name.
///
/// KiCad and Altium both name inner copper this way; the number is the layer
/// index, not a side.
fn inner_copper_index(name: &str) -> Option<u32> {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension)?;
    let digits = extension.strip_prefix('g')?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// Classifies a file name into a layer kind and side.
#[must_use]
pub fn classify(name: &str) -> (LayerKind, LayerSide) {
    let lower = name.to_ascii_lowercase();
    let extension = lower.rsplit_once('.').map(|(_, extension)| extension);
    let named_side = if lower.contains("-f_") || lower.contains("_f_") || lower.contains("top") {
        LayerSide::Top
    } else if lower.contains("-b_") || lower.contains("_b_") || lower.contains("bottom") {
        LayerSide::Bottom
    } else if lower.contains("in1_") || lower.contains("inner") {
        LayerSide::Inner
    } else {
        LayerSide::None
    };

    let named_kind =
        if lower.contains("edge_cuts") || lower.contains("outline") || lower.contains("keepout") {
            LayerKind::Outline
        } else if lower.contains("mask") {
            LayerKind::SolderMask
        } else if lower.contains("silk") {
            LayerKind::Silkscreen
        } else if lower.contains("paste") {
            LayerKind::Paste
        } else if lower.contains("cu.")
            || lower.contains("copper")
            || lower.ends_with(".gtl")
            || lower.ends_with(".gbl")
            || inner_copper_index(&lower).is_some()
        {
            LayerKind::Copper
        } else if lower.contains("fab")
            || lower.contains("courtyard")
            || lower.contains("user")
            || lower.contains("drawing")
            || lower.contains("comment")
            || lower.contains("mechanical")
        {
            LayerKind::Mechanical
        } else {
            LayerKind::Other
        };

    // Altium's level export writes the function into the stem token, not the
    // extension: `gtl_lev.gbr`, `l2n_lev.gbr`, `gts_lev.gbr`. The extension
    // table sees a plain `.gbr` there, so the token is read as well.
    let token = lower
        .rsplit_once('.')
        .map_or(lower.as_str(), |(stem, _)| stem)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .unwrap_or("");
    let named_kind = if named_kind == LayerKind::Other {
        token_layer(token).map_or(LayerKind::Other, |(kind, _)| kind)
    } else {
        named_kind
    };
    let named_side = if named_side == LayerSide::None {
        token_layer(token).map_or(LayerSide::None, |(_, side)| side)
    } else {
        named_side
    };

    // Altium (and KiCad's Gerber export) name the function in the extension
    // when the file name itself says nothing; the extension is only consulted
    // for what the name left unsaid.
    let from_extension = extension.and_then(extension_layer);
    let kind = if named_kind == LayerKind::Other {
        from_extension.map_or(LayerKind::Other, |(kind, _)| kind)
    } else {
        named_kind
    };
    let side = if named_side != LayerSide::None {
        named_side
    } else {
        from_extension.map_or(LayerSide::None, |(_, side)| side)
    };

    // An inner copper layer has no top or bottom, whatever the name says.
    let side = if kind == LayerKind::Copper && inner_copper_index(&lower).is_some() {
        LayerSide::Inner
    } else {
        side
    };

    (kind, side)
}

/// The layer a name token stands for.
///
/// The first token of an Altium level export is the function (`gtl`, `l2n`,
/// `gts`), and the same tokens are the classic Gerber extensions. Inner copper
/// is `l<number><n|s>`, where the letter is Altium's negative or signal plane;
/// both are copper inside the board.
fn token_layer(token: &str) -> Option<(LayerKind, LayerSide)> {
    let named = match token {
        "gtl" | "cmp" => (LayerKind::Copper, LayerSide::Top),
        "gbl" | "sol" => (LayerKind::Copper, LayerSide::Bottom),
        "gts" | "stc" | "smt" => (LayerKind::SolderMask, LayerSide::Top),
        "gbs" | "sts" | "ssb" | "smb" => (LayerKind::SolderMask, LayerSide::Bottom),
        "gto" => (LayerKind::Silkscreen, LayerSide::Top),
        "gbo" => (LayerKind::Silkscreen, LayerSide::Bottom),
        "gtp" | "spt" => (LayerKind::Paste, LayerSide::Top),
        "gbp" | "spb" => (LayerKind::Paste, LayerSide::Bottom),
        "gko" => (LayerKind::Outline, LayerSide::None),
        "gm" => (LayerKind::Mechanical, LayerSide::None),
        _ => {
            if let Some(rest) = token.strip_prefix('g') {
                let plane = rest.chars().next()?;
                if plane == 'm' && rest[1..].chars().all(|c| c.is_ascii_digit()) {
                    return Some((LayerKind::Mechanical, LayerSide::None));
                }
                return None;
            }
            let rest = token.strip_prefix('l')?;
            let plane = rest.chars().last()?;
            let number = rest.strip_suffix(plane)?;
            if !matches!(plane, 'n' | 's' | 'i')
                || number.is_empty()
                || !number.chars().all(|c| c.is_ascii_digit())
            {
                return None;
            }
            (LayerKind::Copper, LayerSide::Inner)
        }
    };
    Some(named)
}

/// The layer an Altium-style extension stands for.
fn extension_layer(extension: &str) -> Option<(LayerKind, LayerSide)> {
    let pair = match extension {
        "gtl" | "cmp" => (LayerKind::Copper, LayerSide::Top),
        "gbl" | "sol" => (LayerKind::Copper, LayerSide::Bottom),
        "gts" | "stc" | "smt" => (LayerKind::SolderMask, LayerSide::Top),
        "gbs" | "sts" | "ssb" | "smb" => (LayerKind::SolderMask, LayerSide::Bottom),
        "gto" => (LayerKind::Silkscreen, LayerSide::Top),
        "gbo" => (LayerKind::Silkscreen, LayerSide::Bottom),
        "gtp" | "spt" => (LayerKind::Paste, LayerSide::Top),
        "gbp" | "spb" => (LayerKind::Paste, LayerSide::Bottom),
        // Altium keeps the board shape on the keep-out layer and writes it as
        // `GKO`; a mechanical `GM1` is a drawing, not an edge.
        "gko" => (LayerKind::Outline, LayerSide::None),
        "gm" | "gm1" | "gm2" | "gm3" | "gm4" | "gm5" | "gm6" | "gm7" | "gm8" | "gm9" => {
            (LayerKind::Mechanical, LayerSide::None)
        }
        _ => return None,
    };
    Some(pair)
}

/// Reports whether a file name looks like Gerber artwork.
#[must_use]
pub fn is_gerber(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let Some(extension) = lower.rsplit_once('.').map(|(_, extension)| extension) else {
        return false;
    };
    // Inner copper layers use `g1`..`g9` in Altium and older KiCad exports.
    if extension.len() >= 2
        && extension.starts_with('g')
        && extension[1..].chars().all(|c| c.is_ascii_digit())
    {
        return true;
    }
    matches!(
        extension,
        "gbr"
            | "ger"
            | "gtl"
            | "gbl"
            | "gts"
            | "gbs"
            | "gto"
            | "gbo"
            | "gtp"
            | "gbp"
            | "gm1"
            | "gm"
            | "gko"
            | "pho"
            | "art"
            | "cmp"
            | "sol"
            | "stc"
            | "sts"
            | "sst"
            | "ssb"
            | "smt"
            | "smb"
            | "spt"
            | "spb"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn altium_level_names_are_classified_by_their_token() {
        // Altium's level export: the function is the stem token and the
        // extension is a plain `.gbr`, so the extension table sees nothing.
        assert_eq!(classify("gtl_lev.gbr"), (LayerKind::Copper, LayerSide::Top));
        assert_eq!(
            classify("gbl_lev.gbr"),
            (LayerKind::Copper, LayerSide::Bottom)
        );
        assert_eq!(
            classify("gts_lev.gbr"),
            (LayerKind::SolderMask, LayerSide::Top)
        );
        assert_eq!(
            classify("gto_lev.gbr"),
            (LayerKind::Silkscreen, LayerSide::Top)
        );
        assert_eq!(classify("gtp_lev.gbr"), (LayerKind::Paste, LayerSide::Top));
        assert_eq!(
            classify("l2n_lev.gbr"),
            (LayerKind::Copper, LayerSide::Inner)
        );
        assert_eq!(
            classify("l13s_lev.gbr"),
            (LayerKind::Copper, LayerSide::Inner)
        );
        assert_eq!(
            classify("gm1_lev.gbr"),
            (LayerKind::Mechanical, LayerSide::None)
        );
        assert_eq!(classify("board.gbr"), (LayerKind::Other, LayerSide::None));
        // The other exporters' habits, so a rename cannot silently lose a
        // layer: KiCad's `-F_Cu`, CAM350's plain `.gbr`, OrCAD's `.art`, and
        // an Altium `-B_SilkS` name.
        assert_eq!(
            classify("project-F_Cu.gbr"),
            (LayerKind::Copper, LayerSide::Top)
        );
        assert_eq!(
            classify("project-B_Cu.gbr"),
            (LayerKind::Copper, LayerSide::Bottom)
        );
        assert_eq!(
            classify("project-F_Silkscreen.gbr"),
            (LayerKind::Silkscreen, LayerSide::Top)
        );
        assert_eq!(
            classify("project-F_Mask.gbr"),
            (LayerKind::SolderMask, LayerSide::Top)
        );
        assert_eq!(
            classify("art/board.art"),
            (LayerKind::Other, LayerSide::None)
        );
    }

    #[test]
    fn altium_extensions_are_classified() {
        assert_eq!(classify("board-A.GTL"), (LayerKind::Copper, LayerSide::Top));
        assert_eq!(
            classify("board-A.GBL"),
            (LayerKind::Copper, LayerSide::Bottom)
        );
        assert_eq!(
            classify("board-A.GTS"),
            (LayerKind::SolderMask, LayerSide::Top)
        );
        assert_eq!(
            classify("board-A.GBS"),
            (LayerKind::SolderMask, LayerSide::Bottom)
        );
        assert_eq!(
            classify("board-A.GKO"),
            (LayerKind::Outline, LayerSide::None)
        );
        assert_eq!(
            classify("board.GTO"),
            (LayerKind::Silkscreen, LayerSide::Top)
        );
        assert_eq!(classify("board.GTP"), (LayerKind::Paste, LayerSide::Top));
        assert_eq!(
            classify("board.GM1"),
            (LayerKind::Mechanical, LayerSide::None)
        );
        // A name that states its function wins over the extension.
        assert_eq!(
            classify("board-Edge_Cuts.gm1"),
            (LayerKind::Outline, LayerSide::None)
        );
    }

    #[test]
    fn kicad_names_are_classified() {
        assert_eq!(
            classify("board-F_Cu.gtl"),
            (LayerKind::Copper, LayerSide::Top)
        );
        assert_eq!(
            classify("board-B_Cu.gbl"),
            (LayerKind::Copper, LayerSide::Bottom)
        );
        assert_eq!(
            classify("board-F_Mask.gts"),
            (LayerKind::SolderMask, LayerSide::Top)
        );
        assert_eq!(
            classify("board-F_Silkscreen.gto"),
            (LayerKind::Silkscreen, LayerSide::Top)
        );
        assert_eq!(
            classify("board-F_Paste.gtp"),
            (LayerKind::Paste, LayerSide::Top)
        );
        assert_eq!(
            classify("board-Edge_Cuts.gm1"),
            (LayerKind::Outline, LayerSide::None)
        );
        assert_eq!(
            classify("board-F_Fab.gbr"),
            (LayerKind::Mechanical, LayerSide::Top)
        );
    }

    #[test]
    fn inner_copper_layers_are_classified() {
        assert_eq!(classify("board.g1"), (LayerKind::Copper, LayerSide::Inner));
        assert_eq!(
            classify("One-Air-Max-GND.g2"),
            (LayerKind::Copper, LayerSide::Inner)
        );
        assert_eq!(classify("board.g12"), (LayerKind::Copper, LayerSide::Inner));
        // A generic Gerber is not guessed at, and a mechanical layer is not
        // inner copper.
        assert_eq!(classify("board.gbr"), (LayerKind::Other, LayerSide::None));
        assert_eq!(
            classify("board-Edge_Cuts.gm1"),
            (LayerKind::Outline, LayerSide::None)
        );
    }

    #[test]
    fn a_format_with_absurd_decimal_digits_is_skipped_not_a_panic() {
        // Found by `cargo fuzz run gerber`: `Y46500000` was read as a decimal
        // count of 6,500,000, so `10i128.pow` panicked with "attempt to
        // exponentiate with overflow". A format field is two digits.
        let text = b"G04 rion conformance fixture*\n\
%TF.FileFunction,Soldermask,Top*%\n\
%FSLAX85Y46500000*%\n\
D10*\n\
X100000Y0010000000D03*\n\
M02*\n";
        let parsed = parse("fuzz.gbr", text).expect("parsed");
        assert_eq!(parsed.layer.objects.len(), 1, "the flash survives");
    }

    #[test]
    fn a_coordinate_too_long_for_i128_is_skipped() {
        let digits = "9".repeat(2000);
        let text = format!("%FSLAX46Y46*%\nD10*\nX{digits}Y0D03*\nM02*\n");
        let parsed = parse("long.gbr", text.as_bytes()).expect("parsed");
        // The coordinate is dropped and the flash keeps the modal position.
        assert!(parsed.layer.objects.len() <= 1);
    }

    #[test]
    fn a_clear_region_opens_a_hole_in_the_pour_before_it() {
        // A pour, then the clearance around a pad, as an exporter writes it.
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100000*%\nG01*\n\
%LPD*%\nG36*\nX0Y0D02*\nX1000000D01*\nY1000000D01*\nX0D01*\nY0D01*\nG37*\n\
%LPC*%\nG36*\nX250000Y250000D02*\nX750000D01*\nY750000D01*\nX250000D01*\nY250000D01*\nG37*\n\
M02*\n";
        let parsed = parse("pour.gbr", text).expect("parsed");
        assert_eq!(parsed.stats.clear_cut, 1, "the pour is cut");
        let layer = &parsed.layer;
        let region = layer
            .objects
            .iter()
            .find(|object| object.kind == etcharion_model::ObjectKind::Region)
            .expect("the pour survives");
        let holes = layer.object_holes(region).collect::<Vec<_>>();
        assert_eq!(holes.len(), 1, "the clearance becomes a hole");
        assert_eq!(holes[0].len(), 4);
        // The hole is the clear square, not the whole pour.
        let bbox = layer.object_bounds_geometry(region).expect("bounds");
        assert_eq!(bbox.width(), etcharion_model::Nm::new(1_000_000));
    }

    #[test]
    fn a_clear_flash_is_dropped_not_kept_as_an_opening() {
        // `%LPC*%` draws where the mask is present. The reader resolves it and
        // drops the flash, so a mask opening can never be a clear object.
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.500000*%\nD10*\n\
%LPC*%\nX0Y0D03*\n%LPD*%\nX1000000Y0D03*\nM02*\n";
        let parsed = parse("mask-clear.gbr", text).expect("parsed");
        assert_eq!(parsed.stats.clear_objects, 1);
        assert_eq!(parsed.layer.objects.len(), 1, "only the dark opening stays");
        assert!(!parsed.layer.objects[0].clear);
    }

    #[test]
    fn a_step_and_repeat_copies_the_block() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\n\
%SRX2Y1I5000000J0*%\nX0Y0D03*\n%SR*%\nM02*\n";
        let parsed = parse("panel.gbr", text).expect("parsed");
        assert_eq!(parsed.stats.repeated, 1);
        assert_eq!(parsed.layer.objects.len(), 2);
        let second = parsed.layer.object_points(&parsed.layer.objects[1]);
        assert_eq!(second[0].x, etcharion_model::Nm::new(5_000_000));
    }

    #[test]
    fn a_turn_moves_the_flash_about_the_origin() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\n\
%LR90*%\nX1000000Y0D03*\nM02*\n";
        let parsed = parse("turned.gbr", text).expect("parsed");
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(point.x.get(), 0);
        assert_eq!(point.y, etcharion_model::Nm::new(1_000_000));
    }

    #[test]
    fn a_mirror_sends_the_flash_to_the_other_side() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\n\
%LMX*%\nX1000000Y500000D03*\nM02*\n";
        let parsed = parse("mirror.gbr", text).expect("parsed");
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(point.x, etcharion_model::Nm::new(-1_000_000));
        assert_eq!(point.y, etcharion_model::Nm::new(500_000));
    }

    #[test]
    fn an_image_offset_moves_the_flash() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\n\
%OFA1000000B-500000*%\nX0Y0D03*\nM02*\n";
        let parsed = parse("offset.gbr", text).expect("parsed");
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(point.x, etcharion_model::Nm::new(1_000_000));
        assert_eq!(point.y, etcharion_model::Nm::new(-500_000));
    }

    #[test]
    fn an_image_scale_doubles_the_board() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\n\
%SFA2B2*%\nX1000000Y0D03*\nM02*\n";
        let parsed = parse("scaled.gbr", text).expect("parsed");
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(point.x, etcharion_model::Nm::new(2_000_000));
        // The pad is drawn from a rebuilt aperture, twice as wide.
        assert!(
            parsed
                .layer
                .apertures
                .values()
                .any(|aperture| aperture.shape
                    == etcharion_model::ApertureShape::Circle {
                        diameter: etcharion_model::Nm::new(2_000_000)
                    }),
            "no scaled aperture among {:?}",
            parsed
                .layer
                .apertures
                .values()
                .map(|aperture| &aperture.shape)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_non_positive_image_scale_is_refused() {
        for command in ["%SFA0B1*%", "%SFA1B-2*%"] {
            let text = format!(
                "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\n{command}\nX0Y0D03*\nM02*\n"
            );
            let error = parse("bad-scale.gbr", text.as_bytes()).unwrap_err();
            assert!(
                error.to_string().contains("not positive and finite"),
                "{error}"
            );
        }
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\n\
%LS0*%\nX0Y0D03*\nM02*\n";
        let error = parse("bad-ls.gbr", text).unwrap_err();
        assert!(
            error.to_string().contains("not positive and finite"),
            "{error}"
        );
    }

    #[test]
    fn an_unrepresentable_offset_is_dropped_not_saturated() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\n\
%OFA999999999999999999999999999999.0B0*%\nX1000000Y0D03*\nM02*\n";
        let parsed = parse("huge-offset.gbr", text).expect("parsed");
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(
            point.x,
            etcharion_model::Nm::new(1_000_000),
            "the absurd offset is ignored instead of pinning the flash to i64::MAX"
        );
    }

    #[test]
    fn a_negative_image_is_recorded() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\n%IPNEG*%\nX0Y0D03*\nM02*\n";
        let parsed = parse("negative.gbr", text).expect("parsed");
        assert_eq!(parsed.layer.polarity, etcharion_model::Polarity::Negative);
    }

    #[test]
    fn a_block_aperture_replays_its_image_at_the_flash() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n\
%ABD12*%\n%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.500000*%\nD10*\n\
X0Y0D02*\nX1000000Y0D01*\n%AB*%\nD12*\nX5000000Y5000000D03*\nM02*\n";
        let parsed = parse("block.gbr", text).expect("parsed");
        assert_eq!(parsed.stats.blocks, 1);
        assert_eq!(parsed.layer.objects.len(), 1, "the block drew one trace");
        let points = parsed.layer.object_points(&parsed.layer.objects[0]);
        assert_eq!(
            points[0],
            etcharion_model::Point::new(
                etcharion_model::Nm::new(5_000_000),
                etcharion_model::Nm::new(5_000_000)
            )
        );
        assert_eq!(
            points[1],
            etcharion_model::Point::new(
                etcharion_model::Nm::new(6_000_000),
                etcharion_model::Nm::new(5_000_000)
            )
        );
    }

    #[test]
    fn a_clear_object_inside_a_block_stays_clear() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n\
%ABD12*%\n%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.500000*%\nD10*\n\
%LPC*%\nX0Y0D02*\nX1000000Y0D01*\n%AB*%\nD12*\nX5000000Y5000000D03*\nM02*\n";
        let parsed = parse("clear-block.gbr", text).expect("parsed");
        assert_eq!(
            parsed.stats.clear_objects, 1,
            "the clear object survived replay"
        );
        assert!(
            parsed.layer.objects.is_empty(),
            "a clear trace over no artwork is erased, not turned dark"
        );
    }

    #[test]
    fn a_block_object_keeps_its_net_attribute() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n\
%ABD12*%\n%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.500000*%\nD10*\n\
%TO.N,ALPHA*%\nX0Y0D02*\nX1000000Y0D01*\n%AB*%\n\
D12*\nX5000000Y5000000D03*\nM02*\n";
        let parsed = parse("attribute-block.gbr", text).expect("parsed");
        let object = parsed.layer.objects.first().expect("the block trace");
        assert_eq!(
            parsed
                .layer
                .object_attributes(object)
                .and_then(|attributes| attributes.get(".N"))
                .map(String::as_str),
            Some("ALPHA")
        );
    }

    #[test]
    fn a_mirrored_block_is_mirrored() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%LMX*%\n\
%ABD12*%\n%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.500000*%\nD10*\n\
X0Y0D02*\nX1000000Y0D01*\n%AB*%\nD12*\nX5000000Y5000000D03*\nM02*\n";
        let parsed = parse("mirror-block.gbr", text).expect("parsed");
        let points = parsed.layer.object_points(&parsed.layer.objects[0]);
        assert_eq!(
            points,
            [
                etcharion_model::Point::new(
                    etcharion_model::Nm::new(-5_000_000),
                    etcharion_model::Nm::new(5_000_000)
                ),
                etcharion_model::Point::new(
                    etcharion_model::Nm::new(-6_000_000),
                    etcharion_model::Nm::new(5_000_000)
                ),
            ]
        );
    }

    #[test]
    fn incremental_coordinates_step_from_the_last_point() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\n\
X1000000Y0D03*\nG91*\nX1000000Y0D03*\nM02*\n";
        let parsed = parse("incremental.gbr", text).expect("parsed");
        let second = parsed.layer.object_points(&parsed.layer.objects[1]);
        assert_eq!(second[0].x, etcharion_model::Nm::new(2_000_000));
        assert_eq!(second[0].y, etcharion_model::Nm::ZERO);
    }

    #[test]
    fn the_deprecated_image_offset_also_moves_the_flash() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\n\
%IOA1000000B-500000*%\nX0Y0D03*\nM02*\n";
        let parsed = parse("io-offset.gbr", text).expect("parsed");
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(point.x, etcharion_model::Nm::new(1_000_000));
        assert_eq!(point.y, etcharion_model::Nm::new(-500_000));
    }

    #[test]
    fn a_layer_takes_the_name_the_file_states() {
        let text = b"%TF.FileFunction,Copper,L1,Top*%\n%LN Top Copper*%\n%FSLAX36Y36*%\n%MOMM*%\nD10*\nM02*\n";
        let parsed = parse("board.gtl", text).expect("parsed");
        assert_eq!(parsed.layer.name, "Top Copper");
    }

    #[test]
    fn a_legacy_byte_in_a_name_or_attribute_is_kept_lossily() {
        // A CP1251 byte in `%LN` and a GBK pair in a `%TF` value: the strings
        // are stored with replacement characters, and neither the layer nor
        // the object is dropped for it.
        let text = b"%LN Top \xf5 Copper*%\n%TF.FileFunction,Copper,L1,\xc4\xe3*%\n\
%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\nX0Y0D03*\nM02*\n";
        let parsed = parse("board.gtl", text).expect("parsed");
        assert!(
            parsed.layer.name.contains("Copper"),
            "the lossy name was dropped: {:?}",
            parsed.layer.name
        );
        assert_eq!(parsed.layer.len(), 1);
        assert!(
            parsed
                .layer
                .attributes
                .keys()
                .any(|key| key.contains("FileFunction")),
            "the attribute was dropped"
        );
    }

    #[test]
    fn a_clear_area_over_a_trace_is_counted() {
        // The trace is drawn first, then a clear square lands on top of it: the
        // file erases that copper, and this reader cuts regions only, so the
        // count is what says the layer is not fully understood.
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100000*%\nD10*\n\
X0Y0D02*\nX1000000Y0D01*\n\
%LPC*%\nG36*\nX-500000Y-500000D02*\nX1500000D01*\nY500000D01*\nX-500000D01*\nY-500000D01*\nG37*\n\
%LPD*%\nM02*\n";
        let parsed = parse("clear-over-trace.gbr", text).expect("parsed");
        assert_eq!(parsed.stats.clear_over_artwork, 1);
        // The trace itself survives, which is the documented limit.
        assert_eq!(parsed.layer.objects.len(), 1);
    }

    #[test]
    fn a_run_of_primitives_shares_one_attribute_set() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\n\
%TO.N,VCC*%\n%TO.P,R1,1*%\nD10*\n\
X0Y0D03*\nX1000000Y0D03*\nX2000000Y0D03*\n\
%TD*%\nX5000000Y0D03*\nM02*\n";
        let parsed = parse("attributes.gbr", text).expect("parsed");
        let layer = &parsed.layer;
        assert_eq!(layer.attribute_sets.len(), 1, "one set for the run");
        let attributed = layer
            .objects
            .iter()
            .filter(|object| layer.object_attributes(object).is_some())
            .collect::<Vec<_>>();
        assert_eq!(attributed.len(), 3, "all three pads carry the set");
        let attributes = layer.object_attributes(attributed[0]).expect("attributes");
        assert_eq!(attributes.get(".N").map(String::as_str), Some("VCC"));
        assert_eq!(attributes.get(".P").map(String::as_str), Some("R1,1"));
        for object in &attributed {
            assert_eq!(object.attributes, attributed[0].attributes);
        }
    }

    #[test]
    fn a_net_attribute_is_kept_on_every_object_until_td() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\n%ADD11C,0.200000*%\n\
%TO.N,ALPHA*%\nD10*\nX0Y0D03*\nD11*\nX0Y0D02*\nX1000000Y0D01*\n\
%TO.N,BETA/1+5V,IGNORED*%\nX2000000Y0D03*\n\
%TD*%\nX5000000Y0D03*\n\
%TO.N,GAMMA\\u002c\"RET*%\nG36*\nX0Y2000000D02*\nX1000000Y2000000D01*\n\
X1000000Y3000000D01*\nX0Y3000000D01*\nX0Y2000000D01*\nG37*\n\
%TD*%\n%TO.C,U1*%\nX7000000Y0D03*\n%TO.N*%\nM02*\n";
        let parsed = parse("nets.gbr", text).expect("parsed");
        let layer = &parsed.layer;
        let net = |index: usize| {
            layer
                .object_attributes(&layer.objects[index])
                .and_then(|attributes| attributes.get(".N"))
                .map(String::as_str)
        };
        assert_eq!(net(0), Some("ALPHA"), "a flash takes the net");
        assert_eq!(net(1), Some("ALPHA"), "the following draw keeps it");
        assert_eq!(
            net(2),
            Some("BETA/1+5V"),
            "extra fields are further nets; the first name is kept"
        );
        assert_eq!(net(3), None, "TD clears the dictionary");
        assert_eq!(
            net(4),
            Some("GAMMA\\u002c\"RET"),
            "a region takes the net; the escaped comma and the quote are verbatim"
        );
        let component = layer
            .object_attributes(&layer.objects[5])
            .expect("TO.C is a different attribute");
        assert_eq!(component.get(".N"), None);
        assert_eq!(component.get(".C").map(String::as_str), Some("U1"));
        assert_eq!(parsed.stats.attribute_errors, 1, "TO.N without a value");
    }

    #[test]
    fn an_arc_and_an_incremental_step_at_the_coordinate_limits_do_not_panic() {
        // Found by the panic sweep. A file may state i64::MAX twice; the hint's
        // centre and the steady position both added them and aborted a debug
        // build. The file is still read, with the arithmetic saturated.
        let arc = b"%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\nG01*\n\
X9223372036854775807Y0D02*\nG03X0Y0I9223372036854775807J0D01*\nM02*\n";
        let parsed = parse("limit-arc.gbr", arc).expect("parsed");
        assert_eq!(parsed.stats.arcs, 1);

        let step = b"%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\nG91*\n\
X9223372036854775807Y0D02*\nX1D01*\nM02*\n";
        let parsed = parse("limit-step.gbr", step).expect("parsed");
        assert_eq!(parsed.stats.draws, 1);
    }

    #[test]
    fn an_image_offset_at_the_coordinate_limit_does_not_panic() {
        // `%OF` takes a decimal distance, so this reaches i64::MAX without a
        // long digit run; the flash must move to the saturated corner.
        let text = b"%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\n\
%OFA9223372036854.775807B0*%\nX1Y1D03*\nM02*\n";
        let parsed = parse("limit-offset.gbr", text).expect("parsed");
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(point.x.get(), i64::MAX);
    }

    #[test]
    fn a_count_above_a_declared_maximum_is_an_error() {
        // A repeat of 4 000 000 000 copies would loop until the process died.
        let repeat = b"%FSLAX36Y36*%\n%MOMM*%\n%SRX4000000000Y1I1J0*%\n%SR*%\nM02*\n";
        let error = parse("repeat.gbr", repeat).expect_err("refused");
        assert!(
            matches!(error, GerberError::Limit { what, .. } if what == "step-and-repeat copies"),
            "{error}"
        );

        // A polygon pad with a count from a float would allocate a ring of
        // usize::MAX points when drawn.
        let polygon = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10P,1.0X1e30*%\nD10*\nM02*\n";
        let error = parse("polygon.gbr", polygon).expect_err("refused");
        assert!(
            matches!(error, GerberError::Limit { what, .. } if what == "polygon vertices"),
            "{error}"
        );
    }

    #[test]
    fn a_step_and_repeat_larger_than_the_object_budget_is_refused() {
        // A three-object block repeated 1 000 × 1 000 asks for 3 000 000
        // objects; the audit's 200 k flashes with the same repeat asked for
        // 2e9. The count and the cap come back before anything is allocated.
        let repeat = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100000*%\nD10*\n\
%SRX1000Y1000I0J0*%\nX0Y0D03*\nX1Y1D03*\nX2Y2D03*\n%SR*%\nM02*\n";
        let error = parse("amplify.gbr", repeat).expect_err("refused");
        match error {
            GerberError::Limit {
                what, value, max, ..
            } => {
                assert_eq!(what, "objects");
                assert_eq!(value, 3_000_000);
                assert_eq!(max, 2_000_000);
            }
            other => panic!("expected an object limit, got {other}"),
        }
    }

    #[test]
    fn a_thousand_by_a_thousand_array_of_one_flash_still_works() {
        // A legitimate panel: one pad per cell, a million cells. The copy cap
        // and the object budget must both allow it.
        let repeat = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.100000*%\nD10*\n\
%SRX1000Y1000I100J100*%\nX0Y0D03*\n%SR*%\nM02*\n";
        let parsed = parse("array.gbr", repeat).expect("parsed");
        assert_eq!(parsed.layer.objects.len(), 1_000_000);
        assert_eq!(parsed.stats.repeated, 999_999);
    }

    #[test]
    fn a_macro_count_or_expression_above_the_limit_is_an_error() {
        // The first primitive asks for 1e44 vertices; the old `as usize`
        // saturated and `Vec::with_capacity` aborted on capacity overflow.
        let count = b"%FSLAX36Y36*%\n%MOMM*%\n%AMXX*4,1,$1,0,0,1,1*%\n\
%ADD10XX,1e44*%\nD10*\nX0Y0D03*\nM02*\n";
        let error = parse("macro-count.gbr", count).expect_err("refused");
        assert!(
            matches!(error, GerberError::Limit { what, .. } if what == "macro polygon vertices"),
            "{error}"
        );

        // A thousand opening parentheses would recurse the expression parser
        // until the stack ran out.
        let deep = format!(
            "%FSLAX36Y36*%\n%MOMM*%\n%AMXX*1,1,{}1{}*%\n%ADD10XX*%\nD10*\nM02*\n",
            "(".repeat(1000),
            ")".repeat(1000)
        );
        let error = parse("macro-deep.gbr", deep.as_bytes()).expect_err("refused");
        assert!(
            matches!(error, GerberError::Limit { what, .. } if what.starts_with("macro expression")),
            "{error}"
        );
    }

    #[test]
    fn a_macro_primitive_the_reader_cannot_model_is_counted() {
        // A primitive outside the supported set is reported rather than
        // silently lost; what the macro still draws is kept.
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%AMTH*3,1,0,0,1,0.5,0.1,0,4*1,1,0.2,0,0*%\
%ADD10TH*%\nD10*\nX0Y0D03*\nM02*\n";
        let parsed = parse("thermal.gbr", text).expect("parsed");
        assert_eq!(parsed.stats.macro_primitives_dropped, 1);
        let aperture = parsed.layer.apertures.get(&10).expect("aperture");
        assert!(
            !matches!(aperture.shape, etcharion_model::ApertureShape::Unsupported),
            "the circle the macro still draws is kept"
        );
    }

    #[test]
    fn adversarial_files_return_a_result_and_never_panic() {
        // The four fixtures the security queue names, with the reader that owns
        // them. An empty file is the one Gerber refuses outright; the rest are
        // malformed or extreme and must still come back as a `Result`.
        assert!(matches!(
            parse("empty.gbr", b""),
            Err(GerberError::Empty(_))
        ));

        // A header that never closes: the extended command runs to the end and
        // the file is read leniently, which is this parser's documented rule.
        let truncated = b"%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\n%FSLAX46";
        assert!(parse("truncated.gbr", truncated).is_ok());

        // A coordinate at `i64::MIN` is representable, so it is kept; it must
        // not overflow anything downstream.
        let minimum = b"%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\n\
X-9223372036854775808Y0D03*\nM02*\n";
        let parsed = parse("minimum.gbr", minimum).expect("parsed");
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(point.x.get(), i64::MIN);

        // An inch declaration with inch-sized numbers is a valid file; the
        // point is 25.4 times the millimetre one.
        let inch = b"%FSLAX46Y46*%\n%MOIN*%\n%ADD10C,0.1*%\nD10*\nX1000000Y0D03*\nM02*\n";
        let parsed = parse("inch.gbr", inch).expect("parsed");
        let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(point.x.get(), 25_400_000);
    }

    #[test]
    fn a_clear_object_at_the_coordinate_limits_does_not_panic() {
        // `%LPC*%` turns the aperture outline into a clear ring; translating a
        // circle whose flash is at `i64::MIN` used to overflow the model's `+`.
        // The image offset places the flash exactly at both minima.
        let text = b"%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\n\
%OFA-9223372036854.775808B-9223372036854.775808*%\n%LPC*%\nX0Y0D03*\n\
%LPD*%\nX0Y0D03*\nM02*\n";
        let parsed = parse("clear-limit.gbr", text).expect("parsed");
        let clear = parsed.layer.object_points(&parsed.layer.objects[0])[0];
        assert_eq!(clear.x.get(), i64::MIN);
        assert_eq!(clear.y.get(), i64::MIN);
        assert!(parsed.layer.objects[0].clear);

        // The audit's literal coordinate: whichever way the format rounds it,
        // resolving the clear geometry must return a result, not a panic.
        let literal = b"%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\n%LPC*%\n\
X-9223372036854775808Y-9223372036854775808D03*\n%LPD*%\nX0Y0D03*\nM02*\n";
        assert!(parse("clear-literal.gbr", literal).is_ok());
    }

    #[test]
    fn gerber_extensions_are_recognised() {
        assert!(is_gerber("a.gtl"));
        assert!(is_gerber("a.GM1"));
        assert!(is_gerber("a.gbr"));
        assert!(is_gerber("a.ger"));
        assert!(!is_gerber("a.drl"));
        assert!(!is_gerber("a.txt"));
        assert!(!is_gerber("noextension"));
    }
}
