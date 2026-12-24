//! Kittest and layout probes for the inspector panel.

use super::*;
use etcharion_model::{Layer, LayerSide, ObjectKind, Point};

fn trace(layer: &mut Layer, points: &[(i64, i64)]) {
    let points: Vec<Point> = points
        .iter()
        .map(|&(x, y)| Point::new(Nm::new(x), Nm::new(y)))
        .collect();
    layer.add_object(ObjectKind::Trace, 0, Nm::ZERO, &points, &[]);
}

fn outlined_board() -> Board {
    let mut board = Board::new();
    let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    trace(
        &mut outline,
        &[(0, 0), (10_000_000, 0), (10_000_000, 5_000_000)],
    );
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    trace(
        &mut copper,
        &[(0, 0), (12_000_000, 0), (12_000_000, 5_000_000)],
    );
    board.push(outline);
    board.push(copper);
    board
}

/// The rows the empty inspector would print for a board.
fn sizes(board: Board, units_mil: bool) -> Vec<(String, String)> {
    let shared = crate::shared::SharedBoard::new(board);
    let mut cache = BoardSizes::default();
    cache.refresh(&shared);
    cache.rows(units_mil, "Board", "Drawing")
}

/// A board with one placed part that has a single pin.
struct PinProbe {
    board: crate::shared::SharedBoard,
    localizer: Localizer,
}

fn pin_probe() -> PinProbe {
    let mut component = etcharion_model::Component::new(
        "R1",
        "10k",
        "0603",
        LayerSide::Top,
        Point::ORIGIN,
        etcharion_model::Deg::ZERO,
    );
    component
        .pins
        .push(etcharion_model::ComponentPin::new("1", Point::ORIGIN));
    let mut board = crate::shared::SharedBoard::new(outlined_board());
    board.edit_components(|board| board.components.push(component));
    PinProbe {
        board,
        localizer: crate::test_support::english(),
    }
}

#[test]
fn drawing_the_pin_net_field_does_not_move_the_revision() {
    let mut harness = egui_kittest::Harness::new_ui_state(
        |ui, probe: &mut PinProbe| {
            crate::Theme::Dark.apply(ui.ctx());
            pin_net_field(
                ui,
                crate::Theme::Dark,
                &probe.localizer,
                &mut probe.board,
                0,
                0,
            );
        },
        pin_probe(),
    );
    for _ in 0..3 {
        harness.run();
    }
    assert_eq!(
        harness.state().board.revision(),
        0,
        "a drawn pin editor is read-only"
    );
    #[cfg(debug_assertions)]
    assert!(
        harness.state().board.last_bump_site().is_none(),
        "no frame took a mutable borrow of the board"
    );
}

#[test]
fn a_pin_net_edit_is_one_component_epoch_and_no_revision() {
    let mut probe = pin_probe();
    let revision = probe.board.revision();
    let epoch = probe.board.components_epoch();
    probe.board.edit_component(0, |component| {
        component.pins[0].net = Some("GND".to_owned());
    });
    assert_eq!(
        probe.board.revision(),
        revision,
        "a net name is not geometry"
    );
    assert_eq!(
        probe.board.components_epoch(),
        epoch + 1,
        "one pin edit is one epoch, not two"
    );
    assert_eq!(
        probe.board.components[0].pins[0].net.as_deref(),
        Some("GND")
    );
}

#[test]
fn the_summary_reads_the_board_and_its_drawing_apart() {
    let rows = sizes(outlined_board(), false);
    assert_eq!(rows.len(), 2, "a drawing past the edge is a second row");
    assert_eq!(
        rows[0],
        ("Board".to_owned(), "10.000 × 5.000 mm".to_owned())
    );
    assert_eq!(
        rows[1],
        ("Drawing".to_owned(), "12.000 × 5.000 mm".to_owned())
    );
}

#[test]
fn a_board_without_an_outline_reads_as_its_drawing() {
    let mut board = Board::new();
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    trace(
        &mut copper,
        &[(1_000_000, 2_000_000), (4_000_000, 6_000_000)],
    );
    board.push(copper);
    let rows = sizes(board, false);
    assert_eq!(
        rows,
        vec![("Drawing".to_owned(), "3.000 × 4.000 mm".to_owned())]
    );
}

#[test]
fn an_empty_board_shows_neither_size() {
    let rows = sizes(Board::new(), false);
    assert!(rows.is_empty());
}

#[test]
fn the_size_follows_the_unit_switch() {
    let mut board = Board::new();
    let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    trace(
        &mut outline,
        &[(0, 0), (10_000_000, 0), (10_000_000, 5_000_000)],
    );
    board.push(outline);
    let rows = sizes(board, true);
    assert_eq!(rows.len(), 1, "an outline is its own drawing");
    assert_eq!(rows[0].1, "393.701 × 196.850 mil");
}

