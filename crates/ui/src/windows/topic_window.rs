//! The two-column window Help and Preferences share.
//!
//! A list of topics on the left, the chosen page on the right, with one set of
//! metrics: an 860 by 700 default, a 170-point list, 11.5-point topic buttons
//! that read as one row when selected, an 8.5-point muted caption above each
//! group, a search row of the same width and a pane that scrolls in a fixed
//! viewport. The two windows differ only in what they put in the columns, so a
//! change to any of these belongs here and shows in both. A save from before
//! the window grew, still holding the old 860 by 520 default, opens at the
//! current default instead: see [`migrated_old_default`].

use crate::*;

pub(crate) use super::stable_window::{RectForce, SIZE_SNAP, keep_window_rect};

/// The shared rule behind the topic size: a default, a minimum and a maximum.
pub(crate) const TOPIC_WINDOW: super::stable_window::WindowSize =
    super::stable_window::WindowSize::new(TOPIC_WINDOW_SIZE, TOPIC_WINDOW_MIN, TOPIC_WINDOW_MAX);

/// Width of the topic list, in points.
pub(crate) const TOPIC_WIDTH: f32 = 170.0;
/// Default outer size, shared by Help and Preferences.
pub(crate) const TOPIC_WINDOW_SIZE: [f32; 2] = [860.0, 700.0];
/// The default the topic windows opened at before stage 0.0.785.
///
/// A save still holding this size carries the old default, not a choice: it
/// opens the window at 180 points less height than a taller pane needs. It is
/// migrated to [`TOPIC_WINDOW_SIZE`] once, because the migrated target is what
/// the next forced opening writes back to the layout.
const OLD_TOPIC_WINDOW_SIZE: [f32; 2] = [860.0, 520.0];
/// Smallest outer size a topic window may be dragged to.
pub(crate) const TOPIC_WINDOW_MIN: [f32; 2] = [520.0, 360.0];
/// Largest outer size a remembered rectangle may restore.
pub(crate) const TOPIC_WINDOW_MAX: [f32; 2] = [1000.0, 900.0];
/// Height the window chrome adds outside the content.
///
/// A little more than the title bar and frame need, so the bounded content can
/// never ask the window to grow past its target.
const WINDOW_CHROME: f32 = 80.0;
/// Height the content spends outside the two scrolling columns.
///
/// The search row and footer are fixed parts of the content; reserving a little
/// more than they need keeps the bounded box stable when a topic or a search
/// changes the rows.
const PANE_RESERVE: f32 = 80.0;

/// The rectangle a topic window opens in.
///
/// A remembered rectangle is kept when both sides already lie inside the
/// minimum, the maximum and the screen, and differ from the default by more
/// than a few points. A size that is the old 860 by 520 default within
/// [`SIZE_SNAP`], or that is the current default within a few points, is
/// replaced by the default and centred: neither is a size the owner chose, so
/// the new default is the honest opening. Any other size is the owner's and is
/// kept where it was saved. With nothing remembered the default is centred.
/// Nothing about a topic or a search is an input here.
pub(crate) fn topic_window_rect(remembered: Option<[f32; 4]>, screen: egui::Rect) -> egui::Rect {
    TOPIC_WINDOW.open_rect(migrated_old_default(remembered), screen)
}

/// Drops a remembered size that is the pre-0.0.785 default within [`SIZE_SNAP`].
///
/// Only the exact old default qualifies. A 620 by 500 or a 1000 by 900 is a
/// resize the owner made and stays as saved, which is why this tests the size
/// and not merely "short".
fn migrated_old_default(remembered: Option<[f32; 4]>) -> Option<[f32; 4]> {
    remembered.filter(|rect| {
        (rect[2] - OLD_TOPIC_WINDOW_SIZE[0]).abs() > SIZE_SNAP
            || (rect[3] - OLD_TOPIC_WINDOW_SIZE[1]).abs() > SIZE_SNAP
    })
}

/// The fixed viewport both columns scroll in.
pub(crate) fn topic_pane_height(size: egui::Vec2) -> f32 {
    (size.y - WINDOW_CHROME - PANE_RESERVE).max(120.0)
}

/// The bounded content height: the scrolling viewport plus its fixed rows.
pub(crate) fn topic_content_height(size: egui::Vec2) -> f32 {
    topic_pane_height(size) + PANE_RESERVE
}

/// The search field, the same width and height in both windows.
pub(crate) fn topic_search(ui: &mut egui::Ui, query: &mut String, hint: &str) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(query)
            .hint_text(hint.to_owned())
            .desired_width(220.0),
    )
}

/// A topic button: one type size and one selected treatment in both windows.
pub(crate) fn topic_button(ui: &mut egui::Ui, selected: bool, label: &str) -> bool {
    // A button sized to its label starts on the same edge as the group caption
    // above it; a fixed width would centre the text instead.
    ui.add(
        egui::Button::selectable(selected, egui::RichText::new(label).size(11.5))
            .min_size(egui::vec2(0.0, 22.0)),
    )
    .clicked()
}

/// A muted caption above a run of topics or settings.
pub(crate) fn topic_group_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(8.5)
            .color(egui::Color32::from_gray(120)),
    );
}

/// One row of the topic list, already localised.
pub(crate) struct TopicRow {
    /// The caption this row sits under.
    pub(crate) group: String,
    /// The topic's own name.
    pub(crate) title: String,
    /// Whether this is the page in front.
    pub(crate) selected: bool,
}

