//! Footprint graphics: what a placed pattern draws on each layer.

use std::collections::BTreeMap;

use crate::Node;

/// One shape of a footprint, in the footprint's own coordinates.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A pad: its style name and where it sits.
    Pad {
        /// The pad style the aperture comes from.
        style: String,
        /// Local position, in millimetres.
        at: [f64; 2],
        /// The pad's own turn, in degrees; a footprint states one per pad.
        rotation: f64,
    },
    /// A straight line with a width, in millimetres.
    Line {
        /// Start.
        a: [f64; 2],
        /// End.
        b: [f64; 2],
        /// Stroke width.
        width: f64,
    },
    /// A line of text: its string, position, style name and turn.
    Text {
        /// The characters to draw.
        text: String,
        /// Local position, in millimetres.
        at: [f64; 2],
        /// The `textStyleDef` that gives the height and the stroke.
        style: String,
        /// Turn, in degrees, as the file states it (clockwise).
        rotation: f64,
        /// Which corner of the run the point names.
        justify: crate::text::Justify,
        /// Whether the run is mirrored.
        mirror: bool,
        /// The box the record states, in millimetres, when it states one.
        extent: Option<[f64; 2]>,
    },
    /// A stroked arc: a cap or a rounded outline.
    Arc {
        /// Its centre, in millimetres.
        centre: [f64; 2],
        /// Radius, in millimetres.
        radius: f64,
        /// Where it starts, in degrees, counter-clockwise from +X.
        start: f64,
        /// How far it runs, in degrees; negative turns the other way.
        sweep: f64,
        /// Stroke width.
        width: f64,
    },
    /// A filled polygon.
    Poly {
        /// Its ring, in millimetres.
        points: Vec<[f64; 2]>,
    },
}

/// A footprint's graphics, keyed by layer number.
pub type Graphic = BTreeMap<u32, Vec<Shape>>;

/// One footprint: its graphics by variant name (`Primary`, `HorL`, ...).
pub type Footprint = BTreeMap<String, Graphic>;

/// Reads every `patternDefExtended`, with its graphics by variant name.
#[must_use]
pub fn read_footprints(tree: &crate::Tree) -> BTreeMap<String, Footprint> {
    let mut footprints = BTreeMap::new();
    for node in walk(tree) {
        if !is(node, "patternDefExtended") {
            continue;
        }
        let Some(items) = node.items() else {
            continue;
        };
        let name = items
            .get(1)
            .and_then(Node::atom)
            .unwrap_or_default()
            .to_owned();
        let mut footprint = Footprint::new();
        for graphics in items.iter().filter(|item| is(item, "patternGraphicsDef")) {
            let Some(graphics_items) = graphics.items() else {
                continue;
            };
            let (variant, graphic) = read_graphics(graphics_items);
            footprint.insert(variant, graphic);
        }
        if !name.is_empty() {
            footprints.insert(name, footprint);
        }
    }
    footprints
}

/// A rounded end stated as its centre and the two points it runs between.
///
/// The sweep is the one that turns counter-clockwise from the first point to
/// the second, which is how an oval gets its cap outside the pad and a notch
/// its bite.
fn triple_point_arc(items: &[Node]) -> Option<Shape> {
    let mut points: Vec<[f64; 2]> = Vec::new();
    let mut width = 0.0;
    for item in items.iter().skip(1) {
        match head(item) {
            Some("pt") => points.push([item.number(1)?, item.number(2)?]),
            Some("width") => width = item.number(1).unwrap_or(0.0),
            _ => {}
        }
    }
    let (centre, start, end) = (points.first()?, points.get(1)?, points.get(2)?);
    let radius = ((start[0] - centre[0]).powi(2) + (start[1] - centre[1]).powi(2)).sqrt();
    if radius <= 0.0 {
        return None;
    }
    let begin = (start[1] - centre[1])
        .atan2(start[0] - centre[0])
        .to_degrees();
    let finish = (end[1] - centre[1]).atan2(end[0] - centre[0]).to_degrees();
    Some(Shape::Arc {
        centre: *centre,
        radius,
        start: begin,
        sweep: (finish - begin).rem_euclid(360.0),
        width,
    })
}

/// One `patternGraphicsDef`: its variant name and its shapes.
fn read_graphics(items: &[Node]) -> (String, Graphic) {
    let mut name = String::new();
    let mut graphic = Graphic::new();
    {
        for item in items.iter().skip(1) {
            match head(item) {
                Some("patternGraphicsNameDef") => {
                    name = text(item);
                }
                // A multilayer entry draws on every copper layer, so it is filed
                // under layer zero and expanded at placement time.
                Some("multiLayer") => add_block(&mut graphic, 0, item),
                Some("layerContents") => {
                    add_block(&mut graphic, layer_number(item), item);
                }
                _ => {}
            }
        }
    }
    (name, graphic)
}

