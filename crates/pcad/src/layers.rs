//! The `layerDef` records: what the board's layers are called and which number
//! they carry.

use crate::Node;

/// How P-CAD classifies a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerType {
    /// Copper that carries signals.
    Signal,
    /// A plane, drawn as a negative.
    Plane,
    /// Everything that is not copper: silkscreen, assembly, keep-out.
    NonSignal,
}

/// One layer of the design.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerDef {
    /// The name the objects refer to.
    pub name: String,
    /// The one-based number in the stack.
    pub number: u32,
    /// Its classification.
    pub kind: LayerType,
}

/// Reads the layer definitions, in file order.
#[must_use]
pub fn read_layers(tree: &crate::Tree) -> Vec<LayerDef> {
    let mut layers = Vec::new();
    let Some(design) = tree.find("pcbDesign") else {
        return layers;
    };
    let Some(items) = design.items() else {
        return layers;
    };
    // The definitions sit beside the header as often as inside it, so both
    // levels are walked in file order.
    for record in items.iter() {
        if is(record, "layerDef")
            && let Some(layer) = read_layer(record)
        {
            layers.push(layer);
        }
        if is(record, "pcbDesignHeader")
            && let Some(header_items) = record.items()
        {
            for inner in header_items.iter().filter(|item| is(item, "layerDef")) {
                if let Some(layer) = read_layer(inner) {
                    layers.push(layer);
                }
            }
        }
    }
    layers
}

fn read_layer(record: &Node) -> Option<LayerDef> {
    let items = record.items()?;
    let name = items.get(1)?.atom()?.to_owned();
    let mut number = 0;
    let mut kind = LayerType::NonSignal;
    for item in items.iter().skip(2) {
        match item.items()?.first()?.atom()? {
            "layerNum" => number = item.number(1)? as u32,
            "layerType" => {
                kind = match item.items()?.get(1)?.atom()? {
                    "Signal" => LayerType::Signal,
                    "Plane" => LayerType::Plane,
                    _ => LayerType::NonSignal,
                };
            }
            _ => {}
        }
    }
    Some(LayerDef { name, number, kind })
}

fn is(node: &Node, name: &str) -> bool {
    node.items()
        .and_then(|items| items.first())
        .and_then(Node::atom)
        == Some(name)
}
