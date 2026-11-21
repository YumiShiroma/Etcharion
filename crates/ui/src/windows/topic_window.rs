//! The two-column window Help and Preferences share.
//!
//! A list of topics on the left, the chosen page on the right, with one set of
//! metrics: an 860 by 520 default, a 170-point list, 11.5-point topic buttons
//! that read as one row when selected, an 8.5-point muted caption above each
//! group, a search row of the same width and a pane that scrolls in a fixed
//! viewport. The two windows differ only in what they put in the columns, so a
//! change to any of these belongs here and shows in both.

use crate::*;

/// Width of the topic list, in points.
pub(crate) const TOPIC_WIDTH: f32 = 170.0;
/// Default outer size, shared by Help and Preferences.
pub(crate) const TOPIC_WINDOW_SIZE: [f32; 2] = [860.0, 520.0];
/// Smallest outer size a topic window may be dragged to.
pub(crate) const TOPIC_WINDOW_MIN: [f32; 2] = [520.0, 360.0];
/// Largest outer size a remembered rectangle may restore.
pub(crate) const TOPIC_WINDOW_MAX: [f32; 2] = [900.0, 720.0];
/// A remembered size this close to the default is the default.
///
/// Two windows opened one after the other must line up: a few points of drift
/// from an older save would otherwise leave their panes at different heights.
const SIZE_SNAP: f32 = 8.0;
/// Height the window spends outside the two scrolling columns.
///
/// The title bar, frame, search row and footer are fixed parts of the window;
/// reserving a little more than they need means the content never asks the
/// window to grow, so a topic switch or a search cannot resize it.
const PANE_RESERVE: f32 = 140.0;

/// Tracks the open transition of a topic window.
///
/// egui restores a window rectangle from its own memory by `Id`, and
/// `default_rect` only applies when no stored state exists. The window is
/// therefore forced to the computed rect on the frame it opens and left alone
/// afterwards, so resizing works normally from the next frame.
#[derive(Debug, Default)]
pub(crate) struct RectForce {
    /// Whether the window was open last frame.
    was_open: bool,
}

impl RectForce {
    /// Whether this frame is the first of an opening.
    pub(crate) fn step(&mut self, open: bool) -> bool {
        let forcing = open && !self.was_open;
        self.was_open = open;
        forcing
    }
}

/// The rectangle a topic window opens in.
///
/// A remembered rectangle is kept when both sides already lie inside the
/// minimum, the maximum and the screen, and differ from the default by more
/// than a few points. A size that has to be clamped, or that is the default
/// within [`SIZE_SNAP`], is replaced by the default and centred, because the
/// saved top-left belonged to a frame of another size. With nothing remembered
/// the default is centred. Nothing about a topic or a search is an input here.
pub(crate) fn topic_window_rect(remembered: Option<[f32; 4]>, screen: egui::Rect) -> egui::Rect {
    let default = egui::vec2(TOPIC_WINDOW_SIZE[0], TOPIC_WINDOW_SIZE[1]);
    let Some([x, y, saved_w, saved_h]) = remembered else {
        return egui::Rect::from_center_size(screen.center(), default);
    };
    let clamped = egui::vec2(
        clamp_side(
            saved_w,
            TOPIC_WINDOW_MIN[0],
            TOPIC_WINDOW_MAX[0],
            screen.width(),
        ),
        clamp_side(
            saved_h,
            TOPIC_WINDOW_MIN[1],
            TOPIC_WINDOW_MAX[1],
            screen.height(),
        ),
    );
    let size = if (clamped.x - default.x).abs() <= SIZE_SNAP
        && (clamped.y - default.y).abs() <= SIZE_SNAP
    {
        default
    } else {
        clamped
    };
    if size == egui::vec2(saved_w, saved_h) {
        egui::Rect::from_min_size(egui::pos2(x, y), size)
    } else {
        egui::Rect::from_center_size(screen.center(), size)
    }
}

/// One side of a remembered size, kept between the minimum, the maximum and
/// the screen. A screen smaller than the minimum still wins.
fn clamp_side(value: f32, min: f32, max: f32, screen: f32) -> f32 {
    value.max(min).min(max).min(screen)
}

/// The fixed viewport both columns scroll in.
pub(crate) fn topic_pane_height(size: egui::Vec2) -> f32 {
    (size.y - PANE_RESERVE).max(120.0)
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
