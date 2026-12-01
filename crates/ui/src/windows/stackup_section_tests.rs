//! Section, ruler, toggle and cut-face tests for the Stackup window.
//!
//! The window's own table tests live in `stackup_tests.rs`; these cover the 2D
//! section layout, the drill gaps on the section line, the switches and the
//! copper foils of the 2.5D cut face. They share the parent module's board
//! builders, so a fixture stays in one place.

use super::*;

/// A pane a test can lay a section on.
fn pane() -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(200.0, 300.0))
}

/// Adds one 0.3 mm drill hit at a board position.
fn drilled_at(mut board: Board, x_mm: i64, y_mm: i64) -> Board {
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    let code = drill.alloc_aperture(ApertureShape::Circle {
        diameter: Nm::new(300_000),
    });
    let centre = Point::new(Nm::new(x_mm * 1_000_000), Nm::new(y_mm * 1_000_000));
    drill.add_object(ObjectKind::Flash, code, Nm::ZERO, &[centre], &[]);
    board.push(drill);
    board
}

/// Adds one 0.3 mm plated via hit at a board position.
fn via_at(mut board: Board, x_mm: i64, y_mm: i64) -> Board {
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    let code = drill.alloc_aperture(ApertureShape::Circle {
        diameter: Nm::new(300_000),
    });
    drill.drill_tools.insert(
        code,
        etcharion_model::DrillTool {
            plating: etcharion_model::Plating::Plated,
            kind: etcharion_model::DrillKind::Drill,
            hole: etcharion_model::HoleKind::Via,
        },
    );
    let centre = Point::new(Nm::new(x_mm * 1_000_000), Nm::new(y_mm * 1_000_000));
    drill.add_object(ObjectKind::Flash, code, Nm::ZERO, &[centre], &[]);
    board.push(drill);
    board
}

/// A 2×2 panel built from one drilled board.
fn panel_2x2(board: Board) -> Board {
    let spec = etcharion_ops::PanelSpec {
        columns: 2,
        rows: 2,
        ..etcharion_ops::PanelSpec::default()
    };
    etcharion_ops::panelize(&board, &spec)
        .expect("the 2×2 panel builds")
        .0
}

#[test]
fn the_section_orders_its_bands_as_the_stackup_does() {
    let view = refreshed(outlined(board(4)));
    assert_eq!(view.bands.len(), view.rows.len());
    let band_names: Vec<&str> = view.bands.iter().map(|band| band.name.as_str()).collect();
    let row_names: Vec<&str> = view.rows.iter().map(|row| row.row.name.as_str()).collect();
    assert_eq!(band_names, row_names, "the bands are the stacked rows");
    let kinds: Vec<SlabKind> = view.bands.iter().map(|band| band.slab).collect();
    let slabs: Vec<SlabKind> = view.slabs.iter().map(|slab| slab.kind).collect();
    assert_eq!(kinds, slabs, "a band is the slab it describes");
    assert_eq!(
        view.bands
            .iter()
            .find(|band| band.slab == SlabKind::Copper)
            .map(|band| band.kind.as_str()),
        Some("top"),
        "the top foil says which side it is on"
    );

    let heights = section_heights(&view.bands, pane().height(), true, 0.0);
    let total: f32 = view.bands.iter().map(|band| band.mm).sum();
    let scale = pane().height() / total;
    assert_eq!(heights.len(), view.bands.len());
    for (band, height) in view.bands.iter().zip(&heights) {
        let real = band.mm * scale;
        if band.slab == SlabKind::Copper {
            assert!(*height >= COPPER_MIN, "a foil keeps its two points");
        } else {
            assert!(
                (*height - real).abs() < 0.6,
                "laminate keeps its own proportion"
            );
        }
    }
}

#[test]
fn a_hit_on_the_section_line_cuts_every_band() {
    let strip = pane();
    let on = refreshed(drilled_at(outlined(board(2)), 60, 75));
    assert_eq!(on.section.count(), 1, "the default line follows the hit");
    let hits = &on.section.columns[0].hits;
    let gaps = gap_rects(hits, on.section.columns[0].span, strip);
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].top(), strip.top(), "the gap starts at the top band");
    assert_eq!(gaps[0].bottom(), strip.bottom(), "and ends at the last one");
    assert!(gaps[0].width() > 0.0, "the hit has a width on the strip");

    let mut off = refreshed(drilled_at(outlined(board(2)), 60, 20));
    off.set_section_y(75.0);
    assert_eq!(
        off.section.count(),
        0,
        "a hit off the line is not in the cut"
    );
    assert!(
        gap_rects(
            &off.section.columns[0].hits,
            off.section.columns[0].span,
            strip
        )
        .is_empty(),
        "and leaves no gap"
    );
}

