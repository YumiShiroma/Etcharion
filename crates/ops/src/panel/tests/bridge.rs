use super::*;

#[test]
fn a_tab_is_perforated_on_its_board_edges() {
    let spec = PanelSpec {
        attachment: FrameAttachment::Tabs,
        tab_mm: 5.0,
        tabs_per_edge: 1,
        tab_holes: 3,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board(), &spec).unwrap();
    // Eight rail bridges carry one row; four board-to-board bridges carry two.
    assert_eq!(summary.tabs, 12);
    assert_eq!(summary.mouse_bites, (8 + 4 * 2) * 3);
    let holes = layer(&panel, "Mouse-bite_Drill").expect("perforation");
    for object in &holes.objects {
        let point = holes.object_points(object)[0];
        assert!(
            point.x.get() > 0
                && point.y.get() > 0
                && point.x.get() < summary.width_nm
                && point.y.get() < summary.height_nm,
            "no hole is drilled on the panel border"
        );
    }
}

fn two_by_two_tabs() -> (Board, PanelSummary) {
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        attachment: FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 2,
        tab_holes: 5,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    panelize(&board(), &spec).unwrap()
}

fn tab_regions(panel: &Board) -> Vec<(i64, i64, i64, i64)> {
    let drawing = layer(panel, "Mouse-bite").expect("mouse-bite drawing");
    drawing
        .objects
        .iter()
        .filter(|object| object.kind == ObjectKind::Region)
        .map(|object| bounds_of(drawing, object))
        .collect()
}

#[test]
fn a_two_by_two_mouse_bite_layer_perforates_every_tab_on_its_board_edges() {
    let (panel, summary) = two_by_two_tabs();
    assert_eq!(summary.tabs, 24, "two per instance edge that has material");
    // Sixteen rail bridges with one row and eight board-to-board bridges with
    // two rows, four 0.5 mm holes each (five do not fit a 3 mm bridge).
    assert_eq!(summary.mouse_bites, (16 + 8 * 2) * 4);

    let drawing = layer(&panel, "Mouse-bite").expect("mouse-bite drawing");
    assert_eq!(drawing.kind(), LayerKind::Other);
    assert_eq!(drawing.colors, etcharion_model::LayerColors::PANEL);
    let copper = panel
        .layers
        .iter()
        .position(|layer| layer.kind() == LayerKind::Copper)
        .expect("copper");
    let at = panel
        .layers
        .iter()
        .position(|layer| layer.name == "Mouse-bite")
        .expect("the drawing");
    assert!(at < copper, "the tab layer renders above copper");

    let regions = tab_regions(&panel);
    assert_eq!(regions.len(), 24);

    // The board field starts past the 5 mm rail and its 2 mm channel.
    let field_x = mm(7.0).get();
    let seam_x = field_x + mm(20.0).get() + mm(3.0).get() / 2;
    let seam_y = field_x + mm(10.0).get() + mm(3.0).get() / 2;
    let mut vertical = 0;
    let mut horizontal = 0;
    for &(x0, x1, y0, y1) in &regions {
        if x0 < seam_x && x1 > seam_x {
            vertical += 1;
            assert_eq!(y1 - y0, 3_000_000, "a tab is 3 mm wide");
            assert_eq!(x1 - x0, 3_000_000, "the depth is the 3 mm gap");
            assert_eq!(x0 + x1, 2 * seam_x, "a tab is centred on the seam");
        }
        if y0 < seam_y && y1 > seam_y {
            horizontal += 1;
            assert_eq!(x1 - x0, 3_000_000, "a tab is 3 mm wide");
            assert_eq!(y1 - y0, 3_000_000, "the depth is the 3 mm gap");
            assert_eq!(y0 + y1, 2 * seam_y, "a tab is centred on the seam");
        }
    }
    assert_eq!(vertical, 4, "two rows with two tabs on the vertical seam");
    assert_eq!(
        horizontal, 4,
        "two columns with two tabs on the horizontal seam"
    );

    let hole = drawing
        .apertures
        .values()
        .find(|aperture| {
            matches!(
                aperture.shape,
                ApertureShape::Circle { diameter } if diameter == mm(0.5)
            )
        })
        .expect("a 0.5 mm hole aperture");
    assert_eq!(hole.shape, ApertureShape::Circle { diameter: mm(0.5) });
}

