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
    // Eight rail bridges and four board-to-board bridges each carry two rows.
    assert_eq!(summary.tabs, 12);
    assert_eq!(summary.mouse_bites, (8 + 4) * 2 * 3);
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

/// Bounds of every bridge contour on the drawing layer.
fn tab_bodies(panel: &Board) -> Vec<(i64, i64, i64, i64)> {
    let drawing = layer(panel, "Mouse-bite").expect("mouse-bite drawing");
    drawing
        .objects
        .iter()
        .filter(|object| object.kind == ObjectKind::Polygon)
        .map(|object| bounds_of(drawing, object))
        .collect()
}

#[test]
fn a_two_by_two_mouse_bite_layer_perforates_every_tab_on_its_board_edges() {
    let (panel, summary) = two_by_two_tabs();
    assert_eq!(summary.tabs, 24, "two per instance edge that has material");
    // Every rail and board bridge carries two rows of the five requested holes;
    // the waist shrinks the pitch, never the count.
    assert_eq!(summary.mouse_bites, (16 + 8) * 2 * 5);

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

    let regions = tab_bodies(&panel);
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
            assert_eq!(y1 - y0, 4_500_000, "five holes make the tab 4.5 mm wide");
            assert_eq!(x1 - x0, 3_000_000, "the depth is the 3 mm gap");
            assert_eq!(x0 + x1, 2 * seam_x, "a tab is centred on the seam");
        }
        if y0 < seam_y && y1 > seam_y {
            horizontal += 1;
            assert_eq!(x1 - x0, 4_500_000, "five holes make the tab 4.5 mm wide");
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
fn a_bridge_row_sits_on_both_channel_edges_for_a_board_and_a_rail() {
    let (panel, summary) = two_by_two_tabs();
    let drawing = layer(&panel, "Mouse-bite").expect("mouse-bite drawing");
    let regions = tab_bodies(&panel);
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
        assert_eq!(line.len(), 5, "five holes on a board edge");
        line.sort_unstable();
        // Five holes keep the 0.75 mm ligament pitch the layout gives them.
        for pair in line.windows(2) {
            assert_eq!(pair[1] - pair[0], 750_000, "the ligament sets the pitch");
        }
        assert_eq!(line.iter().sum::<i64>() / 5, (y0 + y1) / 2);
    }
    assert!(
        flashes.iter().all(|point| point.x.get() != seam_x),
        "no row in the middle of the channel"
    );

    // A rail bridge is the same body with two rows, one on each channel edge:
    // the board edge and the rail edge.
    let rail_centre = mm(6.0).get();
    let rail = *regions
        .iter()
        .find(|&&(x0, x1, _, _)| x0 < rail_centre && x1 > rail_centre)
        .expect("a rail bridge");
    assert_eq!(rail.1 - rail.0, 2_000_000, "the depth is the rail channel");
    for edge in [rail.0, rail.1] {
        let mut line = flashes
            .iter()
            .filter(|point| {
                point.x.get() == edge && point.y.get() > rail.2 && point.y.get() < rail.3
            })
            .map(|point| point.y.get())
            .collect::<Vec<_>>();
        assert_eq!(line.len(), 5, "five holes on each channel edge");
        line.sort_unstable();
        // A rail row uses the same ligament pitch as a board row.
        for pair in line.windows(2) {
            assert_eq!(pair[1] - pair[0], 750_000, "the ligament sets the pitch");
        }
        assert_eq!(line.iter().sum::<i64>() / 5, (rail.2 + rail.3) / 2);
    }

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
    assert_eq!(xs.len(), 4, "the count survives the waist");
    // Four holes keep the 0.75 mm pitch: their outer centres are 2.25 mm apart.
    assert_eq!(xs.last().unwrap() - xs.first().unwrap(), mm(2.25).get());
    assert_eq!((xs[0] + xs[3]) / 2, mm(100.0).get(), "the row is centred");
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
        .find(|object| object.kind == ObjectKind::Polygon)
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
    assert_eq!(copper, 2, "both fiducial copper layers on a bare board");
}

