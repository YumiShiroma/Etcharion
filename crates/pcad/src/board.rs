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

    board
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