#[test]
fn the_sizes_are_measured_once_per_board() {
    let mut shared = crate::shared::SharedBoard::new(outlined_board());
    let mut cache = BoardSizes::default();

    cache.refresh(&shared);
    assert_eq!(cache.measured, 1, "the first frame measures the board");
    let rows = cache.rows(false, "Board", "Drawing");
    // A pan or a zoom asks again with the board unchanged: no walk, and the
    // same answer.
    cache.refresh(&shared);
    cache.refresh(&shared);
    assert_eq!(cache.measured, 0, "an unchanged board measures nothing");
    assert_eq!(cache.rows(false, "Board", "Drawing"), rows);

    // An edit that moves the drawing is a different board.
    let mut copper = Layer::new("F.CU2", LayerKind::Copper, LayerSide::Top);
    trace(
        &mut copper,
        &[(0, 0), (20_000_000, 0), (20_000_000, 5_000_000)],
    );
    shared.push(copper);
    cache.refresh(&shared);
    assert_eq!(cache.measured, 1, "a new revision is measured once");
    assert_eq!(
        cache.rows(false, "Board", "Drawing")[1],
        ("Drawing".to_owned(), "20.000 × 5.000 mm".to_owned())
    );
}

#[test]
fn a_component_edit_keeps_the_measured_sizes() {
    // A part is not drawn geometry: it adds no object, so the drawing is the
    // same box and the revision deliberately stays put.
    let mut shared = crate::shared::SharedBoard::new(outlined_board());
    let mut cache = BoardSizes::default();
    cache.refresh(&shared);
    shared.edit_components(|board| {
        board.components.push(etcharion_model::Component::new(
            "R1",
            "10k",
            "0603",
            LayerSide::Top,
            Point::ORIGIN,
            etcharion_model::Deg::ZERO,
        ));
    });
    cache.refresh(&shared);
    assert_eq!(cache.measured, 0, "the outline did not move");
}

fn many_issues(count: usize) -> etcharion_ops::StencilSummary {
    let issues = (0..count)
        .map(|index| etcharion_ops::StencilIssue {
            side: LayerSide::Top,
            point: Point::new(
                Nm::new(10_000_000 + index as i64 * 500_000),
                Nm::new(10_000_000),
            ),
            area_ratio: 0.52,
            aspect_ratio: 1.04,
        })
        .collect();
    etcharion_ops::StencilSummary {
        pads: 100,
        layers: 1,
        min_area_ratio: 0.52,
        below_area: 100,
        below_aspect: 100,
        issues,
    }
}

struct InspectProbe {
    summary: etcharion_ops::StencilSummary,
    localizer: Localizer,
    span: [f32; 2],
    content: [f32; 2],
    inner: [f32; 2],
    offset_y: f32,
    field_rect: Option<egui::Rect>,
}

