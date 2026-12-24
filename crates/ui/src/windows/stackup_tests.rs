use super::stackup_preview::{
    BAND_EDGE, COPPER_MIN, MAX_HOLES, MAX_SLABS, MERGE_GAP, SectionHit, SlabKind, band_rects,
    gap_rects, ruler_marks, section_heights,
};
use super::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use etcharion_model::{ApertureShape, Layer, LayerSide};

/// A board with `copper` linked copper layers and the stackup they imply.
fn board(copper: usize) -> Board {
    let mut board = Board::new();
    for index in 0..copper {
        board.push(etcharion_model::Layer::new(
            format!("l{index}-F_Cu"),
            LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        ));
    }
    board.stackup = etcharion_model::Stackup::auto_build(&board);
    board
}

/// Adds a rectangular edge layer to a board.
fn outlined(mut board: Board) -> Board {
    let mut edge = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    let points = [
        Point::new(Nm::new(0), Nm::new(0)),
        Point::new(Nm::new(200_000_000), Nm::new(0)),
        Point::new(Nm::new(200_000_000), Nm::new(150_000_000)),
        Point::new(Nm::new(0), Nm::new(150_000_000)),
    ];
    edge.add_object(ObjectKind::Region, 0, Nm::ZERO, &points, &[]);
    board.push(edge);
    board
}

/// Adds a round drill hit of `diameter` to every `count` position.
fn drilled_with(mut board: Board, count: usize, diameter: i64) -> Board {
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    let code = drill.alloc_aperture(ApertureShape::Circle {
        diameter: Nm::new(diameter),
    });
    for index in 0..count {
        let centre = Point::new(
            Nm::new(5_000_000 + (index % 40) as i64 * 4_000_000),
            Nm::new(5_000_000 + (index / 40 % 30) as i64 * 4_000_000),
        );
        drill.add_object(ObjectKind::Flash, code, Nm::ZERO, &[centre], &[]);
    }
    board.push(drill);
    board
}

/// Adds `count` 0.3 mm drill hits inside the test outline.
fn drilled(board: Board, count: usize) -> Board {
    drilled_with(board, count, 300_000)
}

fn locale() -> Localizer {
    crate::test_support::english()
}

const BOUNDS: [f32; 4] = [0.0, 0.0, 200.0, 150.0];

/// Refreshes a view with a fresh report, as the shell's cache would hand it one.
fn refresh(
    view: &mut StackupView,
    board: &SharedBoard,
    bounds: [f32; 4],
    localizer: &Localizer,
    language: &str,
) {
    let summary = etcharion_netlist::spans::report(board);
    view.refresh(board, bounds, localizer, language, &summary);
}

fn refreshed(board: Board) -> StackupView {
    let board = SharedBoard::new(board);
    let mut view = StackupView::default();
    refresh(&mut view, &board, BOUNDS, &locale(), "en");
    view
}

#[test]
fn the_transition_report_is_reused_until_the_board_moves() {
    let mut board = SharedBoard::new(drilled(outlined(board(4)), 20));
    let mut cache = crate::shell_state::TransitionCache::default();
    let first = cache.summary(&board);
    assert_eq!(cache.built, 20, "the first call walked the holes");
    let second = cache.summary(&board);
    assert_eq!(cache.built, 0, "an idle frame reuses the report");
    assert!(std::sync::Arc::ptr_eq(&first, &second));

    board.push(etcharion_model::Layer::new(
        "extra",
        LayerKind::Copper,
        etcharion_model::LayerSide::Inner,
    ));
    let third = cache.summary(&board);
    assert_eq!(cache.built, 20, "a board edit rebuilds the report");
    assert!(!std::sync::Arc::ptr_eq(&first, &third));
}

#[test]
fn the_cached_copy_is_built_once_per_stackup() {
    let board = SharedBoard::new(drilled(outlined(board(10)), 500));
    let localizer = locale();
    let mut view = StackupView::default();
    refresh(&mut view, &board, BOUNDS, &localizer, "en");
    let bands = view.bands.len();
    assert_eq!(bands, 19, "ten copper layers make nineteen rows");
    assert_eq!(view.built, bands, "the first frame built the section");
    assert!(
        view.section.count() <= MAX_HOLES,
        "the drill sample is bounded"
    );

    refresh(&mut view, &board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 0, "an idle frame rebuilds no band");
    assert_eq!(view.bands.len(), bands);
    assert_eq!(view.rows.len(), 19);
}

