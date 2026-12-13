use super::*;

/// A point from millimetre coordinates.
fn at(x: f64, y: f64) -> Point {
    Point::new(mm(x), mm(y))
}

/// A 20 x 10 board whose border is four two-point traces, one per edge.
///
/// A bridge splits one straight trace, so the border is drawn the way a CAD
/// export draws it: separate segments rather than one closed ring.
fn edge_board() -> Board {
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    let mut edge = |a: Point, b: Point| {
        border.add_object(ObjectKind::Trace, 0, Nm::new(100_000), &[a, b], &[]);
    };
    edge(at(0.0, 0.0), at(20.0, 0.0));
    edge(at(20.0, 0.0), at(20.0, 10.0));
    edge(at(20.0, 10.0), at(0.0, 10.0));
    edge(at(0.0, 10.0), at(0.0, 0.0));
    let mut board = Board::new();
    board.push(border);
    board
}

/// The uncut run on one cell's top edge, in cell-local nanometres.
///
/// `None` means the edge is whole: one span and no gap.
fn top_gap(panel: &Board, origin: (i64, i64), cell_w: i64, cell_h: i64) -> Option<(i64, i64)> {
    let border = layer(panel, "Edge").expect("the instance outline");
    let top = origin.1 + cell_h;
    let mut spans = border
        .objects
        .iter()
        .filter_map(|object| {
            let points = border.object_points(object);
            (points.len() == 2 && points[0].y.get() == top && points[1].y.get() == top).then(|| {
                let (a, b) = (points[0].x.get(), points[1].x.get());
                (a.min(b), a.max(b))
            })
        })
        .filter(|(a, b)| *a >= origin.0 && *b <= origin.0 + cell_w)
        .collect::<Vec<_>>();
    spans.sort_unstable();
    spans
        .windows(2)
        .find(|pair| pair[1].0 > pair[0].1)
        .map(|pair| (pair[0].1 - origin.0, pair[1].0 - origin.0))
}

/// The lower-left corner of each cell, in the order the spec enumerates them.
fn cell_origins(spec: &PanelSpec, geometry: &Geometry) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    for row in 0..i64::from(spec.rows) {
        for column in 0..i64::from(spec.columns) {
            out.push((
                geometry.field_x + column * (geometry.cell_w + geometry.gap),
                geometry.field_y + row * (geometry.cell_h + geometry.gap),
            ));
        }
    }
    out
}

#[test]
fn a_bridge_keeps_a_run_of_the_top_edge_uncut() {
    let board = edge_board();
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        bridges: vec![Bridge {
            cell: Cell::Index(0),
            at: [10.0, 10.0],
            length_mm: 4.0,
        }],
        ..PanelSpec::default()
    };
    let plain = PanelSpec {
        bridges: Vec::new(),
        ..spec.clone()
    };
    let geometry = measure(&board, &spec).expect("a 2 x 2 array");
    let origin = (geometry.field_x, geometry.field_y);

    let (before, before_summary) = panelize(&board, &plain).expect("the plain panel");
    assert!(
        top_gap(&before, origin, geometry.cell_w, geometry.cell_h).is_none(),
        "an unbridged edge is one span"
    );

    let (panel, summary) = panelize(&board, &spec).expect("the bridged panel");
    assert_eq!(summary.bridges, 1);
    assert_eq!(summary.bridges_skipped, 0);
    assert_eq!(
        (summary.width_nm, summary.height_nm),
        (before_summary.width_nm, before_summary.height_nm),
        "a bridge removes material, it does not resize the panel"
    );
    let gap = top_gap(&panel, origin, geometry.cell_w, geometry.cell_h).expect("one split edge");
    assert_eq!(gap, (mm(8.0).get(), mm(12.0).get()));
    assert_eq!(gap.1 - gap.0, mm(4.0).get(), "the run is exactly 4 mm");
}

#[test]
fn a_bridge_on_every_cell_lands_at_the_same_local_position() {
    let board = edge_board();
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        bridges: vec![Bridge {
            cell: Cell::All,
            at: [10.0, 10.0],
            length_mm: 4.0,
        }],
        ..PanelSpec::default()
    };
    let geometry = measure(&board, &spec).expect("a 2 x 2 array");
    let (panel, summary) = panelize(&board, &spec).expect("the bridged panel");
    assert_eq!(summary.bridges, 4);
    assert_eq!(summary.bridges_skipped, 0);
    for origin in cell_origins(&spec, &geometry) {
        let gap = top_gap(&panel, origin, geometry.cell_w, geometry.cell_h)
            .expect("every cell's top edge is split");
        assert_eq!(
            gap,
            (mm(8.0).get(), mm(12.0).get()),
            "the run sits at the same place in cell {origin:?}"
        );
    }
}