#[test]
fn turning_real_heights_off_makes_every_band_equal() {
    let view = refreshed(outlined(board(4)));
    let equal = section_heights(&view.bands, pane().height(), false, 0.0);
    assert!(
        equal
            .windows(2)
            .all(|pair| (pair[0] - pair[1]).abs() < 1e-4),
        "every row is the same height"
    );
    let real = section_heights(&view.bands, pane().height(), true, 0.0);
    assert!(
        real.iter().any(|height| (height - real[0]).abs() > 1.0),
        "real heights do not collapse to one value"
    );
}

#[test]
fn gaps_add_separation_in_both_views() {
    let view = refreshed(outlined(board(4)));
    let room = pane().height();
    let tight = section_heights(&view.bands, room, true, 0.0);
    let apart = section_heights(&view.bands, room, true, SECTION_GAP);
    let seams = SECTION_GAP * (apart.len() - 1) as f32;
    assert!(
        apart.iter().sum::<f32>() + seams <= room + 1e-3,
        "the seams and the bands fill the pane without overflowing it"
    );
    assert!(
        apart.iter().sum::<f32>() < tight.iter().sum::<f32>(),
        "the seams take room from the bands"
    );

    let last = view.slabs.last().expect("a stack");
    assert!(
        (view.stack - (view.lift + last.offset)).abs() < 1e-2,
        "the 2.5D diagram grows by the same seams"
    );
    assert!(view.stack > view.lift, "gaps are visible in the projection");
}

#[test]
fn the_ruler_marks_the_start_middle_and_total() {
    let strip = pane();
    let view = refreshed(outlined(board(4)));
    let heights = section_heights(&view.bands, strip.height(), true, 0.0);
    let marks = ruler_marks(&view.bands, &heights, 0.0, strip);
    assert_eq!(marks.len(), 3, "start, middle and total");
    let total: f32 = view.bands.iter().map(|band| band.mm).sum();
    assert!(marks[0].1.abs() < 1e-4, "the ruler starts at zero");
    assert!((marks[2].1 - total).abs() < 1e-4, "and ends at the total");
    assert!(
        (marks[1].1 - total * 0.5).abs() < total * 0.25,
        "the middle mark lands near half the stackup"
    );
}

#[test]
fn the_cut_face_shows_one_foil_line_per_copper_row() {
    let view = refreshed(outlined(board(4)));
    let ring = [
        egui::pos2(0.0, 0.0),
        egui::pos2(200.0, 0.0),
        egui::pos2(200.0, 100.0),
        egui::pos2(0.0, 100.0),
    ];
    let face = super::render::quadrant_piece(&ring, 100.0, 50.0);
    let foils = super::render::cut_foils(&face, 50.0, &view);
    let copper: Vec<_> = view
        .slabs
        .iter()
        .filter(|slab| slab.kind == SlabKind::Copper)
        .collect();
    assert_eq!(foils.len(), copper.len(), "one line per copper row");
    for (index, (from, to, _)) in foils.iter().enumerate() {
        assert!(to.x > from.x, "the line spans the cut face");
        assert!(
            from.y >= 50.0 + copper[index].elevation,
            "the line sits at its row's elevation"
        );
        assert!(
            from.y <= 50.0 + copper[index].elevation + copper[index].drop,
            "and stays inside the row's band"
        );
    }
}

#[test]
fn a_drill_on_the_cut_keeps_the_half_the_board_has() {
    let ring = [
        egui::pos2(0.0, 0.0),
        egui::pos2(40.0, 0.0),
        egui::pos2(40.0, 40.0),
        egui::pos2(0.0, 40.0),
    ];
    let kept = super::render::kept_piece(&ring, 20.0, 20.0);
    assert!(!kept.is_empty(), "the near half survives the cut");
    assert!(
        kept.iter()
            .all(|point| point.x <= 20.0 + 1e-3 && point.y <= 20.0 + 1e-3),
        "nothing is drawn past the cut lines"
    );
    assert!(
        kept.iter().any(|point| point.x > 19.0) && kept.iter().any(|point| point.y > 19.0),
        "the ring still reaches the cut"
    );
}

