//! Tests for the layout layer theme applied to boards.

use super::*;
use crate::shell::apply_layout_colours;

#[test]
fn a_new_board_takes_the_selected_layout_theme() {
    let mut board = Board::new();
    let top =
        etcharion_model::Layer::new("Top", LayerKind::Copper, etcharion_model::LayerSide::Top);
    board.push(top);
    let layout = Layout {
        layer_theme: "nord".to_owned(),
        ..Layout::default()
    };
    let changed = apply_layout_colours(&mut board, &layout);
    assert_eq!(changed, vec![0]);
    assert_eq!(
        board.layers[0].colors,
        etcharion_model::LayerTheme::Nord.colours(etcharion_model::ColourSlot::TopCopper)
    );
    // Applying the same theme again changes nothing.
    assert!(apply_layout_colours(&mut board, &layout).is_empty());
}

#[test]
fn a_saved_theme_colour_follows_a_newer_theme_but_hand_colours_stay() {
    let mut board = Board::new();
    let mut top =
        etcharion_model::Layer::new("Top", LayerKind::Copper, etcharion_model::LayerSide::Top);
    top.colors = etcharion_model::LayerTheme::Nord.colours(etcharion_model::ColourSlot::TopCopper);
    board.push(top);
    let mut hand = etcharion_model::Layer::new(
        "Bottom",
        LayerKind::Copper,
        etcharion_model::LayerSide::Bottom,
    );
    hand.colors = etcharion_model::LayerColors {
        flash: [1, 2, 3, 255],
        draw: [4, 5, 6, 255],
    };
    board.push(hand);
    let layout = Layout {
        layer_theme: "solarized".to_owned(),
        ..Layout::default()
    };
    assert_eq!(apply_layout_colours(&mut board, &layout), vec![0]);
    assert_eq!(
        board.layers[0].colors,
        etcharion_model::LayerTheme::Solarized.colours(etcharion_model::ColourSlot::TopCopper)
    );
    assert_eq!(board.layers[1].colors.flash, [1, 2, 3, 255]);
}

#[test]
fn a_slot_override_is_applied_to_a_new_board() {
    let mut board = Board::new();
    board.push(etcharion_model::Layer::new(
        "Top",
        LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    ));
    let custom = etcharion_model::LayerColors {
        flash: [9, 8, 7, 255],
        draw: [6, 5, 4, 255],
    };
    let layout = Layout {
        layer_theme: "dracula".to_owned(),
        layer_defaults: std::collections::BTreeMap::from([("top_copper".to_owned(), custom)]),
        ..Layout::default()
    };
    assert_eq!(apply_layout_colours(&mut board, &layout), vec![0]);
    assert_eq!(board.layers[0].colors, custom);
}
