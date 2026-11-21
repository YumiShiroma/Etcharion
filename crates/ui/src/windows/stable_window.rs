//! One stable outer size for the floating windows laid out like dialogs.
//!
//! Help and Preferences gave their size a rule: a default, a minimum, a maximum,
//! and a remembered rectangle that is clamped, snapped and forced onto the frame
//! the window opens on. The windows here — Reports, Shortcuts, Datum and Quick
//! part — put rows, a table or a warning in the same frame, so they follow the
//! same rule instead of sizing themselves to whatever today's contents are.
//!
//! A window only ever grows: egui keeps the largest content it has seen as the
//! size it wants. Bounding the content to [`bound_content`] is what stops a
//! longer tab, a search hit or the Quick part warning from making the frame
//! taller, and a remembered rectangle is replaced by the default when it has to
//! be clamped, because the saved top-left belonged to a frame of another size.

use crate::*;

/// Height the window chrome and frame add outside the content.
///
/// A little more than the title bar and margins need, so the bounded content can
/// never ask the window to grow past its target.
const WINDOW_CHROME: f32 = 72.0;
/// Width the frame adds outside the content, the same reserve on every side.
const WINDOW_FRAME: f32 = 24.0;
/// A remembered size this close to the default is the default.
///
/// Two windows opened one after the other must line up: a few points of drift
/// from an older save would otherwise leave their panes at different heights.
const SIZE_SNAP: f32 = 8.0;

/// A window's stable size: what it opens at, and the smallest and largest frame
/// a remembered rectangle or a drag may reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WindowSize {
    /// Outer size the window opens at when nothing is remembered.
    pub(crate) default: [f32; 2],
    /// Smallest outer size.
    pub(crate) min: [f32; 2],
    /// Largest outer size.
    pub(crate) max: [f32; 2],
}

impl WindowSize {
    /// A size from its three outer measurements.
    pub(crate) const fn new(default: [f32; 2], min: [f32; 2], max: [f32; 2]) -> Self {
        Self { default, min, max }
    }

    /// The rectangle the window opens in, from the saved one and the screen.
    pub(crate) fn open_rect(&self, remembered: Option<[f32; 4]>, screen: egui::Rect) -> egui::Rect {
        stable_rect(remembered, screen, self.default, self.min, self.max)
    }

    /// The rectangle Layout keeps: the target, never the rect egui reported.
    pub(crate) fn saved(&self, target: egui::Rect) -> [f32; 4] {
        [target.min.x, target.min.y, target.width(), target.height()]
    }
}

