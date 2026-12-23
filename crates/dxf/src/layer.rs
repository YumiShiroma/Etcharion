//! DXF layer names mapped to the model's layer types and sides.

use std::collections::{BTreeMap, BTreeSet};

use etcharion_model::{LayerKind, LayerSide, LayerType};

use crate::parse::Pair;

/// Resolves the type of every layer in the drawing by name, then breaks a
/// copper side tie with the colour of the `LAYER` table.
pub(crate) fn resolve_types<'a>(
    names: impl Iterator<Item = &'a String>,
    colours: &BTreeMap<String, i32>,
) -> BTreeMap<String, LayerType> {
    let names: Vec<&String> = names.collect();
    let mut types: BTreeMap<String, LayerType> = names
        .iter()
        .map(|name| ((*name).clone(), classify_layer(name)))
        .collect();
    // A copper layer whose name does not say Top or Bottom (a merged export
    // can rename duplicate layers by appending a number) still usually keeps
    // the colour of its side. The colour only breaks that tie, and only when
    // the same drawing names a top or bottom copper layer to compare with.
    let mut top_colours = BTreeSet::new();
    let mut bottom_colours = BTreeSet::new();
    for name in &names {
        let ty = types[*name];
        if ty.kind() != LayerKind::Copper || name_side(name).is_none() {
            continue;
        }
        let Some(&colour) = colours.get(*name) else {
            continue;
        };
        match ty.side() {
            Some(LayerSide::Top) => {
                top_colours.insert(colour);
            }
            Some(LayerSide::Bottom) => {
                bottom_colours.insert(colour);
            }
            _ => {}
        }
    }
    for (name, ty) in &mut types {
        if !matches!(*ty, LayerType::Top | LayerType::Bottom) || name_side(name).is_some() {
            continue;
        }
        let Some(&colour) = colours.get(name) else {
            continue;
        };
        let top = top_colours.contains(&colour);
        let bottom = bottom_colours.contains(&colour);
        if top && !bottom {
            *ty = LayerType::Top;
        } else if bottom && !top {
            *ty = LayerType::Bottom;
        }
    }
    types
}

/// The unambiguous families a layer name can state outright.
fn named_family(lower: &str, bottom: bool) -> Option<LayerType> {
    if lower.contains("origin") {
        return Some(LayerType::Graphic);
    }
    if lower.contains("drill_drawing")
        || lower.contains("drill drawing")
        || lower.contains("drill_guide")
        || lower.contains("drill guide")
        || lower.contains("drill legend")
    {
        // A drawing of the drill legend is documentation, not drill data.
        return Some(LayerType::Graphic);
    }
    if lower.contains("refdes")
        || lower.contains("ref_des")
        || lower.contains("ref des")
        || lower.contains("designator")
    {
        return Some(if bottom {
            LayerType::RefDesBottom
        } else {
            LayerType::RefDesTop
        });
    }
    if lower.contains("assembly") || lower.contains("fab") {
        return Some(if bottom {
            LayerType::AssemblyBottom
        } else {
            LayerType::AssemblyTop
        });
    }
    if lower.contains("courtyard") || lower.contains("place_bound") || lower.contains("placebound")
    {
        return Some(if bottom {
            LayerType::PlaceBoundBottom
        } else {
            LayerType::PlaceBoundTop
        });
    }
    if lower.contains("silk") || lower.contains("overlay") || lower.contains("legend") {
        return Some(if bottom {
            LayerType::SilkscreenBottom
        } else {
            LayerType::SilkscreenTop
        });
    }
    if lower.contains("paste") {
        return Some(if bottom {
            LayerType::PasteMaskBottom
        } else {
            LayerType::PasteMaskTop
        });
    }
    if lower.contains("solder") || lower.contains("mask") {
        return Some(if bottom {
            LayerType::SoldermaskBottom
        } else {
            LayerType::SoldermaskTop
        });
    }
    None
}

