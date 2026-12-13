//! The routed ring: a channel around the real outline and the tabs that cross
//! it.

use super::*;

/// A square board of `size`, with no copper: the ring and the tabs only.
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

/// A 10 × 10 board with a rectangular notch of `depth` in its right edge.
///
/// The notch runs from 3.5 to 6.5 mm up, so a single slot per side probes its
/// floor; a notch deeper than the gap puts the floor in a bay.
fn notched(depth_mm: f64) -> Board {
    let floor = mm(10.0 - depth_mm);
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    border.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(mm(10.0), Nm::ZERO),
            Point::new(mm(10.0), mm(3.5)),
            Point::new(floor, mm(3.5)),
            Point::new(floor, mm(6.5)),
            Point::new(mm(10.0), mm(6.5)),
            Point::new(mm(10.0), mm(10.0)),
            Point::new(Nm::ZERO, mm(10.0)),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(border);
    board
}

/// The confirmed inner-rail spec: 2 × 2, gap 4, rail 4, inner rail 4, cross.
fn cross_spec() -> PanelSpec {
    PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 4.0,
        rail_mm: 4.0,
        rails: RailSides::All,
        inner_rails: InnerRails::Cross,
        inner_rail_mm: 4.0,
        attachment: FrameAttachment::Tabs,
        tabs_per_edge: 1,
        tab_holes: 5,
        mouse_bite_mm: 0.5,
        fiducial_mm: 0.0,
        ..PanelSpec::default()
    }
}

#[test]
fn a_ring_follows_each_square_two_millimetres_out() {
    // No tabs here: the ring of a board no tab crosses stays one closed contour,
    // which is what this test is about.
    let spec = PanelSpec {
        tabs_per_edge: 0,
        ..cross_spec()
    };
    let (panel, summary) = panelize(&square(10.0), &spec).unwrap();
    // Each ring is the 10 mm square grown by g = 2, so 14 × 14.
    assert_eq!(summary.width_nm, mm(40.0).get(), "2 × 10 + 4 + 4 + 2 × 6");
    assert_eq!(summary.height_nm, mm(40.0).get());
    let ring = layer(&panel, "Panel_Ring").expect("the ring layer");
    assert_eq!(ring.kind(), LayerKind::Outline);
    assert_eq!(ring.side, LayerSide::None);
    assert_eq!(ring.colors, etcharion_model::LayerColors::PANEL);
    assert_eq!(summary.rings, 4, "four squares, no union between them");
    assert_eq!(ring.objects.len(), 4);
    let mut rects = ring
        .objects
        .iter()
        .map(|object| bounds_of(ring, object))
        .collect::<Vec<_>>();
    rects.sort_unstable();
    assert_eq!(
        rects,
        [
            (mm(4.0).get(), mm(18.0).get(), mm(4.0).get(), mm(18.0).get()),
            (
                mm(4.0).get(),
                mm(18.0).get(),
                mm(22.0).get(),
                mm(36.0).get()
            ),
            (
                mm(22.0).get(),
                mm(36.0).get(),
                mm(4.0).get(),
                mm(18.0).get()
            ),
            (
                mm(22.0).get(),
                mm(36.0).get(),
                mm(22.0).get(),
                mm(36.0).get()
            ),
        ]
    );
    // The inner rail is the 4 mm strip between the rings at 18 and 22.
    assert_eq!(mm(22.0).get() - mm(18.0).get(), mm(4.0).get());
    for object in &ring.objects {
        let points = ring.object_points(object);
        assert!(points.len() > 4, "the grown corners are rounded");
        assert_eq!(points.first(), points.last(), "a contour is closed");
    }
    assert_eq!(
        measure_panel(&square(10.0), &spec).unwrap().panel_w_nm,
        summary.width_nm
    );
}

