//! Manual cuts: the extra cut drawn in the band beside a board.

use super::*;

/// A point from millimetre coordinates.
fn at(x: f64, y: f64) -> Point {
    Point::new(mm(x), mm(y))
}

/// A 20 x 10 board whose border is four two-point traces, one per edge.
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
fn a_panel_spec_round_trips_its_extra_cuts() {
    let spec = PanelSpec {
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
fn a_spec_without_extra_cuts_loads_with_empty_defaults() {
    let mut json = serde_json::to_value(PanelSpec::default()).expect("a spec");
    let object = json.as_object_mut().expect("an object");
    object.remove("extra_cuts");
    let old: PanelSpec = serde_json::from_value(json).expect("an older spec");
    assert!(old.extra_cuts.is_empty(), "an older spec loads empty");
    let (today, today_summary) = panelize(&edge_board(), &PanelSpec::default()).expect("today");
    let (older, older_summary) = panelize(&edge_board(), &old).expect("older");
    assert_eq!(today_summary, older_summary);
    assert_eq!(signature(&today), signature(&older));
}

#[test]
fn a_saved_spec_with_bridges_loads_and_ignores_them() {
    // The hand-drawn bridge tool is gone; a project or a layout saved while it
    // existed still carries a `bridges` array and must load as if it did not.
    let mut json = serde_json::to_value(PanelSpec::default()).expect("a spec");
    let object = json.as_object_mut().expect("an object");
    object.insert(
        "bridges".to_owned(),
        serde_json::json!([
            {"cell": "All", "at": [18.0, 60.52], "length_mm": 4.0},
            {"cell": {"Index": 3}, "at": [28.0, -1.5], "length_mm": 2.5}
        ]),
    );
    let old: PanelSpec = serde_json::from_value(json).expect("an older spec loads");
    let (today, today_summary) = panelize(&edge_board(), &PanelSpec::default()).expect("today");
    let (older, older_summary) = panelize(&edge_board(), &old).expect("older");
    assert_eq!(today_summary, older_summary);
    assert_eq!(
        signature(&today),
        signature(&older),
        "the ignored entries leave no geometry behind"
    );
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