#[test]
fn a_row_edit_rebuilds_the_copy_and_keeps_the_revision() {
    let mut board = SharedBoard::new(board(10));
    let localizer = locale();
    let mut view = StackupView::default();
    refresh(&mut view, &board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 19);
    let revision = board.revision();
    let before = view.total_label.clone();

    board.edit_stackup(|stackup| stackup.layers[0].thickness_nm *= 2);
    assert_eq!(
        board.revision(),
        revision,
        "a stackup row is data, not artwork"
    );
    refresh(&mut view, &board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 19, "the thickness moved the cached copy");
    assert_ne!(view.total_label, before, "the total follows the row");
}

#[test]
fn the_row_fingerprint_moves_with_every_field_a_row_shows() {
    let plain = board(10);
    let first = stackup_signature(&plain);
    assert_eq!(first, stackup_signature(&plain), "reading twice is stable");

    for change in [
        Box::new(|stackup: &mut etcharion_model::Stackup| {
            stackup.layers[1].thickness_nm += 1;
        }) as Box<dyn Fn(&mut etcharion_model::Stackup)>,
        Box::new(|stackup| stackup.layers[1].name.push('x')),
        Box::new(|stackup| stackup.layers[1].material.push('x')),
        Box::new(|stackup| stackup.layers[0].layer_index = Some(9)),
    ] {
        let mut plain = plain.clone();
        change(&mut plain.stackup);
        assert_ne!(
            first,
            stackup_signature(&plain),
            "a changed row is a new fingerprint"
        );
    }
}

#[test]
fn a_board_edit_rebuilds_the_copy_and_moves_the_revision() {
    let mut board = SharedBoard::new(outlined(board(2)));
    let localizer = locale();
    let mut view = StackupView::default();
    refresh(&mut view, &board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 3);

    let revision = board.revision();
    board.layers[0].add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[
            Point::new(Nm::new(90_000_000), Nm::new(70_000_000)),
            Point::new(Nm::new(110_000_000), Nm::new(70_000_000)),
        ],
        &[],
    );
    assert!(
        board.revision() > revision,
        "the artwork moved the revision"
    );
    refresh(&mut view, &board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 3, "the board edit moved the cached copy");
}

fn ordered_board() -> Board {
    let mut board = Board::new();
    for (name, side) in [
        ("top", etcharion_model::LayerSide::Top),
        ("int1", etcharion_model::LayerSide::Inner),
        ("int2", etcharion_model::LayerSide::Inner),
        ("bot", etcharion_model::LayerSide::Bottom),
    ] {
        board.push(etcharion_model::Layer::new(name, LayerKind::Copper, side));
    }
    board
}

#[test]
fn rows_follow_the_board_and_number_dielectrics_by_position() {
    let mut board = ordered_board();
    board.stackup = etcharion_model::Stackup {
        layers: vec![
            StackupLayer::dielectric("Core", 100_000, "FR-4"),
            StackupLayer::dielectric("Core", 150_000, "FR-4"),
        ],
    };
    let board = SharedBoard::new(board);
    let localizer = locale();
    let mut view = StackupView::default();
    refresh(&mut view, &board, BOUNDS, &localizer, "en");

    let kinds: Vec<_> = view.rows.iter().map(|row| row.row.kind).collect();
    assert_eq!(
        kinds,
        vec![
            etcharion_model::StackupKind::Copper,
            etcharion_model::StackupKind::Dielectric,
            etcharion_model::StackupKind::Copper,
            etcharion_model::StackupKind::Dielectric,
            etcharion_model::StackupKind::Copper,
            etcharion_model::StackupKind::Dielectric,
            etcharion_model::StackupKind::Copper,
        ]
    );
    let names: Vec<_> = view
        .rows
        .iter()
        .filter(|row| row.row.kind == etcharion_model::StackupKind::Dielectric)
        .map(|row| row.row.name.as_str())
        .collect();
    assert_eq!(names, ["Prepreg 1", "Prepreg 2", "Prepreg 3"]);
    let sum: i64 = view.rows.iter().map(|row| row.row.thickness_nm).sum();
    assert_eq!(view.total_label, format!("{:.3} mm", Nm::new(sum).to_mm()));
}

