//! The layer a Gerber file name names.
//!
//! Function suffixes follow KiCad, Altium, PADS and the fabrication shops that
//! keep their own vocabulary; every table here is a hint the content check can
//! overrule.

use etcharion_model::{LayerKind, LayerSide};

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
    } else if lower.contains("-b_")
        || lower.contains("_b_")
        || lower.contains("-bot")
        || lower.contains("_bot")
        || lower.contains("bottom")
    {
        LayerSide::Bottom
    } else if lower.contains("in1_") || lower.contains("inner") {
        LayerSide::Inner
    } else {
        LayerSide::None
    };

    let named_kind = if lower.contains("edge_cuts")
        || lower.contains("outline")
        || lower.contains("keepout")
        || lower.contains("routing")
    {
        LayerKind::Outline
    } else if lower.contains("mask") {
        LayerKind::SolderMask
    } else if lower.contains("silk") || lower.contains("legend") || lower.contains("overlay") {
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
    // A fab that keeps its own suffixes writes `panel-tp` with no extension at
    // all, so the whole name is read as well as the token.
    let from_token = token_layer(token).or_else(|| fab_suffix_layer(&lower));
    let named_kind = if named_kind == LayerKind::Other {
        from_token.map_or(LayerKind::Other, |(kind, _)| kind)
    } else {
        named_kind
    };
    let named_side = if named_side == LayerSide::None {
        from_token.map_or(LayerSide::None, |(_, side)| side)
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

/// The layer a fabrication shop's own suffix stands for.
///
/// One Chinese fab exports `panel.cs` for top copper, `panel-tp` for top paste
/// and `panel.pthrou` for the milling path, with no extension a CAD program
/// would know. The suffixes are read only when the name says nothing else, and
/// the content check in the loader still has the last word.
fn fab_suffix_layer(lower: &str) -> Option<(LayerKind, LayerSide)> {
    // A `-tp`/`-bp` file has no extension at all, so the stem is the name.
    let stem = lower.rsplit_once('.').map_or(lower, |(stem, _)| stem);
    let suffix = if stem.ends_with("-tp") || stem.ends_with("_tp") {
        (LayerKind::Paste, LayerSide::Top)
    } else if stem.ends_with("-bp") || stem.ends_with("_bp") {
        (LayerKind::Paste, LayerSide::Bottom)
    } else {
        fab_extension_layer(lower.rsplit_once('.').map(|(_, extension)| extension)?)?
    };
    Some(suffix)
}

/// The layer one of the fabrication suffixes stands for.
fn fab_extension_layer(extension: &str) -> Option<(LayerKind, LayerSide)> {
    if let Some(rest) = extension.strip_prefix("sig") {
        let bytes = rest.as_bytes();
        if bytes.len() >= 2
            && bytes[..bytes.len() - 1].iter().all(u8::is_ascii_digit)
            && matches!(bytes[bytes.len() - 1], b't' | b'b')
        {
            return Some((LayerKind::Copper, LayerSide::Inner));
        }
    }
    if let Some(rest) = extension.strip_prefix("2rd")
        && rest.chars().all(|c| c.is_ascii_digit())
    {
        return Some((LayerKind::Drill, LayerSide::None));
    }
    Some(match extension {
        "cs" => (LayerKind::Copper, LayerSide::Top),
        "ss" => (LayerKind::Copper, LayerSide::Bottom),
        "ts" => (LayerKind::SolderMask, LayerSide::Top),
        "bs" => (LayerKind::SolderMask, LayerSide::Bottom),
        // The drill and mill family: the Gerber drill, the secondary drill and
        // the Excellon drill all name a hole layer.
        "szdrl" | "drl" => (LayerKind::Drill, LayerSide::None),
        "rout" => (LayerKind::Outline, LayerSide::None),
        "pthrou" => (LayerKind::Mechanical, LayerSide::None),
        _ => return None,
    })
}

/// The layer an Altium-style extension stands for.
fn extension_layer(extension: &str) -> Option<(LayerKind, LayerSide)> {
    if let Some(suffix) = fab_extension_layer(extension) {
        return Some(suffix);
    }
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
    if let Some(rest) = extension.strip_prefix("sig") {
        let bytes = rest.as_bytes();
        if bytes.len() >= 2
            && bytes[..bytes.len() - 1].iter().all(u8::is_ascii_digit)
            && matches!(bytes[bytes.len() - 1], b't' | b'b')
        {
            return true;
        }
    }
    if let Some(rest) = extension.strip_prefix("2rd")
        && rest.chars().all(|c| c.is_ascii_digit())
    {
        return true;
    }
    matches!(
        extension,
        // Fabrication-shop suffixes: Gerber artwork under a name no CAD program
        // writes. The drill suffixes stay out because excellon owns those.
        "cs" | "ss"
            | "ts"
            | "bs"
            | "szdrl"
            | "rout"
            | "pthrou"
            | "gbr"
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