/// Every bridge contour on the drawing layer, as its ring of points.
fn body_rings(panel: &Board) -> Vec<Vec<Point>> {
    let drawing = layer(panel, "Mouse-bite").expect("drawing layer");
    drawing
        .objects
        .iter()
        .filter(|object| object.kind == ObjectKind::Polygon)
        .map(|object| drawing.object_points(object).to_vec())
        .collect()
}

/// Whether the segments `a-b` and `c-d` cross properly.
fn segments_cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let cross = |p: Point, q: Point, r: Point| -> i128 {
        (i128::from(q.x.get()) - i128::from(p.x.get()))
            * (i128::from(r.y.get()) - i128::from(p.y.get()))
            - (i128::from(q.y.get()) - i128::from(p.y.get()))
                * (i128::from(r.x.get()) - i128::from(p.x.get()))
    };
    let (d1, d2) = (cross(a, b, c), cross(a, b, d));
    let (d3, d4) = (cross(c, d, a), cross(c, d, b));
    ((d1 > 0 && d2 < 0) || (d1 < 0 && d2 > 0)) && ((d3 > 0 && d4 < 0) || (d3 < 0 && d4 > 0))
}

#[test]
fn a_bridge_body_is_a_closed_simple_counter_clockwise_contour() {
    let spec = placed_spec(3.0, 2.0, 4, 0.0);
    let (panel, _) = panelize(&rectangular_board(), &spec).unwrap();
    let drawing = layer(&panel, "Mouse-bite").expect("drawing layer");
    assert_eq!(drawing.kind(), LayerKind::Other);
    assert!(
        drawing
            .objects
            .iter()
            .all(|object| object.kind != ObjectKind::Region),
        "the body is a stroked contour, not a filled region"
    );
    let ring = body_rings(&panel)
        .into_iter()
        .next()
        .expect("one bridge contour");
    assert!(ring.len() > 4, "the fillets are sampled");
    assert_ne!(
        ring.first(),
        ring.last(),
        "the model closes the ring without repeating the first point"
    );
    assert!(
        etcharion_geom::signed_area(&ring) > 0,
        "the contour is counter-clockwise"
    );
    let count = ring.len();
    for i in 0..count {
        for j in (i + 1)..count {
            if j == i + 1 || (i == 0 && j + 1 == count) {
                continue;
            }
            assert!(
                !segments_cross(
                    ring[i],
                    ring[(i + 1) % count],
                    ring[j],
                    ring[(j + 1) % count]
                ),
                "the contour crosses itself between {i} and {j}"
            );
        }
    }
}

#[test]
fn the_waist_arcs_lie_on_the_channel_radius_from_the_seam_ends() {
    let spec = placed_spec(3.0, 2.0, 4, 0.0);
    let (panel, _) = panelize(&rectangular_board(), &spec).unwrap();
    let ring = body_rings(&panel)
        .into_iter()
        .next()
        .expect("one bridge contour");
    // The seam ends are the midpoints of the two short sides; the cutter radius
    // is half the 2 mm channel.
    let radius = mm(1.0).get() as f64;
    let seams = [
        (mm(101.5).get(), mm(50.0).get()),
        (mm(98.5).get(), mm(50.0).get()),
    ];
    for point in &ring {
        let nearest = seams
            .iter()
            .map(|&(x, y)| ((point.x.get() - x) as f64).hypot((point.y.get() - y) as f64))
            .fold(f64::INFINITY, f64::min);
        assert!(
            (nearest - radius).abs() < 1.0,
            "a waist point is {nearest} nm from its seam end, not {radius}"
        );
    }
    for &(x, y) in &seams {
        let count = ring
            .iter()
            .filter(|point| {
                (((point.x.get() - x) as f64).hypot((point.y.get() - y) as f64) - radius).abs()
                    < 1.0
            })
            .count();
        let expected = etcharion_model::arc_geometry::sample(
            etcharion_model::Point::ORIGIN,
            etcharion_model::Point::new(
                etcharion_model::Nm::new(radius as i64),
                etcharion_model::Nm::ZERO,
            ),
            etcharion_model::Point::new(
                etcharion_model::Nm::new(-(radius as i64)),
                etcharion_model::Nm::ZERO,
            ),
            false,
        )
        .len();
        assert_eq!(
            count, expected,
            "each bite is sampled with the shared step count"
        );
    }
}

