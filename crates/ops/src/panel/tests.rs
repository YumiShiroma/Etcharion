use super::*;

fn board() -> Board {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(mm(20.0), mm(10.0)),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

fn layer<'a>(panel: &'a Board, name: &str) -> Option<&'a Layer> {
    panel.layers.iter().find(|layer| layer.name == name)
}

/// A board whose border is a ring, not a rectangle.
fn round_board() -> Board {
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    let points = (0..12)
        .map(|step| {
            let angle = std::f64::consts::TAU * f64::from(step) / 12.0;
            Point::new(
                Nm::new((10.0 * angle.cos() * 1e6) as i64),
                Nm::new((10.0 * angle.sin() * 1e6) as i64),
            )
        })
        .collect::<Vec<_>>();
    border.add_object(ObjectKind::Trace, 0, Nm::new(100_000), &points, &[]);
    let mut board = Board::new();
    board.push(border);
    board
}

/// A board whose border is exactly its box.
fn rectangular_board() -> Board {
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    let points = [
        Point::new(Nm::ZERO, Nm::ZERO),
        Point::new(mm(20.0), Nm::ZERO),
        Point::new(mm(20.0), mm(10.0)),
        Point::new(Nm::ZERO, mm(10.0)),
        Point::new(Nm::ZERO, Nm::ZERO),
    ];
    border.add_object(ObjectKind::Trace, 0, Nm::new(100_000), &points, &[]);
    let mut board = Board::new();
    board.push(border);
    board
}

#[test]
fn the_measurement_agrees_with_the_build() {
    let spec = PanelSpec::default();
    let (_, summary) = panelize(&round_board(), &spec).unwrap();
    let metrics = measure_panel(&round_board(), &spec).unwrap();
    assert_eq!(metrics.instances, summary.instances);
    assert_eq!(metrics.panel_w_nm, summary.width_nm);
    assert_eq!(metrics.panel_h_nm, summary.height_nm);
    assert_eq!(metrics.seams, summary.seams);
    assert_eq!(metrics.tabs, summary.tabs);
    assert_eq!(metrics.fiducials, summary.fiducials);
    assert!(metrics.boxed == (summary.boxed > 0) && metrics.boxed);
}

#[test]
fn measuring_a_built_panel_would_array_the_array() {
    // Why the interface freezes the build's numbers: the panel replaced the
    // source board, so the same spec measures twice the panel.
    let spec = PanelSpec::default();
    let (panel, summary) = panelize(&round_board(), &spec).unwrap();
    let remeasured = measure_panel(&panel, &spec).unwrap();
    assert!(remeasured.panel_w_nm > summary.width_nm);
}

#[test]
fn a_round_board_is_boxed_before_v_cut() {
    let spec = PanelSpec::default();
    let (panel, summary) = panelize(&round_board(), &spec).unwrap();
    assert_eq!(summary.boxed, summary.instances, "every cell is boxed");
    let inner = layer(&panel, "Panel_Inner_Border").expect("the inner border");
    assert_eq!(inner.objects.len(), summary.instances);
    assert_eq!(inner.kind(), LayerKind::Outline);
}

#[test]
fn a_rectangular_board_needs_no_box() {
    let spec = PanelSpec::default();
    let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
    assert_eq!(summary.boxed, 0);
    assert!(layer(&panel, "Panel_Inner_Border").is_none());
}

#[test]
fn a_round_board_with_tabs_is_not_boxed() {
    let spec = PanelSpec {
        attachment: FrameAttachment::Tabs,
        ..PanelSpec::default()
    };
    let (_, summary) = panelize(&round_board(), &spec).unwrap();
    assert_eq!(summary.boxed, 0);
}

