//! Style C layout checks: the three-column rule and the outline's clicks.

use super::*;
use crate::windows::help_type::MEASURE;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn en() -> Localizer {
    crate::test_support::english()
}

#[test]
fn the_help_window_has_its_own_three_column_rule() {
    use crate::windows::help_view::{
        HELP_OUTLINE_WIDTH, HELP_SIDEBAR_WIDTH, HELP_WINDOW_MAX, HELP_WINDOW_MIN, HELP_WINDOW_SIZE,
    };
    assert_eq!(HELP_WINDOW_SIZE, [1000.0, 780.0]);
    assert_eq!(HELP_WINDOW_MIN, [780.0, 520.0]);
    assert_eq!(HELP_WINDOW_MAX, [1240.0, 900.0]);
    assert_eq!(HELP_SIDEBAR_WIDTH, 220.0);
    assert_eq!(HELP_OUTLINE_WIDTH, 200.0);
    assert!((MEASURE - 532.0).abs() < 0.01);
    assert_eq!(help_remembered([10.0, 20.0, 860.0, 700.0]), None);
    assert_eq!(help_remembered([10.0, 20.0, 860.0, 520.0]), None);
    assert_eq!(
        help_remembered([40.0, 60.0, 900.0, 720.0]),
        Some([40.0, 60.0, 900.0, 720.0])
    );
}

#[test]
fn clicking_an_outline_row_reports_its_block() {
    let block_title = crate::windows::help_blocks::page(HelpTopic::Start).blocks[1].title;
    let localizer = en();
    let label = localizer.tr(block_title).to_owned();
    struct OutlineState {
        localizer: Localizer,
        clicked: Option<usize>,
    }
    let mut harness = Harness::new_ui_state(
        |ui, state: &mut OutlineState| {
            if let Some(index) =
                help_outline(ui, HelpTopic::Start, 0, &state.localizer, Theme::Dark)
            {
                state.clicked = Some(index);
            }
        },
        OutlineState {
            localizer,
            clicked: None,
        },
    );
    harness.run();
    harness.get_by_label(&label).click();
    harness.run();
    assert_eq!(harness.state().clicked, Some(1));
}
