//! Placement patterns: where a footprint sits, and which component it is.

use crate::Node;

/// One placed pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    /// The footprint it uses.
    pub footprint: String,
    /// The component's reference designator.
    pub refdes: String,
    /// Its origin, in millimetres.
    pub at: [f64; 2],
    /// Counter-clockwise rotation, in degrees.
    pub rotation: f64,
    /// Whether it sits on the bottom side.
    pub flipped: bool,
    /// Which graphics variant of the footprint it uses.
    pub graphics: String,
}

/// Reads the placements, skipping nested graphics.
#[must_use]
pub fn read_patterns(tree: &crate::Tree) -> Vec<Pattern> {
    let mut patterns = Vec::new();
    for node in walk(tree) {
        if !is(node, "pattern") {
            continue;
        }
        let Some(items) = node.items() else {
            continue;
        };
        let mut pattern = Pattern {
            footprint: String::new(),
            refdes: String::new(),
            at: [0.0, 0.0],
            rotation: 0.0,
            flipped: false,
            graphics: String::new(),
        };
        for item in items.iter().skip(1) {
            let head = item
                .items()
                .and_then(|inner| inner.first())
                .and_then(Node::atom);
            match head {
                Some("patternRef") => pattern.footprint = text(item),
                Some("refDesRef") => pattern.refdes = text(item),
                Some("pt") => {
                    pattern.at = [item.number(1).unwrap_or(0.0), item.number(2).unwrap_or(0.0)];
                }
                Some("rotation") => pattern.rotation = item.number(1).unwrap_or(0.0),
                Some("patternGraphicsNameRef") if pattern.graphics.is_empty() => {
                    pattern.graphics = text(item);
                }
                Some("patternGraphicsRef") => pattern.graphics = graphics_name(item),
                Some("isFlipped") => {
                    pattern.flipped = item
                        .items()
                        .and_then(|inner| inner.get(1))
                        .and_then(Node::atom)
                        == Some("True");
                }
                _ => {}
            }
        }
        if !pattern.refdes.is_empty() {
            patterns.push(pattern);
        }
    }
    patterns
}

/// The variant a graphics reference names.
fn graphics_name(node: &Node) -> String {
    let Some(fields) = node.items() else {
        return String::new();
    };
    for field in fields.iter().skip(1) {
        if head(field) == Some("patternGraphicsNameRef") {
            return text(field);
        }
    }
    String::new()
}

fn head(node: &Node) -> Option<&str> {
    node.items()?.first()?.atom()
}

fn text(node: &Node) -> String {
    node.items()
        .and_then(|inner| inner.get(1))
        .and_then(Node::atom)
        .unwrap_or_default()
        .to_owned()
}

fn walk(tree: &crate::Tree) -> Vec<&Node> {
    fn push<'a>(node: &'a Node, found: &mut Vec<&'a Node>) {
        found.push(node);
        if let Some(items) = node.items() {
            for item in items {
                push(item, found);
            }
        }
    }
    let mut found = Vec::new();
    for node in &tree.nodes {
        push(node, &mut found);
    }
    found
}

fn is(node: &Node, name: &str) -> bool {
    node.items()
        .and_then(|items| items.first())
        .and_then(Node::atom)
        == Some(name)
}