#[test]
fn a_copper_layer_missing_from_the_stackup_is_added() {
    let mut board = ordered_board();
    board.stackup.layers = vec![StackupLayer {
        thickness_nm: 70_000,
        material: "2 oz".to_owned(),
        ..StackupLayer::copper("int1", 1, 70_000)
    }];
    let board = SharedBoard::new(board);
    let localizer = locale();
    let mut view = StackupView::default();
    refresh(&mut view, &board, BOUNDS, &localizer, "en");

    assert!(view.rows[0].added);
    assert_eq!(view.rows[0].row.material, "2 oz");
    assert_eq!(view.rows[0].row.thickness_nm, 70_000);
    assert!(!view.rows[2].added, "the stored int1 row is not added");
}

#[test]
fn the_chip_reason_names_the_first_mismatch() {
    let mut board = board(2);
    board.stackup.layers[1].thickness_nm = 0;
    let board = SharedBoard::new(board);
    let localizer = locale();
    let mut view = StackupView::default();
    refresh(&mut view, &board, BOUNDS, &localizer, "en");

    assert!(!view.consistent);
    let reason = view.reason.as_deref().unwrap_or_default();
    assert!(reason.contains("Prepreg 1"), "the reason is {reason}");
}

#[test]
fn a_malformed_stackup_stops_at_the_band_cap() {
    let board = SharedBoard::new(board(150));
    let mut view = StackupView::default();
    refresh(&mut view, &board, BOUNDS, &locale(), "en");
    assert_eq!(view.bands.len(), MAX_SLABS, "the strip is bounded");

    let mut second = StackupView::default();
    refresh(&mut second, &board, BOUNDS, &locale(), "en");
    assert_eq!(view.bands, second.bands, "the sample is deterministic");
}

#[test]
fn the_hole_sample_is_bounded_and_deterministic() {
    let board = SharedBoard::new(drilled(outlined(board(2)), 10_000));
    let mut first = StackupView::default();
    refresh(&mut first, &board, BOUNDS, &locale(), "en");
    let mut second = StackupView::default();
    refresh(&mut second, &board, BOUNDS, &locale(), "en");
    assert!(
        first.section.count() <= MAX_HOLES,
        "the sample stops at the cap"
    );
    assert_eq!(first.bands, second.bands, "the bands are deterministic");
    assert_eq!(
        first.section.hits(),
        second.section.hits(),
        "the stride is deterministic"
    );

    refresh(&mut first, &board, BOUNDS, &locale(), "en");
    assert_eq!(first.built, 0, "the cached bands are not rebuilt");
}

#[test]
fn a_two_copper_board_puts_a_dielectric_band_between_the_foils() {
    let view = refreshed(outlined(board(2)));
    let kinds: Vec<_> = view.bands.iter().map(|band| band.slab).collect();
    assert_eq!(
        kinds,
        [SlabKind::Copper, SlabKind::Dielectric, SlabKind::Copper],
        "the laminate sits inside the two foils, not beside them"
    );
}

#[test]
fn the_section_bands_read_the_material() {
    let view = refreshed(outlined(board(2)));
    let copper = view
        .bands
        .iter()
        .find(|band| band.slab == SlabKind::Copper)
        .expect("a copper band");
    let dielectric = view
        .bands
        .iter()
        .find(|band| band.slab == SlabKind::Dielectric)
        .expect("a dielectric band");
    assert_eq!(
        copper.fill.to_array(),
        [214, 148, 58, 255],
        "the copper band is the flat amber of the table"
    );
    assert_eq!(
        dielectric.fill.to_array(),
        [70, 78, 68, 255],
        "laminate keeps its body tone"
    );
    assert_ne!(
        copper.edge, dielectric.edge,
        "each material's cut line has its own colour"
    );
    for band in &view.bands {
        assert_ne!(band.edge, band.fill, "the edge is not the band fill");
        let [r, g, b, _] = band.edge.to_array();
        assert!(
            !(r > 200 && g > 200 && b > 200),
            "no band is outlined in white"
        );
    }
}

