//! The design body's simplest records: apertures and vias.

use std::collections::BTreeMap;

use etcharion_model::{ApertureShape, Deg, Nm};

use crate::Node;

/// A D-code with its shape, as the design's aperture dictionary gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct ApertureDef {
    /// The code objects refer to.
    pub code: u32,
    /// The shape it draws.
    pub shape: ApertureShape,
    /// The drill, which is zero for a drawing aperture.
    pub hole: Nm,
}

/// A via: where it sits, which style it takes apart, and what net it joins.
#[derive(Clone, Debug, PartialEq)]
pub struct Via {
    /// The pad style it is built from.
    pub style: String,
    /// Its centre, in millimetres.
    pub at: [f64; 2],
    /// The net name it carries, if the file names one.
    pub net: String,
}

/// Reads the aperture dictionary.
#[must_use]
pub fn read_apertures(tree: &crate::Tree) -> BTreeMap<u32, ApertureDef> {
    let mut apertures = BTreeMap::new();
    for record in walk(tree) {
        if !is(record, "apertureDef") {
            continue;
        }
        let Some(items) = record.items() else {
            continue;
        };
        let mut code = 0;
        let mut kind = "";
        let mut width = 0.0;
        let mut height = 0.0;
        let mut hole = 0.0;
        for item in items.iter().skip(1) {
            let head = item
                .items()
                .and_then(|inner| inner.first())
                .and_then(Node::atom);
            match head {
                Some("dCode") => code = item.number(1).unwrap_or(0.0) as u32,
                Some("apertureShape") => {
                    kind = item
                        .items()
                        .and_then(|inner| inner.get(1))
                        .and_then(Node::atom)
                        .unwrap_or_default();
                }
                Some("width") => width = item.number(1).unwrap_or(0.0),
                Some("height") => height = item.number(1).unwrap_or(0.0),
                Some("holeDiam") => hole = item.number(1).unwrap_or(0.0),
                _ => {}
            }
        }
        if code == 0 {
            continue;
        }
        let shape = match kind {
            "Rect" | "Rectangle" => ApertureShape::RoundedRectangle {
                width: mm(width),
                height: mm(height),
                radius: Nm::ZERO,
                rotation: Deg::ZERO,
            },
            "Obround" => ApertureShape::Obround {
                width: mm(width),
                height: mm(height),
                rotation: Deg::ZERO,
            },
            _ if (width - height).abs() < 1e-9 => ApertureShape::Circle {
                diameter: mm(width),
            },
            _ => ApertureShape::Obround {
                width: mm(width),
                height: mm(height),
                rotation: Deg::ZERO,
            },
        };
        apertures.insert(
            code,
            ApertureDef {
                code,
                shape,
                hole: mm(hole),
            },
        );
    }
    apertures
}

/// Reads the vias, in file order.
#[must_use]
pub fn read_vias(tree: &crate::Tree) -> Vec<Via> {
    let mut vias = Vec::new();
    for record in walk(tree) {
        if !is(record, "via") {
            continue;
        }
        let Some(items) = record.items() else {
            continue;
        };
        let mut via = Via {
            style: String::new(),
            at: [0.0, 0.0],
            net: String::new(),
        };
        for item in items.iter().skip(1) {
            match item
                .items()
                .and_then(|inner| inner.first())
                .and_then(Node::atom)
            {
                Some("viaStyleRef") => {
                    via.style = item
                        .items()
                        .and_then(|inner| inner.get(1))
                        .and_then(Node::atom)
                        .unwrap_or_default()
                        .to_owned();
                }
                Some("netNameRef") => {
                    via.net = item
                        .items()
                        .and_then(|inner| inner.get(1))
                        .and_then(Node::atom)
                        .unwrap_or_default()
                        .to_owned();
                }
                Some("pt") => {
                    via.at = [item.number(1).unwrap_or(0.0), item.number(2).unwrap_or(0.0)];
                }
                _ => {}
            }
        }
        vias.push(via);
    }
    vias
}

/// Every node of the tree, depth first.
fn walk(tree: &crate::Tree) -> Vec<&Node> {
    let mut found = Vec::new();
    for node in &tree.nodes {
        push_all(node, &mut found);
    }
    found
}

fn push_all<'a>(node: &'a Node, found: &mut Vec<&'a Node>) {
    found.push(node);
    if let Some(items) = node.items() {
        for item in items {
            push_all(item, found);
        }
    }
}

fn is(node: &Node, name: &str) -> bool {
    node.items()
        .and_then(|items| items.first())
        .and_then(Node::atom)
        == Some(name)
}

/// Millimetres to nanometres.
fn mm(value: f64) -> Nm {
    Nm::new((value * 1_000_000.0).round() as i64)
}
