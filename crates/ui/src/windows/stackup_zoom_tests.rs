//! Zoom and pan tests for the 2.5D stackup pane.
//!
//! The transform is pure arithmetic on a pane and a body, so the bounds, the
//! anchor, the pan floor and the two ways back to `1×` are tested without a
//! window; the chip and the readout are drawn through a kittest harness, and
//! the 2D section's silence is a property of [`resolve`]. The slab and section
//! tests stay in `stackup_tests.rs` and `stackup_section_tests.rs`.

use super::super::StackupView;
use super::super::render;
use super::super::stackup_preview::StackView;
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