#[test]
fn every_instance_adds_objects_to_the_layer_it_came_from() {
    let spec = PanelSpec::default();
    let (panel, _) = panelize(&board(), &spec).unwrap();
    let copper = panel
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Copper && layer.name != "Fiducials")
        .collect::<Vec<_>>();
    assert_eq!(copper.len(), 1, "one source layer, one panel layer");
    assert_eq!(copper[0].name, "F.CU");
    assert_eq!(copper[0].len(), 4, "four instances inside it");
}

#[test]
fn a_two_by_two_array_quadruples_the_geometry() {
    let spec = PanelSpec::default();
    let (panel, summary) = panelize(&board(), &spec).unwrap();

    assert_eq!(summary.instances, 4);
    let copper: usize = panel
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Copper && layer.name != "Fiducials")
        .map(|layer| layer.len())
        .sum();
    assert_eq!(copper, 4);
    assert!(summary.width_nm > 2 * 20_000_000);
}

#[test]
fn a_two_by_two_v_cut_scribes_the_gap_centres_and_the_frame() {
    let (panel, summary) = panelize(&board(), &PanelSpec::default()).unwrap();
    assert_eq!(summary.fiducials, 3);
    // 20 x 10 cells, a 3 gap, a 5 rail: one line per gap and four frame lines.
    assert_eq!(summary.seams, 6);
    let scribe = layer(&panel, "V-Cut").expect("V-cut scribe layer");
    assert_eq!(scribe.kind(), LayerKind::Other);
    assert_eq!(scribe.colors, etcharion_model::LayerColors::PANEL);
    assert_eq!(scribe.objects.len(), 6);
    let mut vertical = Vec::new();
    let mut horizontal = Vec::new();
    for object in &scribe.objects {
        let points = scribe.object_points(object);
        let (a, b) = (points[0], points[1]);
        if a.x == b.x {
            assert_eq!((a.y.get(), b.y.get()), (0, summary.height_nm));
            vertical.push(a.x.get());
        } else {
            assert_eq!(a.y, b.y);
            assert_eq!((a.x.get(), b.x.get()), (0, summary.width_nm));
            horizontal.push(a.y.get());
        }
    }
    vertical.sort_unstable();
    horizontal.sort_unstable();
    // The gap centre and the two field edges, all on the instance grid.
    assert_eq!(vertical, [5_000_000, 26_500_000, 48_000_000]);
    assert_eq!(horizontal, [5_000_000, 16_500_000, 28_000_000]);
    let copper = panel
        .layers
        .iter()
        .position(|layer| layer.kind() == LayerKind::Copper)
        .expect("copper");
    let at = panel
        .layers
        .iter()
        .position(|layer| layer.name == "V-Cut")
        .expect("the scribe");
    assert!(at < copper, "the scribe renders above copper");
}

#[test]
fn fiducials_sit_on_the_rail_not_on_a_board() {
    let spec = PanelSpec::default();
    let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
    let rail = mm(spec.rail_mm).get();
    let marks = layer(&panel, "Fiducials").expect("fiducials");
    let points = marks
        .objects
        .iter()
        .flat_map(|object| marks.object_points(object))
        .collect::<Vec<_>>();
    assert_eq!(points.len(), summary.fiducials);
    for point in points {
        let (x, y) = (point.x.get(), point.y.get());
        let on_v_rail = x <= rail || x >= summary.width_nm - rail;
        let on_h_rail = y <= rail || y >= summary.height_nm - rail;
        assert!(
            on_v_rail && on_h_rail,
            "a fiducial at {x}, {y} must lie in a rail corner"
        );
    }
}

#[test]
fn fiducials_follow_the_inner_edge_and_the_side_setting() {
    let spec = PanelSpec {
        rail_mm: 10.0,
        fiducial_margin_mm: 8.0,
        ..PanelSpec::default()
    };
    let points = fiducial_points(&spec, 63_000_000, 43_000_000);
    assert_eq!(points.len(), 3);
    assert_eq!(
        (points[0].x.get(), points[0].y.get()),
        (8_000_000, 7_500_000),
        "8 mm from the side, 2.5 mm from the field's inner edge"
    );
    assert_eq!(
        (points[1].x.get(), points[1].y.get()),
        (55_000_000, 7_500_000)
    );
    assert_eq!(
        (points[2].x.get(), points[2].y.get()),
        (8_000_000, 35_500_000)
    );
}

