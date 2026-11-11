//! Assembling a P-CAD design into a [`Board`].

use etcharion_model::{
    Aperture, ApertureShape, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
};

use crate::layers::{LayerType, read_layers};
use crate::{read_apertures, read_library, read_vias};

/// Builds a board from the parsed design.
///
/// The layers and their aperture dictionary come from the design's own records;
/// vias are placed as flashes on the copper they pass through, which is what a
/// viewer needs before the traces are mapped.
#[must_use]
pub fn to_board(tree: &crate::Tree) -> Board {
    let mut board = Board::new();
    let definitions = read_layers(tree);
    let apertures = read_apertures(tree);
    let styles = read_library(tree);

    // Copper first, so the vias have somewhere to land.
    for definition in &definitions {
        let kind = match definition.kind {
            LayerType::Signal | LayerType::Plane => LayerKind::Copper,
            LayerType::NonSignal => kind_of(&definition.name),
        };
        let side = match definition.kind {
            LayerType::Signal | LayerType::Plane => {
                if definition.number == 1 {
                    LayerSide::Top
                } else {
                    LayerSide::Bottom
                }
            }
            LayerType::NonSignal => LayerSide::None,
        };
        let mut layer = Layer::new(&definition.name, kind, side);
        if kind == LayerKind::Copper {
            for aperture in apertures.values() {
                layer.apertures.insert(
                    aperture.code,
                    Aperture {
                        code: aperture.code,
                        shape: aperture.shape.clone(),
                    },
                );
            }
        }
        board.push(layer);
    }

    // Vias become flashes on every copper layer.
    let copper: Vec<usize> = board
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
        .map(|(index, _)| index)
        .collect();
    for (code, via) in (10_000..).zip(read_vias(tree)) {
        let shape = style_shape(&styles, &via.style);
        let point = Point::new(
            Nm::new((via.at[0] * 1_000_000.0).round() as i64),
            Nm::new((via.at[1] * 1_000_000.0).round() as i64),
        );
        for index in &copper {
            let Some(layer) = board.layers.get_mut(*index) else {
                continue;
            };
            layer.apertures.entry(code).or_insert_with(|| Aperture {
                code,
                shape: shape.clone(),
            });
            layer.add_object(ObjectKind::Flash, code, Nm::ZERO, &[point], &[]);
        }
    }

    add_traces(&mut board, tree, &definitions);
    board
}

/// Draws the board's own copper: the `layerContents` records that sit directly in
/// the design, not the ones inside a footprint's graphics.
fn add_traces(board: &mut Board, tree: &crate::Tree, definitions: &[crate::LayerDef]) {
    let Some(design) = tree.find("pcbDesign") else {
        return;
    };
    let Some(items) = design.items() else {
        return;
    };
    for contents in items.iter().filter(|item| is(item, "layerContents")) {
        let Some(children) = contents.items() else {
            continue;
        };
        let number = children
            .iter()
            .find(|item| is(item, "layerNumRef"))
            .and_then(|item| item.number(1))
            .unwrap_or(0.0) as u32;
        let Some(position) = definitions.iter().position(|layer| layer.number == number) else {
            continue;
        };
        let Some(layer) = board.layers.get_mut(position) else {
            continue;
        };
        for child in children.iter() {
            add_shape(layer, child);
        }
    }
}

/// One record of a layer's contents: a trace or a pour.
fn add_shape(layer: &mut Layer, child: &crate::Node) {
    let Some(inner) = child.items() else {
        return;
    };
    match inner.first().and_then(crate::Node::atom) {
        Some("line") => add_trace(layer, inner),
        Some("pcbPoly") => add_pour(layer, inner),
        _ => {}
    }
}

fn add_trace(layer: &mut Layer, inner: &[crate::Node]) {
    let mut points = Vec::new();
    let mut width = 0.0;
    for part in inner.iter().skip(1) {
        match head(part) {
            Some("pt") => points.push(mm_point(part)),
            Some("width") => width = part.number(1).unwrap_or(0.0),
            _ => {}
        }
    }
    if points.len() >= 2 {
        layer.add_object(ObjectKind::Trace, 0, mm(width), &points, &[]);
    }
}

fn add_pour(layer: &mut Layer, inner: &[crate::Node]) {
    let points: Vec<Point> = inner
        .iter()
        .skip(1)
        .filter(|part| head(part) == Some("pt"))
        .map(mm_point)
        .collect();
    if points.len() >= 3 {
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &points, &[]);
    }
}

/// The record name of a node, if it is a list.
fn head(node: &crate::Node) -> Option<&str> {
    node.items()?.first()?.atom()
}

/// Millimetres to nanometres.
fn mm(value: f64) -> Nm {
    Nm::new((value * 1_000_000.0).round() as i64)
}

/// A `(pt x y)` record as a point in nanometres.
fn mm_point(node: &crate::Node) -> Point {
    Point::new(
        Nm::new((node.number(1).unwrap_or(0.0) * 1_000_000.0).round() as i64),
        Nm::new((node.number(2).unwrap_or(0.0) * 1_000_000.0).round() as i64),
    )
}

fn is(node: &crate::Node, name: &str) -> bool {
    node.items()
        .and_then(|items| items.first())
        .and_then(crate::Node::atom)
        == Some(name)
}

/// The shape a via takes, by its style, falling back to a small circle.
fn style_shape(
    styles: &std::collections::BTreeMap<String, crate::Style>,
    style: &str,
) -> ApertureShape {
    let candidates = [format!("{style}.PS"), style.to_owned()];
    for name in candidates {
        if let Some(style) = styles.get(&name)
            && let Some(shape) = style.shape_on(1)
        {
            return shape.clone();
        }
    }
    ApertureShape::Circle {
        diameter: Nm::new(600_000),
    }
}

/// What a non-copper layer is, from its name.
fn kind_of(name: &str) -> LayerKind {
    let lowered = name.to_ascii_lowercase();
    if lowered.contains("silk") || lowered.contains("overlay") {
        LayerKind::Silkscreen
    } else if lowered.contains("mask") {
        LayerKind::SolderMask
    } else if lowered.contains("paste") {
        LayerKind::Paste
    } else if lowered.contains("drill") {
        LayerKind::Drill
    } else if lowered.contains("outline") || lowered.contains("board") {
        LayerKind::Outline
    } else {
        LayerKind::Mechanical
    }
}