#[test]
fn a_three_by_two_bridge_keeps_its_footprint_and_necks_to_one_millimetre() {
    let spec = placed_spec(3.0, 2.0, 4, 0.0);
    let (panel, _) = panelize(&rectangular_board(), &spec).unwrap();
    let drawing = layer(&panel, "Mouse-bite").expect("drawing layer");
    let object = drawing
        .objects
        .iter()
        .find(|object| object.kind == ObjectKind::Polygon)
        .expect("bridge contour");
    assert_eq!(
        bounds_of(drawing, object),
        (
            mm(98.5).get(),
            mm(101.5).get(),
            mm(49.0).get(),
            mm(51.0).get()
        ),
        "the body keeps the full 3.0 × 2.0 footprint"
    );
    let ring = body_rings(&panel)
        .into_iter()
        .next()
        .expect("one bridge contour");
    let at = |x: f64, y: f64| {
        // The shared sampler rounds to the nanometre, so a corner or the middle
        // of the waist is where the file says within a micrometre.
        ring.iter().any(|point| {
            (point.x.get() - mm(x).get()).abs() <= 1_000
                && (point.y.get() - mm(y).get()).abs() <= 1_000
        })
    };
    assert!(at(101.5, 49.0) && at(98.5, 51.0), "the corners survive");
    // width - depth = 1.0 mm at the middle of the moat.
    assert!(at(100.5, 50.0) && at(99.5, 50.0), "the neck is 1 mm wide");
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
    assert_eq!(ys.len(), 4, "the count survives the waist");
    assert_eq!(ys.last().unwrap() - ys.first().unwrap(), mm(2.25).get());
    assert_eq!((ys[0] + ys[3]) / 2, mm(50.0).get(), "the row is centred");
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
fn a_narrow_tab_keeps_every_hole_inside_its_waist() {
    let spec = placed_spec(1.0, 2.0, 8, 0.0);
    let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
    assert_eq!(summary.mouse_bites, 16, "eight holes on each of two rows");
    let drill = layer(&panel, "Mouse-bite_Drill").expect("drill layer");
    // 1.0 - 2.0 is negative, so the waist falls back to 20 % of the width.
    let half = mm(0.1).get();
    for object in &drill.objects {
        let x = drill.object_points(object)[0].x.get();
        assert!(
            (x - mm(100.0).get()).abs() <= half + 1,
            "a hole stays inside the 0.2 mm waist: {x}"
        );
    }
}

#[test]
fn a_generated_rail_bridge_matches_a_board_bridge_in_every_hole_and_row() {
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
    assert_eq!(board_bridge.width_mm, 3.75, "4 × 0.5 + 3 × 0.25 + 2 × 0.5");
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
    ys.dedup();
    assert_eq!(ys.len(), 4, "one row of four distinct offsets");
    assert!((ys[0] - 15.875).abs() < 1e-6 && (ys[3] - 18.125).abs() < 1e-6);
    assert_eq!(
        ys.iter().sum::<f64>() / 4.0,
        17.0,
        "the row is centred on the tab"
    );

    let rail_bridge = tabs
        .iter()
        .find(|generated| generated.key.instance == 0 && generated.key.edge == TabEdge::Left)
        .expect("the bridge from instance 0 to the rail")
        .tab;
    assert_eq!(rail_bridge.width_mm, board_bridge.width_mm);
    assert_eq!(rail_bridge.depth_mm, board_bridge.depth_mm);
    assert_eq!(rail_bridge.holes, board_bridge.holes);
    assert_eq!(rail_bridge.pitch_mm, board_bridge.pitch_mm);
    assert_eq!(rail_bridge.hole_mm, board_bridge.hole_mm);
    assert_eq!(rail_bridge.rows, board_bridge.rows);
    let rail_holes = tab_hole_centres(&rail_bridge);
    assert_eq!(rail_holes.len(), 8, "two rows of four");
    // The rail channel is 10..12, so the rows sit on x = 10 and x = 12: the
    // rail edge and the board edge, mirrored about the seam centre x = 11.
    assert!(
        rail_holes
            .iter()
            .all(|point| (point[0] - 10.0).abs() < 1e-9 || (point[0] - 12.0).abs() < 1e-9)
    );
    let mut rail_ys = rail_holes.iter().map(|point| point[1]).collect::<Vec<_>>();
    rail_ys.sort_by(f64::total_cmp);
    rail_ys.dedup();
    assert_eq!(rail_ys, ys, "the same rows along the seam");
    for (board, rail) in holes.iter().zip(&rail_holes) {
        assert!((board[0] - board_bridge.at[0] - (rail[0] - rail_bridge.at[0])).abs() < 1e-9);
        assert!((board[1] - board_bridge.at[1] - (rail[1] - rail_bridge.at[1])).abs() < 1e-9);
    }
}

#[test]
fn a_rail_bridge_and_a_board_bridge_get_the_same_keepout_count() {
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
    let (panel, _) = panelize(&board(), &spec).unwrap();
    let regions = tab_bodies(&panel);
    let bridge_at = |centre: i64| {
        *regions
            .iter()
            .find(|&&(x0, x1, _, _)| x0 < centre && x1 > centre)
            .expect("a bridge on the seam")
    };
    let rail = bridge_at(mm(11.0).get());
    let board_bridge = bridge_at(mm(33.0).get());
    let mut copper = 0;
    for layer in panel
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Copper)
    {
        copper += 1;
        let strips = layer
            .objects
            .iter()
            .filter(|object| object.clear)
            .map(|object| bounds_of(layer, object))
            .collect::<Vec<_>>();
        let touching = |&(bx0, bx1, by0, by1): &(i64, i64, i64, i64)| {
            strips
                .iter()
                .filter(|&&(x0, x1, y0, y1)| y1 > by0 && y0 < by1 && (x1 == bx0 || x0 == bx1))
                .count()
        };
        assert_eq!(touching(&rail), 2, "two rows on {}", layer.name);
        assert_eq!(touching(&board_bridge), 2, "two rows on {}", layer.name);
        assert_eq!(touching(&rail), touching(&board_bridge));
    }
    assert_eq!(copper, 3, "the source copper and both fiducial layers");
}