#[test]
fn a_bridge_on_an_arc_is_skipped() {
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    let mut edge = |a: Point, b: Point| {
        border.add_object(ObjectKind::Trace, 0, Nm::new(100_000), &[a, b], &[]);
    };
    edge(at(0.0, 0.0), at(20.0, 0.0));
    edge(at(20.0, 0.0), at(20.0, 10.0));
    edge(at(0.0, 10.0), at(0.0, 0.0));
    border.add_object(
        ObjectKind::Arc,
        0,
        Nm::new(100_000),
        &[at(0.0, 10.0), at(10.0, 10.5), at(20.0, 10.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(border);

    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        bridges: vec![Bridge {
            cell: Cell::All,
            at: [10.0, 10.5],
            length_mm: 4.0,
        }],
        ..PanelSpec::default()
    };
    let (_, summary) = panelize(&board, &spec).expect("a panel");
    assert_eq!(summary.bridges, 0, "an arc is not split");
    assert_eq!(summary.bridges_skipped, 4, "each cell reports the skip");
}

#[test]
fn a_bridge_on_a_segment_shorter_than_its_run_is_skipped() {
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    let mut edge = |a: Point, b: Point| {
        border.add_object(ObjectKind::Trace, 0, Nm::new(100_000), &[a, b], &[]);
    };
    edge(at(0.0, 0.0), at(20.0, 0.0));
    edge(at(20.0, 0.0), at(20.0, 10.0));
    edge(at(20.0, 10.0), at(3.0, 10.0));
    edge(at(3.0, 10.0), at(0.0, 10.0));
    edge(at(0.0, 10.0), at(0.0, 0.0));
    let mut board = Board::new();
    board.push(border);

    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        bridges: vec![Bridge {
            cell: Cell::Index(0),
            at: [1.5, 10.0],
            length_mm: 4.0,
        }],
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board, &spec).expect("a panel");
    assert_eq!(summary.bridges, 0);
    assert_eq!(summary.bridges_skipped, 1);
    let geometry = measure(&board, &spec).expect("a 2 x 2 array");
    assert!(
        top_gap(
            &panel,
            (geometry.field_x, geometry.field_y),
            geometry.cell_w,
            geometry.cell_h
        )
        .is_none(),
        "the short trace stays whole"
    );
}

#[test]
fn a_panel_spec_round_trips_bridges_and_cuts() {
    let spec = PanelSpec {
        bridges: vec![
            Bridge {
                cell: Cell::All,
                at: [18.0, 60.52],
                length_mm: 4.0,
            },
            Bridge {
                cell: Cell::Index(3),
                at: [28.0, -1.5],
                length_mm: 2.5,
            },
        ],
        extra_cuts: vec![ExtraCut {
            cell: Cell::Index(2),
            closed: true,
            points: vec![[24.0, -1.5], [30.0, -1.5], [30.0, -0.5], [24.0, -0.5]],
        }],
        ..PanelSpec::default()
    };
    let text = serde_json::to_string(&spec).expect("a spec");
    let read: PanelSpec = serde_json::from_str(&text).expect("the same spec");
    assert_eq!(read, spec);
}

#[test]
fn a_spec_without_bridges_or_cuts_loads_with_empty_defaults() {
    let mut json = serde_json::to_value(PanelSpec::default()).expect("a spec");
    let object = json.as_object_mut().expect("an object");
    object.remove("bridges");
    object.remove("extra_cuts");
    let old: PanelSpec = serde_json::from_value(json).expect("an older spec");
    assert!(old.bridges.is_empty(), "an older spec loads empty");
    assert!(old.extra_cuts.is_empty(), "an older spec loads empty");
    let (today, today_summary) = panelize(&edge_board(), &PanelSpec::default()).expect("today");
    let (older, older_summary) = panelize(&edge_board(), &old).expect("older");
    assert_eq!(today_summary, older_summary);
    assert_eq!(signature(&today), signature(&older));
}

#[test]
fn an_extra_cut_is_one_closed_contour_per_cell() {
    let board = edge_board();
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        extra_cuts: vec![ExtraCut {
            cell: Cell::All,
            closed: true,
            points: vec![[28.0, -1.5], [34.0, -1.5], [34.0, -0.5], [28.0, -0.5]],
        }],
        ..PanelSpec::default()
    };
    let geometry = measure(&board, &spec).expect("a 2 x 2 array");
    let (panel, summary) = panelize(&board, &spec).expect("the cut panel");
    assert_eq!(summary.extra_cuts, 4);
    let cuts = layer(&panel, "Panel_Extra_Cut").expect("the cut layer");
    assert_eq!(cuts.kind(), LayerKind::Outline);
    assert_eq!(cuts.side, LayerSide::None);
    assert_eq!(cuts.colors, etcharion_model::LayerColors::PANEL);
    assert_eq!(cuts.objects.len(), 4, "one slot per cell");
    for (object, origin) in cuts.objects.iter().zip(cell_origins(&spec, &geometry)) {
        let points = cuts.object_points(object);
        assert_eq!(points.len(), 5, "the ring repeats its first point");
        assert_eq!(points[0], points[4]);
        assert_eq!(object.width, Nm::new(100_000));
        let local = |x: f64, y: f64| {
            Point::new(
                Nm::new(origin.0 + mm(x).get()),
                Nm::new(origin.1 + mm(y).get()),
            )
        };
        assert_eq!(points[0], local(28.0, -1.5), "the same local position");
        assert_eq!(points[2], local(34.0, -0.5));
    }
}

#[test]
fn an_extra_cut_is_not_a_board_outline() {
    let board = edge_board();
    let plain = PanelSpec {
        columns: 2,
        rows: 2,
        ..PanelSpec::default()
    };
    let cut = PanelSpec {
        extra_cuts: vec![ExtraCut {
            cell: Cell::All,
            closed: true,
            points: vec![[24.0, -1.5], [30.0, -1.5], [30.0, -0.5], [24.0, -0.5]],
        }],
        ..plain.clone()
    };
    let (base, _) = panelize(&board, &plain).expect("the plain panel");
    let (panel, summary) = panelize(&board, &cut).expect("the cut panel");
    assert_eq!(summary.extra_cuts, 4);
    assert_eq!(
        super::super::scribe::source_outline_segments(&panel).len(),
        super::super::scribe::source_outline_segments(&base).len(),
        "the cut layer is frame geometry, not a board edge"
    );
}
