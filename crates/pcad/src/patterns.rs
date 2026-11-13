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
    /// Where the reference designator is drawn, when it is shown.
    pub refdes_at: Option<[f64; 2]>,
    /// The text style the reference designator uses.
    pub refdes_style: String,
    /// Its turn, in degrees, stated against the board.
    pub refdes_rotation: f64,
    /// Which corner of the run the point names.
    pub refdes_justify: String,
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
            refdes_at: None,
            refdes_style: String::new(),
            refdes_rotation: 0.0,
            refdes_justify: String::new(),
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
                // The placement names the variant it uses. The reference then
                // repeats *every* variant's attributes, so the one named here
                // decides: a `CPD5_HOR_1` part lists `HorL`, `HorR` and
                // `Primary` and uses one of them, and reading the last one put
                // its designator where another variant would have had it.
                Some("patternGraphicsNameRef") if pattern.graphics.is_empty() => {
                    pattern.graphics = text(item);
                }
                Some("patternGraphicsRef")
                    if pattern.graphics.is_empty() || graphics_name(item) == pattern.graphics =>
                {
                    read_attributes(item, &mut pattern);
                }
                Some("attr") => read_attribute(item, &mut pattern),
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
        // A placement that names a variant the file does not list would lose
        // its designator; fall back to the first variant it does list.
        if pattern.refdes_at.is_none()
            && let Some(first) = items
                .iter()
                .skip(1)
                .find(|item| head_of(item) == Some("patternGraphicsRef"))
        {
            read_attributes(first, &mut pattern);
        }
        if !pattern.refdes.is_empty() {
            patterns.push(pattern);
        }
    }
    patterns
}

impl Pattern {
    /// Where the designator's anchor sits, in board millimetres.
    ///
    /// The stored offset is already turned. A pattern definition states its
    /// designator at, say, `(7.25, 0.375)`; the same pattern placed at 90°
    /// states `(-0.375, 7.25)` in its instance attribute - the definition's
    /// offset turned a quarter. Turning it again would move the label twice as
    /// far out as the file says, so the placement supplies the origin only.
    #[must_use]
    pub fn refdes_anchor(&self) -> Option<[f64; 2]> {
        let local = self.refdes_at?;
        Some([self.at[0] + local[0], self.at[1] + local[1]])
    }
}

/// Reads the attributes a graphics reference carries.
///
/// A designator's place and visibility live inside the reference, not beside it.
fn read_attributes(item: &Node, pattern: &mut Pattern) {
    let children = item.items().unwrap_or_default();
    for child in children
        .iter()
        .skip(1)
        .filter(|child| head_of(child) == Some("attr"))
    {
        read_attribute(child, pattern);
    }
}

/// The first word of a node, when it has one.
fn head_of(item: &Node) -> Option<&str> {
    item.items()
        .and_then(|inner| inner.first())
        .and_then(Node::atom)
}

/// The variant a graphics reference names.
/// A component attribute: the reference designator is drawn where it says, when
/// it is shown.
fn read_attribute(item: &Node, pattern: &mut Pattern) {
    let Some(fields) = item.items() else {
        return;
    };
    if fields.get(1).and_then(Node::atom) != Some("RefDes") {
        return;
    }
    let mut at = None;
    let mut visible = true;
    let mut style = String::new();
    let mut rotation = 0.0;
    let mut justify = String::new();
    for field in fields.iter().skip(2) {
        match field
            .items()
            .and_then(|inner| inner.first())
            .and_then(Node::atom)
        {
            Some("pt") => {
                at = Some([
                    field.number(1).unwrap_or(0.0),
                    field.number(2).unwrap_or(0.0),
                ]);
            }
            Some("isVisible") => {
                visible = field
                    .items()
                    .and_then(|inner| inner.get(1))
                    .and_then(Node::atom)
                    == Some("True");
            }
            Some("textStyleRef") => style = text(field),
            Some("rotation") => rotation = field.number(1).unwrap_or(0.0),
            Some("justify") => justify = text(field),
            _ => {}
        }
    }
    if visible {
        pattern.refdes_at = at;
        pattern.refdes_style = style;
        pattern.refdes_rotation = rotation;
        pattern.refdes_justify = justify;
    }
}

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
