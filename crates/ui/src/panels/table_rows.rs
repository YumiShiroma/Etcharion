//! Row metrics and the visible band of a table.
//!
//! A table cell has to be able to say "this wide, no wider". `Ui::add_sized`
//! cannot: it lays the widget out with a justified layout, so the frame it hands
//! back is the available width rather than the requested one, and a `TextEdit`
//! takes its own `text_edit_width` (280 points) inside it. That is how typing a
//! part name used to widen the grid, the grid the dock's content-sized area, and
//! with it every row on the way. The cells here are allocated exactly, and the
//! widget is placed inside that box, so a long value stays in its column.
//!
//! The second job is the row band. An ODB++ job can carry hundreds of parts, and
//! a list that builds every row on every frame relays out all of them on each
//! keystroke. [`visible_rows`] answers the part a test can pin without a window:
//! which rows a clip rectangle and a row pitch put on screen.

use core::ops::Range;

use eframe::egui;

/// Space between two rows, in points. The row height already carries the
/// breathing room a grid's cell padding used to add.
const ROW_GAP: f32 = 2.0;

/// Rows built beyond the visible band on each side, so a small scroll does not
/// build a fresh set on the next frame.
const ROW_MARGIN: usize = 2;

/// One row's height, from the theme's control height rather than a number per
/// table: a text cell, a `TextEdit` and a drag value all fit it.
pub(crate) fn row_height(ui: &egui::Ui) -> f32 {
    ui.spacing().interact_size.y
}

/// A caption row's height, from the theme's small text.
pub(crate) fn header_height(ui: &egui::Ui) -> f32 {
    ui.text_style_height(&egui::TextStyle::Small) + 3.0
}

/// The distance from one row's top to the next one's.
pub(crate) fn row_pitch(ui: &egui::Ui) -> f32 {
    row_height(ui) + ui.spacing().item_spacing.y
}

/// Gives a table the row gap its band arithmetic assumes.
pub(crate) fn tighten(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = ROW_GAP;
}

/// An empty box of exactly `width` by `height` for one cell.
///
/// The returned ui has that box as its whole available space, so the widget
/// added to it cannot ask for more.
pub(crate) fn cell(ui: &mut egui::Ui, width: f32, height: f32) -> egui::Ui {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    )
}

/// One row of a table, of a height the caller decides rather than the tallest
/// widget inside it: a row must not change its pitch when a cell wraps.
pub(crate) fn row(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), height),
        egui::Layout::left_to_right(egui::Align::Center),
        add,
    );
}

/// The rows a clip band shows, from the top of the first row, the pitch and the
/// row count.
///
/// A list shorter than the band is built whole; a list scrolled past its end
/// shows its last page rather than an empty stretch, which is what a search that
/// filtered rows away under a large offset needs; a band above the list builds
/// nothing.
pub(crate) fn visible_rows(
    top: f32,
    clip_min: f32,
    clip_max: f32,
    pitch: f32,
    rows: usize,
    margin: usize,
) -> Range<usize> {
    if rows == 0
        || pitch <= 0.0
        || !top.is_finite()
        || !clip_min.is_finite()
        || !clip_max.is_finite()
        || clip_max <= top
    {
        return 0..0;
    }
    let first = ((clip_min - top) / pitch).floor().max(0.0) as usize;
    let last = ((clip_max - top) / pitch).ceil().max(0.0) as usize;
    let first = first.saturating_sub(margin);
    let last = last.saturating_add(margin);
    if last > rows {
        // The offset points past the list - a search widened it back, or a tall
        // table got shorter. Build the end of it, not a band of skipped rows.
        let count = last - first;
        return rows.saturating_sub(count)..rows;
    }
    first..last
}

/// The band's rows and the space the rows above and below it take.
///
/// The two spacers keep the content as tall as the whole list, so the scroll
/// area's bar and offset still describe three hundred rows while only the
/// visible ones are built.
pub(crate) fn band(ui: &mut egui::Ui, rows: usize) -> (Range<usize>, f32, f32) {
    let pitch = row_pitch(ui);
    let clip = ui.clip_rect();
    let range = visible_rows(
        ui.cursor().top(),
        clip.min.y,
        clip.max.y,
        pitch,
        rows,
        ROW_MARGIN,
    );
    let leading = range.start as f32 * pitch;
    let trailing = (rows - range.end) as f32 * pitch;
    (range, leading, trailing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;

    #[test]
    fn a_long_value_cannot_widen_its_cell() {
        // The reported defect: the name cell grew with the text, the grid with
        // the cell, the dock with the grid, and every keystroke relayed out the
        // whole table.
        let mut harness = Harness::new_ui_state(
            |ui, width: &mut f32| {
                crate::Theme::Dark.apply(ui.ctx());
                let mut text =
                    String::from("a component name long enough to overflow a hundred points");
                let mut cell = cell(ui, 100.0, row_height(ui));
                let response = cell.add(
                    egui::TextEdit::singleline(&mut text)
                        .desired_width(100.0)
                        .clip_text(true),
                );
                *width = response.rect.width();
            },
            f32::NAN,
        );
        harness.run();
        let width = *harness.state();
        assert!(
            width <= 100.5,
            "the cell asked for 100 points and drew {width:.1}"
        );
    }

    #[test]
    fn a_tall_cell_does_not_move_the_column_after_it() {
        // A row built on its own still lines up: the columns are boxes of a
        // fixed width, so a two-line name cannot shift the next column.
        let mut harness = Harness::new_ui_state(
            |ui, starts: &mut [f32; 2]| {
                crate::Theme::Dark.apply(ui.ctx());
                let height = row_height(ui);
                for (start, text) in starts.iter_mut().zip(["short", "two\nlines"]) {
                    row(ui, height, |ui| {
                        let mut name = cell(ui, 60.0, height);
                        name.add(egui::Label::new(text).wrap());
                        let next = cell(ui, 60.0, height);
                        *start = next.min_rect().min.x;
                    });
                }
            },
            [0.0; 2],
        );
        harness.run();
        let starts = *harness.state();
        assert!(
            (starts[0] - starts[1]).abs() < 0.5,
            "the second column moved: {starts:?}"
        );
    }

    #[test]
    fn an_empty_list_builds_no_rows() {
        assert_eq!(visible_rows(0.0, 0.0, 400.0, 20.0, 0, 2), 0..0);
    }

    #[test]
    fn a_list_shorter_than_the_viewport_is_built_whole() {
        assert_eq!(visible_rows(0.0, 0.0, 400.0, 20.0, 5, 2), 0..5);
    }

    #[test]
    fn the_band_keeps_a_margin_of_rows_on_both_sides() {
        assert_eq!(visible_rows(0.0, 400.0, 500.0, 20.0, 100, 2), 18..27);
    }

    #[test]
    fn scrolling_to_the_end_reaches_the_last_row() {
        let range = visible_rows(0.0, 1800.0, 2000.0, 20.0, 100, 2);
        assert_eq!(range.end, 100, "the last row is built");
        assert!(range.start < 100, "and the page before it: {range:?}");
    }

    #[test]
    fn a_filtered_list_shorter_than_the_offset_shows_its_rows() {
        // The search left five rows while the offset is at row sixty: the band
        // must still build rows, or the table is an empty stretch until the
        // scroll area clamps on the next frame.
        assert_eq!(visible_rows(0.0, 1200.0, 1400.0, 20.0, 5, 2), 0..5);
    }

    #[test]
    fn a_band_above_the_list_builds_nothing() {
        assert_eq!(visible_rows(0.0, -50.0, -10.0, 20.0, 100, 2), 0..0);
    }
}