#[test]
fn a_tab_in_the_ring_mode_sits_on_the_outline_and_not_on_the_cell_edge() {
    let spec = PanelSpec {
        columns: 1,
        rows: 1,
        inner_rails: InnerRails::Cross,
        inner_rail_mm: 4.0,
        ..cross_spec()
    };
    // The notch is 3 mm deep, inside the 4 mm gap, so the probe finds its floor.
    let (_, summary) = panelize(&notched(3.0), &spec).unwrap();
    let metrics = measure_panel(&notched(3.0), &spec).unwrap();
    let tabs = generated_tabs(&spec, &metrics);
    assert!(tabs.is_empty(), "the interface has no outline to probe");

    let geometry = measure(&notched(3.0), &spec).unwrap();
    let cells = crate::panel::ring::cell_outlines(&notched(3.0), &geometry);
    let (generated, skipped) = crate::panel::ring::tab_slots(&spec, &geometry, &cells);
    assert_eq!(skipped, 0);
    assert_eq!(summary.tabs, generated.len());
    // The one cell starts one rail and one channel in: 4 + 2 = 6 mm.
    let field = geometry.field_x as f64 / 1e6;
    assert_eq!(field, 6.0);
    let right = generated
        .iter()
        .find(|tab| tab.key.edge == TabEdge::Right)
        .expect("a right-edge tab");
    // g = 2: the centre sits 1 mm outside the 7 mm floor, and the bridge is
    // 2 mm deep, so it reaches the ring the board never touches.
    assert_eq!(right.tab.at, [14.0, 11.0]);
    assert_eq!(right.tab.depth_mm, 2.0);
    assert_eq!(right.tab.angle_deg, 90.0);
    assert_ne!(right.tab.at[0], 16.0, "the cell edge is not the anchor");
    assert!(right.tab.at[0] < 16.0, "the tab lies inside the cell");
    let left = generated
        .iter()
        .find(|tab| tab.key.edge == TabEdge::Left)
        .expect("a left-edge tab");
    assert_eq!(left.tab.at, [field - 1.0, 11.0]);
    assert_eq!(left.tab.angle_deg, 90.0);
    let top = generated
        .iter()
        .find(|tab| tab.key.edge == TabEdge::Top)
        .expect("a top-edge tab");
    assert_eq!(top.tab.at, [11.0, 17.0]);
    assert_eq!(top.tab.angle_deg, 0.0);
}

#[test]
fn a_slot_over_a_bay_is_skipped_and_counted() {
    let spec = PanelSpec {
        columns: 1,
        rows: 1,
        ..cross_spec()
    };
    // A 5 mm notch is deeper than the 4 mm gap: a rail there is the bay, not the
    // cell's side, so the slot has no board edge under it.
    let (panel, summary) = panelize(&notched(5.0), &spec).unwrap();
    assert_eq!(summary.tabs_skipped, 1);
    assert_eq!(summary.tabs, 3, "four sides, one slot each, one refused");
    let metrics = measure_panel(&notched(5.0), &spec).unwrap();
    assert_eq!(metrics.tabs, summary.tabs);
    let drawing = layer(&panel, "Mouse-bite").expect("the surviving tabs are drawn");
    assert_eq!(
        drawing
            .objects
            .iter()
            .filter(|object| object.kind == ObjectKind::Polygon)
            .count(),
        3,
        "one contour per surviving tab"
    );
}

#[test]
fn the_ring_is_not_a_board_outline() {
    let spec = PanelSpec {
        columns: 1,
        rows: 1,
        ..cross_spec()
    };
    let (panel, summary) = panelize(&square(10.0), &spec).unwrap();
    assert_eq!(summary.rings, 1);
    // The scribe reads the source outline as a segment soup; a 1 × 1 square has
    // four edges, and the ring's contours must add none of their own.
    assert_eq!(
        crate::panel::scribe::source_outline_segments(&panel).len(),
        4
    );
    // A press on the ring must not name a cut path: the nearest board edge is
    // 2 mm away, further than the grab. The ring's left edge sits at x = 4.
    let on_ring = Point::new(mm(4.0), mm(10.0));
    assert!(cut_path_at(&panel, on_ring, Nm::new(400_000)).is_none());
}

