use super::*;
use etcharion_model::{Aperture, ApertureShape, LayerKind, LayerSide, ObjectKind};

fn board() -> Board {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    for (code, diameter) in [(10, 600_000), (20, 1_200_000)] {
        layer.apertures.insert(
            code,
            Aperture {
                code,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(diameter),
                },
            },
        );
    }
    layer.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(1_000_000), Nm::new(1_000_000))],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

#[test]
fn renaming_a_layer_undoes_and_redoes() {
    let mut board = board();
    let mut history = History::new(10);
    set_layer_properties(
        &mut board,
        &mut history,
        0,
        "Top copper",
        LayerKind::Silkscreen,
        LayerSide::Bottom,
    )
    .unwrap();
    assert_eq!(board.layers[0].name, "Top copper");
    assert_eq!(board.layers[0].kind(), LayerKind::Silkscreen);
    assert_eq!(board.layers[0].side, LayerSide::Bottom);

    history.undo(&mut board);
    assert_eq!(board.layers[0].name, "F.Cu");
    assert_eq!(board.layers[0].kind(), LayerKind::Copper);
    assert_eq!(board.layers[0].side, LayerSide::Top);

    history.redo(&mut board);
    assert_eq!(board.layers[0].name, "Top copper");
}

#[test]
fn a_duplicate_or_empty_name_is_rejected() {
    let mut board = board();
    let mut second = Layer::new("B.Cu", LayerKind::Copper, LayerSide::Bottom);
    second.add_object(
        ObjectKind::Flash,
        0,
        Nm::ZERO,
        &[Point::new(Nm::ZERO, Nm::ZERO)],
        &[],
    );
    board.push(second);
    let mut history = History::new(10);

    assert_eq!(
        set_layer_properties(
            &mut board,
            &mut history,
            0,
            "b.cu",
            LayerKind::Copper,
            LayerSide::Top
        ),
        Err(EditError::DuplicateLayerName)
    );
    assert_eq!(
        set_layer_properties(
            &mut board,
            &mut history,
            0,
            "   ",
            LayerKind::Copper,
            LayerSide::Top
        ),
        Err(EditError::EmptyLayerName)
    );
    assert_eq!(history.depth(), 0, "rejected edits are not recorded");
}

#[test]
fn changing_the_aperture_undoes() {
    let mut board = board();
    let mut history = History::new(10);
    set_object_aperture(&mut board, &mut history, 0, 0, 20).unwrap();
    assert_eq!(board.layers[0].objects[0].aperture, 20);
    history.undo(&mut board);
    assert_eq!(board.layers[0].objects[0].aperture, 10);
}

#[test]
fn a_missing_aperture_is_rejected() {
    let mut board = board();
    let mut history = History::new(10);
    assert_eq!(
        set_object_aperture(&mut board, &mut history, 0, 0, 99),
        Err(EditError::NoAperture { layer: 0, code: 99 })
    );
}

#[test]
fn changing_polarity_undoes() {
    let mut board = board();
    let mut history = History::new(10);
    set_object_polarity(&mut board, &mut history, 0, 0, true).unwrap();
    assert!(board.layers[0].objects[0].clear);
    history.undo(&mut board);
    assert!(!board.layers[0].objects[0].clear);
    history.redo(&mut board);
    assert!(board.layers[0].objects[0].clear);
}
