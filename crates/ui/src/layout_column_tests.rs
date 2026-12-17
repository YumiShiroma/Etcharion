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
    for mode in Mode::ALL {
        assert_eq!(
            left_panel_height(mode, stage.height(), gap, reserved),
            stack.layers,
            "{mode:?} must stretch to Coords instead of leaving a gap"
        );
    }
}

#[test]
fn panelize_folds_compact_and_leaves_the_layer_list_its_space() {
    let available = 600.0;
    let gap = CHROME_GAP;
    let (folded, layers) = panelize_split([true, true, true], available, gap);
    assert_eq!(folded, PANEL_FOLDED_HEIGHT);
    assert_eq!(layers, available - gap - folded);
    let (one_open, one_layers) = panelize_split([true, false, true], available, gap);
    assert_eq!(one_open, PANEL_FOLDED_HEIGHT + PANEL_STEP_EXTRA[1]);
    assert_eq!(one_layers, available - gap - one_open);
    let (all_open, all_layers) = panelize_split([false, false, false], available, gap);
    assert!(all_layers >= MIN_LAYER_LIST, "the list keeps its minimum");
    assert!(all_open + gap + all_layers <= available + 0.01);
}

#[test]
fn a_short_stage_keeps_the_left_panel_at_its_minimum() {
    let reserved = 88.0 + CHROME_GAP + 168.0;
    assert_eq!(
        left_panel_height(Mode::Cam, 200.0, CHROME_GAP, reserved),
        MIN_LAYER_LIST
    );
}

#[test]
fn every_hidden_side_tab_names_its_mode_panels() {
    let mut keys = std::collections::BTreeSet::new();
    for mode in Mode::ALL {
        for left in [true, false] {
            let key = hidden_panel_key(mode, left);
            assert!(key.starts_with("panel-tab-"), "{mode:?} {left}: {key}");
            assert!(keys.insert(key), "duplicate key {key}");
        }
    }
    assert_eq!(keys.len(), 8);
}