#[test]
fn inner_rails_with_a_scored_frame_are_refused() {
    for attachment in [FrameAttachment::VCut, FrameAttachment::Mixed] {
        let spec = PanelSpec {
            attachment,
            ..cross_spec()
        };
        let error = panelize(&square(10.0), &spec).expect_err("a ring is routed");
        assert_eq!(error, PanelError::InnerRailsScored);
        assert!(error.to_string().contains("routed"), "{error}");
        assert_eq!(
            measure_panel(&square(10.0), &spec),
            Err(PanelError::InnerRailsScored)
        );
    }
    let plain = PanelSpec {
        inner_rails: InnerRails::None,
        inner_rail_mm: 5.0,
        ..cross_spec()
    };
    assert!(panelize(&square(10.0), &plain).is_ok(), "the mode is off");
}

#[test]
fn the_inner_rail_width_is_clamped_to_twenty_millimetres() {
    let spec = PanelSpec {
        inner_rail_mm: 50.0,
        ..cross_spec()
    };
    let metrics = measure_panel(&square(10.0), &spec).unwrap();
    assert_eq!(
        metrics.panel_w_nm,
        mm(2.0 * 10.0 + 4.0 + MAX_INNER_RAIL_MM + 2.0 * (2.0 + 4.0)).get()
    );
    let negative = PanelSpec {
        inner_rail_mm: -5.0,
        ..cross_spec()
    };
    assert_eq!(
        measure_panel(&square(10.0), &negative).unwrap().panel_w_nm,
        mm(2.0 * 10.0 + 4.0 + 2.0 * (2.0 + 4.0)).get()
    );
}

#[test]
fn only_the_directions_with_a_rail_grow_the_pitch() {
    let columns = PanelSpec {
        inner_rails: InnerRails::Columns,
        ..cross_spec()
    };
    let metrics = measure_panel(&square(10.0), &columns).unwrap();
    assert_eq!(
        metrics.panel_w_nm,
        mm(2.0 * 10.0 + 4.0 + 4.0 + 2.0 * (2.0 + 4.0)).get()
    );
    assert_eq!(
        metrics.panel_h_nm,
        mm(2.0 * 10.0 + 4.0 + 2.0 * (2.0 + 4.0)).get()
    );
    let rows = PanelSpec {
        inner_rails: InnerRails::Rows,
        ..columns
    };
    let metrics = measure_panel(&square(10.0), &rows).unwrap();
    assert_eq!(
        metrics.panel_h_nm,
        mm(2.0 * 10.0 + 4.0 + 4.0 + 2.0 * (2.0 + 4.0)).get()
    );
    assert_eq!(
        metrics.panel_w_nm,
        mm(2.0 * 10.0 + 4.0 + 2.0 * (2.0 + 4.0)).get()
    );
}

#[test]
fn the_default_topology_stays_the_cell_rectangle() {
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        attachment: FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 1,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&notched(3.0), &spec).unwrap();
    assert_eq!(summary.rings, 0);
    assert_eq!(summary.tabs_skipped, 0);
    assert!(layer(&panel, "Panel_Ring").is_none());
    let metrics = measure_panel(&notched(3.0), &spec).unwrap();
    assert_eq!(metrics.tabs, summary.tabs);
    // A width in the field with the mode off changes nothing: the rail is not
    // an inner rail until `inner_rails` names a direction.
    let off = PanelSpec {
        inner_rail_mm: 5.0,
        ..spec.clone()
    };
    assert_eq!(measure_panel(&notched(3.0), &off), Ok(metrics));
}

