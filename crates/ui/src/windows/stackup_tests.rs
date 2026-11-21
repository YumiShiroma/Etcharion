use super::stackup_preview::{MAX_HOLES, MAX_OUTLINE_POINTS, MAX_SLABS};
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

/// Adds a rounded outline with `segments` points to a board.
fn ringed(mut board: Board, segments: usize) -> Board {
    let mut edge = Layer::new("Round", LayerKind::Outline, LayerSide::None);
    let points: Vec<Point> = (0..segments)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / segments as f64;
            Point::new(
                Nm::new(100_000_000 + (angle.cos() * 90_000_000.0) as i64),
                Nm::new(75_000_000 + (angle.sin() * 65_000_000.0) as i64),
            )
        })
        .collect();
    edge.add_object(ObjectKind::Region, 0, Nm::ZERO, &points, &[]);
    board.push(edge);
    board
}

/// Adds `count` round drill hits inside the test outline.
fn drilled(mut board: Board, count: usize) -> Board {
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    let code = drill.alloc_aperture(ApertureShape::Circle {
        diameter: Nm::new(300_000),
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

fn locale() -> Localizer {
    Localizer::new("en").expect("the test locale loads")
}

const BOUNDS: [f32; 4] = [0.0, 0.0, 200.0, 150.0];

#[test]
fn the_cached_copy_is_built_once_per_stackup() {
    let board = SharedBoard::new(drilled(outlined(board(10)), 500));
    let localizer = locale();
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &localizer, "en");
    let slabs = view.slabs.len();
    let holes = view.holes.len();
    assert_eq!(slabs, 19, "ten copper layers make nineteen rows");
    assert_eq!(view.built, slabs, "the first frame built the diagram");
    assert_eq!(holes, MAX_HOLES, "the drill sample reached its cap");
    assert_eq!(view.built_holes, holes, "the first frame built the holes");

    view.refresh(&board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 0, "an idle frame rebuilds no slab");
    assert_eq!(view.built_holes, 0, "an idle frame rebuilds no hole");
    assert_eq!(view.slabs.len(), slabs);
    assert_eq!(view.holes.len(), holes);
    assert_eq!(view.rows.len(), 19);
}

#[test]
fn a_row_edit_rebuilds_the_copy_and_keeps_the_revision() {
    let mut board = SharedBoard::new(board(10));
    let localizer = locale();
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 19);
    let revision = board.revision();
    let before = view.total_label.clone();

    board.edit_stackup(|stackup| stackup.layers[0].thickness_nm *= 2);
    assert_eq!(
        board.revision(),
        revision,
        "a stackup row is data, not artwork"
    );
    view.refresh(&board, BOUNDS, &localizer, "en");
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
    view.refresh(&board, BOUNDS, &localizer, "en");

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
    view.refresh(&board, BOUNDS, &localizer, "en");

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
    view.refresh(&board, BOUNDS, &localizer, "en");

    assert!(!view.consistent);
    let reason = view.reason.as_deref().unwrap_or_default();
    assert!(reason.contains("Prepreg 1"), "the reason is {reason}");
}

#[test]
fn a_malformed_stackup_stops_at_the_preview_cap() {
    // A board longer than the slab cap still draws a bounded diagram,
    // whatever the stored stackup says.
    let board = SharedBoard::new(board(150));
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &locale(), "en");
    assert_eq!(view.slabs.len(), MAX_SLABS, "the diagram is bounded");
}

#[test]
fn the_hole_sample_is_bounded_and_deterministic() {
    let board = SharedBoard::new(drilled(outlined(board(2)), 10_000));
    let mut first = StackupView::default();
    first.refresh(&board, BOUNDS, &locale(), "en");
    let mut second = StackupView::default();
    second.refresh(&board, BOUNDS, &locale(), "en");
    assert_eq!(first.holes.len(), MAX_HOLES, "the sample stops at the cap");
    assert_eq!(first.holes, second.holes, "the stride is deterministic");

    first.refresh(&board, BOUNDS, &locale(), "en");
    assert_eq!(first.built_holes, 0, "the cached holes are not rebuilt");
}