/// The layer number a `layerContents` block declares.
fn layer_number(node: &Node) -> u32 {
    node.items()
        .and_then(|fields| {
            fields
                .iter()
                .find(|field| is(field, "layerNumRef"))
                .and_then(|field| field.number(1))
        })
        .unwrap_or(0.0) as u32
}

/// Adds the shapes of a block to a layer; layer zero means every copper layer.
fn add_block(graphic: &mut Graphic, layer: u32, node: &Node) {
    let Some(children) = node.items() else {
        return;
    };
    for child in children.iter().skip(1) {
        if let Some(shape) = read_shape(child) {
            graphic.entry(layer).or_default().push(shape);
        }
    }
}

fn read_shape(node: &Node) -> Option<Shape> {
    let items = node.items()?;
    match head(node)? {
        "pad" => {
            let mut style = String::new();
            let mut at = [0.0, 0.0];
            let mut rotation = 0.0;
            for item in items.iter().skip(1) {
                match head(item) {
                    Some("padStyleRef") => style = text(item),
                    Some("pt") => at = [item.number(1)?, item.number(2)?],
                    Some("rotation") => rotation = item.number(1).unwrap_or(0.0),
                    _ => {}
                }
            }
            Some(Shape::Pad {
                style,
                at,
                rotation,
            })
        }
        "text" => {
            let mut at = [0.0, 0.0];
            let mut content = String::new();
            let mut style = String::new();
            let mut rotation = 0.0;
            let mut justify = crate::text::Justify::LowerLeft;
            let mut mirror = false;
            let mut extent: Option<[f64; 2]> = None;
            for item in items.iter().skip(1) {
                match head(item) {
                    Some("pt") => at = [item.number(1)?, item.number(2)?],
                    Some("textStyleRef") => style = text(item),
                    Some("rotation") => rotation = item.number(1).unwrap_or(0.0),
                    Some("justify") => justify = crate::text::Justify::parse(&text(item)),
                    Some("isFlipped") => mirror = text(item).eq_ignore_ascii_case("true"),
                    Some("extent") => {
                        extent = Some([item.number(1)?, item.number(2)?]);
                    }
                    None => {
                        if let Some(atom) = item.atom() {
                            content = atom.to_owned();
                        }
                    }
                    _ => {}
                }
            }
            (!content.is_empty()).then_some(Shape::Text {
                text: content,
                at,
                style,
                rotation,
                justify,
                mirror,
                extent,
            })
        }
        "line" => {
            let mut a = [0.0, 0.0];
            let mut b = [0.0, 0.0];
            let mut width = 0.0;
            let mut seen = 0;
            for item in items.iter().skip(1) {
                match head(item) {
                    Some("pt") => {
                        let point = [item.number(1)?, item.number(2)?];
                        if seen == 0 {
                            a = point;
                        } else {
                            b = point;
                        }
                        seen += 1;
                    }
                    Some("width") => width = item.number(1).unwrap_or(0.0),
                    _ => {}
                }
            }
            Some(Shape::Line { a, b, width })
        }
        "triplePointArc" => triple_point_arc(items),
        "arc" => {
            let mut centre = [0.0, 0.0];
            let mut radius = 0.0;
            let mut start = 0.0;
            let mut sweep = 0.0;
            let mut width = 0.0;
            for item in items.iter().skip(1) {
                match head(item) {
                    Some("pt") => centre = [item.number(1)?, item.number(2)?],
                    Some("radius") => radius = item.number(1).unwrap_or(0.0),
                    Some("startAngle") => start = item.number(1).unwrap_or(0.0),
                    Some("sweepAngle") => sweep = item.number(1).unwrap_or(0.0),
                    Some("width") => width = item.number(1).unwrap_or(0.0),
                    _ => {}
                }
            }
            (radius > 0.0).then_some(Shape::Arc {
                centre,
                radius,
                start,
                sweep,
                width,
            })
        }
        "pcbPoly" => {
            let points: Vec<[f64; 2]> = items
                .iter()
                .skip(1)
                .filter(|item| head(item) == Some("pt"))
                .filter_map(|item| Some([item.number(1)?, item.number(2)?]))
                .collect();
            (!points.is_empty()).then_some(Shape::Poly { points })
        }
        _ => None,
    }
}

fn text(node: &Node) -> String {
    node.items()
        .and_then(|inner| inner.get(1))
        .and_then(Node::atom)
        .unwrap_or_default()
        .to_owned()
}

fn head(node: &Node) -> Option<&str> {
    node.items()?.first()?.atom()
}

fn is(node: &Node, name: &str) -> bool {
    head(node) == Some(name)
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