/// The drawing and drill objects, as one comparable list.
fn bridge_geometry(panel: &Board) -> Vec<String> {
    let mut out = Vec::new();
    for name in ["Mouse-bite", "Mouse-bite_Drill"] {
        let layer = layer(panel, name).expect(name);
        for object in &layer.objects {
            out.push(format!(
                "{name}:{:?}:{:?}",
                object.kind,
                layer.object_points(object)
            ));
        }
    }
    out
}

#[test]
fn a_rail_without_copper_changes_no_tab_geometry() {
    let bare = PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 2.0,
        rail_gap_mm: 2.0,
        rail_mm: 10.0,
        fiducial_mm: 0.0,
        attachment: FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 1,
        tab_holes: 4,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let with_copper = PanelSpec {
        fiducial_mm: 1.0,
        ..bare.clone()
    };
    let (bare_panel, _) = panelize(&board(), &bare).unwrap();
    let (copper_panel, _) = panelize(&board(), &with_copper).unwrap();
    assert!(
        layer(&bare_panel, "Fiducials").is_none(),
        "the bare rail carries no copper"
    );
    assert!(layer(&copper_panel, "Fiducials").is_some());
    assert_eq!(
        bridge_geometry(&bare_panel),
        bridge_geometry(&copper_panel),
        "the bridge body and its holes do not depend on rail copper"
    );
}