/// The sample board's numbers, on a synthetic outline with the same shape.
///
/// It is the measured fixture's box (61.2 × 64.2 mm), its 11.1 × 15.8 mm bay on
/// the left and four lugs at the corners; the customer profile itself stays out
/// of the repository.
fn sample_board() -> Board {
    let points = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 3.38),
        (54.0, 3.38),
        (54.0, 0.0),
        (61.2, 0.0),
        (61.2, 6.0),
        (56.89, 6.0),
        (56.89, 58.2),
        (61.2, 58.2),
        (61.2, 64.2),
        (54.0, 64.2),
        (54.0, 60.52),
        (6.0, 60.52),
        (6.0, 64.2),
        (0.0, 64.2),
        (0.0, 58.2),
        (3.32, 58.2),
        (3.32, 56.21),
        (14.42, 56.21),
        (14.42, 40.42),
        (3.32, 40.42),
        (3.32, 6.0),
        (0.0, 6.0),
        (0.0, 0.0),
    ];
    let points = points
        .iter()
        .map(|(x, y)| Point::new(mm_round(*x), mm_round(*y)))
        .collect::<Vec<_>>();
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    border.add_object(ObjectKind::Trace, 0, Nm::new(100_000), &points, &[]);
    let mut board = Board::new();
    board.push(border);
    board
}

/// A millimetre value the model can hold.
fn mm_round(value: f64) -> Nm {
    Nm::new((value * 1e6).round() as i64)
}

#[test]
fn the_sample_board_builds_the_confirmed_panel() {
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 5.0,
        rail_mm: 5.0,
        rails: RailSides::All,
        inner_rails: InnerRails::Cross,
        inner_rail_mm: 5.0,
        attachment: FrameAttachment::Tabs,
        tabs_per_edge: 2,
        tab_holes: 5,
        mouse_bite_mm: 0.5,
        fiducial_mm: 1.0,
        ..PanelSpec::default()
    };
    let source = sample_board();
    let (panel, summary) = panelize(&source, &spec).unwrap();
    let geometry = measure(&source, &spec).unwrap();
    // 2 × 61.2 + 5 + 5 + 2 × (2.5 + 5) = 147.4; the same down.
    assert_eq!(summary.width_nm, mm(147.4).get());
    assert_eq!(summary.height_nm, mm(153.4).get());
    assert_eq!(
        summary.rings, 4,
        "the inner rails keep the four rings apart"
    );
    assert_eq!(summary.tabs, 28, "32 slots, four left-side ones in a bay");
    assert_eq!(summary.tabs_skipped, 4);
    let metrics = measure_panel(&source, &spec).unwrap();
    assert_eq!(metrics.panel_w_nm, summary.width_nm);
    assert_eq!(metrics.panel_h_nm, summary.height_nm);
    assert_eq!(metrics.tabs, summary.tabs);

    // The ring follows the bay: the contour has a vertical wall at
    // 14.42 - 2.5 mm from the cell's left side, spanning the bay's inset.
    let ring = layer(&panel, "Panel_Ring").expect("the ring");
    let wall = ring
        .objects
        .iter()
        .flat_map(|object| ring.object_points(object))
        .filter(|point| {
            point.x.get() == geometry.field_x + mm(14.42).get() - mm(2.5).get()
                && point.y.get() < geometry.field_y + mm(70.0).get()
        })
        .map(|point| point.y.get())
        .collect::<Vec<_>>();
    assert_eq!(
        (wall.iter().min(), wall.iter().max()),
        (
            Some(&(geometry.field_y + mm(42.92).get())),
            Some(&(geometry.field_y + mm(53.71).get()))
        ),
        "the ring's bay wall is not where the bay's offset puts it"
    );
    let geometry_cells = crate::panel::ring::cell_outlines(&source, &geometry);
    let (tabs, _) = crate::panel::ring::tab_slots(&spec, &geometry, &geometry_cells);
    let left = tabs
        .iter()
        .find(|tab| tab.key.instance == 0 && tab.key.edge == TabEdge::Left && tab.key.index == 0)
        .expect("the lower left slot sits below the bay");
    // The board's left edge is 3.32 mm inside the cell; g / 2 = 1.25 mm over it.
    assert!(
        (left.tab.at[0] - (geometry.field_x as f64 / 1e6 + 3.32 - 1.25)).abs() < 1e-9,
        "{:?}",
        left.tab.at
    );
    assert!(
        !tabs.iter().any(|tab| {
            tab.key.instance == 0 && tab.key.edge == TabEdge::Left && tab.key.index == 1
        }),
        "the slot over the bay is gone"
    );
    let top = tabs
        .iter()
        .find(|tab| tab.key.instance == 0 && tab.key.edge == TabEdge::Top)
        .expect("a top-edge tab");
    // 64.2 - 60.52 = 3.68 mm inside the cell, plus g/2.
    let cell_top = geometry.field_y as f64 / 1e6 + 64.2;
    assert!((top.tab.at[1] - (cell_top - 3.68 + 1.25)).abs() < 1e-6);
    assert_eq!(top.tab.depth_mm, 2.5);
}