#[test]
fn the_toggles_reach_the_preview_state() {
    let view = refreshed(board(2));
    let mut harness = Harness::new_ui_state(
        |ui, view: &mut StackupView| {
            crate::Theme::Dark.apply(ui.ctx());
            super::render::controls(ui, crate::Theme::Dark, view);
        },
        view,
    );
    harness.run();
    assert_eq!(harness.state().options.mode, StackView::Section);
    assert!(!harness.state().options.gaps);

    harness.get_by_label("Gaps").click();
    harness.run();
    assert!(harness.state().options.gaps, "Gaps reaches the view");
    harness.get_by_label("Names").click();
    harness.run();
    assert!(!harness.state().options.names, "Names reaches the view");
    harness.get_by_label("Real heights").click();
    harness.run();
    assert!(
        !harness.state().options.real_heights,
        "Real heights reaches the view"
    );
    harness.get_by_label("2.5D").click();
    harness.run();
    assert_eq!(
        harness.state().options.mode,
        StackView::Cutaway,
        "2.5D opens the cutaway"
    );
    harness.get_by_label("Exploded").click();
    harness.run();
    assert_eq!(harness.state().options.mode, StackView::Exploded);
    harness.get_by_label("2D").click();
    harness.run();
    assert_eq!(harness.state().options.mode, StackView::Section);
}

#[test]
fn the_default_line_is_the_busiest_row_of_hits() {
    let mut board = outlined(board(2));
    for x in [30, 60, 90] {
        board = drilled_at(board, x, 20);
    }
    for x in [30, 60, 90, 120, 150] {
        board = drilled_at(board, x, 75);
    }
    let mut view = refreshed(board);
    assert!(
        (view.section.y - 75.0).abs() < 0.01,
        "the line lands on the row with five hits, not the three-hit row"
    );
    assert_eq!(view.section.count(), 5, "the readout counts that row");

    view.set_section_y(20.0);
    assert_eq!(view.section.count(), 3, "moving the line changes the hits");
}

#[test]
fn a_line_with_no_hits_says_so() {
    let board = drilled_at(outlined(board(2)), 60, 20);
    let mut view = refreshed(board);
    view.set_section_y(75.0);
    assert_eq!(view.section.count(), 0, "nothing is drilled on this line");
    assert!(view.section.crossed(), "the line still crosses the board");
    assert_eq!(
        view.section.note(),
        super::stackup_preview::SectionNote::NoHoles,
        "the strip says there are no holes"
    );
}

#[test]
fn a_line_between_panel_rows_crosses_no_board() {
    let panel = panel_2x2(drilled_at(outlined(board(2)), 100, 75));
    let mut view = refreshed(panel);
    view.set_section_y(156.5);
    assert!(!view.section.crossed(), "the moat has no material");
    assert_eq!(view.section.count(), 0);
    assert_eq!(
        view.section.note(),
        super::stackup_preview::SectionNote::Empty,
        "the strip says no board is on this line"
    );
}

#[test]
fn a_via_is_a_hit_with_a_plated_wall() {
    let view = refreshed(via_at(outlined(board(2)), 60, 75));
    assert_eq!(view.section.count(), 1, "the via is on the default line");
    assert!(
        view.section.columns[0].hits[0].plated,
        "a via's wall is a copper barrel"
    );
}

#[test]
fn a_2x2_panel_yields_four_bodies_and_four_section_columns() {
    let panel = panel_2x2(drilled_at(outlined(board(2)), 100, 75));
    let view = refreshed(panel);
    assert_eq!(view.slabs[0].bodies.len(), 4, "four plates in the cutaway");
    assert_eq!(
        view.section.columns.len(),
        4,
        "four outlines in the section"
    );
    assert_eq!(view.section.count(), 2, "the line crosses the bottom row");
}

#[test]
fn the_cut_face_is_the_plate_clipped_at_the_cut_lines() {
    let ring =
        [(0.0, 0.0), (100.0, 0.0), (120.0, 60.0), (0.0, 60.0)].map(|(x, y)| egui::pos2(x, y));
    let piece = super::render::quadrant_piece(&ring, 70.0, 20.0);
    for point in &piece {
        let (x, y) = (point.x, point.y);
        let inside = (70.0..=120.0).contains(&x) && (20.0..=60.0).contains(&y);
        assert!(inside, "the face stays inside the cut");
    }
    let slanted = piece.iter().any(|point| point.x > 110.0);
    assert!(slanted, "the plate edge closes the cut");
}

#[test]
fn a_cut_face_spans_the_whole_silhouette() {
    let hull = vec![
        egui::pos2(0.0, 0.0),
        egui::pos2(10.0, 0.0),
        egui::pos2(12.0, 6.0),
        egui::pos2(0.0, 6.0),
    ];
    let (left, right) = super::render::span_at(&hull, 3.0).expect("the middle row crosses");
    assert!(left.abs() < 1e-3, "the span starts at the left wall");
    assert!((right - 11.0).abs() < 0.6, "and ends on the slanted wall");
    assert!(
        super::render::span_at(&hull, 7.0).is_none(),
        "above the cap"
    );
}
