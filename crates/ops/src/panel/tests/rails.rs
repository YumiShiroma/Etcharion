//! The rail rectangles that hold the array, and the moat they leave.

use super::*;

/// Two 20 × 10 boards, a 2 mm gap, a 5 mm rail and a 2 mm routed moat.
fn rail_spec(rails: RailSides, attachment: FrameAttachment) -> PanelSpec {
    PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 2.0,
        rail_gap_mm: 2.0,
        rail_mm: 5.0,
        rails,
        fiducial_mm: 0.0,
        attachment,
        tab_mm: 3.0,
        tabs_per_edge: 1,
        tab_holes: 5,
        mouse_bite_mm: 0.5,
        ..PanelSpec::default()
    }
}

/// Bounds of every object on `Panel_Rails`, as `(x0, x1, y0, y1)`.
fn rail_rects(panel: &Board) -> Vec<(i64, i64, i64, i64)> {
    let rails = layer(panel, "Panel_Rails").expect("the rail outline layer");
    rails
        .objects
        .iter()
        .map(|object| bounds_of(rails, object))
        .collect()
}

/// The placed instances' bounds, read from the outline they carry.
fn instance_bounds(panel: &Board) -> (i64, i64, i64, i64) {
    let edge = layer(panel, "Edge").expect("the board outline");
    let bounds = edge.bounds().expect("placed outlines");
    (
        bounds.min().x.get(),
        bounds.max().x.get(),
        bounds.min().y.get(),
        bounds.max().y.get(),
    )
}

#[test]
fn a_rail_rectangle_starts_past_the_moat_and_is_rail_mm_deep() {
    let spec = rail_spec(RailSides::TopBottom, FrameAttachment::Tabs);
    let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
    assert_eq!(
        summary.height_nm,
        mm(36.0).get(),
        "2 × 10, a gap and two rails"
    );
    let (_, _, board_lo, board_hi) = instance_bounds(&panel);
    let moat = mm(2.0).get();
    let rail = mm(5.0).get();
    let mut rects = rail_rects(&panel);
    rects.sort_unstable();
    assert_eq!(rects.len(), 2, "one rectangle for each rail side");
    // Bottom: the outer edge is the panel border, the inner edge the moat's
    // far side, one rail deep.
    assert_eq!(rects[0].2, board_lo - moat - rail);
    assert_eq!(rects[0].3, board_lo - moat);
    // Top: the same, mirrored.
    assert_eq!(rects[1].2, board_hi + moat);
    assert_eq!(rects[1].3, board_hi + moat + rail);
    for rect in &rects {
        assert_eq!(
            (rect.0, rect.1),
            (0, mm(42.0).get()),
            "the rail spans the panel"
        );
        for edge in [rect.2, rect.3] {
            assert_ne!(edge, board_lo, "a rail edge lies on the board edge");
            assert_ne!(edge, board_hi, "a rail edge lies on the board edge");
        }
    }
}

#[test]
fn each_rail_side_draws_exactly_one_closed_rectangle() {
    for (rails, expected) in [
        (RailSides::TopBottom, 2),
        (RailSides::LeftRight, 2),
        (RailSides::All, 4),
        (RailSides::None, 0),
    ] {
        let spec = rail_spec(rails, FrameAttachment::Tabs);
        let (panel, _) = panelize(&rectangular_board(), &spec).unwrap();
        if expected == 0 {
            assert!(layer(&panel, "Panel_Rails").is_none());
            continue;
        }
        let outline = layer(&panel, "Panel_Rails").expect("the rail outline layer");
        assert_eq!(outline.objects.len(), expected, "{rails:?}");
        for object in &outline.objects {
            let points = outline.object_points(object);
            assert_eq!(points.len(), 5, "a rail is a closed rectangle");
            assert_eq!(points[0], points[4]);
        }
    }
    let spec = PanelSpec {
        rail_mm: 0.0,
        ..rail_spec(RailSides::TopBottom, FrameAttachment::Tabs)
    };
    let (panel, _) = panelize(&rectangular_board(), &spec).unwrap();
    assert!(
        layer(&panel, "Panel_Rails").is_none(),
        "a zero-width rail draws nothing"
    );
}

#[test]
fn nothing_but_tabs_lies_inside_the_moat() {
    let spec = rail_spec(RailSides::TopBottom, FrameAttachment::Tabs);
    let (panel, _) = panelize(&rectangular_board(), &spec).unwrap();
    let (_, _, board_lo, board_hi) = instance_bounds(&panel);
    let moat = mm(2.0).get();
    let bands = [(board_lo - moat, board_lo), (board_hi, board_hi + moat)];
    for layer in &panel.layers {
        if layer.name.starts_with("Mouse-bite") {
            continue;
        }
        for object in &layer.objects {
            if !matches!(object.kind, ObjectKind::Trace | ObjectKind::Polygon) {
                continue;
            }
            for point in layer.object_points(object) {
                for (from, to) in bands {
                    assert!(
                        point.y.get() <= from || point.y.get() >= to,
                        "{} puts a point at y {} inside the moat",
                        layer.name,
                        Nm::new(point.y.get()).to_mm()
                    );
                }
            }
        }
    }
}