#[test]
fn a_board_bridge_row_sits_on_each_board_edge_and_a_rail_bridge_on_one() {
    let (panel, summary) = two_by_two_tabs();
    let drawing = layer(&panel, "Mouse-bite").expect("mouse-bite drawing");
    let regions = tab_regions(&panel);
    let field_x = mm(7.0).get();
    let seam_x = field_x + mm(20.0).get() + mm(3.0).get() / 2;
    let flashes = drawing
        .objects
        .iter()
        .filter(|object| object.kind == ObjectKind::Flash)
        .map(|object| drawing.object_points(object)[0])
        .collect::<Vec<_>>();
    assert_eq!(flashes.len(), summary.mouse_bites);

    // An internal vertical bridge puts one row on each board edge, not in the
    // middle of the channel.
    let (x0, x1, y0, y1) = *regions
        .iter()
        .find(|&&(x0, x1, _, _)| x0 < seam_x && x1 > seam_x)
        .expect("an internal vertical bridge");
    for edge in [x0, x1] {
        let mut line = flashes
            .iter()
            .filter(|point| point.x.get() == edge && point.y.get() > y0 && point.y.get() < y1)
            .map(|point| point.y.get())
            .collect::<Vec<_>>();
        assert_eq!(line.len(), 4, "four holes on a board edge");
        line.sort_unstable();
        for pair in line.windows(2) {
            assert_eq!(pair[1] - pair[0], 750_000, "0.75 mm pitch");
        }
        assert_eq!(line.iter().sum::<i64>() / 4, (y0 + y1) / 2);
    }
    assert!(
        flashes.iter().all(|point| point.x.get() != seam_x),
        "no row in the middle of the channel"
    );

    // A rail bridge is the same body, one row on the board edge only.
    let rail_centre = mm(6.0).get();
    let rail = *regions
        .iter()
        .find(|&&(x0, x1, _, _)| x0 < rail_centre && x1 > rail_centre)
        .expect("a rail bridge");
    assert_eq!(rail.1 - rail.0, 2_000_000, "the depth is the rail channel");
    assert_eq!(
        flashes
            .iter()
            .filter(|point| point.x.get() == rail.1
                && point.y.get() > rail.2
                && point.y.get() < rail.3)
            .count(),
        4,
        "one row on the board edge"
    );

    let drill = layer(&panel, "Mouse-bite_Drill").expect("drill layer");
    assert_eq!(drill.kind(), LayerKind::Drill);
    assert_eq!(
        drill
            .objects
            .iter()
            .filter(|object| object.kind == ObjectKind::Flash)
            .count(),
        summary.mouse_bites
    );
}

#[test]
fn tabs_leave_bridges_in_the_routed_border() {
    let spec = PanelSpec {
        attachment: FrameAttachment::Tabs,
        tab_mm: 2.0,
        tabs_per_edge: 2,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board(), &spec).unwrap();
    // Four border edges, each with four bridges (two per cell) and so five cuts.
    let route = layer(&panel, "Panel_Route").expect("routed border");
    assert_eq!(route.objects.len(), 20);
    assert_eq!(measure_panel(&board(), &spec).unwrap().tabs, summary.tabs);
    assert!(layer(&panel, "V-Cut").is_none());
}

#[test]
fn a_placed_tab_drills_each_row_on_a_board_edge() {
    let spec = placed_spec(3.0, 2.0, 4, 0.0);
    let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
    assert_eq!(summary.tabs, 1);
    assert_eq!(summary.mouse_bites, 8, "two rows of four");
    let drill = layer(&panel, "Mouse-bite_Drill").expect("drill layer");
    assert_eq!(drill.kind(), LayerKind::Drill);
    let mut xs = drill
        .objects
        .iter()
        .map(|object| drill.object_points(object)[0].x.get())
        .collect::<Vec<_>>();
    xs.sort_unstable();
    xs.dedup();
    assert_eq!(
        xs,
        vec![
            mm(98.875).get(),
            mm(99.625).get(),
            mm(100.375).get(),
            mm(101.125).get(),
        ]
    );
    let mut ys = drill
        .objects
        .iter()
        .map(|object| drill.object_points(object)[0].y.get())
        .collect::<Vec<_>>();
    ys.sort_unstable();
    ys.dedup();
    assert_eq!(ys, vec![mm(49.0).get(), mm(51.0).get()]);
}