#[test]
fn a_spec_without_the_inner_rail_fields_builds_the_same_panel() {
    let spec = PanelSpec {
        attachment: FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 2,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let mut json = serde_json::to_value(&spec).unwrap();
    let object = json.as_object_mut().unwrap();
    object.remove("inner_rails");
    object.remove("inner_rail_mm");
    let old: PanelSpec = serde_json::from_value(json).unwrap();
    assert_eq!(old.inner_rails, InnerRails::None);
    assert_eq!(old.inner_rail_mm, 0.0);
    let (today, today_summary) = panelize(&notched(3.0), &spec).unwrap();
    let (older, older_summary) = panelize(&notched(3.0), &old).unwrap();
    assert_eq!(today_summary, older_summary);
    assert_eq!(signature(&today), signature(&older));
    assert_eq!(today_summary.rings, 0);
    assert_eq!(today_summary.tabs_skipped, 0);
    assert!(layer(&today, "Panel_Ring").is_none());
}

#[test]
fn the_inner_rail_fields_round_trip_through_json() {
    let spec = cross_spec();
    let text = serde_json::to_string(&spec).unwrap();
    assert!(text.contains("\"inner_rails\":\"Cross\""), "{text}");
    assert!(text.contains("\"inner_rail_mm\":4.0"), "{text}");
    let read: PanelSpec = serde_json::from_str(&text).unwrap();
    assert_eq!(read, spec);
}

/// The ring layer's traces, object by object.
fn ring_traces(panel: &Board) -> Vec<Vec<Point>> {
    let ring = layer(panel, "Panel_Ring").expect("the ring");
    ring.objects
        .iter()
        .map(|object| ring.object_points(object).to_vec())
        .collect()
}

/// How many ring traces a segment crosses.
fn ring_crossings(traces: &[Vec<Point>], from: Point, to: Point) -> usize {
    let (ax, ay) = (from.x.get() as f64, from.y.get() as f64);
    let (bx, by) = (to.x.get() as f64, to.y.get() as f64);
    let (dx, dy) = (bx - ax, by - ay);
    let mut count = 0;
    for trace in traces {
        for pair in trace.windows(2) {
            let (cx, cy) = (pair[0].x.get() as f64, pair[0].y.get() as f64);
            let (sx, sy) = (pair[1].x.get() as f64 - cx, pair[1].y.get() as f64 - cy);
            let denominator = dx * sy - dy * sx;
            if denominator.abs() < 1e-9 {
                continue;
            }
            let t = ((cx - ax) * sy - (cy - ay) * sx) / denominator;
            let u = ((cx - ax) * dy - (cy - ay) * dx) / denominator;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                count += 1;
            }
        }
    }
    count
}

/// Whether a point is inside a ring, by even-odd parity.
fn inside_test_ring(ring: &[Point], point: (f64, f64)) -> bool {
    let (x, y) = point;
    let mut crossings = 0;
    for pair in ring.windows(2) {
        let (ax, ay) = (pair[0].x.get() as f64, pair[0].y.get() as f64);
        let (bx, by) = (pair[1].x.get() as f64, pair[1].y.get() as f64);
        if (ay > y) != (by > y) {
            let at = ax + (y - ay) * (bx - ax) / (by - ay);
            if x < at {
                crossings += 1;
            }
        }
    }
    crossings % 2 == 1
}

/// The outward direction of a generated tab.
fn outward_of(edge: TabEdge) -> (f64, f64) {
    match edge {
        TabEdge::Left => (-1.0, 0.0),
        TabEdge::Right => (1.0, 0.0),
        TabEdge::Bottom => (0.0, -1.0),
        TabEdge::Top => (0.0, 1.0),
    }
}