#[test]
fn the_stencil_inspector_body_lays_out_in_one_scroll_with_a_selection() {
    let summary = many_issues(20);
    let (visible, more) = visible_stencil_issues(&summary.issues);
    assert_eq!(visible.len(), STENCIL_ISSUE_ROWS);
    assert_eq!(more, 20 - STENCIL_ISSUE_ROWS);
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).expect("the test locale loads");
        assert!(localizer.has("stencil-paste-more"));
        let text = localizer.tr_args("stencil-paste-more", &[("count", "12".to_owned())]);
        assert!(text.contains("12"), "{locale}: {text}");
    }

    let probe = InspectProbe {
        summary: many_issues(20),
        localizer: crate::test_support::english(),
        span: [0.0; 2],
        content: [0.0; 2],
        inner: [0.0; 2],
        offset_y: 0.0,
        field_rect: None,
    };
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(360.0, 420.0))
        .build_ui_state(
            |ui, probe: &mut InspectProbe| {
                let theme = crate::Theme::Dark;
                theme.apply(ui.ctx());
                let span = [ui.available_width(), ui.available_height()];
                probe.span = span;
                ui.set_width(span[0]);
                let out = egui::ScrollArea::vertical()
                    .id_salt("inspector-scroll")
                    .max_height(span[1])
                    .max_width(span[0])
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let _ = stencil_summary_body(ui, &theme, &probe.localizer, &probe.summary);
                        ui.label(
                            egui::RichText::new(format!(
                                "{}: 50",
                                probe.localizer.tr("panel-selected")
                            ))
                            .size(11.0)
                            .strong(),
                        );
                        for (index, key) in [
                            "panel-kind",
                            "panel-at",
                            "panel-net",
                            "panel-layer",
                            "panel-layer-type",
                            "panel-dcode",
                            "panel-shape",
                            "panel-size",
                            "panel-side",
                            "panel-stroke",
                            "panel-polarity",
                            "panel-index",
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let response = inspector_field_row(
                                ui,
                                &theme,
                                index,
                                &probe.localizer.tr(key),
                                "value",
                                false,
                            );
                            probe.field_rect = Some(response.rect);
                        }
                    });
                probe.content = [out.content_size.x, out.content_size.y];
                probe.inner = [out.inner_rect.width(), out.inner_rect.height()];
                probe.offset_y = out.state.offset.y;
            },
            probe,
        );
    harness.run();
    let state = harness.state();
    assert!(
        state.content[0] <= state.span[0] + 0.5,
        "the inspector content overflowed width: {} > {}",
        state.content[0],
        state.span[0]
    );
    let field = state.field_rect.expect("the selected object field drew");
    assert!(
        field.width() <= state.span[0] + 0.5,
        "the selected row overflows: {field:?} in {}",
        state.span[0]
    );
    assert!(
        state.content[1] > state.inner[1],
        "summary, issues and selection need the outer scroll"
    );
    assert_eq!(state.offset_y, 0.0, "the list starts at the top");

    // A wheel over the issue rows must scroll the inspector itself, not a
    // nested scroll area that traps the selected fields below it.
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(egui::pos2(160.0, 250.0)));
    harness.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, -6.0),
        modifiers: egui::Modifiers::default(),
        phase: egui::TouchPhase::Move,
    });
    harness.run();
    assert!(
        harness.state().offset_y > 0.0,
        "the wheel over the issues scrolled the inspector"
    );
}

#[test]
fn the_stencil_issue_list_is_collapsed_until_the_header_is_opened() {
    use egui_kittest::kittest::Queryable;
    let summary = many_issues(3);
    let localizer = crate::test_support::english();
    let mut harness = egui_kittest::Harness::new_ui_state(
        |ui, (summary, localizer): &mut (etcharion_ops::StencilSummary, Localizer)| {
            let theme = crate::Theme::Dark;
            theme.apply(ui.ctx());
            ui.set_width(360.0);
            let _ = stencil_summary_body(ui, &theme, localizer, summary);
        },
        (summary, localizer),
    );
    harness.run();
    let first = "0.52 area · 1.04 aspect · 10.0, 10.0";
    assert!(
        harness.query_by_label(first).is_none(),
        "the issue coordinates stay hidden while the header is closed"
    );
    harness
        .get_by_label_contains("openings below the release threshold (3)")
        .click();
    harness.run();
    assert!(
        harness.query_by_label(first).is_some(),
        "opening the header shows the clickable issue points"
    );
}

/// The measurement behind `docs/metrics-log.md` 0.0.711.
///
/// The drawing's box is the whole board, so this is the cost of the empty
/// Info panel per frame before the cache and per board after it. The board is
/// synthetic and shaped like the working project: 11 layers, 38 060 objects.
#[test]
#[ignore]
fn a_large_drawing_measures_its_bounds_once() {
    let mut board = Board::new();
    for layer in 0..11 {
        let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        for object in 0..3_460_i64 {
            let x = (object * 50_000) % 190_000_000;
            trace(&mut copper, &[(x, layer * 1_000_000), (x + 100_000, 0)]);
        }
        board.push(copper);
    }
    let objects: usize = board.layers.iter().map(|layer| layer.objects.len()).sum();
    println!("objects: {objects}");

    let mut before = Vec::new();
    for _ in 0..10 {
        let start = std::time::Instant::now();
        for _ in 0..10 {
            let bounds = (board.outline_bounds(), board.drawing_bounds());
            std::hint::black_box(bounds);
        }
        before.push(start.elapsed().as_secs_f64() * 100.0);
    }
    before.sort_by(f64::total_cmp);
    println!("bounds, per frame: {:.3} ms", before[5]);

    let shared = crate::shared::SharedBoard::new(board);
    let mut cache = BoardSizes::default();
    cache.refresh(&shared);
    let mut after = Vec::new();
    for _ in 0..10 {
        let start = std::time::Instant::now();
        for _ in 0..10 {
            cache.refresh(&shared);
        }
        after.push(start.elapsed().as_secs_f64() * 100.0);
    }
    after.sort_by(f64::total_cmp);
    println!(
        "bounds, per frame, cached: {:.5} ms, {} measured",
        after[5], cache.measured
    );
}
