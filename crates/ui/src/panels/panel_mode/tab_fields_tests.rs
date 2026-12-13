//! The Cells selector's test: `This one` keeps the clicked board.
//!
//! Kept beside `tab_fields.rs` and compiled as its `tests` module, so the
//! selector stays private while still drawn through egui without a shell.

use super::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// The Cells selector drawn on its own.
struct CellsProbe {
    cell: etcharion_ops::Cell,
    picked: Option<etcharion_ops::Cell>,
}

fn draw_cells(ui: &mut egui::Ui, state: &mut CellsProbe) {
    crate::Theme::Dark.apply(ui.ctx());
    let localizer = crate::test_support::english();
    if let Some(picked) = cells_row(ui, &localizer, Theme::Dark, state.cell, 1) {
        state.picked = Some(picked);
    }
}

#[test]
fn this_one_narrows_a_pattern_to_the_clicked_cell() {
    let mut harness = Harness::new_ui_state(
        draw_cells,
        CellsProbe {
            cell: etcharion_ops::Cell::All,
            picked: None,
        },
    );
    harness.run();
    assert!(
        harness
            .query_by_label("the tab repeats in every cell")
            .is_none(),
        "the hint is a hover, not a row"
    );
    harness.get_by_label("This one").click();
    harness.run();
    assert_eq!(
        harness.state().picked,
        Some(etcharion_ops::Cell::Index(1)),
        "This one keeps the clicked cell"
    );
    harness.state_mut().cell = etcharion_ops::Cell::Index(1);
    harness.run();
    harness.get_by_label("All").click();
    harness.run();
    assert_eq!(harness.state().picked, Some(etcharion_ops::Cell::All));
    let ru = Localizer::new("ru").expect("the test locale loads");
    for key in [
        "panel-tab-cells",
        "panel-tab-cells-all",
        "panel-tab-cells-one",
        "panel-tab-cells-hint",
    ] {
        assert!(!ru.tr(key).starts_with('⟦'), "{key} is missing in ru");
    }
}