/// The far-row centre of a generated tab, the point on the ring.
fn far_row(tab: &Tab, edge: TabEdge) -> (f64, f64) {
    let (dx, dy) = outward_of(edge);
    let half = tab.depth_mm / 2.0;
    (tab.at[0] + dx * half, tab.at[1] + dy * half)
}

/// A panel point from millimetres.
fn at_mm(x: f64, y: f64) -> Point {
    Point::new(mm(x), mm(y))
}

/// The tab bodies grown by the test's 50 µm, as outer rings and their boxes.
fn grown_tabs(tabs: &[Tab]) -> Vec<(Vec<Point>, BBox)> {
    let mut out = Vec::new();
    for tab in tabs {
        let contour = tab_contour(tab);
        if contour.len() < 3 {
            continue;
        }
        let ring = contour
            .iter()
            .map(|[x, y]| at_mm(*x, *y))
            .collect::<Vec<_>>();
        for compound in etcharion_geom::boolean::grow(&ring, Nm::new(50_000)).unwrap_or_default() {
            if let Some(bounds) = BBox::of_points(&compound.outer) {
                out.push((compound.outer, bounds));
            }
        }
    }
    out
}

/// Whether a point lies in any grown tab body.
fn in_grown_tab(grown: &[(Vec<Point>, BBox)], point: (f64, f64)) -> bool {
    grown.iter().any(|(ring, bounds)| {
        point.0 >= bounds.min().x.get() as f64
            && point.0 <= bounds.max().x.get() as f64
            && point.1 >= bounds.min().y.get() as f64
            && point.1 <= bounds.max().y.get() as f64
            && inside_test_ring(ring, point)
    })
}

/// The gap ends on the ring line across one tab, in millimetres, sorted.
fn gap_ends(traces: &[Vec<Point>], tab: &Tab, edge: TabEdge) -> Vec<f64> {
    let (fx, fy) = far_row(tab, edge);
    let vertical = matches!(edge, TabEdge::Left | TabEdge::Right);
    let half = tab.width_mm / 2.0 + 0.4;
    let mut ends = traces
        .iter()
        .flat_map(|trace| [trace.first(), trace.last()].into_iter().flatten())
        .filter(|point| {
            let (x, y) = (point.x.get() as f64 / 1e6, point.y.get() as f64 / 1e6);
            if vertical {
                (x - fx).abs() < 1e-6 && (y - fy).abs() < half
            } else {
                (y - fy).abs() < 1e-6 && (x - fx).abs() < half
            }
        })
        .map(|point| {
            if vertical {
                point.y.get() as f64 / 1e6
            } else {
                point.x.get() as f64 / 1e6
            }
        })
        .collect::<Vec<_>>();
    ends.sort_by(f64::total_cmp);
    ends
}