/// The layer type and side a DXF layer name stands for.
pub(crate) fn classify_layer(name: &str) -> LayerType {
    let lower = name.trim().to_ascii_lowercase();
    let side = name_side(&lower);
    let bottom = side == Some(LayerSide::Bottom);
    if let Some(ty) = named_family(&lower, bottom) {
        return ty;
    }
    if lower.contains("keep-out")
        || lower.contains("keepout")
        || lower.contains("outline")
        || lower.contains("border")
        || lower.contains("profile")
        || lower.contains("edge_cuts")
        || lower.contains("edge.cuts")
        || lower.contains("edge cuts")
    {
        return LayerType::Border;
    }
    // Pads are copper artwork even when their name also says "hole" or "SMD".
    let pad = lower.contains("pad");
    if !pad {
        if lower.contains("rout") || lower.contains("mill") {
            return LayerType::NcPunchRout;
        }
        if (lower.contains("drill") || lower.contains("hole"))
            && (lower.contains("npth") || lower.contains("secondary"))
        {
            return LayerType::NcSecondary;
        }
        if lower.contains("drill") || lower.contains("hole") {
            return LayerType::NcPrimary;
        }
    }
    let copper = pad
        || lower.contains("copper")
        || lower.contains("layer")
        || lower.contains("signal")
        || lower.contains("sig")
        || lower.contains("gnd")
        || lower.contains("pwr")
        || lower.contains("power")
        || lower.contains("poly")
        || lower.contains("core")
        || lower.contains("plane")
        || lower.contains("f_cu")
        || lower.contains("f.cu")
        || lower.contains("b_cu")
        || lower.contains("b.cu")
        || lower.ends_with(".gtl")
        || lower.ends_with(".gbl")
        || lower == "top"
        || lower == "bottom";
    if copper {
        let copper_side = side.unwrap_or(if pad {
            LayerSide::Top
        } else {
            LayerSide::Inner
        });
        return LayerType::from_name(name, LayerKind::Copper, copper_side);
    }
    if lower.contains("mechanical") || lower.contains("dimension") {
        return LayerType::from_name(name, LayerKind::Mechanical, side.unwrap_or(LayerSide::None));
    }
    LayerType::Graphic
}

/// The side word in a layer name, if it names one.
pub(crate) fn name_side(name: &str) -> Option<LayerSide> {
    let lower = name.trim().to_ascii_lowercase();
    let bottom = lower.contains("bottom")
        || lower.contains("btm")
        || lower.contains("_bot")
        || lower.contains("-bot")
        || lower.contains(" bot")
        || lower.starts_with("bot")
        || lower.ends_with("bot")
        || lower.contains(".gbl")
        || lower.contains("b_cu")
        || lower.contains("b.cu");
    let top = lower.contains("top")
        || lower.contains(".gtl")
        || lower.contains("f_cu")
        || lower.contains("f.cu");
    if bottom {
        Some(LayerSide::Bottom)
    } else if top {
        Some(LayerSide::Top)
    } else {
        None
    }
}

/// The colour of every named layer in the `LAYER` table, if it has one.
///
/// The colour is only a tie-breaker for a copper layer whose name omits its
/// side; the geometry and the type never depend on it.
pub(crate) fn table_colours(pairs: &[Pair<'_>]) -> BTreeMap<String, i32> {
    let mut colours = BTreeMap::new();
    let mut index = 0;
    while index < pairs.len() {
        if pairs[index].code == 0 && pairs[index].value.eq_ignore_ascii_case("LAYER") {
            let end = entity_end(pairs, index);
            let fields = &pairs[index + 1..end];
            if let (Some(name), Some(colour)) = (field(fields, 2), integer(fields, 62)) {
                let name = name.trim();
                if !name.is_empty() {
                    colours.insert(name.to_owned(), colour.abs());
                }
            }
            index = end;
        } else {
            index += 1;
        }
    }
    colours
}

/// The next code-0 record at or after `start + 1`.
fn entity_end(pairs: &[Pair<'_>], start: usize) -> usize {
    let mut index = start + 1;
    while index < pairs.len() && pairs[index].code != 0 {
        index += 1;
    }
    index
}

/// First value with one group code.
fn field<'a>(fields: &[Pair<'a>], code: i32) -> Option<&'a str> {
    fields
        .iter()
        .find(|pair| pair.code == code)
        .map(|pair| pair.value)
}

/// First integer with one group code.
fn integer(fields: &[Pair<'_>], code: i32) -> Option<i32> {
    field(fields, code).and_then(|value| value.trim().parse::<i32>().ok())
}