#[test]
fn a_placed_tab_draws_its_bridge_and_clears_only_the_rows() {
    let spec = placed_spec(3.0, 2.0, 4, 0.0);
    let (panel, _) = panelize(&rectangular_board(), &spec).unwrap();
    let drawing = layer(&panel, "Mouse-bite").expect("drawing layer");
    assert_eq!(drawing.kind(), LayerKind::Other);
    let body = drawing
        .objects
        .iter()
        .find(|object| object.kind == ObjectKind::Region)
        .expect("bridge body");
    let bridge = bounds_of(drawing, body);
    assert_eq!(
        bridge,
        (
            mm(98.5).get(),
            mm(101.5).get(),
            mm(49.0).get(),
            mm(51.0).get()
        )
    );

    let mut copper = 0;
    for layer in panel
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Copper)
    {
        copper += 1;
        let clears = layer
            .objects
            .iter()
            .filter(|object| object.clear)
            .collect::<Vec<_>>();
        assert_eq!(clears.len(), 2, "one strip per row on {}", layer.name);
        for clear in clears {
            let (x0, x1, y0, y1) = bounds_of(layer, clear);
            let (bx0, bx1, by0, by1) = bridge;
            let overlaps_x = x1 > bx0 && x0 < bx1;
            let overlaps_y = y1 > by0 && y0 < by1;
            assert!(
                !(overlaps_x && overlaps_y),
                "a keepout never cuts the bridge: {x0}..{x1} × {y0}..{y1}"
            );
            assert_eq!(x0, mm(98.325).get(), "the 0.3 margin starts at the hole");
            assert_eq!(x1, mm(101.675).get());
        }
        let strips = layer
            .objects
            .iter()
            .filter(|object| object.clear)
            .map(|object| bounds_of(layer, object))
            .collect::<Vec<_>>();
        assert!(
            strips.iter().any(|&(_, _, _, y1)| y1 == mm(49.0).get()),
            "a strip runs out of the low board edge"
        );
        assert!(
            strips.iter().any(|&(_, _, y0, _)| y0 == mm(51.0).get()),
            "a strip runs out of the high board edge"
        );
    }
    assert_eq!(copper, 1, "the source copper layer");
}

#[test]
fn a_placed_tab_turns_ninety_degrees_with_its_rows() {
    let spec = placed_spec(3.0, 2.0, 4, 90.0);
    let (panel, _) = panelize(&rectangular_board(), &spec).unwrap();
    let drill = layer(&panel, "Mouse-bite_Drill").expect("drill layer");
    let mut ys = drill
        .objects
        .iter()
        .map(|object| drill.object_points(object)[0].y.get())
        .collect::<Vec<_>>();
    ys.sort_unstable();
    ys.dedup();
    assert_eq!(
        ys,
        vec![
            mm(48.875).get(),
            mm(49.625).get(),
            mm(50.375).get(),
            mm(51.125).get(),
        ]
    );
    let mut xs = drill
        .objects
        .iter()
        .map(|object| drill.object_points(object)[0].x.get())
        .collect::<Vec<_>>();
    xs.sort_unstable();
    xs.dedup();
    assert_eq!(xs, vec![mm(99.0).get(), mm(101.0).get()]);
}

#[test]
fn a_placed_tab_shortens_its_row_instead_of_drilling_outside_it() {
    let spec = placed_spec(1.0, 2.0, 8, 0.0);
    let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
    assert!(summary.mouse_bites < 8, "the row is cut to the bridge");
    assert_eq!(summary.mouse_bites, 2, "one hole on each of two rows");
    let drill = layer(&panel, "Mouse-bite_Drill").expect("drill layer");
    for object in &drill.objects {
        let x = drill.object_points(object)[0].x.get();
        assert!(
            (x - mm(100.0).get()).abs() <= mm(0.5).get(),
            "a hole stays inside the tab's width: {x}"
        );
    }
}

#[test]
fn a_generated_board_bridge_has_two_edge_rows_and_a_rail_bridge_one() {
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 2.0,
        rail_gap_mm: 2.0,
        rail_mm: 10.0,
        attachment: FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 1,
        tab_holes: 4,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let metrics = measure_panel(&board(), &spec).unwrap();
    let tabs = generated_tabs(&spec, &metrics);
    let board_bridge = tabs
        .iter()
        .find(|generated| generated.key.instance == 0 && generated.key.edge == TabEdge::Right)
        .expect("the bridge from instance 0 to its neighbour")
        .tab;
    assert_eq!(board_bridge.depth_mm, 2.0);
    assert_eq!(board_bridge.width_mm, 3.0);
    assert_eq!(board_bridge.rows, TabRows::Both);
    let holes = tab_hole_centres(&board_bridge);
    assert_eq!(holes.len(), 8);
    // The field starts at 12 mm; the first cell ends at 32 and the gap centre
    // is at 33. The rows sit on x = 32 and x = 34, the two board edges.
    assert!(
        holes
            .iter()
            .all(|point| (point[0] - 32.0).abs() < 1e-9 || (point[0] - 34.0).abs() < 1e-9)
    );
    let mut ys = holes.iter().map(|point| point[1]).collect::<Vec<_>>();
    ys.sort_by(f64::total_cmp);
    assert_eq!(
        ys,
        vec![
            15.875, 15.875, 16.625, 16.625, 17.375, 17.375, 18.125, 18.125
        ]
    );

    let rail_bridge = tabs
        .iter()
        .find(|generated| generated.key.instance == 0 && generated.key.edge == TabEdge::Left)
        .expect("the bridge from instance 0 to the rail")
        .tab;
    assert_eq!(rail_bridge.width_mm, board_bridge.width_mm);
    assert_eq!(rail_bridge.depth_mm, board_bridge.depth_mm);
    assert_eq!(rail_bridge.holes, board_bridge.holes);
    assert_eq!(rail_bridge.rows, TabRows::High);
    let holes = tab_hole_centres(&rail_bridge);
    assert_eq!(holes.len(), 4, "one row on the board edge");
    // The rail channel is 10..12, the board edge is x = 12.
    assert!(holes.iter().all(|point| (point[0] - 12.0).abs() < 1e-9));
}

