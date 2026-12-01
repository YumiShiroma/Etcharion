//! Section, ruler, toggle and cut-face tests for the Stackup window.
//!
//! The window's own table tests live in `stackup_tests.rs`; these cover the 2D
//! section layout, the drill gaps on the section line, the switches and the
//! copper foils of the 2.5D cut face. They share the parent module's board
//! builders, so a fixture stays in one place.

use super::stackup_preview::Cut;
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

/// A cut strictly inside the 200 × 100 test rectangle, so both faces and both
/// kept pieces exist.
fn quarter_cut() -> Cut {
    Cut { x: 50.0, y: 40.0 }
}

/// Twice the signed area of a screen ring.
fn area(ring: &[egui::Pos2]) -> f32 {
    let mut sum = 0.0;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    (sum * 0.5).abs()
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
fn the_section_draws_one_band_rather_than_one_per_body() {
    let panel = panel_2x2(drilled_at(outlined(board(2)), 100, 75));
    let view = refreshed(panel);
    assert_eq!(view.slabs[0].bodies.len(), 4, "the panel is four bodies");
    let hits = view.section.hits();
    assert_eq!(hits.len(), 2, "one hit per instance the line crosses");
    assert_ne!(
        hits[0].centre, hits[1].centre,
        "the two instances keep their own x in one strip"
    );
    let strip = pane();
    let gaps = gap_rects(hits, view.span, strip);
    assert_eq!(gaps.len(), hits.len(), "two far-apart hits stay two gaps");
    for gap in &gaps {
        assert_eq!(
            gap.rect.top(),
            strip.top(),
            "every band spans the whole strip"
        );
        assert_eq!(gap.rect.bottom(), strip.bottom());
        assert!(gap.rect.width() > 0.0);
        assert_eq!(gap.hits, 1, "each gap covers one hit");
    }
}

#[test]
fn hole_gaps_sit_at_their_own_x() {
    let panel = panel_2x2(drilled_at(outlined(board(2)), 100, 75));
    let view = refreshed(panel);
    let strip = pane();
    let hits = view.section.hits();
    let gaps = gap_rects(hits, view.span, strip);
    let width = (view.span[1] - view.span[0]).max(1e-3);
    for (hit, gap) in hits.iter().zip(&gaps) {
        let expected = strip.left() + (hit.centre - view.span[0]) / width * strip.width();
        assert!(
            (gap.rect.center().x - expected).abs() < 0.01,
            "hit at {} drew at {}, expected {expected}",
            hit.centre,
            gap.rect.center().x
        );
    }
}

#[test]
fn a_hit_on_the_section_line_cuts_every_band() {
    let strip = pane();
    let on = refreshed(drilled_at(outlined(board(2)), 60, 75));
    assert_eq!(on.section.count(), 1, "the default line follows the hit");
    let hits = on.section.hits();
    let gaps = gap_rects(hits, on.span, strip);
    assert_eq!(gaps.len(), 1);
    assert_eq!(
        gaps[0].rect.top(),
        strip.top(),
        "the gap starts at the top band"
    );
    assert_eq!(
        gaps[0].rect.bottom(),
        strip.bottom(),
        "and ends at the last one"
    );
    assert!(
        gaps[0].rect.width() > 0.0,
        "the hit has a width on the strip"
    );

    let mut off = refreshed(drilled_at(outlined(board(2)), 60, 20));
    off.set_section_y(75.0);
    assert_eq!(
        off.section.count(),
        0,
        "a hit off the line is not in the cut"
    );
    assert!(
        gap_rects(off.section.hits(), off.span, strip).is_empty(),
        "and leaves no gap"
    );
}

/// One hit of the test strip, at `x` points along its span.
fn hit_at(x: f32, plated: bool) -> SectionHit {
    SectionHit {
        centre: x,
        radius: 0.15,
        plated,
    }
}

#[test]
fn the_section_merges_hits_within_three_points() {
    let strip = pane();
    let span = [0.0, strip.width()];
    let hits = [
        hit_at(100.0, true),
        hit_at(101.0, false),
        hit_at(190.0, false),
    ];
    let gaps = gap_rects(&hits, span, strip);
    assert_eq!(
        gaps.len(),
        2,
        "two close hits are one gap, the far one its own"
    );
    assert_eq!(gaps[0].hits, 2, "the merged gap reports the hits it covers");
    assert!(
        gaps[0].plated,
        "one wall on each side, copper because a hit in it is plated"
    );
    assert_eq!(gaps[1].hits, 1);
    assert!(!gaps[1].plated, "a bare hit keeps a bare wall");
    assert!(
        gaps[0].rect.width() > 2.4,
        "the merged gap spans both hits, not just the first"
    );
    assert!(
        gaps.windows(2)
            .all(|pair| pair[1].rect.left() > pair[0].rect.right()),
        "no gap is nested in another: one wall each side and nothing inside"
    );

    let far = [hit_at(100.0, false), hit_at(100.0 + MERGE_GAP * 3.0, false)];
    assert_eq!(
        gap_rects(&far, span, strip).len(),
        2,
        "hits further apart than {MERGE_GAP} points stay two gaps"
    );
}

#[test]
fn bands_touch_with_only_a_one_point_edge_between_them() {
    let strip = pane();
    let view = refreshed(outlined(board(4)));
    let heights = section_heights(&view.bands, strip.height(), true, 0.0);
    let rects = band_rects(strip, &heights, 0.0);
    assert_eq!(rects.len(), view.bands.len());
    assert_eq!(
        rects[0].top(),
        strip.top(),
        "the first band starts the strip"
    );
    for pair in rects.windows(2) {
        let gutter = pair[1].top() - pair[0].bottom();
        assert!(
            gutter.abs() < 1e-4,
            "two bands touch, their gutter is {gutter}"
        );
        assert!(gutter <= BAND_EDGE, "no gutter wider than the edge line");
    }
    assert!(
        (0.5..=1.0).contains(&BAND_EDGE),
        "the edge between two rows is one point, not a gutter"
    );
    let apart = band_rects(strip, &heights, SECTION_GAP);
    assert!(
        (apart[1].top() - apart[0].bottom() - SECTION_GAP).abs() < 1e-4,
        "the Gaps toggle alone opens a seam between the bands"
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
fn names_skips_a_label_that_would_collide() {
    let mut board = board(4);
    for row in &mut board.stackup.layers {
        row.thickness_nm = 35_000;
    }
    let view = refreshed(outlined(board));
    let copper = view
        .slabs
        .iter()
        .filter(|slab| slab.kind == SlabKind::Copper)
        .count();
    let marks = super::render::name_marks(&view, 40.0, false, 1.0);
    assert!(
        marks.len() < copper,
        "a tight stack drops the names that would overlap, kept {} of {copper}",
        marks.len()
    );
    for pair in marks.windows(2) {
        assert!(
            pair[1].0 - pair[0].0 >= super::render::NAME_GAP - 1e-3,
            "two names are closer than their font allows"
        );
    }
}

#[test]
fn the_fit_leaves_the_mockup_margins() {
    let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(760.0, 420.0));
    let stack = 0.740_f32 * super::THICKNESS_SCALE as f32;
    assert!(
        (60.0..=80.0).contains(&stack),
        "a 0.74 mm stack is 60–80 points: {stack}"
    );
    let plan = [281.0, 54.0];
    let scale = super::render::fit(pane, plan, stack, super::render::MARGIN);
    let width = plan[0] * scale;
    let height = plan[1] * scale + stack;
    assert!(
        ((pane.width() - width) * 0.5 - super::render::MARGIN).abs() < 0.01,
        "the fitted body keeps the mockup's side margin"
    );
    assert!(
        (pane.height() - height) * 0.5 >= super::render::MARGIN - 0.01,
        "and its top and bottom margin"
    );
    assert!(width <= pane.width() - 2.0 * super::render::MARGIN + 0.01);
    assert!(height <= pane.height() - 2.0 * super::render::MARGIN + 0.01);
}

#[test]
fn the_cut_face_shows_one_foil_line_per_copper_row_on_each_face() {
    let view = refreshed(outlined(board(4)));
    let ring = [
        egui::pos2(0.0, 0.0),
        egui::pos2(200.0, 0.0),
        egui::pos2(200.0, 100.0),
        egui::pos2(0.0, 100.0),
    ];
    let cut = quarter_cut();
    let face = super::render::quadrant_piece(&ring, &cut);
    let foils = super::render::cut_foils(&face, &cut, &view, false, 1.0);
    let copper: Vec<_> = view
        .slabs
        .iter()
        .filter(|slab| slab.kind == SlabKind::Copper)
        .collect();
    assert_eq!(
        foils.len(),
        copper.len() * 2,
        "one line on each of the two cut faces per copper row"
    );
    for slab in &copper {
        let expected = cut.y + slab.elevation + slab.drop * 0.5;
        assert_eq!(
            foils
                .iter()
                .filter(|(from, _, _)| (from.y - expected).abs() < 0.01)
                .count(),
            2,
            "both faces carry the row at its own depth"
        );
    }
    for (from, to, _) in &foils {
        assert!(to.distance(*from) > 1.0, "the line spans its cut face");
    }
}

#[test]
fn the_cut_keeps_exactly_the_far_quadrant() {
    let ring = [
        egui::pos2(0.0, 0.0),
        egui::pos2(200.0, 0.0),
        egui::pos2(200.0, 100.0),
        egui::pos2(0.0, 100.0),
    ];
    let cut = quarter_cut();
    let removed = super::render::quadrant_piece(&ring, &cut);
    let kept = super::render::kept_pieces(&ring, &cut);
    assert!(!removed.is_empty() && !kept.is_empty());
    assert!(
        removed
            .iter()
            .all(|point| super::render::removed(*point, &cut)),
        "the cut face is inside the removed quadrant: {removed:?}"
    );
    for piece in &kept {
        assert!(
            piece
                .iter()
                .all(|point| !super::render::inside(*point, &cut)),
            "the kept pieces are outside the removed quadrant: {piece:?}"
        );
    }
    let total: f32 = std::iter::once(&removed)
        .chain(kept.iter())
        .map(|piece| area(piece))
        .sum();
    assert!(
        (total - 200.0 * 100.0).abs() < 1.0,
        "the two pieces cover the plate exactly: {total}"
    );
    let left_strip = kept.iter().flatten().any(|point| point.x < cut.x);
    let far_below = kept
        .iter()
        .flatten()
        .any(|point| point.x > cut.x + 1.0 && point.y < cut.y - 1.0);
    assert!(left_strip, "the left of the plate survives");
    assert!(
        far_below,
        "the part below the y cut survives even right of the x cut"
    );
}

#[test]
fn a_drill_on_the_cut_keeps_the_parts_outside_the_removed_quadrant() {
    let ring = [
        egui::pos2(0.0, 0.0),
        egui::pos2(40.0, 0.0),
        egui::pos2(40.0, 40.0),
        egui::pos2(0.0, 40.0),
    ];
    let cut = Cut { x: 20.0, y: 20.0 };
    let kept = super::render::kept_pieces(&ring, &cut);
    assert!(!kept.is_empty(), "the board keeps most of the ring");
    for piece in &kept {
        assert!(
            piece
                .iter()
                .all(|point| !super::render::inside(*point, &cut)),
            "nothing is drawn inside the removed quadrant"
        );
    }
    assert!(
        kept.iter().flatten().any(|point| point.y > 19.0)
            && kept.iter().flatten().any(|point| point.x > 19.0),
        "the ring still reaches both cut lines"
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
        view.section.hits()[0].plated,
        "a via's wall is a copper barrel"
    );
}

#[test]
fn a_2x2_panel_yields_four_bodies_in_one_section_strip() {
    let panel = panel_2x2(drilled_at(outlined(board(2)), 100, 75));
    let view = refreshed(panel);
    assert_eq!(view.slabs[0].bodies.len(), 4, "four plates in the cutaway");
    assert_eq!(view.section.count(), 2, "the line crosses the bottom row");
    let x: Vec<f32> = view.section.hits().iter().map(|hit| hit.centre).collect();
    assert_ne!(x[0], x[1], "both instances appear at their own x");
}

#[test]
fn the_cut_face_is_the_plate_clipped_at_the_cut_planes() {
    let ring =
        [(0.0, 0.0), (100.0, 0.0), (120.0, 60.0), (0.0, 60.0)].map(|(x, y)| egui::pos2(x, y));
    let cut = Cut { x: 40.0, y: 20.0 };
    let piece = super::render::quadrant_piece(&ring, &cut);
    assert!(piece.len() >= 3, "the cut face keeps an area");
    for point in &piece {
        assert!(
            super::render::removed(*point, &cut),
            "the face stays inside the removed quadrant"
        );
    }
    let slanted = piece
        .iter()
        .any(|point| point.x - super::stackup_preview::SHEAR * point.y > cut.x - 0.01);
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
