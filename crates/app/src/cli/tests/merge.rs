use etcharion_model::{Board, Layer, LayerKind, LayerSide};

#[test]
fn an_import_into_an_open_project_aligns_to_its_origin() {
    use etcharion_model::{Component, ComponentPin, Deg, Nm, ObjectKind, OriginKind, Point};
    let mut open = Board::new();
    open.origins.set(
        OriginKind::Space,
        Some(Point::new(Nm::new(10_000_000), Nm::new(20_000_000))),
    );
    let mut extra_board = Board::new();
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(1_000_000), Nm::new(2_000_000))],
        &[],
    );
    extra_board.push(layer);
    let mut part = Component::new(
        "C1",
        "100n",
        "R0402",
        LayerSide::Top,
        Point::new(Nm::new(1_000_000), Nm::new(2_000_000)),
        Deg::ZERO,
    );
    part.pins.push(ComponentPin::new(
        "1",
        Point::new(Nm::new(3_000_000), Nm::new(4_000_000)),
    ));
    extra_board.components.push(part);
    let extra = crate::cli::load::Loaded {
        board: extra_board,
        board_name: "gerbers".to_owned(),
        summary: String::new(),
        sources: Vec::new(),
        unknown_macros: 0,
        unsupported: 0,
        panel_spec: None,
        panel: None,
        film: None,
        stencil: None,
    };
    let merged = crate::cli::merge_into(open, "sample".to_owned(), extra);
    let object = &merged.board.layers[0].objects[0];
    assert_eq!(
        merged.board.layers[0].object_points(object)[0],
        Point::new(Nm::new(11_000_000), Nm::new(22_000_000)),
        "the imported object sits on the project origin, not file zero"
    );
    assert_eq!(
        merged.board.components[0].position,
        Point::new(Nm::new(11_000_000), Nm::new(22_000_000))
    );
    assert_eq!(
        merged.board.components[0].pins[0].position,
        Point::new(Nm::new(13_000_000), Nm::new(24_000_000))
    );
}