#[test]
fn the_cache_key_still_covers_the_stackup_and_the_board() {
    let mut board = SharedBoard::new(outlined(board(2)));
    let localizer = locale();
    let mut view = StackupView::default();
    refresh(&mut view, &board, BOUNDS, &localizer, "en");
    let bands = view.built;
    assert!(bands > 0, "the first frame built the section");

    refresh(&mut view, &board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 0, "the stackup and the board are unchanged");

    board.edit_stackup(|stackup| stackup.layers[1].thickness_nm += 10_000);
    refresh(&mut view, &board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, bands, "a row edit still rebuilds the section");

    board.layers[0].add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[
            Point::new(Nm::new(10_000_000), Nm::new(10_000_000)),
            Point::new(Nm::new(20_000_000), Nm::new(10_000_000)),
        ],
        &[],
    );
    refresh(&mut view, &board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, bands, "a board edit still rebuilds the section");
}

/// The window's body, drawn on a board a test can inspect.
struct Probe {
    board: SharedBoard,
    view: StackupView,
    localizer: Localizer,
    open: bool,
    bounds: [f32; 4],
}

impl Probe {
    fn new(copper: usize) -> Self {
        Self {
            board: SharedBoard::new(board(copper)),
            view: StackupView::default(),
            localizer: locale(),
            open: true,
            bounds: BOUNDS,
        }
    }
}

#[test]
fn drawing_the_window_leaves_the_board_revision_alone() {
    let mut harness = Harness::new_ui_state(
        |ui, probe: &mut Probe| {
            crate::Theme::Dark.apply(ui.ctx());
            refresh(
                &mut probe.view,
                &probe.board,
                probe.bounds,
                &probe.localizer,
                "en",
            );
            egui::ScrollArea::vertical().show(ui, |ui| {
                window_body(
                    ui,
                    &mut probe.board,
                    &mut probe.view,
                    crate::Theme::Dark,
                    &probe.localizer,
                );
            });
        },
        Probe::new(10),
    );
    for _ in 0..3 {
        harness.run();
    }
    assert_eq!(
        harness.state().board.revision(),
        0,
        "no frame takes a mutable borrow of the board"
    );
    assert_eq!(harness.state().view.built, 0, "the copy is not rebuilt");
}

#[test]
fn a_through_hole_fills_the_transitions_block() {
    let mut board = board(4);
    for layer in &mut board.layers {
        let code = layer.alloc_aperture(ApertureShape::Circle {
            diameter: Nm::new(1_500_000),
        });
        layer.add_object(
            ObjectKind::Flash,
            code,
            Nm::ZERO,
            &[Point::new(Nm::new(5_000_000), Nm::new(5_000_000))],
            &[],
        );
    }
    let view = refreshed(drilled(board, 1));
    let through = view
        .summary
        .classes
        .iter()
        .find(|(label, _)| label == "through")
        .map(|(_, count)| *count);
    assert_eq!(through, Some(1), "one plated hit joins all four layers");
    assert!(
        view.summary
            .spans
            .iter()
            .any(|span| span == "L1\u{2013}L4: 1"),
        "the common span names the range: {:?}",
        view.summary.spans
    );
    assert!(
        view.summary.drills_value.starts_with("1 · 0.3"),
        "the drill row counts the hit and its diameter: {}",
        view.summary.drills_value
    );
}

#[test]
fn the_window_shows_the_tab_chip_segment_and_transitions() {
    let mut harness = Harness::new_ui_state(
        |ui, probe: &mut Probe| {
            crate::Theme::Dark.apply(ui.ctx());
            refresh(
                &mut probe.view,
                &probe.board,
                probe.bounds,
                &probe.localizer,
                "en",
            );
            window_body(
                ui,
                &mut probe.board,
                &mut probe.view,
                crate::Theme::Dark,
                &probe.localizer,
            );
        },
        Probe::new(4),
    );
    harness.run();
    for label in [
        "2D — section",
        "natural thickness",
        "2D",
        "2.5D",
        "Transitions",
        "through",
        "blind",
        "buried",
        "NPTH",
        "open",
        "Real heights",
    ] {
        assert!(
            harness.query_by_label(label).is_some(),
            "{label} is not in the window"
        );
    }
    assert!(
        harness.query_all_by_label("0.740 mm").count() >= 1,
        "the total is missing"
    );
    assert!(
        harness
            .query_by_label(
                "In 2D the section shows where the drill passes and which copper it borders; \
                 thicknesses are proportional, the drill columns are not.",
            )
            .is_some(),
        "the explanatory line is missing"
    );
}

