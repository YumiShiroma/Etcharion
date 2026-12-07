use super::*;

mod bridge;
mod edges;
mod rails;
mod tabs;
mod width;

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

/// A 20 x 10 board with a rectangular notch cut into its top edge.
fn notched_board() -> Board {
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    let points = [
        Point::new(Nm::ZERO, Nm::ZERO),
        Point::new(mm(20.0), Nm::ZERO),
        Point::new(mm(20.0), mm(10.0)),
        Point::new(mm(12.0), mm(10.0)),
        Point::new(mm(12.0), mm(7.0)),
        Point::new(mm(8.0), mm(7.0)),
        Point::new(mm(8.0), mm(10.0)),
        Point::new(Nm::ZERO, mm(10.0)),
        Point::new(Nm::ZERO, Nm::ZERO),
    ];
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
fn a_panel_grid_above_the_cell_limit_is_refused() {
    // The audit's manifest: 65 536 × 65 536 is 4 294 967 296 cells, which used
    // to allocate one box per cell and never finish.
    let spec = PanelSpec {
        columns: 65_536,
        rows: 65_536,
        ..PanelSpec::default()
    };
    let error = panelize(&board(), &spec).expect_err("refused");
    assert_eq!(
        error,
        PanelError::TooManyCells {
            cells: 4_294_967_296,
            max: MAX_PANEL_CELLS,
        }
    );
    assert!(error.to_string().contains("4294967296"), "{error}");
    assert!(error.to_string().contains("100000"), "{error}");
}

#[test]
fn a_panel_grid_at_the_cell_limit_is_measured() {
    let spec = PanelSpec {
        columns: 100,
        rows: 1_000,
        ..PanelSpec::default()
    };
    assert_eq!(
        u64::from(spec.columns) * u64::from(spec.rows),
        MAX_PANEL_CELLS
    );
    let geometry = measure(&board(), &spec).expect("at the cap");
    assert!(geometry.panel_w > 0 && geometry.panel_h > 0);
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
    assert_eq!(metrics.fiducial_pads, summary.fiducial_pads);
    assert!(metrics.boxed == (summary.boxed > 0) && metrics.boxed);
}

#[test]
fn a_panel_inherits_the_source_datum_and_stackup() {
    let mut source = rectangular_board();
    source.origins.set(
        etcharion_model::OriginKind::Space,
        Some(Point::new(mm(1.0), mm(2.0))),
    );
    source.origins.set(
        etcharion_model::OriginKind::Stencil,
        Some(Point::new(mm(3.0), mm(4.0))),
    );
    let mut stackup = etcharion_model::Stackup::default();
    stackup
        .layers
        .push(etcharion_model::StackupLayer::copper("top", 0, 70_000));
    stackup
        .layers
        .push(etcharion_model::StackupLayer::dielectric(
            "core", 1_600_000, "FR-4",
        ));
    source.stackup = stackup.clone();

    let (panel, _) = panelize(&source, &PanelSpec::default()).expect("panel");

    assert_eq!(
        panel.origins.stencil(),
        source.origins.stencil(),
        "the panel's stencil datum is not the source's"
    );
    assert_eq!(panel.origins.space(), source.origins.space());
    assert_eq!(panel.stackup, stackup, "the panel lost the stackup");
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
fn a_v_cut_seam_does_not_cross_a_top_edge_notch() {
    let spec = PanelSpec {
        gap_mm: 0.0,
        ..PanelSpec::default()
    };
    let (panel, _) = panelize(&notched_board(), &spec).unwrap();
    let scribe = layer(&panel, "V-Cut").expect("the scribe layer");
    // The row seam sits at y = 5 rail + 10 cell; the notches of the bottom row
    // open onto it at 13..17 and 33..37 mm.
    let seam = mm(15.0).get();
    let mut kept = 0;
    for object in &scribe.objects {
        let points = scribe.object_points(object);
        let [a, b] = [points[0], points[1]];
        if a.y.get().abs_diff(seam) > 1_000 || b.y.get().abs_diff(seam) > 1_000 {
            continue;
        }
        kept += 1;
        let (low, high) = (a.x.get().min(b.x.get()), a.x.get().max(b.x.get()));
        for (from, to) in [
            (mm(13.0).get(), mm(17.0).get()),
            (mm(33.0).get(), mm(37.0).get()),
        ] {
            assert!(
                high <= from || low >= to,
                "a seam {low}..{high} crosses the notch {from}..{to}"
            );
        }
    }
    assert!(kept > 0, "the seam outside the notches is still scored");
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
        .filter(|layer| layer.kind() == LayerKind::Copper && !layer.name.starts_with("Fiducials"))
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
        .filter(|layer| layer.kind() == LayerKind::Copper && !layer.name.starts_with("Fiducials"))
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
fn both_sides_carry_a_pad_and_a_mask_opening_at_every_fiducial() {
    let spec = PanelSpec::default();
    let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
    assert_eq!(summary.fiducials, 3, "the count stays positions");
    assert_eq!(summary.fiducial_pads, 6, "one pad per position and side");
    let top = layer(&panel, "Fiducials").expect("top pads");
    let bottom = layer(&panel, "Fiducials_Bottom").expect("bottom pads");
    assert_eq!((top.kind(), top.side), (LayerKind::Copper, LayerSide::Top));
    assert_eq!(
        (bottom.kind(), bottom.side),
        (LayerKind::Copper, LayerSide::Bottom)
    );
    assert_eq!(top.objects.len(), summary.fiducials);
    assert_eq!(bottom.objects.len(), summary.fiducials);
    for (pad, mirror) in top.objects.iter().zip(&bottom.objects) {
        assert_eq!(top.object_points(pad), bottom.object_points(mirror));
        assert_eq!(pad.kind, ObjectKind::Flash);
    }
    for (name, side) in [
        ("Fiducials_Mask", LayerSide::Top),
        ("Fiducials_Mask_Bottom", LayerSide::Bottom),
    ] {
        let mask = layer(&panel, name).expect("an opening for each side");
        assert_eq!((mask.kind(), mask.side), (LayerKind::SolderMask, side));
        assert_eq!(mask.objects.len(), summary.fiducials);
        let pads = if side == LayerSide::Top { top } else { bottom };
        for (opening, pad) in mask.objects.iter().zip(&pads.objects) {
            assert_eq!(mask.object_points(opening), pads.object_points(pad));
        }
    }
}

#[test]
fn inner_copper_carries_no_fiducial_pad() {
    let mut board = Board::new();
    for (name, side) in [
        ("F.CU", LayerSide::Top),
        ("In1.CU", LayerSide::Inner),
        ("B.CU", LayerSide::Bottom),
    ] {
        let mut layer = Layer::new(name, LayerKind::Copper, side);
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
    }
    let (panel, summary) = panelize(&board, &PanelSpec::default()).unwrap();
    assert_eq!(summary.fiducial_pads, 6);
    for name in ["F.CU", "In1.CU", "B.CU"] {
        let copper = layer(&panel, name).expect(name);
        assert!(
            copper
                .objects
                .iter()
                .all(|object| object.kind != ObjectKind::Flash),
            "{name} carries no fiducial"
        );
    }
    assert_eq!(layer(&panel, "Fiducials").map(Layer::len), Some(3));
    assert_eq!(layer(&panel, "Fiducials_Bottom").map(Layer::len), Some(3));
}

#[test]
fn the_top_only_choice_leaves_the_bottom_bare() {
    let spec = PanelSpec {
        fiducials: FiducialSides::Top,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
    assert_eq!(summary.fiducials, 3);
    assert_eq!(summary.fiducial_pads, 3);
    assert!(layer(&panel, "Fiducials").is_some());
    assert!(layer(&panel, "Fiducials_Mask").is_some());
    assert!(layer(&panel, "Fiducials_Bottom").is_none());
    assert!(layer(&panel, "Fiducials_Mask_Bottom").is_none());
    assert_eq!(
        measure_panel(&rectangular_board(), &spec)
            .unwrap()
            .fiducial_pads,
        3
    );
}

#[test]
fn the_bottom_only_choice_leaves_the_top_bare() {
    let spec = PanelSpec {
        fiducials: FiducialSides::Bottom,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
    assert_eq!(summary.fiducials, 3);
    assert_eq!(summary.fiducial_pads, 3);
    assert!(layer(&panel, "Fiducials").is_none());
    assert!(layer(&panel, "Fiducials_Mask").is_none());
    assert_eq!(
        layer(&panel, "Fiducials_Bottom").map(Layer::len),
        Some(summary.fiducials)
    );
    assert!(layer(&panel, "Fiducials_Mask_Bottom").is_some());
}

#[test]
fn a_spec_without_a_fiducial_side_field_is_both() {
    let mut json = serde_json::to_value(PanelSpec::default()).unwrap();
    json.as_object_mut().unwrap().remove("fiducials");
    let old: PanelSpec = serde_json::from_value(json).unwrap();
    assert_eq!(old.fiducials, FiducialSides::Both);
    let (today, today_summary) = panelize(&rectangular_board(), &PanelSpec::default()).unwrap();
    let (older, older_summary) = panelize(&rectangular_board(), &old).unwrap();
    assert_eq!(today_summary, older_summary);
    assert_eq!(signature(&today), signature(&older));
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
            rows: TabRows::Both,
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

#[test]
fn a_tab_length_round_trips_through_json_with_its_fraction() {
    // The tab is a length, not a count: 2.5 mm is a width the router can cut,
    // and the saved array must not come back as 2 mm.
    let spec = PanelSpec {
        attachment: FrameAttachment::Tabs,
        tab_mm: 2.5,
        tabs_per_edge: 2,
        ..PanelSpec::default()
    };
    let text = serde_json::to_string(&spec).unwrap();
    assert!(text.contains("\"tab_mm\":2.5"), "{text}");
    let read: PanelSpec = serde_json::from_str(&text).unwrap();
    assert_eq!(read.tab_mm, 2.5, "the tab width lost its fraction");
    assert_eq!(read, spec);
}
