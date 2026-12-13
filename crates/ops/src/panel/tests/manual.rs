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

/// A built 2 x 1 panel of `edge_board` and the cells its instances occupy.
fn built_panel() -> (Board, PanelSpec, Vec<BBox>) {
    let board = edge_board();
    let spec = PanelSpec {
        columns: 2,
        rows: 1,
        gap_mm: 3.0,
        rail_mm: 5.0,
        ..PanelSpec::default()
    };
    let cells = panel_cells(&board, &spec).expect("two placed cells");
    let (panel, _) = panelize(&board, &spec).expect("the built panel");
    (panel, spec, cells)
}

#[test]
fn a_panel_point_maps_to_its_cell_and_local_position() {
    let (_, _, cells) = built_panel();
    // A V-cut frame is scored where the board meets the rail, so the field
    // starts at the 5 mm rail alone.
    assert_eq!(cells[0].min(), at(5.0, 5.0));
    assert_eq!(cells[1].min(), at(28.0, 5.0));
    let (index, local) = cell_local(&cells, at(12.0, 9.0)).expect("inside the first cell");
    assert_eq!(index, 0);
    assert_eq!(local, [7.0, 4.0]);

    let second = cells[1].min();
    let point = Point::new(
        Nm::new(second.x.get() + mm(3.0).get()),
        Nm::new(second.y.get() + mm(1.0).get()),
    );
    let (index, local) = cell_local(&cells, point).expect("inside the second cell");
    assert_eq!(index, 1);
    assert_eq!(local, [3.0, 1.0]);

    assert_eq!(
        cell_local(&cells, at(-4.0, -4.0)),
        None,
        "the rail is not a cell"
    );
}

#[test]
fn a_drag_along_a_straight_run_makes_a_four_millimetre_bridge() {
    let (panel, _, cells) = built_panel();
    // 0.2 mm off the bottom edge of the first instance: still on the path.
    let path = cut_path_at(&panel, at(12.0, 5.2), BRIDGE_GRAB).expect("the bottom edge is a path");
    assert_eq!(
        path.anchor,
        at(12.0, 5.0),
        "the press projects onto the edge"
    );
    let run = bridge_run(path, at(16.0, 5.2), &cells).expect("the path has a direction");
    assert_eq!(run.start, at(12.0, 5.0));
    assert_eq!(run.end, at(16.0, 5.0));
    assert_eq!(run.length_mm, 4.0);
    let bridge = run.bridge.expect("a 4 mm run is a bridge");
    assert_eq!(bridge.cell, Cell::All);
    assert_eq!(
        bridge.at,
        [9.0, 0.0],
        "local to the cell's lower-left corner"
    );
    assert_eq!(bridge.length_mm, 4.0);
}

#[test]
fn a_run_shorter_than_a_millimetre_is_discarded() {
    let (panel, _, cells) = built_panel();
    let path = cut_path_at(&panel, at(12.0, 5.0), BRIDGE_GRAB).expect("a cut path");
    let run = bridge_run(path, at(12.5, 5.0), &cells).expect("the path has a direction");
    assert!((run.length_mm - 0.5).abs() < 1e-9);
    assert!(run.bridge.is_none(), "half a millimetre is not a bridge");
}

