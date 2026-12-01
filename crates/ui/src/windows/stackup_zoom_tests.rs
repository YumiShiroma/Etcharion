//! Zoom and pan tests for the 2.5D stackup pane.
//!
//! The transform is pure arithmetic on a pane and a body, so the bounds, the
//! anchor, the pan floor and the two ways back to `1×` are tested without a
//! window; the chip and the readout are drawn through a kittest harness, and
//! the 2D section's silence is a property of [`resolve`]. The slab and section
//! tests stay in `stackup_tests.rs` and `stackup_section_tests.rs`.

use super::super::StackupView;
use super::super::render;
use super::super::stackup_preview::{Cut, Slab, SlabKind, StackView};
use super::*;
use crate::shared::SharedBoard;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// A pane and the body it fits: 800 × 600 with a 200 × 150 body in the middle.
///
/// The numbers make a quarter of the body easy to state — 50 × 37.5 points —
/// and leave room for the body to grow before it overtakes the pane.
fn fitted() -> Fitted {
    Fitted {
        pane: egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0)),
        body: egui::Rect::from_min_size(egui::pos2(300.0, 225.0), egui::vec2(200.0, 150.0)),
    }
}

/// A pointer over the pane, asking for nothing until a test says otherwise.
fn pointer() -> Pointer {
    Pointer {
        over: true,
        at: egui::pos2(400.0, 300.0),
        pinch: 1.0,
        wheel: 0.0,
        drag: None,
        double: false,
    }
}

#[test]
fn the_zoom_clamps_between_one_and_eight() {
    let fitted = fitted();
    let mut transform = ViewTransform::default();
    transform.zoom_about(fitted, fitted.pane.center(), 0.25);
    assert_eq!(
        transform.factor(),
        MIN_ZOOM,
        "a notch below 1× stays at the fit"
    );
    for _ in 0..8 {
        transform.zoom_about(fitted, fitted.pane.center(), 2.0);
    }
    assert_eq!(transform.factor(), MAX_ZOOM, "repeated notches stop at 8×");
    transform.zoom_about(fitted, fitted.pane.center(), 2.0);
    assert_eq!(transform.factor(), MAX_ZOOM, "and stay there");
}

#[test]
fn a_zoom_keeps_the_point_under_the_pointer() {
    let fitted = fitted();
    let mut transform = ViewTransform::default();
    transform.zoom_about(fitted, egui::pos2(430.0, 320.0), 2.0);
    transform.pan_by(fitted, egui::vec2(30.0, -12.0));
    let centre = fitted.pane.center();
    let point = egui::pos2(350.0, 260.0);
    // Where the pointer is when it starts turning the wheel: the point of the
    // drawing that sits under it.
    let anchor = transform.map(centre, point);
    transform.zoom_about(fitted, anchor, 1.6);
    assert!(
        (transform.map(centre, point) - anchor).length() < 0.01,
        "the point under the pointer moved with the zoom"
    );
}

#[test]
fn a_zoom_out_at_the_fit_does_not_slide_the_drawing() {
    let fitted = fitted();
    let mut transform = ViewTransform::default();
    transform.zoom_about(fitted, egui::pos2(120.0, 90.0), 0.5);
    assert!(transform.is_fit(), "1× is the floor, not a new centre");
}

#[test]
fn the_pan_clamp_keeps_a_quarter_of_the_body_in_view() {
    let fitted = fitted();
    let mut transform = ViewTransform::default();
    transform.zoom_about(fitted, fitted.pane.center(), 2.0);
    transform.pan_by(fitted, egui::vec2(10_000.0, -10_000.0));
    let body = transform.rect(fitted);
    let overlap = body.intersect(fitted.pane);
    assert!(
        overlap.width() >= body.width() * 0.25 - 0.01,
        "the body's quarter stays across: {} of {}",
        overlap.width(),
        body.width()
    );
    assert!(
        overlap.height() >= body.height() * 0.25 - 0.01,
        "and down: {} of {}",
        overlap.height(),
        body.height()
    );
}