#[test]
fn a_rail_bridge_spans_the_whole_four_point_two_millimetre_moat() {
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 2.0,
        rail_gap_mm: 4.2,
        rail_mm: 5.0,
        fiducial_mm: 0.0,
        attachment: FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 1,
        tab_holes: 4,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let (panel, _) = panelize(&board(), &spec).unwrap();
    let rails = layer(&panel, "Panel_Rails").expect("the rail outline layer");
    let left = rails
        .objects
        .iter()
        .map(|object| bounds_of(rails, object))
        .find(|&(x0, x1, _, _)| x0 == 0 && x1 == mm(5.0).get())
        .expect("the left rail rectangle");
    assert_eq!(left.1, mm(5.0).get(), "the rail outline's inner edge");
    // The board field starts past the 5 mm rail and the 4.2 mm moat.
    let board_edge = mm(9.2).get();
    let bridge = *tab_bodies(&panel)
        .iter()
        .find(|&&(x0, x1, _, _)| x0 < mm(7.1).get() && x1 > mm(7.1).get())
        .expect("a bridge on the left moat");
    assert_eq!(bridge.0, left.1, "the far edge lands on the rail outline");
    assert_eq!(
        bridge.1, board_edge,
        "the near edge lands on the board outline"
    );
    assert_eq!(
        bridge.1 - bridge.0,
        mm(4.2).get(),
        "the depth is the whole moat"
    );
    let metrics = measure_panel(&board(), &spec).unwrap();
    let depth = generated_tabs(&spec, &metrics)
        .iter()
        .find(|generated| generated.key.edge == TabEdge::Left)
        .map(|generated| generated.tab.depth_mm)
        .expect("a left rail bridge");
    assert_eq!(depth, 4.2);
}

#[test]
fn a_panel_without_copper_clears_nothing_and_keeps_the_bridges() {
    fn clad() -> Board {
        let mut board = rectangular_board();
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(mm(20.0), mm(10.0)),
            ],
            &[],
        );
        board.push(layer);
        board
    }
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 2.0,
        rail_gap_mm: 2.0,
        rail_mm: 5.0,
        fiducial_mm: 0.0,
        attachment: FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 1,
        tab_holes: 4,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let (bare, _) = panelize(&rectangular_board(), &spec).unwrap();
    let (copper, _) = panelize(&clad(), &spec).unwrap();
    assert!(
        bare.layers
            .iter()
            .all(|layer| layer.kind() != LayerKind::Copper),
        "the bare panel has no copper at all"
    );
    assert!(
        bare.layers
            .iter()
            .flat_map(|layer| &layer.objects)
            .all(|object| !object.clear),
        "there is nothing to clear without copper"
    );
    assert_eq!(
        bridge_geometry(&bare),
        bridge_geometry(&copper),
        "the missing copper changes no bridge coordinate"
    );
    assert!(
        copper
            .layers
            .iter()
            .filter(
                |layer| layer.kind() == LayerKind::Copper && !layer.name.starts_with("Fiducials")
            )
            .flat_map(|layer| &layer.objects)
            .any(|object| object.clear),
        "the copper is cleared around the rows"
    );
}

