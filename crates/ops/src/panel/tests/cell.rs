use super::*;

#[test]
fn a_cell_follows_the_outline_and_drops_artwork_past_it() {
    // A silk marker past the board edge made the cell 30 mm wide although the
    // board is 20 mm: the panel was sized by the drawing, and the marker was
    // copied into the rail.
    let mut board = board();
    let mut edge = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    edge.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(mm(20.0), Nm::ZERO),
            Point::new(mm(20.0), mm(10.0)),
            Point::new(Nm::ZERO, mm(10.0)),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    board.push(edge);
    let mut silk = Layer::new("F.SILK", LayerKind::Silkscreen, LayerSide::Top);
    silk.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[
            Point::new(mm(25.0), Nm::ZERO),
            Point::new(mm(30.0), mm(5.0)),
        ],
        &[],
    );
    // A second marker line reaches from inside the board to past its edge.
    silk.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[Point::new(mm(15.0), mm(5.0)), Point::new(mm(25.0), mm(5.0))],
        &[],
    );
    board.push(silk);

    let spec = PanelSpec {
        columns: 1,
        rows: 1,
        gap_mm: 0.0,
        rail_mm: 0.0,
        fiducial_mm: 0.0,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board, &spec).unwrap();
    assert_eq!(summary.width_nm, 20_000_000, "the cell is the outline");
    assert_eq!(summary.height_nm, 10_000_000);
    let silk = layer(&panel, "F.SILK").expect("the silk layer is kept");
    assert!(
        silk.objects.is_empty(),
        "the marker past the edge was copied into the panel"
    );
    let copper = layer(&panel, "F.CU").expect("the board copper");
    assert_eq!(copper.objects.len(), 1, "the board itself is copied");
}
