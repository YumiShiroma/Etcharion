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

/// Tracks the open transition of a topic window.
///
/// egui restores a window rectangle from its own memory by `Id`, and
/// `default_rect` only applies when no stored state exists. The window is
/// therefore forced to the computed rect while the rect egui reported differs
/// from the target; the forced frame overwrites that memory, and once the
/// reported rect matches the target the force stops so dragging works.
#[derive(Debug, Default)]
pub(crate) struct RectForce {
    /// Whether the window was open last frame.
    was_open: bool,
    /// Whether the reported rect differed on the previous frame.
    force_next: bool,
    /// Whether the reported rect has matched the target since opening.
    converged: bool,
    /// Height of the title bar: the reported rect excludes it.
    chrome: f32,
}

impl RectForce {
    /// Whether this frame must force the target rect.
    pub(crate) fn step(&mut self, open: bool) -> bool {
        if !open {
            self.was_open = false;
            self.force_next = false;
            self.converged = false;
            return false;
        }
        let forcing = !self.was_open || (!self.converged && self.force_next);
        self.was_open = true;
        self.force_next = false;
        forcing
    }

    /// Records the rect egui reported after the frame was shown.
    ///
    /// The reported rect excludes the title bar, so a forced frame teaches the
    /// chrome height and every comparison adds it back. A mismatch of more
    /// than two points schedules another forced frame; once the outer height
    /// matches, the user owns the size and a later resize is not fought.
    pub(crate) fn observe(&mut self, shown: egui::Rect, target: egui::Rect, forced: bool) {
        if forced {
            let learned = target.height() - shown.height();
            if learned > 0.0 && learned <= 120.0 {
                self.chrome = learned;
            }
        }
        if self.converged {
            return;
        }
        let outer_height = shown.height() + self.chrome;
        let off = (shown.width() - target.width()).abs() > 2.0
            || (outer_height - target.height()).abs() > 2.0;
        if off {
            self.force_next = true;
        } else {
            self.converged = true;
        }
    }

    /// The outer rectangle: the reported one with the title bar added back.
    pub(crate) fn outer_rect(&self, shown: egui::Rect) -> egui::Rect {
        egui::Rect::from_min_size(
            shown.min,
            egui::vec2(shown.width(), shown.height() + self.chrome),
        )
    }

    /// Whether the reported rect has matched the target since opening.
    pub(crate) fn settled(&self) -> bool {
        self.converged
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
        let target = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(860.0, 520.0));
        let tall = egui::Rect::from_min_size(target.min, egui::vec2(860.0, 900.0));
        let mut open = true;
        let mut window = egui::Window::new("topic-window-probe")
            .id(egui::Id::new("topic-window-probe"))
            .resizable(true)
            .default_rect(tall);
        let forced = state.force.step(open);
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
            state.force.observe(rect, target, forced);
        }
    }

    #[test]
    fn a_tall_remembered_window_converges_to_the_target_height() {
        // Start as if the window had been open: the tall default is what
        // egui's own memory reports, and only the repeated force can replace it.
        let probe_state = Probe {
            force: RectForce {
                was_open: true,
                force_next: false,
                converged: false,
                chrome: 0.0,
            },
            seen: None,
        };
        let mut harness = egui_kittest::Harness::builder()
            .with_size([1000.0, 1000.0])
            .build_ui_state(probe, probe_state);
        for _ in 0..3 {
            harness.run();
        }
        let rect = harness.state().seen.expect("the probe window was shown");
        let outer = harness.state().force.outer_rect(rect);
        assert!(
            (outer.height() - 520.0).abs() <= 2.0,
            "the window stayed at {} points tall",
            outer.height()
        );
        assert!((rect.width() - 860.0).abs() <= 2.0);
    }
}
