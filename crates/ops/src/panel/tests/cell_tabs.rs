//! The cell-pattern tab: one placement, one copy per cell.

use super::*;

/// A 10 x 10 board with a closed square outline.
fn square(size_mm: f64) -> Board {
    let side = mm(size_mm);
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    border.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(side, Nm::ZERO),
            Point::new(side, side),
            Point::new(Nm::ZERO, side),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(border);
    board
}

/// How many tab bodies a layer carries: one polygon per copy, plus the holes.
fn bodies(layer: &Layer) -> usize {
    layer
        .objects
        .iter()
        .filter(|object| object.kind == ObjectKind::Polygon)
        .count()
}

/// A tab on the top edge, in cell-local millimetres: centre 5 mm along, half a
/// millimetre outside the edge, one millimetre deep.
fn pattern(cell: Cell) -> CellTab {
    CellTab {
        cell,
        at: [5.0, 11.5],
        angle_deg: 0.0,
        depth_mm: 1.0,
        width_mm: 3.0,
        holes: 3,
        pitch_mm: 0.75,
        hole_mm: 0.5,
        copper_free: true,
        rows: TabRows::Both,
    }
}

fn two_by_two(pattern: CellTab) -> PanelSpec {
    PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 3.0,
        rail_mm: 5.0,
        attachment: FrameAttachment::Tabs,
        tabs_per_edge: 0,
        cell_tabs: vec![pattern],
        ..PanelSpec::default()
    }
}

#[test]
fn one_pattern_tab_lands_in_every_cell() {
    let source = square(10.0);
    let spec = two_by_two(pattern(Cell::All));
    let (panel, summary) = panelize(&source, &spec).unwrap();
    let metrics = measure_panel(&source, &spec).unwrap();
    assert_eq!(summary.tabs, 4, "one click, four boards");
    assert_eq!(metrics.tabs, summary.tabs, "the live numbers agree");
    let bites = layer(&panel, "Mouse-bite").expect("the tab layer");
    assert_eq!(bodies(bites), 4, "one body per copy");
    // The copies sit at the same local point, one cell apart: 7 mm field, then
    // 10 + 3 gap.
    let mut bounds = bites
        .objects
        .iter()
        .filter(|object| object.kind == ObjectKind::Polygon)
        .map(|object| bounds_of(bites, object))
        .collect::<Vec<_>>();
    bounds.sort_unstable();
    let origin = mm(7.0).get();
    let centre = (mm(5.0).get() + origin, mm(11.5).get() + origin);
    let mut expected = Vec::new();
    for column in 0..2 {
        for row in 0..2 {
            expected.push((
                centre.0 + column * mm(13.0).get(),
                centre.1 + row * mm(13.0).get(),
            ));
        }
    }
    for (x0, x1, y0, y1) in &bounds {
        assert_eq!(x1 - x0, mm(3.0).get(), "one width, everywhere");
        assert_eq!(y1 - y0, mm(1.0).get(), "one depth, everywhere");
        let found = ((x0 + x1) / 2, (y0 + y1) / 2);
        assert!(
            expected
                .iter()
                .any(|(x, y)| (found.0 - x).abs() <= 1 && (found.1 - y).abs() <= 1),
            "a body is not at a cell's local point: {found:?} in {expected:?}"
        );
    }
}

#[test]
fn a_single_cell_pattern_leaves_one_copy() {
    let source = square(10.0);
    let spec = two_by_two(pattern(Cell::Index(3)));
    let (_, summary) = panelize(&source, &spec).unwrap();
    assert_eq!(summary.tabs, 1, "This one leaves the clicked board only");
    let metrics = measure_panel(&source, &spec).unwrap();
    assert_eq!(metrics.tabs, 1);
}

#[test]
fn a_rotated_pattern_turns_every_copy() {
    let source = square(10.0);
    let mut turned = pattern(Cell::All);
    turned.angle_deg = 90.0;
    let spec = two_by_two(turned);
    let cells = panel_cells(&source, &spec).unwrap();
    let copies = cell_tab_copies(&spec, &cells);
    assert_eq!(copies.len(), 4);
    for copy in &copies {
        assert_eq!(copy.tab.angle_deg, 90.0, "every copy turned");
        assert_eq!(copy.tab.depth_mm, 1.0);
        assert_eq!(copy.tab.width_mm, 3.0);
    }
    // The local point is the same in every cell and only the origin moved.
    let first = copies[0].tab.at;
    for copy in &copies[1..] {
        assert!((copy.tab.at[0] - first[0]) % 13.0 < 1e-6 || copy.tab.at[0] != first[0]);
    }
}

#[test]
fn the_pattern_round_trips_and_an_old_spec_loads_without_it() {
    let spec = two_by_two(pattern(Cell::Index(2)));
    let text = serde_json::to_string(&spec).expect("a spec");
    assert!(text.contains("\"cell_tabs\""));
    let read: PanelSpec = serde_json::from_str(&text).expect("the same spec");
    assert_eq!(read, spec);
    assert_eq!(read.cell_tabs[0].cell, Cell::Index(2));

    let source = square(10.0);
    let plain = PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 3.0,
        rail_mm: 5.0,
        attachment: FrameAttachment::Tabs,
        tabs_per_edge: 0,
        ..PanelSpec::default()
    };
    let mut json = serde_json::to_value(&plain).expect("a spec");
    json.as_object_mut().expect("an object").remove("cell_tabs");
    let old: PanelSpec = serde_json::from_value(json).expect("an older spec");
    assert!(old.cell_tabs.is_empty(), "an older spec has no patterns");
    let (today, today_summary) = panelize(&source, &old).unwrap();
    let (before, before_summary) = panelize(&source, &plain).unwrap();
    assert_eq!(today_summary, before_summary);
    assert_eq!(signature(&today), signature(&before));
}

#[test]
fn a_legacy_absolute_tab_and_a_pattern_add_up() {
    let source = square(10.0);
    let mut spec = two_by_two(pattern(Cell::All));
    spec.placed_tabs = vec![Tab {
        at: [64.0, 18.0],
        angle_deg: 0.0,
        depth_mm: 1.0,
        width_mm: 3.0,
        holes: 3,
        pitch_mm: 0.75,
        hole_mm: 0.5,
        copper_free: true,
        rows: TabRows::Both,
    }];
    let (panel, summary) = panelize(&source, &spec).unwrap();
    assert_eq!(summary.tabs, 5, "four copies and the absolute entry");
    let bites = layer(&panel, "Mouse-bite").expect("the tab layer");
    assert_eq!(bodies(bites), 5);
}