#[test]
fn a_body_larger_than_the_pane_keeps_a_quarter_of_the_pane() {
    let fitted = fitted();
    let mut transform = ViewTransform::default();
    transform.zoom_about(fitted, fitted.pane.center(), MAX_ZOOM);
    transform.pan_by(fitted, egui::vec2(-10_000.0, 10_000.0));
    let overlap = transform.rect(fitted).intersect(fitted.pane);
    assert!(
        overlap.width() >= fitted.pane.width() * 0.25 - 0.01,
        "at 8× a quarter of the body does not fit, so the pane keeps a quarter of itself"
    );
    assert!(overlap.height() >= fitted.pane.height() * 0.25 - 0.01);
}

#[test]
fn fit_and_a_double_click_return_to_the_identity() {
    let fitted = fitted();
    let mut transform = ViewTransform::default();
    transform.apply(
        fitted,
        Effect::Zoom {
            anchor: egui::pos2(520.0, 260.0),
            factor: 2.5,
        },
    );
    transform.pan_by(fitted, egui::vec2(30.0, 12.0));
    assert!(!transform.is_fit(), "the pane is not at 1× any more");

    let double = Pointer {
        double: true,
        ..pointer()
    };
    let effect = resolve(StackView::Cutaway, double).expect("a double click asks for the fit");
    assert_eq!(effect, Effect::Fit);
    transform.apply(fitted, effect);
    assert!(transform.is_fit(), "the double click restored the fit");
    assert_eq!(transform.factor(), MIN_ZOOM);
    assert_eq!(
        transform.map(fitted.pane.center(), egui::pos2(100.0, 100.0)),
        egui::pos2(100.0, 100.0),
        "the fitted projection is the identity"
    );
}

#[test]
fn a_wheel_notch_zooms_about_the_pointer() {
    let wheel = Pointer {
        at: egui::pos2(600.0, 200.0),
        wheel: 120.0,
        ..pointer()
    };
    assert_eq!(
        resolve(StackView::Cutaway, wheel),
        Some(Effect::Zoom {
            anchor: egui::pos2(600.0, 200.0),
            factor: crate::input::WHEEL_STEP.powf(120.0),
        })
    );
    let pinch = Pointer {
        pinch: 1.3,
        wheel: 120.0,
        drag: Some(egui::vec2(3.0, -2.0)),
        ..pointer()
    };
    assert_eq!(
        resolve(StackView::Cutaway, pinch),
        Some(Effect::Zoom {
            anchor: egui::pos2(400.0, 300.0),
            factor: 1.3,
        }),
        "a pinch wins over the wheel and the drag beside it"
    );
}

#[test]
fn the_2d_section_ignores_the_transform() {
    let busy = Pointer {
        pinch: 1.4,
        wheel: 120.0,
        drag: Some(egui::vec2(8.0, -4.0)),
        double: true,
        ..pointer()
    };
    assert_eq!(
        resolve(StackView::Section, busy),
        None,
        "the 2D section's drag is the section line, not a zoom"
    );
    assert!(
        resolve(StackView::Cutaway, busy).is_some(),
        "the same pointer moves the 2.5D view"
    );
}

/// The bounds the test board is previewed in.
const BOUNDS: [f32; 4] = [0.0, 0.0, 200.0, 150.0];

/// The preview drawn on a board a test can inspect.
struct Probe {
    board: SharedBoard,
    view: StackupView,
    localizer: Localizer,
}

impl Probe {
    /// A four-layer board with the stackup its copper layers imply.
    fn new() -> Self {
        let mut board = Board::new();
        for index in 0..4 {
            board.push(etcharion_model::Layer::new(
                format!("l{index}-F_Cu"),
                LayerKind::Copper,
                etcharion_model::LayerSide::Top,
            ));
        }
        board.stackup = etcharion_model::Stackup::auto_build(&board);
        let board = SharedBoard::new(board);
        let localizer = Localizer::new("en").expect("the test locale loads");
        let mut view = StackupView::default();
        view.refresh(&board, BOUNDS, &localizer, "en");
        Self {
            board,
            view,
            localizer,
        }
    }
}

