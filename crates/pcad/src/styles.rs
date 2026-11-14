//! The pad-style library: `padStyleDef` records to apertures.

use std::collections::BTreeMap;

use etcharion_model::stroke_font::Face;
use etcharion_model::{ApertureShape, Deg, Nm};

use crate::Node;

/// Which layer a pad shape applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerRef {
    /// A numbered copper layer, one-based.
    Number(u32),
    /// Any signal layer without its own entry.
    Signal,
    /// A plane layer, where a thermal shape applies.
    Plane,
    /// Something that is not copper at all.
    NonSignal,
}

/// One entry of a style: the shape on a layer.
#[derive(Clone, Debug, PartialEq)]
pub struct PadShape {
    /// The layer it applies to.
    pub layer: LayerRef,
    /// The shape itself, in nanometres.
    pub shape: ApertureShape,
}

/// A pad style: a drill and the shapes it takes per layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// The name the design records refer to, without the quotes.
    pub name: String,
    /// Drill diameter, in nanometres.
    pub hole: Nm,
    /// Shapes by layer, in file order.
    pub shapes: Vec<PadShape>,
}

impl Style {
    /// The shape to draw on a copper layer numbered from one.
    ///
    /// A style states "no shape here" by giving a zero size, which is how a
    /// surface-mount pad says it is not on the other copper layer. Such a shape
    /// is skipped, so the layer it belongs to is the only one that draws.
    #[must_use]
    pub fn shape_on(&self, layer: u32) -> Option<&ApertureShape> {
        let real = |pad: &&PadShape| !empty(&pad.shape);
        self.shapes
            .iter()
            .filter(real)
            .find(|pad| pad.layer == LayerRef::Number(layer))
            .or_else(|| {
                self.shapes
                    .iter()
                    .filter(real)
                    .find(|pad| pad.layer == LayerRef::Signal)
            })
            .map(|pad| &pad.shape)
    }
}

/// The names a style answers to: with and without its prefix and bracket suffix.
fn aliases(name: &str) -> Vec<String> {
    let bare = name
        .strip_prefix("P:")
        .or_else(|| name.strip_prefix("V:"))
        .unwrap_or(name);
    let short = bare.split(" [").next().unwrap_or(bare);
    let mut names = vec![name.to_owned(), bare.to_owned(), short.to_owned()];
    names.dedup();
    names
}

/// True when a shape states "nothing here": every dimension is zero.
fn empty(shape: &ApertureShape) -> bool {
    match shape {
        ApertureShape::Circle { diameter } => *diameter == Nm::ZERO,
        ApertureShape::Obround { width, height, .. }
        | ApertureShape::RoundedRectangle { width, height, .. }
        | ApertureShape::Rectangle { width, height, .. } => {
            *width == Nm::ZERO && *height == Nm::ZERO
        }
        _ => false,
    }
}

/// Share of a style's `fontHeight` that the capitals actually reach.
///
/// P-CAD states a line height, not a cap height. Two independent renderings of
/// this board agree on the share: the Gerber export draws an `H50W5` designator
/// about 1.0 mm tall where the style says 1.27, and the made board prints the
/// same string at the same size. Drawing the full height made every string a
/// fifth too tall and set it against its neighbours.
const CAP_HEIGHT_RATIO: f64 = 0.8;

/// Reads the text styles: the cap height and stroke width of each.
#[must_use]
pub(crate) fn read_text_styles(tree: &crate::Tree) -> BTreeMap<String, TextStyle> {
    let mut styles = BTreeMap::new();
    for node in crate::walk_all(tree) {
        if !is(node, "textStyleDef") {
            continue;
        }
        let Some(items) = node.items() else {
            continue;
        };
        let Some(name) = items.get(1).and_then(Node::atom) else {
            continue;
        };
        let mut height = Nm::new(1_000_000);
        let mut stroke = Nm::new(150_000);
        let mut face = Face::Sharp;
        for item in items.iter().skip(2) {
            if !is(item, "font") {
                continue;
            }
            for field in item.items().unwrap_or_default() {
                if is(field, "fontHeight") {
                    height = cap_height(millimetres(field.number(1).unwrap_or(1.0)));
                } else if is(field, "strokeWidth") {
                    stroke = millimetres(field.number(1).unwrap_or(0.15));
                } else if is(field, "fontFace") {
                    face = read_face(field);
                }
            }
        }
        styles.insert(
            name.to_owned(),
            TextStyle {
                height,
                stroke,
                face,
            },
        );
    }
    styles
}

/// A text style: the height its capitals reach, the pen it names and the face.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextStyle {
    /// Cap height.
    pub height: Nm,
    /// The stroke width the style states.
    pub stroke: Nm,
    /// The face the style names.
    pub face: Face,
}

/// The face a style names, as the model knows it.
///
/// The file writes `QUALITY` in capitals for the square face its designators
/// use and `Quality` for the round one its captions use; the two differ in case
/// alone, so the word is matched exactly.
fn read_face(field: &Node) -> Face {
    match field.atom() {
        Some("QUALITY") => Face::Sharp,
        Some("Quality") => Face::Round,
        _ => Face::Sharp,
    }
}

/// The pen the exporter draws every string with, in nanometres.
///
/// A P-CAD style states a stroke width of its own - `T:H60W6` says 0.152 mm and
/// `T:H120W12` says 0.305 - and the Gerber export of the same board draws every
/// string with 0.254 mm whatever its style says: measured on two strings of
/// different styles, 0.255 mm and 0.261 mm.
pub(crate) const EXPORT_PEN: Nm = Nm::new(254_000);

