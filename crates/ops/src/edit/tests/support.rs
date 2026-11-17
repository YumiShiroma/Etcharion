//! The board the edit tests start from.

use etcharion_model::{Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};

pub(super) fn board() -> Board {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(100_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(1_000_000), Nm::new(0)),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}