#[test]
fn a_zoom_rebuilds_no_slab() {
    let probe = Probe::new();
    let mut view = StackupView::default();
    view.refresh(&probe.board, BOUNDS, &probe.localizer, "en");
    let built = view.built;
    assert!(built > 0, "the first frame built the diagram");
    let fitted = fitted();
    view.transform.zoom_about(fitted, fitted.pane.center(), 2.0);
    view.refresh(&probe.board, BOUNDS, &probe.localizer, "en");
    assert_eq!(
        view.built, 0,
        "the transform is not in the cache key: the plates are in board millimetres"
    );
    assert_eq!(view.slabs.len(), built);
}

/// A body transform a test can read: three points per plan millimetre, moved
/// down by the screen shift.
fn body() -> impl Fn([f32; 2], f32) -> egui::Pos2 {
    |point: [f32; 2], down: f32| egui::pos2(point[0] * 3.0, point[1] * 3.0 + down)
}

/// The screen rectangle of a ring.
fn boxed(ring: &[egui::Pos2]) -> egui::Rect {
    ring.iter().fold(egui::Rect::NOTHING, |mut rect, point| {
        rect.extend_with(*point);
        rect
    })
}

/// The depth a row is drawn at, stated independently of the painter: its
/// elevation plus the seam the explode or the `Gaps` toggle opens.
fn plane(view: &StackupView, slab: &Slab, exploded: bool) -> f32 {
    slab.elevation
        + if exploded || view.options.gaps {
            slab.offset
        } else {
            0.0
        }
}

/// A cut strictly inside the plate, in screen points.
fn inner_cut(ring: &[egui::Pos2]) -> Cut {
    let bounds = boxed(ring);
    Cut {
        x: bounds.center().x,
        y: bounds.center().y,
    }
}

/// The scales every registration test runs at.
const SCALES: [f32; 3] = [1.0, 2.0, 4.0];

#[test]
fn a_copper_row_and_its_plate_share_one_transform_at_every_zoom() {
    let view = Probe::new().view;
    let screen = body();
    let screen: &dyn Fn([f32; 2], f32) -> egui::Pos2 = &screen;
    for zoom in SCALES {
        for exploded in [false, true] {
            for slab in &view.slabs {
                let row = render::row(screen, &view, slab, exploded, zoom);
                let shift = plane(&view, slab, exploded) * zoom;
                assert!(
                    (row.shift - shift).abs() < 1e-3,
                    "a row at {zoom}× is moved by its own depth: {} vs {shift}",
                    row.shift
                );
                let body = &slab.bodies[0];
                // The plate and the copper face laid on it are one rectangle,
                // moved down from the stack's top by that same shift.
                let top = boxed(&row.top(&body.outer));
                let face = boxed(&row.ring(&body.outer));
                assert!((face.min.y - top.min.y - shift).abs() < 1e-3);
                assert_eq!(face.min.x, top.min.x, "the zoom never slides a face");
                assert_eq!(face.width(), top.width());
                // Its edge is one drop below it, scaled with the same zoom.
                let foot = boxed(&row.foot_ring(&body.outer));
                assert!((foot.min.y - face.min.y - slab.drop * zoom).abs() < 1e-3);
                // Its cut face is clipped at the top and lifted onto the row,
                // so its straight edge is the row's own plane.
                let cut = inner_cut(&row.top(&body.outer));
                let cut_face = boxed(&render::cut_face(&body.outer, &cut, &row));
                assert!(
                    (cut_face.min.y - cut.y - shift).abs() < 1e-3,
                    "the cut face of a row at {zoom}× sits on the plate's plane"
                );
            }
        }
    }
}