#[test]
fn a_rail_tabs_far_row_sits_on_the_rectangle_inner_edge() {
    let spec = rail_spec(RailSides::TopBottom, FrameAttachment::Tabs);
    let (panel, _) = panelize(&rectangular_board(), &spec).unwrap();
    let (_, _, board_lo, board_hi) = instance_bounds(&panel);
    let drill = layer(&panel, "Mouse-bite_Drill").expect("the perforation");
    let row = |y: i64| {
        drill
            .objects
            .iter()
            .filter(|object| object.kind == ObjectKind::Flash)
            .filter(|object| drill.object_points(object)[0].y.get() == y)
            .count()
    };
    let rects = rail_rects(&panel);
    let bottom_inner = rects
        .iter()
        .find(|rect| rect.2 == 0)
        .expect("the bottom rail")
        .3;
    let top_inner = rects
        .iter()
        .find(|rect| rect.3 == mm(36.0).get())
        .expect("the top rail")
        .2;
    assert_eq!(bottom_inner, board_lo - mm(2.0).get());
    assert_eq!(top_inner, board_hi + mm(2.0).get());
    for edge in [bottom_inner, top_inner, board_lo, board_hi] {
        assert!(row(edge) >= 5, "no hole row on the outline at {edge}");
    }
}

#[test]
fn a_border_is_scored_only_for_a_v_cut_frame() {
    for (attachment, expected) in [
        (FrameAttachment::Mixed, 0),
        (FrameAttachment::Tabs, 0),
        (FrameAttachment::VCut, 4),
    ] {
        let spec = rail_spec(RailSides::All, attachment);
        let (panel, summary) = panelize(&round_board(), &spec).unwrap();
        let drawn = layer(&panel, "Panel_Inner_Border").map_or(0, |inner| inner.objects.len());
        assert_eq!(drawn, expected, "{attachment:?} border objects");
        assert_eq!(summary.boxed, expected, "{attachment:?} boxed cells");
        assert_eq!(
            measure_panel(&round_board(), &spec).unwrap().boxed,
            expected > 0,
            "{attachment:?} measured box"
        );
    }
}

#[test]
fn a_border_lives_in_the_field_and_never_in_the_moat() {
    // The moat is the routed channel between the field and a rail, so a border
    // point on the board edge would be the second gold line across the tabs;
    // only the field's own coordinates are allowed.
    for attachment in [
        FrameAttachment::VCut,
        FrameAttachment::Tabs,
        FrameAttachment::Mixed,
    ] {
        let spec = rail_spec(RailSides::All, attachment);
        let (panel, summary) = panelize(&round_board(), &spec).unwrap();
        let Some(inner) = layer(&panel, "Panel_Inner_Border") else {
            continue;
        };
        let moat = if attachment == FrameAttachment::VCut {
            0
        } else {
            mm(2.0).get()
        };
        let proximity = mm(5.0).get() + moat;
        let (panel_w, panel_h) = (summary.width_nm, summary.height_nm);
        for object in &inner.objects {
            for point in inner.object_points(object) {
                let (x, y) = (point.x.get(), point.y.get());
                assert!(
                    x >= proximity && x <= panel_w - proximity,
                    "{attachment:?} border point at x {} is in the moat",
                    Nm::new(x).to_mm()
                );
                assert!(
                    y >= proximity && y <= panel_h - proximity,
                    "{attachment:?} border point at y {} is in the moat",
                    Nm::new(y).to_mm()
                );
            }
        }
    }
}

#[test]
fn a_single_instance_gets_no_inner_border() {
    for attachment in [
        FrameAttachment::VCut,
        FrameAttachment::Tabs,
        FrameAttachment::Mixed,
    ] {
        let spec = PanelSpec {
            columns: 1,
            rows: 1,
            ..rail_spec(RailSides::All, attachment)
        };
        let (panel, summary) = panelize(&round_board(), &spec).unwrap();
        assert_eq!(summary.boxed, 0, "{attachment:?} has no seam");
        assert!(
            layer(&panel, "Panel_Inner_Border").is_none(),
            "{attachment:?}"
        );
        assert!(!measure_panel(&round_board(), &spec).unwrap().boxed);
    }
}