/// Tracks the open transition of a window with a forced size.
///
/// egui restores a window rectangle from its own memory by `Id`, and
/// `default_rect` only applies when no stored state exists. The window is
/// therefore forced to the computed rect while the rect egui reported differs
/// from the target; the forced frame overwrites that memory, and once the
/// reported rect matches the target the force stops so dragging works.
#[derive(Debug, Default)]
pub(crate) struct RectForce {
    /// Whether the window was open last frame.
    pub(crate) was_open: bool,
    /// Whether the reported rect differed on the previous frame.
    pub(crate) force_next: bool,
    /// Whether the reported rect has matched the target since opening.
    pub(crate) converged: bool,
    /// Height of the title bar: the reported rect excludes it.
    pub(crate) chrome: f32,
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

/// The rectangle a window opens in.
///
/// A remembered rectangle is kept when both sides already lie inside the
/// minimum, the maximum and the screen, and differ from the default by more
/// than a few points. A size that has to be clamped, or that is the default
/// within [`SIZE_SNAP`], is replaced by the default and centred, because the
/// saved top-left belonged to a frame of another size. With nothing remembered
/// the default is centred. Nothing about the window's contents is an input.
pub(crate) fn stable_rect(
    remembered: Option<[f32; 4]>,
    screen: egui::Rect,
    default: [f32; 2],
    min: [f32; 2],
    max: [f32; 2],
) -> egui::Rect {
    let default = egui::vec2(default[0], default[1]);
    let Some([x, y, saved_w, saved_h]) = remembered else {
        return egui::Rect::from_center_size(screen.center(), default);
    };
    let clamped = egui::vec2(
        clamp_side(saved_w, min[0], max[0], screen.width()),
        clamp_side(saved_h, min[1], max[1], screen.height()),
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

/// The window at its target size, before it is shown.
///
/// The target comes from [`WindowSize::open_rect`]; the forced frame keeps the
/// title bar too, and the content has to be bounded with [`bound_content`] so a
/// longer page cannot raise the size egui remembers for the next frame.
pub(crate) fn sized_window(
    title: impl Into<egui::WidgetText>,
    id: &'static str,
    size: WindowSize,
    target: egui::Rect,
    forcing: bool,
) -> egui::Window<'static> {
    let window = window_above_chrome(title)
        .id(egui::Id::new(("floating-window", id)))
        .resizable(true)
        .default_rect(target)
        .min_size(size.min)
        .max_size(size.max);
    if forcing {
        window.fixed_pos(target.min).fixed_size(target.size())
    } else {
        window
    }
}

/// Bounds the content to the target's inside and returns the content height.
///
/// egui sizes a window to the largest content it has seen, so a tab with more
/// rows, a search that lists different rows or a warning that replaces a form
/// would each leave the frame taller than the one before. The bounded content
/// cannot ask for more than the target; anything longer scrolls inside it.
pub(crate) fn bound_content(ui: &mut egui::Ui, target: egui::Rect) -> f32 {
    let size = egui::vec2(
        (target.width() - WINDOW_FRAME).max(120.0),
        (target.height() - WINDOW_CHROME).max(120.0),
    );
    ui.set_min_size(size);
    ui.set_max_size(size);
    size.y
}

/// Reads the rect egui reported and returns what Layout keeps for the window.
///
/// The saved rect is the target, never the reported one: egui's rect carries the
/// frame and the title bar, so writing it back made the saved size drift. Once
/// the target has settled, a larger or smaller reported rect is the user
/// dragging an edge; that rect is clamped and snapped like a remembered one, so
/// a resize is kept without egui's chrome.
pub(crate) fn keep_window_rect(
    force: &mut RectForce,
    size: WindowSize,
    reported: Option<[f32; 4]>,
    target: egui::Rect,
    forcing: bool,
    screen: egui::Rect,
) -> [f32; 4] {
    let keep = size.saved(target);
    let Some([x, y, width, height]) = reported else {
        return keep;
    };
    let area = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(width, height));
    force.observe(area, target, forcing);
    let outer = force.outer_rect(area);
    if !forcing
        && force.settled()
        && ((outer.width() - target.width()).abs() > 2.0
            || (outer.height() - target.height()).abs() > 2.0)
    {
        let resized = size.open_rect(
            Some([outer.min.x, outer.min.y, outer.width(), outer.height()]),
            screen,
        );
        return size.saved(resized);
    }
    keep
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;

    fn screen() -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 1000.0))
    }

    fn probe() -> WindowSize {
        WindowSize::new([470.0, 540.0], [380.0, 340.0], [760.0, 820.0])
    }

    #[test]
    fn an_oversized_remembered_rect_is_clamped_and_centred() {
        let rect = probe().open_rect(Some([0.0, 0.0, 2400.0, 2000.0]), screen());
        assert_eq!(rect.size(), egui::vec2(760.0, 820.0));
        assert_eq!(rect.center(), screen().center(), "a clamped size recentres");
    }

    #[test]
    fn an_undersized_remembered_rect_is_raised_to_the_minimum() {
        let rect = probe().open_rect(Some([30.0, 40.0, 200.0, 150.0]), screen());
        assert_eq!(rect.size(), egui::vec2(380.0, 340.0));
        assert_eq!(rect.center(), screen().center());
    }

    #[test]
    fn a_remembered_rect_inside_the_bounds_is_kept() {
        let remembered = [120.0, 90.0, 600.0, 700.0];
        let rect = probe().open_rect(Some(remembered), screen());
        assert_eq!(rect.min, egui::pos2(120.0, 90.0));
        assert_eq!(rect.size(), egui::vec2(600.0, 700.0));
    }

    #[test]
    fn a_near_default_size_snaps_to_the_default_and_recentres() {
        let rect = probe().open_rect(Some([10.0, 20.0, 475.0, 536.0]), screen());
        assert_eq!(rect.size(), egui::vec2(470.0, 540.0));
        assert_eq!(rect.center(), screen().center());
    }

    /// A probe that runs the force-and-keep flow of a real window.
    struct Forced {
        size: WindowSize,
        force: RectForce,
        seen: Option<egui::Rect>,
    }

    fn forced_probe(ui: &mut egui::Ui, state: &mut Forced) {
        let target = state.size.open_rect(None, ui.ctx().content_rect());
        // The tall frame egui's own memory would report after a session on a
        // bigger screen; only the repeated force can replace it.
        let tall = egui::Rect::from_min_size(target.min, egui::vec2(target.width(), 900.0));
        let mut open = true;
        let forcing = state.force.step(open);
        let window = sized_window("forced-probe", "forced", state.size, target, forcing)
            .default_rect(tall)
            .open(&mut open);
        let shown = window.show(ui.ctx(), |ui| {
            let content = bound_content(ui, target);
            ui.add_space((content - 40.0).max(20.0));
        });
        let keep = keep_window_rect(
            &mut state.force,
            state.size,
            window_rect(&shown),
            target,
            forcing,
            ui.ctx().content_rect(),
        );
        let _ = keep;
        state.seen = shown.map(|inner| inner.response.rect);
    }

    #[test]
    fn a_tall_remembered_frame_converges_to_the_target() {
        let mut harness = Harness::builder()
            .with_size([1000.0, 1000.0])
            .build_ui_state(
                forced_probe,
                Forced {
                    size: probe(),
                    // As if the window was open last frame at the tall rect.
                    force: RectForce {
                        was_open: true,
                        force_next: false,
                        converged: false,
                        chrome: 0.0,
                    },
                    seen: None,
                },
            );
        for _ in 0..3 {
            harness.run();
        }
        let state = harness.state();
        let rect = state.seen.expect("the probe window was shown");
        let outer = state.force.outer_rect(rect);
        assert!(
            state.force.settled(),
            "the force never converged to the target"
        );
        assert!(
            (outer.height() - 540.0).abs() <= 2.0,
            "the frame stayed at {} points tall",
            outer.height()
        );
        assert!((rect.width() - 470.0).abs() <= 2.0);
    }

    #[test]
    fn nothing_remembered_opens_the_default_centred() {
        let rect = probe().open_rect(None, screen());
        assert_eq!(rect.size(), egui::vec2(470.0, 540.0));
        assert_eq!(rect.center(), screen().center());
    }

    #[test]
    fn a_screen_smaller_than_the_minimum_wins() {
        let tiny = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(300.0, 240.0));
        let rect = probe().open_rect(Some([0.0, 0.0, 900.0, 900.0]), tiny);
        assert_eq!(rect.width(), 300.0);
        assert_eq!(rect.height(), 240.0);
    }

    /// The four windows this rule was added for, with the sizes they now open at.
    #[test]
    fn every_content_sized_window_has_its_stated_size() {
        let table = [
            (
                "reports",
                crate::windows::reports::REPORTS_WINDOW,
                [760.0, 520.0],
                [600.0, 380.0],
                [1100.0, 780.0],
            ),
            (
                "shortcuts",
                crate::windows::shortcuts::SHORTCUTS_WINDOW,
                [470.0, 540.0],
                [380.0, 340.0],
                [760.0, 820.0],
            ),
            (
                "datum",
                crate::windows::datum::DATUM_WINDOW,
                [400.0, 320.0],
                [340.0, 260.0],
                [560.0, 480.0],
            ),
            (
                "quick",
                crate::windows::quick::QUICK_WINDOW,
                [392.0, 260.0],
                [360.0, 220.0],
                [520.0, 420.0],
            ),
        ];
        for (name, size, default, min, max) in table {
            assert_eq!(size.default, default, "{name} default");
            assert_eq!(size.min, min, "{name} minimum");
            assert_eq!(size.max, max, "{name} maximum");
            assert!(default[0] <= max[0] && default[1] <= max[1], "{name}");
            assert!(min[0] <= default[0] && min[1] <= default[1], "{name}");
            // With nothing remembered the window opens at its default …
            let opened = size.open_rect(None, screen());
            assert_eq!(opened.size(), egui::vec2(default[0], default[1]), "{name}");
            // … and an oversized remembered rect cannot bring back a tall frame.
            let clamped = size.open_rect(Some([0.0, 0.0, 4000.0, 4000.0]), screen());
            assert_eq!(
                clamped.size(),
                egui::vec2(max[0], max[1]),
                "{name} clamped to maximum"
            );
        }
    }

    /// A probe window over `size` whose content height follows `extra`.
    struct Probe {
        size: WindowSize,
        extra: f32,
    }

    fn probe_window(ui: &mut egui::Ui, state: &mut Probe) {
        let target = state.size.open_rect(None, ui.ctx().content_rect());
        let mut open = true;
        let window = sized_window("stable-window-probe", "stable", state.size, target, false)
            .open(&mut open);
        window.show(ui.ctx(), |ui| {
            let content = bound_content(ui, target);
            // A page longer than the frame scrolls inside it, the way the
            // reports table and the shortcut list do.
            egui::ScrollArea::vertical()
                .id_salt("stable-window-probe-page")
                .max_height((content - 20.0).max(60.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // The form and the warning differ only in how much they draw.
                    ui.add_space(state.extra);
                });
        });
    }

    /// The probe window's frame, as egui itself remembers it.
    fn shown_rect(harness: &Harness<'_, Probe>) -> egui::Rect {
        let id = egui::Id::new(("floating-window", "stable"));
        harness
            .ctx
            .memory(|memory| memory.area_rect(id))
            .expect("the probe window was shown")
    }

    #[test]
    fn a_longer_page_does_not_grow_the_window() {
        let size = WindowSize::new([470.0, 540.0], [380.0, 340.0], [760.0, 820.0]);
        let mut harness = Harness::builder()
            .with_size([1000.0, 900.0])
            .build_ui_state(probe_window, Probe { size, extra: 10.0 });
        harness.run();
        let short = shown_rect(&harness).size();
        harness.state_mut().extra = 900.0;
        harness.run();
        let long = shown_rect(&harness).size();
        assert_eq!(long, short, "a page past the frame made it taller");
        assert!(
            long.y <= size.max[1] + 2.0,
            "the frame passed its maximum: {}",
            long.y
        );
    }

    #[test]
    fn a_quick_part_state_change_keeps_the_window_size() {
        let size = crate::windows::quick::QUICK_WINDOW;
        let mut harness = Harness::builder()
            .with_size([1000.0, 900.0])
            .build_ui_state(probe_window, Probe { size, extra: 26.0 });
        let mut rects = Vec::new();
        for extra in [26.0_f32, 140.0, 26.0] {
            harness.state_mut().extra = extra;
            harness.run();
            rects.push(shown_rect(&harness).size());
        }
        assert_eq!(
            rects[0], rects[1],
            "the warning changed the width or height"
        );
        assert_eq!(rects[0], rects[2], "the form came back at another size");
        assert_eq!(
            rects[1].x, size.default[0],
            "the window opened at its default width"
        );
    }
}