#[test]
fn the_title_bar_closes_the_window_on_the_first_frames() {
    let mut harness = Harness::new_ui_state(
        |ui, probe: &mut Probe| {
            crate::Theme::Dark.apply(ui.ctx());
            refresh(
                &mut probe.view,
                &probe.board,
                probe.bounds,
                &probe.localizer,
                "en",
            );
            floating_window(
                None,
                "stackup-probe",
                "Stackup",
                [600.0, 640.0],
                &crate::Layout::default(),
                ui.ctx(),
            )
            .open(&mut probe.open)
            .show(ui.ctx(), |ui| {
                window_body(
                    ui,
                    &mut probe.board,
                    &mut probe.view,
                    crate::Theme::Dark,
                    &probe.localizer,
                );
            });
        },
        Probe::new(10),
    );
    harness.run();
    harness.get_by_label("Close window").click();
    harness.run();
    assert!(!harness.state().open, "the title cross closes the window");
}

/// The measurement behind `docs/metrics-log.md` 0.0.777.
///
/// The window body on a synthetic ten-layer board with 400 drill hits: the
/// first frame builds the cached copy, the frames after it read it. A second
/// pass times the section alone, which is the draw cost the cache protects.
/// Run with `cargo test -p etcharion-ui the_stackup_window_measures --
/// --ignored --nocapture`.
#[test]
#[ignore]
fn the_stackup_window_measures_its_frames() {
    let mut probe = Probe::new(10);
    probe.board = SharedBoard::new(drilled(outlined(board(10)), 10_000));
    let ctx = egui::Context::default();
    crate::Theme::Dark.apply(&ctx);
    let input = |frame: usize| {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..egui::RawInput::default()
        };
        input.time = Some(frame as f64 / 60.0);
        input
    };
    let mut frames = Vec::new();
    let mut built = 0;
    for frame in 0..30 {
        let started = std::time::Instant::now();
        let mut output = ctx.run_ui(input(frame), |ctx| {
            refresh(
                &mut probe.view,
                &probe.board,
                probe.bounds,
                &probe.localizer,
                "en",
            );
            floating_window(
                None,
                "stackup-measure",
                "Stackup",
                [600.0, 640.0],
                &crate::Layout::default(),
                ctx,
            )
            .show(ctx, |ui| {
                window_body(
                    ui,
                    &mut probe.board,
                    &mut probe.view,
                    crate::Theme::Dark,
                    &probe.localizer,
                );
            });
        });
        output.textures_delta.clear();
        built += probe.view.built;
        frames.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let first = frames[0];
    let mut warm = frames[4..].to_vec();
    warm.sort_by(f64::total_cmp);
    let window_median = warm[warm.len() / 2];

    let mut draws = Vec::new();
    for frame in 0..30 {
        let started = std::time::Instant::now();
        let mut output = ctx.run_ui(input(frame), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                preview(ui, &mut probe.view, crate::Theme::Dark, &probe.localizer)
            });
        });
        output.textures_delta.clear();
        draws.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let mut warm_draws = draws[4..].to_vec();
    warm_draws.sort_by(f64::total_cmp);
    println!(
        "19 rows, {} holes: first frame {first:.3} ms, window median {window_median:.3} ms, \
         preview draw {:.3} ms, idle builds {built} bands over 30 frames, revision {}",
        probe.view.section.count(),
        warm_draws[warm_draws.len() / 2],
        probe.board.revision()
    );
}

#[test]
fn the_section_is_the_only_view_and_keeps_real_heights() {
    let view = StackupView::default();
    assert!(view.options.real_heights, "a fresh view keeps real heights");
}

#[path = "stackup_section_tests.rs"]
mod section_tests;