#[test]
fn the_holes_field_sets_the_generated_row_for_three_through_six() {
    for holes in 3..=6 {
        let spec = PanelSpec {
            columns: 2,
            rows: 2,
            gap_mm: 2.0,
            rail_gap_mm: 2.0,
            rail_mm: 5.0,
            attachment: FrameAttachment::Tabs,
            tab_mm: 3.0,
            tabs_per_edge: 1,
            tab_holes: holes,
            mouse_bite_mm: 0.5,
            ..PanelSpec::default()
        };
        let (panel, summary) = panelize(&board(), &spec).unwrap();
        let metrics = measure_panel(&board(), &spec).unwrap();
        let tab = generated_tabs(&spec, &metrics)
            .into_iter()
            .find(|generated| generated.key.instance == 0 && generated.key.edge == TabEdge::Right)
            .expect("the bridge to the right neighbour")
            .tab;
        assert_eq!(tab.holes, holes, "the field is the count");
        let centres = tab_hole_centres(&tab);
        assert_eq!(centres.len(), usize::try_from(holes * 2).unwrap());
        let row = centres.iter().filter(|point| point[0] < tab.at[0]);
        assert_eq!(
            row.count(),
            usize::try_from(holes).unwrap(),
            "five requested means five drilled on a row"
        );
        // A 3 mm tab across a 2 mm gap leaves a 1 mm waist.
        assert!(
            centres
                .iter()
                .all(|point| (point[1] - tab.at[1]).abs() <= mm(0.5).get() as f64 + 1e-9),
            "the row stays inside the waist"
        );
        assert_eq!(
            summary.mouse_bites,
            summary.tabs * 2 * usize::try_from(holes).unwrap()
        );
        assert!(layer(&panel, "Mouse-bite_Drill").is_some());
    }
}

#[test]
fn a_manual_tab_dropped_on_a_rail_seam_gets_two_rows() {
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 2.0,
        rail_gap_mm: 2.0,
        rail_mm: 10.0,
        attachment: FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 1,
        ..PanelSpec::default()
    };
    let metrics = measure_panel(&board(), &spec).unwrap();
    let channels = channels(&spec, &metrics);
    let rail = channels
        .iter()
        .find(|channel| channel.axis == ChannelAxis::Vertical && channel.at < 15.0)
        .copied()
        .expect("the left rail channel");
    assert!(
        rail.board_low != rail.board_high,
        "a rail channel has a board on one side"
    );
    let click = [rail.at + 1.0, 17.0];
    let tab = snap_tab(&Tab::default_at(click), click, &channels).expect("the drop snaps");
    assert_eq!(tab.at[0], rail.at, "the drop lands on the rail seam");
    assert_eq!(tab.depth_mm, rail.depth_mm, "the depth is the rail moat");
    assert_eq!(tab.rows, TabRows::Both, "a rail seam perforates both edges");
    let holes = tab_hole_centres(&tab);
    assert_eq!(holes.len(), 6, "two rows of three");
    let low = rail.at - rail.depth_mm / 2.0;
    let high = rail.at + rail.depth_mm / 2.0;
    assert!(
        holes
            .iter()
            .all(|point| { (point[0] - low).abs() < 1e-9 || (point[0] - high).abs() < 1e-9 })
    );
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
        .filter(|object| object.kind == ObjectKind::Polygon)
        .map(|object| bounds_of(drawing, object))
        .collect::<Vec<_>>();
    // Twelve bridges, each with two rows: eight to the rails and four between
    // the instances.
    let expected = (8 + 4) * 2;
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
    assert_eq!(copper, 3, "the source copper and both fiducial layers");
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

    let reach = (body.width_mm * 1e6 / 2.0) as i64 + 1;
    let regions = |panel: &Board| {
        layer(panel, "Mouse-bite")
            .expect("drawing")
            .objects
            .iter()
            .filter(|object| object.kind == ObjectKind::Polygon)
            .filter(|object| {
                let (x0, x1, y0, y1) =
                    bounds_of(layer(panel, "Mouse-bite").expect("drawing"), object);
                x0.min(x1) >= (body.at[0] * 1e6) as i64 - reach
                    && x0.max(x1) <= (body.at[0] * 1e6) as i64 + reach
                    && y0.min(y1) >= (body.at[1] * 1e6) as i64 - reach
                    && y0.max(y1) <= (body.at[1] * 1e6) as i64 + reach
            })
            .count()
    };
    assert_eq!(regions(&full), 1);
    assert_eq!(regions(&panel), 0, "exactly the suppressed bridge is gone");

    let (restored, restored_summary) = panelize(&board(), &spec).unwrap();
    assert_eq!(restored_summary, full_summary);
    assert_eq!(regions(&restored), 1);
}