#[test]
fn a_board_without_an_outline_keeps_the_rectangle_slabs() {
    let board = SharedBoard::new(board(4));
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &locale(), "en");
    assert_eq!(view.slabs.len(), 7);
    assert!(
        view.slabs.iter().all(|slab| slab.face.len() == 4),
        "the fallback plate is the bounds rectangle"
    );
}

#[test]
fn a_ten_thousand_point_outline_is_sampled_to_the_cap() {
    let board = SharedBoard::new(ringed(board(2), 10_000));
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &locale(), "en");
    assert_eq!(view.slabs.len(), 3);
    assert!(
        view.slabs
            .iter()
            .all(|slab| slab.face.len() == MAX_OUTLINE_POINTS),
        "the ring keeps at most {MAX_OUTLINE_POINTS} points"
    );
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
            probe
                .view
                .refresh(&probe.board, probe.bounds, &probe.localizer, "en");
            egui::ScrollArea::vertical().show(ui, |ui| {
                header(ui, &mut probe.board, &probe.view, &probe.localizer);
                rows(ui, &mut probe.view, &mut probe.board, &probe.localizer);
                actions(ui, &probe.view, &mut probe.board, &probe.localizer);
                issues(ui, &probe.view);
                preview(ui, &probe.view);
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
fn the_title_bar_closes_the_window_on_the_first_frames() {
    let mut harness = Harness::new_ui_state(
        |ui, probe: &mut Probe| {
            crate::Theme::Dark.apply(ui.ctx());
            probe
                .view
                .refresh(&probe.board, probe.bounds, &probe.localizer, "en");
            floating_window(None, "stackup-probe", "Stackup", [600.0, 640.0])
                .open(&mut probe.open)
                .show(ui.ctx(), |ui| {
                    header(ui, &mut probe.board, &probe.view, &probe.localizer);
                    rows(ui, &mut probe.view, &mut probe.board, &probe.localizer);
                    preview(ui, &probe.view);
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
/// pass times the preview alone, which is the draw cost the cache protects.
/// Run with `cargo test -p etcharion-ui the_stackup_window_measures --
/// --ignored --nocapture`.
#[test]
#[ignore]
fn the_stackup_window_measures_its_frames() {
    let mut probe = Probe::new(10);
    probe.board = SharedBoard::new(drilled(ringed(board(10), 10_000), 10_000));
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
    let mut built_holes = 0;
    for frame in 0..30 {
        let started = std::time::Instant::now();
        let mut output = ctx.run_ui(input(frame), |ctx| {
            probe
                .view
                .refresh(&probe.board, probe.bounds, &probe.localizer, "en");
            floating_window(None, "stackup-measure", "Stackup", [600.0, 640.0]).show(ctx, |ui| {
                header(ui, &mut probe.board, &probe.view, &probe.localizer);
                rows(ui, &mut probe.view, &mut probe.board, &probe.localizer);
                actions(ui, &probe.view, &mut probe.board, &probe.localizer);
                issues(ui, &probe.view);
                preview(ui, &probe.view);
            });
        });
        output.textures_delta.clear();
        built += probe.view.built;
        built_holes += probe.view.built_holes;
        frames.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let first = frames[0];
    let mut warm = frames[4..].to_vec();
    warm.sort_by(f64::total_cmp);
    let window_median = warm[warm.len() / 2];

    let mut draws = Vec::new();
    for frame in 0..30 {
        let started = std::time::Instant::now();
        let mut output = ctx.run_ui(input(frame), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| preview(ui, &probe.view));
        });
        output.textures_delta.clear();
        draws.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let mut warm_draws = draws[4..].to_vec();
    warm_draws.sort_by(f64::total_cmp);
    println!(
        "19 rows, {} holes: first frame {first:.3} ms, window median {window_median:.3} ms, \
         preview draw {:.3} ms, idle builds {built} slabs / {built_holes} holes over 30 frames, \
         revision {}",
        probe.view.holes.len(),
        warm_draws[warm_draws.len() / 2],
        probe.board.revision()
    );
}