#[test]
fn a_tab_opens_the_ring_over_its_body() {
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 5.0,
        rail_mm: 5.0,
        rails: RailSides::All,
        inner_rails: InnerRails::Cross,
        inner_rail_mm: 5.0,
        attachment: FrameAttachment::Tabs,
        tabs_per_edge: 2,
        tab_holes: 5,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let source = sample_board();
    let (panel, summary) = panelize(&source, &spec).unwrap();
    assert_eq!((summary.tabs, summary.tabs_skipped), (28, 4));
    let geometry = measure(&source, &spec).unwrap();
    let cells = crate::panel::ring::cell_outlines(&source, &geometry);
    let (generated, _) = crate::panel::ring::tab_slots(&spec, &geometry, &cells);
    let tabs = generated
        .iter()
        .map(|bridge| bridge.tab)
        .collect::<Vec<_>>();
    let traces = ring_traces(&panel);
    assert!(
        traces.len() > summary.rings,
        "the ring is not broken: {} traces for {} contours",
        traces.len(),
        summary.rings
    );

    // No ring segment comes within 50 µm of a tab body.
    let grown = grown_tabs(&tabs);
    for trace in &traces {
        for pair in trace.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let midpoint = (
                (a.x.get() + b.x.get()) as f64 / 2.0,
                (a.y.get() + b.y.get()) as f64 / 2.0,
            );
            for point in [
                (a.x.get() as f64, a.y.get() as f64),
                (b.x.get() as f64, b.y.get() as f64),
                midpoint,
            ] {
                assert!(
                    !in_grown_tab(&grown, point),
                    "a ring segment sits on a tab body at {point:?}"
                );
            }
        }
    }

    // The far row opens into the rail: a probe across it crosses no ring trace.
    for bridge in &generated {
        let (fx, fy) = far_row(&bridge.tab, bridge.key.edge);
        let (dx, dy) = outward_of(bridge.key.edge);
        let from = at_mm(fx + dx * 0.5, fy + dy * 0.5);
        let to = at_mm(fx - dx * 0.5, fy - dy * 0.5);
        assert_eq!(
            ring_crossings(&traces, from, to),
            0,
            "a cut crosses the far row of {:?} at {fx}, {fy}",
            bridge.key.edge
        );
        // And the point beyond the row is rail: outside every grown board.
        let mut boards = Vec::new();
        for cell in &cells {
            for ring in cell {
                boards.extend(
                    etcharion_geom::boolean::grow(ring, Nm::new(geometry.channel))
                        .unwrap_or_default(),
                );
            }
        }
        let beyond = (fx + dx * 0.5, fy + dy * 0.5);
        assert!(
            !boards.iter().any(|compound| {
                inside_test_ring(&compound.outer, beyond)
                    && !compound
                        .holes
                        .iter()
                        .any(|hole| inside_test_ring(hole, beyond))
            }),
            "the point beyond the far row is inside a ring"
        );
    }

    // A tab's gap is its width plus the clearance at each end: 4.5 + 0.2.
    let tab = generated
        .iter()
        .find(|bridge| {
            bridge.key.instance == 0 && bridge.key.edge == TabEdge::Top && bridge.key.index == 0
        })
        .expect("a top-edge tab")
        .tab;
    let ends = gap_ends(&traces, &tab, TabEdge::Top);
    assert_eq!(ends.len(), 2, "two gap ends on the tab's ring line");
    let gap = ends[1] - ends[0];
    assert!(
        (gap - (tab.width_mm + 0.2)).abs() < 0.005,
        "the gap is {gap} mm, not the tab plus two clearances"
    );
    assert!(gap > tab.width_mm, "the cut would graze the tab");
}

#[test]
fn the_ring_mode_tab_list_is_the_outline_the_build_walks() {
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 5.0,
        rail_mm: 5.0,
        rails: RailSides::All,
        inner_rails: InnerRails::Cross,
        inner_rail_mm: 5.0,
        attachment: FrameAttachment::Tabs,
        tabs_per_edge: 2,
        tab_holes: 5,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let source = sample_board();
    let (_, summary) = panelize(&source, &spec).unwrap();
    assert_eq!((summary.tabs, summary.tabs_skipped), (28, 4));
    let interface = generated_tabs_for(&source, &spec);
    assert_eq!(
        interface.len(),
        summary.tabs,
        "the overlay would draw a different count from the build"
    );
    let geometry = measure(&source, &spec).unwrap();
    let cells = crate::panel::ring::cell_outlines(&source, &geometry);
    let (built, skipped) = crate::panel::ring::tab_slots(&spec, &geometry, &cells);
    assert_eq!(skipped, summary.tabs_skipped);
    assert_eq!(
        interface
            .iter()
            .map(|bridge| bridge.key)
            .collect::<Vec<_>>(),
        built.iter().map(|bridge| bridge.key).collect::<Vec<_>>(),
        "the interface and the build key their tabs differently"
    );
    // The old entry point has no outline to probe and still says so.
    let metrics = measure_panel(&source, &spec).unwrap();
    assert!(generated_tabs(&spec, &metrics).is_empty());
}