#[test]
fn a_foil_line_lies_on_its_plate_cut_edge_at_every_zoom() {
    let view = Probe::new().view;
    let screen = body();
    let screen: &dyn Fn([f32; 2], f32) -> egui::Pos2 = &screen;
    for zoom in SCALES {
        for exploded in [false, true] {
            let row = render::row(screen, &view, &view.slabs[0], exploded, zoom);
            let ring = row.top(&view.slabs[0].bodies[0].outer);
            let cut = inner_cut(&ring);
            let face = render::quadrant_piece(&ring, &cut);
            let foils = render::cut_foils(&face, &cut, &view, exploded, zoom);
            for slab in view
                .slabs
                .iter()
                .filter(|slab| slab.kind == SlabKind::Copper)
            {
                let row = render::row(screen, &view, slab, exploded, zoom);
                let edge = cut.y + row.shift;
                let expected = edge + row.drop * 0.5;
                assert_eq!(
                    foils
                        .iter()
                        .filter(|(from, _, _)| (from.y - expected).abs() < 0.01)
                        .count(),
                    2,
                    "both cut faces carry the foil half a drop below the plate's edge at {zoom}×"
                );
            }
        }
    }
}

#[test]
fn the_explode_seam_moves_the_plate_the_face_and_the_foils_together() {
    let view = Probe::new().view;
    let screen = body();
    let screen: &dyn Fn([f32; 2], f32) -> egui::Pos2 = &screen;
    for zoom in SCALES {
        let row = render::row(screen, &view, &view.slabs[0], false, zoom);
        let ring = row.top(&view.slabs[0].bodies[0].outer);
        let cut = inner_cut(&ring);
        let face = render::quadrant_piece(&ring, &cut);
        let tight = render::cut_foils(&face, &cut, &view, false, zoom);
        let fanned = render::cut_foils(&face, &cut, &view, true, zoom);
        for slab in view
            .slabs
            .iter()
            .filter(|slab| slab.kind == SlabKind::Copper)
        {
            let delta = slab.offset * zoom;
            let tight_row = render::row(screen, &view, slab, false, zoom);
            let fanned_row = render::row(screen, &view, slab, true, zoom);
            assert!((fanned_row.shift - tight_row.shift - delta).abs() < 1e-3);
            let body = &slab.bodies[0];
            let moved = boxed(&fanned_row.ring(&body.outer)).min.y
                - boxed(&tight_row.ring(&body.outer)).min.y;
            assert!(
                (moved - delta).abs() < 1e-3,
                "the seam moves the plate by {moved}, not {delta}"
            );
            let cut_moved = boxed(&render::cut_face(&body.outer, &cut, &fanned_row))
                .min
                .y
                - boxed(&render::cut_face(&body.outer, &cut, &tight_row))
                    .min
                    .y;
            assert!(
                (cut_moved - delta).abs() < 1e-3,
                "the seam moves the cut face by {cut_moved}, not {delta}"
            );
            for (lines, row) in [(&tight, &tight_row), (&fanned, &fanned_row)] {
                let expected = cut.y + row.shift + row.drop * 0.5;
                assert!(
                    lines
                        .iter()
                        .any(|(from, _, _)| (from.y - expected).abs() < 0.01),
                    "the seam moves the foil with its plate at {zoom}×"
                );
            }
        }
    }
}

#[test]
fn the_fit_chip_restores_the_identity_and_the_readout_states_the_zoom() {
    let mut probe = Probe::new();
    probe.view.options.mode = StackView::Cutaway;
    let fitted = fitted();
    probe
        .view
        .transform
        .zoom_about(fitted, fitted.pane.center(), 2.0);
    let mut harness = Harness::new_ui_state(
        |ui, probe: &mut Probe| {
            crate::Theme::Dark.apply(ui.ctx());
            render::preview(ui, &mut probe.view, crate::Theme::Dark, &probe.localizer);
        },
        probe,
    );
    harness.run();
    assert!(
        harness.query_by_label("2.0×").is_some(),
        "the readout sits beside the chips"
    );
    harness.get_by_label("Fit").click();
    harness.run();
    assert!(
        harness.state().view.transform.is_fit(),
        "the Fit chip returns to 1× and the centre"
    );
    assert!(harness.query_by_label("1.0×").is_some());
}