/// A line height turned into the height its capitals reach.
fn cap_height(line: Nm) -> Nm {
    Nm::new((line.get() as f64 * CAP_HEIGHT_RATIO).round() as i64)
}

/// Reads the library's pad styles, keyed by name.
#[must_use]
pub fn read_library(tree: &crate::Tree) -> BTreeMap<String, Style> {
    let mut styles = BTreeMap::new();
    let Some(library) = tree.find("library") else {
        return styles;
    };
    let Some(items) = library.items() else {
        return styles;
    };
    for record in items {
        // A via style is a pad style with a smaller shape: same records, the
        // shape is called `viaShape` and it carries the drill diameter too.
        if !is(record, "padStyleDef") && !is(record, "viaStyleDef") {
            continue;
        }
        if let Some(style) = read_style(record) {
            // A reference carries a prefix the definition does not: the library
            // says `EF39X39TOP1`, the footprint asks for `P:EF39X39TOP1`. Both
            // spellings, and the one without a ` [n]` suffix, name the style.
            for alias in aliases(&style.name) {
                styles.entry(alias).or_insert_with(|| style.clone());
            }
        }
    }
    styles
}

fn read_style(record: &Node) -> Option<Style> {
    let items = record.items()?;
    // The name is quoted in the file and arrives as its own atom.
    let name = items.get(1)?.atom()?.to_owned();
    let mut style = Style {
        name,
        hole: Nm::ZERO,
        shapes: Vec::new(),
    };
    for item in items.iter().skip(1) {
        if is(item, "holeDiam") {
            style.hole = millimetres(item.number(1).unwrap_or(0.0));
        } else if (is(item, "padShape") || is(item, "viaShape"))
            && let Some(pad) = read_pad_shape(item)
        {
            style.shapes.push(pad);
        }
    }
    Some(style)
}

fn read_pad_shape(record: &Node) -> Option<PadShape> {
    let items = record.items()?;
    let mut layer = None;
    let mut kind = "";
    let mut width = 0.0;
    let mut height = 0.0;
    let mut outside = 0.0;
    for item in items.iter().skip(1) {
        let head = item.items()?.first()?.atom()?;
        match head {
            "layerNumRef" => layer = Some(LayerRef::Number(item.number(1)? as u32)),
            "layerType" => {
                layer = Some(match item.items()?.get(1)?.atom()? {
                    "Plane" => LayerRef::Plane,
                    "NonSignal" => LayerRef::NonSignal,
                    _ => LayerRef::Signal,
                });
            }
            "padShapeType" | "viaShapeType" => kind = item.items()?.get(1)?.atom()?,
            "shapeWidth" => width = item.number(1)?,
            "shapeHeight" => height = item.number(1)?,
            "outsideDiam" => outside = item.number(1)?,
            _ => {}
        }
    }
    let shape = match kind {
        // A thermal relief is a ring with spokes; the outer boundary is what a
        // viewer shows, so it is drawn as its circle.
        "Thrm4_45" | "Thrm4_90" | "Thrm8_45" | "Thrm8_90" => ApertureShape::Circle {
            diameter: millimetres(outside),
        },
        "Rect" | "Rectangle" | "Polygon" => ApertureShape::Rectangle {
            width: millimetres(width),
            height: millimetres(height),
            rotation: Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        },
        // P-CAD states no corner radius for a rounded pad; a quarter of the
        // short side is the roundness the reference shows, and what KiCad's
        // importer uses for the same records.
        "RndRect" => {
            let (w, h) = (millimetres(width), millimetres(height));
            ApertureShape::RoundedRectangle {
                width: w,
                height: h,
                radius: Nm::new(w.get().min(h.get()) / 4),
                rotation: Deg::ZERO,
            }
        }
        "Obround" => ApertureShape::Obround {
            width: millimetres(width),
            height: millimetres(height),
            rotation: Deg::ZERO,
        },
        _ if (width - height).abs() < 1e-9 && width > 0.0 => ApertureShape::Circle {
            diameter: millimetres(width),
        },
        _ if width > 0.0 => ApertureShape::Obround {
            width: millimetres(width),
            height: millimetres(height),
            rotation: Deg::ZERO,
        },
        _ => return None,
    };
    Some(PadShape {
        layer: layer?,
        shape,
    })
}

fn is(node: &Node, name: &str) -> bool {
    node.items()
        .and_then(|items| items.first())
        .and_then(Node::atom)
        == Some(name)
}

/// Millimetres to nanometres.
fn millimetres(value: f64) -> Nm {
    Nm::new((value * 1_000_000.0).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(shapes: Vec<(LayerRef, Nm)>) -> Style {
        Style {
            name: "s".to_owned(),
            hole: Nm::ZERO,
            shapes: shapes
                .into_iter()
                .map(|(layer, diameter)| PadShape {
                    layer,
                    shape: ApertureShape::Circle { diameter },
                })
                .collect(),
        }
    }

    #[test]
    fn a_zero_size_shape_means_the_pad_is_not_on_that_layer() {
        let surface_mount = style(vec![
            (LayerRef::Number(1), Nm::new(1_500_000)),
            (LayerRef::Number(2), Nm::ZERO),
        ]);
        assert!(surface_mount.shape_on(1).is_some());
        // The bottom asks for a shape and is told there is none, which is how a
        // surface-mount pad says so.
        assert!(surface_mount.shape_on(2).is_none());
    }

    #[test]
    fn a_shape_on_both_sides_is_a_through_hole_pad() {
        let through = style(vec![
            (LayerRef::Number(1), Nm::new(1_800_000)),
            (LayerRef::Number(2), Nm::new(1_800_000)),
        ]);
        assert!(through.shape_on(1).is_some());
        assert!(through.shape_on(2).is_some());
    }
}