/// The topic list with Help's captions, spacing and buttons.
///
/// Returns the index of the row that was clicked.
pub(crate) fn topic_rows(ui: &mut egui::Ui, rows: &[TopicRow]) -> Option<usize> {
    let mut group = "";
    let mut picked = None;
    for (index, row) in rows.iter().enumerate() {
        if row.group != group {
            if !group.is_empty() {
                ui.add_space(6.0);
            }
            group = &row.group;
            topic_group_label(ui, &row.group);
        }
        if topic_button(ui, row.selected, &row.title) {
            picked = Some(index);
        }
    }
    picked
}

/// The page title, the divider under it and the gap before the content.
pub(crate) fn topic_page_heading(ui: &mut egui::Ui, title: impl Into<egui::RichText>) {
    ui.heading(title);
    ui.separator();
    ui.add_space(6.0);
}

/// A sub-heading inside a page, in Help's small muted type.
pub(crate) fn topic_subheading(ui: &mut egui::Ui, text: &str, colour: egui::Color32) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(8.5)
            .color(colour),
    );
}

/// The left column: a fixed-width topic list that scrolls on its own.
///
/// Called inside the caller's `ui.horizontal_top`, before the separator and
/// [`topic_pane`], so both windows open the same geometry.
pub(crate) fn topic_list_column(
    ui: &mut egui::Ui,
    id: &str,
    height: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    ui.vertical(|ui| {
        ui.set_width(TOPIC_WIDTH);
        column_scroll(ui, id, height, add);
    });
}

/// The right column: the page, scrolling on its own under the same padding.
pub(crate) fn topic_pane(
    ui: &mut egui::Ui,
    id: &str,
    height: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    ui.vertical(|ui| column_scroll(ui, id, height, add));
}

/// One column's scroll area with its fixed viewport.
fn column_scroll(ui: &mut egui::Ui, id: &str, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, add);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame of a probe window that starts tall, as egui's memory does.
    struct Probe {
        force: RectForce,
        seen: Option<egui::Rect>,
    }

    fn probe(ui: &mut egui::Ui, state: &mut Probe) {
        let target = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(860.0, 700.0));
        let tall = egui::Rect::from_min_size(target.min, egui::vec2(860.0, 940.0));
        let mut open = true;
        let forced = state.force.step(open, target);
        let mut window = egui::Window::new("topic-window-probe")
            .id(egui::Id::new("topic-window-probe"))
            .resizable(true)
            .default_rect(tall);
        if forced {
            window = window.fixed_pos(target.min).fixed_size(target.size());
        }
        let shown = window.open(&mut open).show(ui.ctx(), |ui| {
            let content = topic_content_height(target.size());
            ui.set_min_height(content);
            ui.set_max_height(content);
            ui.allocate_space(egui::vec2(10.0, 10.0));
        });
        if let Some(inner) = shown {
            let rect = inner.response.rect;
            state.seen = Some(rect);
            let _ = keep_window_rect(
                &mut state.force,
                TOPIC_WINDOW,
                Some([rect.min.x, rect.min.y, rect.width(), rect.height()]),
                target,
                forced,
                ui.ctx().content_rect(),
            );
        }
    }

    #[test]
    fn the_old_860_by_520_default_migrates_to_the_tall_default_centred() {
        let monitor = screen();
        let rect = topic_window_rect(Some([10.0, 20.0, 860.0, 520.0]), monitor);
        assert_eq!(
            rect.size(),
            egui::vec2(TOPIC_WINDOW_SIZE[0], TOPIC_WINDOW_SIZE[1]),
            "the old default did not become the new one"
        );
        assert_eq!(
            rect.center(),
            monitor.center(),
            "the migration did not centre"
        );
    }

    #[test]
    fn a_rect_within_a_few_points_of_the_old_default_still_migrates() {
        let monitor = screen();
        let rect = topic_window_rect(Some([10.0, 20.0, 856.0, 516.0]), monitor);
        assert_eq!(
            rect.size(),
            egui::vec2(TOPIC_WINDOW_SIZE[0], TOPIC_WINDOW_SIZE[1])
        );
        assert_eq!(rect.center(), monitor.center());
    }

    #[test]
    fn a_remembered_size_the_owner_chose_is_left_alone() {
        let monitor = screen();
        for kept in [[40.0, 60.0, 620.0, 500.0], [40.0, 60.0, 1000.0, 900.0]] {
            let rect = topic_window_rect(Some(kept), monitor);
            assert_eq!(
                rect,
                egui::Rect::from_min_size(
                    egui::pos2(kept[0], kept[1]),
                    egui::vec2(kept[2], kept[3])
                ),
                "{:?} was migrated or moved",
                [kept[2], kept[3]]
            );
        }
    }

    fn screen() -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1080.0))
    }

    #[test]
    fn a_tall_remembered_window_reaches_the_target_height_in_two_frames() {
        let probe_state = Probe {
            force: RectForce::default(),
            seen: None,
        };
        let mut harness = egui_kittest::Harness::builder()
            .with_size([1000.0, 1000.0])
            .build_ui_state(probe, probe_state);
        for _ in 0..4 {
            harness.run();
        }
        let rect = harness.state().seen.expect("the probe window was shown");
        let outer = harness.state().force.outer_rect(rect);
        assert!(
            harness.state().force.settled(),
            "the forced frames never ended"
        );
        assert!(
            (outer.height() - 700.0).abs() <= 2.0,
            "the window stayed at {} points tall",
            outer.height()
        );
        assert!((rect.width() - 860.0).abs() <= 2.0);
    }
}
