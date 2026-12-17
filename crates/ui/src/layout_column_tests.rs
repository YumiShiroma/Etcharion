//! Tests for the height of the left panel column.

use eframe::egui;

use super::*;

#[test]
fn the_cam_layer_panel_fills_the_column_down_to_coords() {
    let stage = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(300.0, 800.0));
    let gap = CHROME_GAP;
    let status = 88.0;
    let coords = 168.0;
    let stack = left_stack(stage, gap, status, coords);
    let reserved = status + gap + coords;
    for mode in [Mode::Cam, Mode::Dfm, Mode::Stencil] {
        assert_eq!(
            left_panel_height(mode, stage.height(), gap, reserved),
            stack.layers,
            "{mode:?} must stretch to Coords instead of leaving a gap"
        );
    }
    assert_eq!(
        left_panel_height(Mode::Panelize, stage.height(), gap, reserved),
        crate::panels::PANEL_HEIGHT
    );
}

#[test]
fn a_short_stage_keeps_the_left_panel_at_its_minimum() {
    let reserved = 88.0 + CHROME_GAP + 168.0;
    assert_eq!(
        left_panel_height(Mode::Cam, 200.0, CHROME_GAP, reserved),
        MIN_LAYER_LIST
    );
}