#[test]
fn the_cell_mode_tab_list_is_the_same_through_both_entry_points() {
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 3.0,
        rail_mm: 5.0,
        attachment: FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 2,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let source = square(10.0);
    let (_, summary) = panelize(&source, &spec).unwrap();
    let metrics = measure_panel(&source, &spec).unwrap();
    let legacy = generated_tabs(&spec, &metrics);
    assert_eq!(legacy.len(), metrics.tabs);
    assert_eq!(legacy.len(), summary.tabs);
    assert_eq!(
        legacy.iter().map(|bridge| bridge.key).collect::<Vec<_>>(),
        generated_tabs_for(&source, &spec)
            .iter()
            .map(|bridge| bridge.key)
            .collect::<Vec<_>>(),
        "the new entry point changed the cell mode's list"
    );
}

#[test]
fn a_hand_placed_tab_sits_half_a_channel_outside_the_outline_it_was_clicked_on() {
    let source = square(10.0);
    let spec = PanelSpec {
        columns: 1,
        rows: 1,
        tabs_per_edge: 0,
        ..cross_spec()
    };
    let template = tab_template(&spec, [0.0, 0.0]);
    // g = 2 and the field starts at 4 + 2: the board's top edge is y = 16 and
    // its right edge is x = 16.
    let top = snap_tab_to_outline(&source, &spec, &template, [11.0, 16.4])
        .expect("a click on the top run");
    assert_eq!(top.at, [11.0, 17.0], "one half-channel outside the edge");
    assert_eq!(top.depth_mm, 2.0, "the depth is one whole channel");
    assert_eq!(top.angle_deg, 0.0, "the width runs along the top edge");
    let right = snap_tab_to_outline(&source, &spec, &template, [16.3, 12.0])
        .expect("a click on the right run");
    assert_eq!(right.at, [17.0, 12.0]);
    assert_eq!(right.depth_mm, 2.0);
    assert_eq!(right.angle_deg, 90.0, "the width turns with the edge");
    // A millimetre off the outline is not a placement, and the mode off has no
    // outline to place on.
    assert_eq!(
        snap_tab_to_outline(&source, &spec, &template, [11.0, 15.0]),
        None
    );
    let cell = PanelSpec {
        inner_rails: InnerRails::None,
        ..spec
    };
    assert!(snap_tab_to_outline(&source, &cell, &template, [11.0, 16.4]).is_none());
}

#[test]
fn a_placed_tab_also_opens_the_ring() {
    let source = square(10.0);
    let mut spec = PanelSpec {
        columns: 1,
        rows: 1,
        tabs_per_edge: 0,
        ..cross_spec()
    };
    // The owner's click on the top run, half a channel above the board's edge.
    let template = tab_template(&spec, [11.0, 16.2]);
    let tab = snap_tab_to_outline(&source, &spec, &template, [11.0, 16.2])
        .expect("a click on the top run places a tab");
    assert_eq!(tab.at, [11.0, 17.0]);
    assert_eq!(tab.depth_mm, 2.0);
    spec.placed_tabs = vec![tab];
    // The board is 10 × 10 at 6..16; its ring's top is at 18, so the tab at 17
    // spans the channel from the board edge to the ring.
    let (panel, summary) = panelize(&source, &spec).unwrap();
    assert_eq!(summary.tabs, 1);
    assert_eq!(summary.rings, 1);
    let traces = ring_traces(&panel);
    assert_eq!(traces.len(), 1, "one cut in a loop leaves one piece");
    assert_ne!(
        traces[0].first(),
        traces[0].last(),
        "the contour is not closed at the tab"
    );
    let tab = spec.placed_tabs[0];
    let ends = gap_ends(&traces, &tab, TabEdge::Top);
    assert_eq!(ends.len(), 2);
    assert!(
        ((ends[1] - ends[0]) - (tab.width_mm + 0.2)).abs() < 0.005,
        "the placed tab's gap is {} mm",
        ends[1] - ends[0]
    );
    let (fx, fy) = far_row(&tab, TabEdge::Top);
    assert_eq!(
        ring_crossings(&traces, at_mm(fx, fy + 0.5), at_mm(fx, fy - 0.5)),
        0
    );
}