#[test]
fn every_generated_row_gets_a_clear_strip_that_leaves_the_bridge_whole() {
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 3.0,
        rail_gap_mm: 2.0,
        rail_mm: 5.0,
        attachment: FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 1,
        tab_holes: 4,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let (panel, _) = panelize(&board(), &spec).unwrap();
    let drawing = layer(&panel, "Mouse-bite").expect("drawing");
    let bodies = drawing
        .objects
        .iter()
        .filter(|object| object.kind == ObjectKind::Region)
        .map(|object| bounds_of(drawing, object))
        .collect::<Vec<_>>();
    // Eight rail rows and four board-to-board bridges with two rows each.
    let expected = 8 + 4 * 2;
    let mut copper = 0;
    for layer in panel
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Copper)
    {
        copper += 1;
        let clears = layer
            .objects
            .iter()
            .filter(|object| object.clear)
            .collect::<Vec<_>>();
        assert_eq!(
            clears.len(),
            expected,
            "one strip per row on {}",
            layer.name
        );
        for clear in clears {
            let (x0, x1, y0, y1) = bounds_of(layer, clear);
            for &(bx0, bx1, by0, by1) in &bodies {
                let overlaps_x = x1 > bx0 && x0 < bx1;
                let overlaps_y = y1 > by0 && y0 < by1;
                assert!(
                    !(overlaps_x && overlaps_y),
                    "a strip cuts the bridge: {x0}..{x1} × {y0}..{y1}"
                );
            }
        }
    }
    assert_eq!(copper, 2, "the source copper and the fiducial copper");
}

#[test]
fn suppressing_one_key_removes_exactly_that_bridge_and_restoring_it_brings_it_back() {
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 3.0,
        rail_gap_mm: 2.0,
        rail_mm: 5.0,
        attachment: FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 1,
        tab_holes: 4,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let metrics = measure_panel(&board(), &spec).unwrap();
    let generated = generated_tabs(&spec, &metrics);
    let key = generated[0].key;
    let body = generated[0].tab;
    let (full, full_summary) = panelize(&board(), &spec).unwrap();
    let mut reduced = spec.clone();
    reduced.suppressed_tabs.push(key);
    let (panel, summary) = panelize(&board(), &reduced).unwrap();
    assert_eq!(summary.tabs, full_summary.tabs - 1);
    let holes = tab_hole_centres(&body).len();
    assert_eq!(summary.mouse_bites, full_summary.mouse_bites - holes);

    let regions = |panel: &Board| {
        layer(panel, "Mouse-bite")
            .expect("drawing")
            .objects
            .iter()
            .filter(|object| object.kind == ObjectKind::Region)
            .filter(|object| {
                let (x0, x1, y0, y1) =
                    bounds_of(layer(panel, "Mouse-bite").expect("drawing"), object);
                x0.min(x1) >= (body.at[0] * 1e6) as i64 - 1_500_001
                    && x0.max(x1) <= (body.at[0] * 1e6) as i64 + 1_500_001
                    && y0.min(y1) >= (body.at[1] * 1e6) as i64 - 1_500_001
                    && y0.max(y1) <= (body.at[1] * 1e6) as i64 + 1_500_001
            })
            .count()
    };
    assert_eq!(regions(&full), 1);
    assert_eq!(regions(&panel), 0, "exactly the suppressed bridge is gone");

    let (restored, restored_summary) = panelize(&board(), &spec).unwrap();
    assert_eq!(restored_summary, full_summary);
    assert_eq!(regions(&restored), 1);
}
