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

/// The shortest a table row may be, in points.
///
/// The theme's control height is 18, which made a row a strip thinner than the
/// finger that has to click the field inside it: the search row was the height
/// of its glyphs and a name cell was a line of text. A row and every cell in it
/// are at least this tall, and a row never grows past it either, so the band
/// arithmetic keeps one pitch.
pub(crate) const ROW_HEIGHT: f32 = 24.0;

/// One row's height, from the theme's control height rather than a number per
/// table: a text cell, a `TextEdit` and a drag value all fit it, and the height
/// never drops below [`ROW_HEIGHT`].
pub(crate) fn row_height(ui: &egui::Ui) -> f32 {
    ui.spacing().interact_size.y.max(ROW_HEIGHT)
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
/// added to it cannot ask for more. Its control height is the cell's, so a
/// `DragValue` or a button fills the cell instead of leaving a dead strip above
/// and below the click it answers.
pub(crate) fn cell(ui: &mut egui::Ui, width: f32, height: f32) -> egui::Ui {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let mut cell = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    cell.spacing_mut().interact_size.y = height;
    cell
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

/// A single-line editor that fills the cell it is added to.
///
/// `TextEdit` is as tall as its line plus the frame, which is less than a row:
/// the strip left over answered no click, so a name could be edited only by
/// hitting the glyphs. The field takes the cell's height instead, and its width
/// is the column's.
pub(crate) fn text_edit<'a>(ui: &egui::Ui, width: f32, text: &'a mut String) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(text)
        .desired_width(width)
        .min_size(egui::vec2(width, ui.available_height()))
}

/// The dock's search row: the table's first line, as tall as a row, and the
/// whole of it is the field.
///
/// A `TextEdit` alone is a box of the theme's control height, so the row the
/// owner aimed at was a strip of 18 points and only the field's own glyphs took
/// the click; the rest of the row did nothing. The row is allocated at
/// [`row_height`] and the field fills that box, so a click anywhere on the row
/// lands in the field and focuses it.
pub(crate) fn search_row(ui: &mut egui::Ui, text: &mut String, hint: &str) -> egui::Response {
    let height = row_height(ui);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let field = text_edit(&row, rect.width(), text).hint_text(hint);
    row.add(field)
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
    use egui_kittest::kittest::Queryable;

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
    fn a_row_is_at_least_the_shortest_clickable_height() {
        // The theme's control height is 18; a row is at least `ROW_HEIGHT` and
        // the pitch the band arithmetic uses follows the same number.
        let mut harness = Harness::new_ui_state(
            |ui, seen: &mut (f32, f32, f32)| {
                crate::Theme::Dark.apply(ui.ctx());
                ui.spacing_mut().interact_size.y = 18.0;
                tighten(ui);
                *seen = (row_height(ui), row_pitch(ui), ROW_HEIGHT);
            },
            (0.0, 0.0, 0.0),
        );
        harness.run();
        let (height, pitch, shortest) = *harness.state();
        assert_eq!(shortest, 24.0, "the shortest row is 24 points");
        assert!(height >= shortest, "the row is {height:.1} points tall");
        assert!(
            (pitch - (height + ROW_GAP)).abs() < 1e-6,
            "the pitch {pitch:.1} is the row and its gap"
        );
    }

    #[test]
    fn the_band_counts_the_new_row_pitch() {
        // 24 points and a 2-point gap: a 104-point viewport holds four rows, and
        // the two-row margin on each side makes the band six.
        let pitch = ROW_HEIGHT + ROW_GAP;
        assert_eq!(visible_rows(0.0, 0.0, 104.0, pitch, 300, ROW_MARGIN), 0..6);
    }

    #[test]
    fn an_editor_fills_the_cell_it_sits_in() {
        // A `TextEdit` is shorter than a row unless it is told otherwise, and
        // the strip it leaves answered no click at all.
        let mut harness = Harness::new_ui_state(
            |ui, seen: &mut (f32, f32)| {
                crate::Theme::Dark.apply(ui.ctx());
                let height = row_height(ui);
                let mut text = String::from("R1");
                let mut name = cell(ui, 100.0, height);
                let field = text_edit(&name, 100.0, &mut text);
                *seen = (name.add(field).rect.height(), height);
            },
            (0.0, 0.0),
        );
        harness.run();
        let (field, row) = *harness.state();
        assert!(
            field >= row - 0.5,
            "the field is {field:.1} points in a {row:.1}-point cell"
        );
    }

    #[test]
    fn the_search_row_is_full_width_and_a_row_tall() {
        let mut harness = Harness::builder().with_size([260.0, 80.0]).build_ui_state(
            |ui, seen: &mut (f32, f32)| {
                crate::Theme::Dark.apply(ui.ctx());
                let mut text = String::new();
                let response = search_row(ui, &mut text, "search");
                *seen = (response.rect.width(), response.rect.height());
            },
            (0.0, 0.0),
        );
        harness.run();
        let (width, height) = *harness.state();
        assert!(height >= ROW_HEIGHT, "the row is {height:.1} points tall");
        assert!(
            width >= 240.0,
            "the row is {width:.1} points of the 260-point dock"
        );
    }

    #[test]
    fn a_click_on_the_search_row_focuses_its_field() {
        let mut harness = Harness::builder().with_size([260.0, 80.0]).build_ui_state(
            |ui, seen: &mut Option<egui::Id>| {
                crate::Theme::Dark.apply(ui.ctx());
                let mut text = String::new();
                *seen = Some(search_row(ui, &mut text, "search").id);
            },
            None,
        );
        harness.run();
        harness
            .get_by_role(egui::accesskit::Role::TextInput)
            .click();
        harness.run();
        assert_eq!(
            harness.ctx.memory(|memory| memory.focused()),
            *harness.state(),
            "a click on the row puts the keyboard in its field"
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
