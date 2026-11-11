//! The pad-style library: `padStyleDef` records to apertures.

use std::collections::BTreeMap;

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
    #[must_use]
    pub fn shape_on(&self, layer: u32) -> Option<&ApertureShape> {
        self.shapes
            .iter()
            .find(|pad| pad.layer == LayerRef::Number(layer))
            .or_else(|| self.shapes.iter().find(|pad| pad.layer == LayerRef::Signal))
            .map(|pad| &pad.shape)
    }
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
        if !is(record, "padStyleDef") {
            continue;
        }
        if let Some(style) = read_style(record) {
            styles.insert(style.name.clone(), style);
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
        } else if is(item, "padShape")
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
            "padShapeType" => kind = item.items()?.get(1)?.atom()?,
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
        "Rect" | "Rectangle" => ApertureShape::RoundedRectangle {
            width: millimetres(width),
            height: millimetres(height),
            radius: Nm::ZERO,
            rotation: Deg::ZERO,
        },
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