#[test]
fn a_fiducial_gets_a_mask_opening() {
    let (panel, summary) = panelize(&rectangular_board(), &PanelSpec::default()).unwrap();
    let copper = layer(&panel, "Fiducials").expect("copper marks");
    let mask = layer(&panel, "Fiducials_Mask").expect("mask openings");
    assert_eq!(mask.len(), summary.fiducials);
    assert_eq!(
        mask.apertures.get(&11).map(|aperture| &aperture.shape),
        Some(&ApertureShape::Circle { diameter: mm(3.0) })
    );
    for (mark, opening) in copper.objects.iter().zip(&mask.objects) {
        assert_eq!(
            copper.object_points(mark)[0],
            mask.object_points(opening)[0]
        );
    }
}

#[test]
fn a_panel_without_a_rail_has_no_fiducials() {
    let spec = PanelSpec {
        rail_mm: 0.0,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
    assert_eq!(summary.fiducials, 0);
    assert!(layer(&panel, "Fiducials").is_none());
    assert_eq!(
        measure_panel(&rectangular_board(), &spec)
            .unwrap()
            .fiducials,
        0
    );
}

#[test]
fn features_can_be_switched_off() {
    let spec = PanelSpec {
        fiducial_mm: 0.0,
        attachment: FrameAttachment::Tabs,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board(), &spec).unwrap();
    assert_eq!(summary.fiducials, 0);
    assert_eq!(summary.seams, 0);
    assert!(layer(&panel, "V-Cut").is_none());
}

#[test]
fn tabs_and_mouse_bites_are_counted() {
    let spec = PanelSpec {
        attachment: FrameAttachment::Tabs,
        tab_mm: 1.0,
        tabs_per_edge: 1,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board(), &spec).unwrap();
    // Eight bridges to the frame and four between the instances, placed once.
    assert_eq!(summary.tabs, 12);
    assert!(
        summary.mouse_bites >= summary.tabs,
        "every tab breaks on a line"
    );
    let route = layer(&panel, "Panel_Route").expect("routed array border");
    assert!(!route.objects.is_empty());
    let drawing = layer(&panel, "Mouse-bite").expect("mouse-bite drawing");
    assert_eq!(drawing.kind(), LayerKind::Other);
    let bites = layer(&panel, "Mouse-bite_Drill").expect("mouse bites");
    assert!(
        bites
            .objects
            .iter()
            .all(|object| object.kind == ObjectKind::Flash)
    );
}

#[test]
fn a_tab_is_perforated_on_its_centre_line() {
    let spec = PanelSpec {
        attachment: FrameAttachment::Tabs,
        tab_mm: 5.0,
        tabs_per_edge: 1,
        tab_holes: 3,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board(), &spec).unwrap();
    // Eight bridges to the frame and four between boards, one row each.
    assert_eq!(summary.tabs, 12);
    assert_eq!(summary.mouse_bites, 12 * 3);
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

#[test]
fn a_two_by_two_mouse_bite_layer_perforates_every_tab_centred_on_its_seam() {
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
    let (panel, summary) = panelize(&board(), &spec).unwrap();
    assert_eq!(summary.tabs, 24, "two per instance edge that has material");
    assert_eq!(summary.mouse_bites, 120, "five holes on every tab");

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

    let mut regions = Vec::new();
    for object in drawing
        .objects
        .iter()
        .filter(|object| object.kind == ObjectKind::Region)
    {
        let points = drawing.object_points(object);
        let (mut x0, mut x1) = (points[0].x.get(), points[0].x.get());
        let (mut y0, mut y1) = (points[0].y.get(), points[0].y.get());
        for point in &points[1..] {
            x0 = x0.min(point.x.get());
            x1 = x1.max(point.x.get());
            y0 = y0.min(point.y.get());
            y1 = y1.max(point.y.get());
        }
        regions.push((x0, x1, y0, y1));
    }
    assert_eq!(regions.len(), 24);

    // The seams of a 20 x 10 cell with a 3 gap and a 5 rail.
    let seam_x = mm(5.0).get() + mm(20.0).get() + mm(3.0).get() / 2;
    let seam_y = mm(5.0).get() + mm(10.0).get() + mm(3.0).get() / 2;
    let mut vertical = 0;
    let mut horizontal = 0;
    for &(x0, x1, y0, y1) in &regions {
        if x0 < seam_x && x1 > seam_x {
            vertical += 1;
            assert_eq!(y1 - y0, 3_000_000, "a tab is tab_mm wide");
            assert_eq!(x0 + x1, 2 * seam_x, "a tab is centred on the seam");
        }
        if y0 < seam_y && y1 > seam_y {
            horizontal += 1;
            assert_eq!(x1 - x0, 3_000_000, "a tab is tab_mm wide");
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
    let flashes = drawing
        .objects
        .iter()
        .filter(|object| object.kind == ObjectKind::Flash)
        .map(|object| drawing.object_points(object)[0])
        .collect::<Vec<_>>();
    assert_eq!(flashes.len(), summary.mouse_bites);

    for &(_, _, y0, y1) in regions
        .iter()
        .filter(|&&(x0, x1, _, _)| x0 < seam_x && x1 > seam_x)
    {
        let mut line = flashes
            .iter()
            .filter(|point| point.x.get() == seam_x && point.y.get() > y0 && point.y.get() < y1)
            .map(|point| point.y.get())
            .collect::<Vec<_>>();
        assert_eq!(line.len(), 5, "five holes on a tab");
        line.sort_unstable();
        for pair in line.windows(2) {
            assert_eq!(pair[1] - pair[0], 500_000, "the row is evenly spaced");
        }
        assert_eq!(line.iter().sum::<i64>() / 5, (y0 + y1) / 2);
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
fn rotation_by_ninety_swaps_the_cell() {
    let spec = PanelSpec {
        columns: 1,
        rows: 1,
        gap_mm: 0.0,
        rail_mm: 0.0,
        fiducial_mm: 0.0,
        attachment: FrameAttachment::Tabs,
        rotation_deg: 90.0,
        ..PanelSpec::default()
    };
    eprintln!(
        "rotation {} quarter {}",
        spec.rotation_deg,
        quarter_turns(spec.rotation_deg).unwrap()
    );
    let (panel, summary) = panelize(&board(), &spec).unwrap();
    eprintln!(
        "panel {} x {}, source bounds {:?}",
        summary.width_nm,
        summary.height_nm,
        board().bounds()
    );
    // The source is 20 x 10 mm; a quarter turn makes it 10 x 20.
    assert_eq!(summary.width_nm, 10_000_000);
    assert_eq!(summary.height_nm, 20_000_000);
    let bounds = panel.bounds().unwrap();
    assert_eq!(bounds.width(), Nm::new(10_000_000));
    assert_eq!(bounds.height(), Nm::new(20_000_000));
}

#[test]
fn a_rotation_off_the_quarter_turn_is_rejected() {
    let spec = PanelSpec {
        rotation_deg: 45.0,
        ..PanelSpec::default()
    };
    assert!(matches!(
        panelize(&board(), &spec),
        Err(PanelError::InvalidRotation)
    ));
}

#[test]
fn vents_land_in_every_rail_that_exists() {
    let spec = PanelSpec {
        vent_mm: 1.0,
        vents_per_rail: 4,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board(), &spec).unwrap();
    assert_eq!(summary.vents, 16, "four per rail, four rails");
    assert!(layer(&panel, "Vents").is_some());

    let sides = PanelSpec {
        rails: RailSides::LeftRight,
        ..spec
    };
    let (_, summary) = panelize(&board(), &sides).unwrap();
    assert_eq!(summary.vents, 8, "four per rail, two side rails");
}

#[test]
fn the_frame_line_goes_through_the_rails_to_the_panel_edge() {
    let (panel, summary) = panelize(&rectangular_board(), &PanelSpec::default()).unwrap();
    let lines = layer(&panel, "V-Cut").expect("V-cut lines");
    let rail = 5_000_000;
    assert!(
        lines.objects.iter().any(|object| {
            let points = lines.object_points(object);
            points[0].x == points[1].x
                && points[0].x.get() == rail
                && points[0].y == Nm::ZERO
                && points[1].y.get() == summary.height_nm
        }),
        "the line at the array edge runs through the top and bottom rails"
    );
}

#[test]
fn rails_can_be_on_two_sides_or_none() {
    let sides = PanelSpec {
        rails: RailSides::LeftRight,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board(), &sides).unwrap();
    // 20 x 10 cells, a 3 gap, a 5 rail on each side only.
    assert_eq!(summary.width_nm, 53_000_000);
    assert_eq!(summary.height_nm, 23_000_000);
    // Every board is still scribed to the field edge.
    assert_eq!(summary.seams, 6);
    assert_eq!(summary.fiducials, 3);
    let marks = layer(&panel, "Fiducials").expect("marks on the side rails");
    for mark in &marks.objects {
        let x = marks.object_points(mark)[0].x.get();
        assert!(
            x <= 2_500_000 || x >= summary.width_nm - 2_500_000,
            "every mark sits on a side rail"
        );
    }

    let none = PanelSpec {
        rails: RailSides::None,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board(), &none).unwrap();
    assert_eq!(summary.width_nm, 43_000_000);
    assert_eq!(summary.height_nm, 23_000_000);
    assert_eq!(summary.seams, 6, "the scribe does not depend on a rail");
    assert_eq!(summary.fiducials, 0);
    assert!(layer(&panel, "Fiducials").is_none());
}

#[test]
fn tabs_follow_the_rails_that_exist() {
    let spec = PanelSpec {
        attachment: FrameAttachment::Tabs,
        rails: RailSides::LeftRight,
        tab_mm: 2.0,
        tabs_per_edge: 1,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board(), &spec).unwrap();
    assert_eq!(summary.tabs, 8, "two side rails and the row boundary");
    assert_eq!(measure_panel(&board(), &spec).unwrap().tabs, summary.tabs);
    let route = layer(&panel, "Panel_Route").expect("routed side borders");
    // A side edge has two tabs, so three cuts; the top and bottom are open.
    assert_eq!(route.objects.len(), 6);
}

#[test]
fn a_bad_instance_gets_a_mark() {
    let spec = PanelSpec {
        bad_instances: vec![1],
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board(), &spec).unwrap();
    assert_eq!(summary.marked, 1);
    let marks = layer(&panel, "BadBoards").expect("mark layer");
    assert_eq!(marks.len(), 2, "a cross has two strokes");
}

#[test]
fn an_empty_board_is_rejected() {
    assert!(matches!(
        panelize(&Board::new(), &PanelSpec::default()),
        Err(PanelError::EmptySource)
    ));
}

#[test]
fn a_narrow_rail_puts_a_fiducial_too_close_to_the_field() {
    let board = board();
    let mut spec = PanelSpec {
        columns: 2,
        rows: 2,
        ..PanelSpec::default()
    };
    spec.rails = RailSides::All;
    spec.rail_mm = 3.0;
    let metrics = measure_panel(&board, &spec).unwrap();
    let warnings = panel_warnings(&spec, &metrics, 15.0);
    assert!(
        warnings
            .iter()
            .any(|warning| matches!(warning, PanelWarning::FiducialClearance { .. })),
        "a 3 mm rail leaves 1.5 mm around the mark: {warnings:?}"
    );
}

#[test]
fn the_default_rail_clears_the_fiducial() {
    let board = board();
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        ..PanelSpec::default()
    };
    let metrics = measure_panel(&board, &spec).unwrap();
    let warnings = panel_warnings(&spec, &metrics, 15.0);
    assert!(
        !warnings
            .iter()
            .any(|warning| matches!(warning, PanelWarning::FiducialClearance { .. })),
        "{warnings:?}"
    );
}

#[test]
fn the_ratio_warning_follows_its_tolerance() {
    let board = board();
    // 1 x 4 of a 20 x 10 board is tall: far from 3:2 either way.
    let spec = PanelSpec {
        columns: 1,
        rows: 4,
        ..PanelSpec::default()
    };
    let metrics = measure_panel(&board, &spec).unwrap();
    let ratio = metrics.panel_w_nm.max(metrics.panel_h_nm) as f64
        / metrics.panel_w_nm.min(metrics.panel_h_nm) as f64;
    let off = (ratio - PANEL_RATIO).abs() / PANEL_RATIO * 100.0;
    let strict = panel_warnings(&spec, &metrics, 0.0);
    assert!(
        strict
            .iter()
            .any(|warning| matches!(warning, PanelWarning::AspectRatio { .. })),
        "{strict:?}"
    );
    let loose = panel_warnings(&spec, &metrics, off + 1.0);
    assert!(
        !loose
            .iter()
            .any(|warning| matches!(warning, PanelWarning::AspectRatio { .. })),
        "{loose:?}"
    );
}

#[test]
fn mixed_scores_the_boards_and_routes_the_frame() {
    let board = board();
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        attachment: FrameAttachment::Mixed,
        tab_mm: 4.0,
        tabs_per_edge: 2,
        gap_mm: 3.0,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&board, &spec).unwrap();
    assert!(summary.seams > 0, "the internal seams are scored");
    assert!(summary.tabs > 0, "the frame is held by tabs");
    assert!(
        layer(&panel, "Panel_Route").is_some(),
        "the border is routed"
    );
    let seams = layer(&panel, "V-Cut").expect("scored seams");
    let rail = mm(spec.rail_mm).get();
    let right = summary.width_nm - rail;
    let bottom = summary.height_nm - rail;
    for object in &seams.objects {
        let points = seams.object_points(object);
        let first = points[0];
        let (x, y) = (first.x.get(), first.y.get());
        let on_border = x == rail || x == right || y == rail || y == bottom;
        assert!(!on_border, "a seam sits on the routed border: ({x}, {y})");
    }
}

#[test]
fn a_single_board_in_a_frame_has_no_seams_to_score() {
    let board = board();
    let spec = PanelSpec {
        columns: 1,
        rows: 1,
        attachment: FrameAttachment::Mixed,
        tab_mm: 4.0,
        tabs_per_edge: 2,
        ..PanelSpec::default()
    };
    let metrics = measure_panel(&board, &spec).unwrap();
    assert_eq!(metrics.seams, 0, "nothing to separate from itself");
    assert!(metrics.tabs > 0);
}

/// A board whose one pad is a rotated rectangle flash on copper and mask.
fn pad_board() -> Board {
    let shape = ApertureShape::Rectangle {
        width: Nm::new(6_000_000),
        height: Nm::new(4_000_000),
        rotation: etcharion_model::Deg::ZERO,
        corner: etcharion_model::CornerStyle::Square,
        mirror: etcharion_model::Mirror::None,
        corner_size: Nm::ZERO,
    };
    let mut board = Board::new();
    for (name, kind, side) in [
        ("F.CU", LayerKind::Copper, LayerSide::Top),
        ("F.MASK", LayerKind::SolderMask, LayerSide::Top),
    ] {
        let mut layer = Layer::new(name, kind, side);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: shape.clone(),
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(2_000_000), Nm::new(1_000_000))],
            &[],
        );
        board.push(layer);
    }
    board
}

#[test]
fn a_rotated_panel_turns_the_apertures_with_the_pads() {
    let board = pad_board();
    let spec = PanelSpec {
        columns: 1,
        rows: 1,
        rotation_deg: 90.0,
        ..PanelSpec::default()
    };
    let (panel, _) = panelize(&board, &spec).unwrap();
    for name in ["F.CU", "F.MASK"] {
        let layer = layer(&panel, name).expect(name);
        let shape = &layer.apertures.get(&10).expect("D10 survived").shape;
        let ApertureShape::Rectangle { rotation, .. } = shape else {
            panic!("{name} lost its rectangle");
        };
        assert!(
            (rotation.get() - 90.0).abs() < 1e-9,
            "{name} kept the old angle: {}",
            rotation.get()
        );
    }
}

#[test]
fn an_unrotated_panel_leaves_the_apertures_alone() {
    let board = pad_board();
    let spec = PanelSpec {
        columns: 1,
        rows: 1,
        ..PanelSpec::default()
    };
    let (panel, _) = panelize(&board, &spec).unwrap();
    let layer = layer(&panel, "F.CU").expect("copper");
    let ApertureShape::Rectangle { rotation, .. } = &layer.apertures.get(&10).unwrap().shape else {
        panic!("lost the rectangle");
    };
    assert!(rotation.get().abs() < 1e-9);
}

/// A panel with one hand-placed tab, for the geometry tests below.
fn placed_spec(width: f64, depth: f64, holes: u32, angle: f64) -> PanelSpec {
    PanelSpec {
        placed_tabs: vec![Tab {
            at: [100.0, 50.0],
            angle_deg: angle,
            depth_mm: depth,
            width_mm: width,
            holes,
            pitch_mm: 0.75,
            hole_mm: 0.5,
            copper_free: true,
        }],
        ..PanelSpec::default()
    }
}

/// Bounding box of one object, as (x0, x1, y0, y1).
fn bounds_of(layer: &Layer, object: &etcharion_model::GraphicObject) -> (i64, i64, i64, i64) {
    let points = layer.object_points(object);
    let mut x0 = points[0].x.get();
    let mut x1 = x0;
    let mut y0 = points[0].y.get();
    let mut y1 = y0;
    for point in &points[1..] {
        x0 = x0.min(point.x.get());
        x1 = x1.max(point.x.get());
        y0 = y0.min(point.y.get());
        y1 = y1.max(point.y.get());
    }
    (x0, x1, y0, y1)
}

/// Everything a layer carries, as one comparable string.
fn signature(panel: &Board) -> Vec<String> {
    panel
        .layers
        .iter()
        .map(|layer| {
            let mut out = format!(
                "{}|{:?}|{:?}|{:?}|{:?}|{}",
                layer.name,
                layer.ty,
                layer.side,
                layer.polarity,
                layer.colors,
                layer.objects.len()
            );
            for object in &layer.objects {
                out.push_str(&format!("{object:?}"));
                for point in layer.object_points(object) {
                    out.push_str(&format!("[{} {}]", point.x.get(), point.y.get()));
                }
            }
            for (code, aperture) in &layer.apertures {
                out.push_str(&format!("{code}={:?}", aperture.shape));
            }
            out
        })
        .collect()
}

#[test]
fn a_placed_tab_drills_four_hits_on_its_centre_line() {
    let spec = placed_spec(2.0, 2.0, 4, 0.0);
    let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
    assert_eq!(summary.tabs, 1);
    assert_eq!(summary.mouse_bites, 4);
    let drill = layer(&panel, "Mouse-bite_Drill").expect("drill layer");
    assert_eq!(drill.kind(), LayerKind::Drill);
    let mut xs = drill
        .objects
        .iter()
        .map(|object| drill.object_points(object)[0].x.get())
        .collect::<Vec<_>>();
    xs.sort_unstable();
    assert_eq!(
        xs,
        vec![
            mm(98.875).get(),
            mm(99.625).get(),
            mm(100.375).get(),
            mm(101.125).get(),
        ]
    );
    for object in &drill.objects {
        assert_eq!(drill.object_points(object)[0].y.get(), mm(50.0).get());
    }
}

#[test]
fn a_placed_tab_draws_its_bridge_and_clears_every_copper_layer() {
    let spec = placed_spec(2.0, 2.0, 4, 0.0);
    let (panel, _) = panelize(&rectangular_board(), &spec).unwrap();
    let drawing = layer(&panel, "Mouse-bite").expect("drawing layer");
    assert_eq!(drawing.kind(), LayerKind::Other);
    let body = drawing
        .objects
        .iter()
        .find(|object| object.kind == ObjectKind::Region)
        .expect("bridge body");
    assert_eq!(
        bounds_of(drawing, body),
        (
            mm(99.0).get(),
            mm(101.0).get(),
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
        assert_eq!(clears.len(), 1, "one keepout on {}", layer.name);
        let (x0, x1, y0, y1) = bounds_of(layer, clears[0]);
        assert_eq!((x1 - x0, y1 - y0), (mm(2.5).get(), mm(2.5).get()));
        assert_eq!((x0 + x1) / 2, mm(100.0).get());
        assert_eq!((y0 + y1) / 2, mm(50.0).get());
    }
    assert_eq!(copper, 1, "the source copper layer");
}

#[test]
fn a_placed_tab_turns_ninety_degrees_with_its_row() {
    let spec = placed_spec(2.0, 2.0, 4, 90.0);
    let (panel, _) = panelize(&rectangular_board(), &spec).unwrap();
    let drill = layer(&panel, "Mouse-bite_Drill").expect("drill layer");
    let mut ys = drill
        .objects
        .iter()
        .map(|object| drill.object_points(object)[0].y.get())
        .collect::<Vec<_>>();
    ys.sort_unstable();
    assert_eq!(
        ys,
        vec![
            mm(48.875).get(),
            mm(49.625).get(),
            mm(50.375).get(),
            mm(51.125).get(),
        ]
    );
    for object in &drill.objects {
        assert_eq!(drill.object_points(object)[0].x.get(), mm(100.0).get());
    }
}

#[test]
fn a_placed_tab_shortens_its_row_instead_of_drilling_outside_it() {
    let spec = placed_spec(1.0, 2.0, 8, 0.0);
    let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
    assert!(summary.mouse_bites < 8, "the row is cut to the bridge");
    assert_eq!(summary.mouse_bites, 3);
    let drill = layer(&panel, "Mouse-bite_Drill").expect("drill layer");
    for object in &drill.objects {
        let x = drill.object_points(object)[0].x.get();
        assert!(
            (x - mm(100.0).get()).abs() <= mm(1.0).get(),
            "a hole stays inside the tab's width: {x}"
        );
    }
}

#[test]
fn a_spec_without_placed_tabs_builds_the_same_layers_as_before() {
    let mut json = serde_json::to_value(PanelSpec::default()).unwrap();
    json.as_object_mut().unwrap().remove("placed_tabs");
    let old: PanelSpec = serde_json::from_value(json).unwrap();
    assert!(old.placed_tabs.is_empty(), "an older spec loads empty");
    let (today, today_summary) = panelize(&rectangular_board(), &PanelSpec::default()).unwrap();
    let (older, older_summary) = panelize(&rectangular_board(), &old).unwrap();
    assert_eq!(today_summary, older_summary);
    assert_eq!(signature(&today), signature(&older));
    assert!(layer(&today, "Mouse-bite").is_none());
}
