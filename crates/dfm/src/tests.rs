//! Rule tests: one behaviour per name.

use super::*;

use etcharion_model::{Aperture, ApertureShape, Layer, LayerSide};

mod assembly;
mod board;
mod copper;
mod drill;
mod mask;
mod silkscreen;

fn profile() -> Profile {
    Profile::built_in("jlcpcb").unwrap()
}

fn close_pair() -> Board {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.0), point(5.0, 0.0)],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.25), point(5.0, 0.25)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

fn pad_and_drill(drill_nm: i64) -> Board {
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(drill_nm),
            },
        },
    );
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut board = Board::new();
    board.push(copper);
    board.push(drill);
    board
}

fn mask_and_copper(mask_diameter_nm: i64) -> Board {
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
    mask.apertures.insert(
        11,
        Aperture {
            code: 11,
            shape: ApertureShape::Circle {
                diameter: Nm::new(mask_diameter_nm),
            },
        },
    );
    mask.add_object(ObjectKind::Flash, 11, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut board = Board::new();
    board.push(copper);
    board.push(mask);
    board
}

fn component_board() -> Board {
    use etcharion_model::Component;

    let mut outline = Layer::new("outline", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            point(0.0, 0.0),
            point(20.0, 0.0),
            point(20.0, 20.0),
            point(0.0, 20.0),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(outline);
    let mut component = Component::new(
        "R1",
        "10k",
        "R0402",
        LayerSide::Top,
        point(5.0, 5.0),
        etcharion_model::Deg::ZERO,
    );
    component.reference = "R1".to_owned();
    board.components.push(component);
    board
}

fn pour_and_trace(trace_x: f64, same_net: bool) -> (Board, NetMap) {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(0.0, 0.0),
            point(10.0, 0.0),
            point(10.0, 10.0),
            point(0.0, 10.0),
        ],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(trace_x, 5.0), point(trace_x + 2.0, 5.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    let mut nets = NetMap::new();
    if same_net {
        nets.insert((0, 0), 7);
        nets.insert((0, 1), 7);
    }
    (board, nets)
}

fn two_pours(gap_mm: f64) -> Board {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(0.0, 0.0),
            point(10.0, 0.0),
            point(10.0, 10.0),
            point(0.0, 10.0),
        ],
        &[],
    );
    let start = 10.0 + gap_mm;
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(start, 0.0),
            point(start + 10.0, 0.0),
            point(start + 10.0, 10.0),
            point(start, 10.0),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}