#[test]
fn a_drag_past_twenty_millimetres_is_clamped() {
    // A 60 mm edge: the run is clamped to 20 mm before it reaches the end, so
    // the two limits cannot be confused with each other.
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    border.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[at(0.0, 0.0), at(60.0, 0.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(border);
    let spec = PanelSpec::default();
    let cells = panel_cells(&board, &spec).expect("one placed cell");
    let (panel, _) = panelize(&board, &spec).expect("the built panel");
    let origin = cells[0].min();
    let press = Point::new(
        Nm::new(origin.x.get() + mm(30.0).get()),
        Nm::new(origin.y.get()),
    );
    let path = cut_path_at(&panel, press, BRIDGE_GRAB).expect("the 60 mm edge");
    let far = Point::new(
        Nm::new(origin.x.get() + mm(55.0).get()),
        Nm::new(origin.y.get()),
    );
    let run = bridge_run(path, far, &cells).expect("the path has a direction");
    assert_eq!(run.length_mm, BRIDGE_MAX_MM);
    assert_eq!(
        run.end,
        Point::new(
            Nm::new(origin.x.get() + mm(50.0).get()),
            Nm::new(origin.y.get())
        ),
        "20 mm from the anchor, 5 mm short of the trace end"
    );
    assert!(run.bridge.is_some());
}

#[test]
fn a_drag_across_a_segment_end_stops_at_it() {
    let (panel, _, cells) = built_panel();
    // The first bottom edge runs from x = 5 to x = 25; press 2 mm from its
    // end and drag past the corner. The run stops on the end and is 2 mm.
    let path = cut_path_at(&panel, at(23.0, 5.0), BRIDGE_GRAB).expect("a cut path");
    let run = bridge_run(path, at(35.0, 5.0), &cells).expect("the path has a direction");
    assert_eq!(run.end, at(25.0, 5.0), "the run does not leave the trace");
    assert_eq!(run.length_mm, 2.0);
}

#[test]
fn an_arc_and_the_gap_between_traces_are_not_cut_paths() {
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    border.add_object(
        ObjectKind::Arc,
        0,
        Nm::new(100_000),
        &[at(0.0, 0.0), at(10.0, 5.0), at(20.0, 0.0)],
        &[],
    );
    border.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[at(0.0, 10.0), at(5.0, 10.0)],
        &[],
    );
    border.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[at(8.0, 10.0), at(13.0, 10.0)],
        &[],
    );
    border.add_object(
        ObjectKind::Region,
        0,
        Nm::new(100_000),
        &[at(0.0, 20.0), at(5.0, 20.0), at(5.0, 25.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(border);

    assert_eq!(
        cut_path_at(&board, at(10.0, 5.0), BRIDGE_GRAB),
        None,
        "the arc is not a straight cut path"
    );
    assert_eq!(
        cut_path_at(&board, at(6.5, 10.0), BRIDGE_GRAB),
        None,
        "the gap between two traces is not a cut path"
    );
    assert_eq!(
        cut_path_at(&board, at(2.0, 20.0), BRIDGE_GRAB),
        None,
        "a region edge is not a trace"
    );
    assert!(
        cut_path_at(&board, at(2.0, 10.0), BRIDGE_GRAB).is_some(),
        "a straight trace is a cut path"
    );
}

#[test]
fn delete_takes_the_nearest_bridge_and_leaves_the_others() {
    let (_, mut spec, cells) = built_panel();
    let mut bridges = vec![
        Bridge {
            cell: Cell::All,
            at: [5.0, 0.0],
            length_mm: 4.0,
        },
        Bridge {
            cell: Cell::All,
            at: [14.0, 0.0],
            length_mm: 4.0,
        },
    ];
    spec.bridges = bridges.clone();
    // The first bridge sits at panel x = 5 + 5 = 10 and x = 28 + 5 = 33.
    assert_eq!(
        bridge_at(&spec, &cells, at(10.2, 5.1), BRIDGE_DELETE),
        Some(0)
    );
    assert_eq!(
        bridge_at(&spec, &cells, at(33.1, 5.0), BRIDGE_DELETE),
        Some(0),
        "a Cell::All bridge repeats in every cell"
    );
    // The second entry sits at 19 and 47: 9 mm from the first in the same cell.
    assert_eq!(bridge_at(&spec, &cells, at(21.0, 5.0), BRIDGE_DELETE), None);
    let taken = take_bridge(&mut bridges, &cells, at(19.2, 5.2), BRIDGE_DELETE);
    assert_eq!(taken.map(|bridge| bridge.at), Some([14.0, 0.0]));
    assert_eq!(bridges.len(), 1, "only the named bridge went");
    assert_eq!(bridges[0].at, [5.0, 0.0]);
}

#[test]
fn the_panel_frame_is_never_a_cut_path() {
    let (panel, _, _) = built_panel();
    let outline = layer(&panel, "Panel_Outline").expect("the frame outline");
    let points = outline.object_points(&outline.objects[0]);
    let middle = Point::new(
        Nm::new((points[0].x.get() + points[1].x.get()) / 2),
        Nm::new((points[0].y.get() + points[1].y.get()) / 2),
    );
    assert!(
        cut_path_at(&panel, middle, BRIDGE_GRAB).is_none(),
        "the panel frame is not an instance edge"
    );
}
