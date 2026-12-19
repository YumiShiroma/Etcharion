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
pub(crate) const SIZE_SNAP: f32 = 8.0;
/// Frames the target rect is forced when a window opens or its target moves.
///
/// The first frame replaces the rectangle egui restores from its own memory by
/// `Id`; the second shows the frame that replacement produced. Forcing any
/// longer is what locked the size: the rect egui reports carries the title bar,
/// so it could never equal the target and the comparison never converged.
const FORCED_FRAMES: u8 = 2;
/// How far the outer rect may sit from the target and still be rounding.
///
/// Past this the difference is either the user dragging an edge or egui
/// ignoring the forced size; both are recorded, neither is fought.
const RECT_TOLERANCE: f32 = 2.0;
/// A title bar taller than this is not a measurement but a frame egui sized
/// itself, so its height is not learned as chrome.
const MAX_CHROME: f32 = 120.0;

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

/// Tracks the open transition and the forced frames of a window with a target.
///
/// egui restores a window rectangle from its own memory by `Id`, and
/// `default_rect` only applies when no stored state exists. The window is
/// therefore forced for [`FORCED_FRAMES`] frames after it opens or its target
/// moves, and then the user owns the size. The rect egui reports is only read
/// to learn the title-bar chrome and, once the force is over, to record a size
/// that differs from the target instead of forcing it again.
#[derive(Debug, Default)]
pub(crate) struct RectForce {
    /// Whether the window was open last frame.
    was_open: bool,
    /// Forced frames left in this open.
    frames_left: u8,
    /// The target the current open was started with.
    target: Option<egui::Rect>,
    /// The outer rect recorded when the target was not what was shown.
    kept: Option<egui::Rect>,
    /// Height of the title bar: the reported rect excludes it.
    chrome: f32,
}

impl RectForce {
    /// Whether this frame must force the target rect.
    ///
    /// A window that opens, or whose target moves, starts [`FORCED_FRAMES`]
    /// forced frames; after them nothing is forced until the next opening or
    /// target change, so a drag is not overwritten every frame.
    pub(crate) fn step(&mut self, open: bool, target: egui::Rect) -> bool {
        if !open {
            self.was_open = false;
            self.frames_left = 0;
            self.target = None;
            self.kept = None;
            return false;
        }
        let reopened = !self.was_open;
        let moved = self
            .target
            .is_some_and(|applied| !same_rect(applied, target));
        if reopened || moved {
            self.frames_left = FORCED_FRAMES;
            self.kept = None;
        }
        self.was_open = true;
        self.target = Some(target);
        let forcing = self.frames_left > 0;
        self.frames_left = self.frames_left.saturating_sub(1);
        forcing
    }

    /// Reads the rect egui reported and returns the outer rect Layout keeps.
    ///
    /// While the forced frames run, the comparison decides nothing: a frame
    /// that differs is the next forced frame's job. Once they are over the
    /// comparison is a measurement, not a fight. A window that ignored the
    /// forced size — or a user who dragged an edge — is recorded once as the
    /// actual outer rect, so the next open starts from there and the force
    /// does not run forever.
    fn observe(
        &mut self,
        shown: egui::Rect,
        target: egui::Rect,
        forced: bool,
    ) -> Option<egui::Rect> {
        if forced {
            let learned = target.height() - shown.height();
            if learned > 0.0 && learned <= MAX_CHROME {
                self.chrome = learned;
            }
        }
        let outer = self.outer_rect(shown);
        let off = (outer.width() - target.width()).abs() > RECT_TOLERANCE
            || (outer.height() - target.height()).abs() > RECT_TOLERANCE;
        if !off {
            self.kept = None;
            return None;
        }
        if forced {
            return None;
        }
        if self.kept.is_none() {
            self.kept = Some(outer);
        }
        self.kept
    }

    /// The outer rectangle: the reported one with the title bar added back.
    pub(crate) fn outer_rect(&self, shown: egui::Rect) -> egui::Rect {
        egui::Rect::from_min_size(
            shown.min,
            egui::vec2(shown.width(), shown.height() + self.chrome),
        )
    }

    /// Whether the forced frames are over for the current open.
    ///
    /// Only the tests need to look: the windows ask [`RectForce::step`] instead.
    #[cfg(test)]
    pub(crate) fn settled(&self) -> bool {
        self.was_open && self.frames_left == 0
    }

    /// Takes the rect just recorded as the target, so the write-back is not
    /// mistaken for an outside target change on the next frame.
    fn adopt_target(&mut self, target: egui::Rect) {
        self.target = Some(target);
    }
}

/// Whether two window rects are the same within [`RECT_TOLERANCE`].
fn same_rect(a: egui::Rect, b: egui::Rect) -> bool {
    (a.min.x - b.min.x).abs() <= RECT_TOLERANCE
        && (a.min.y - b.min.y).abs() <= RECT_TOLERANCE
        && (a.max.x - b.max.x).abs() <= RECT_TOLERANCE
        && (a.max.y - b.max.y).abs() <= RECT_TOLERANCE
}

/// The rectangle a window opens in.
///
/// A remembered rectangle is kept when both sides already lie inside the
/// minimum, the maximum and the screen, and differ from the default by more
/// than a few points. A size that has to be clamped, or that is the default
/// within [`SIZE_SNAP`], is replaced by the default and centred, because the
/// saved top-left belonged to a frame of another size. A rectangle of the right
/// size parked on a monitor that is no longer attached is pulled back inside
/// the current screen instead of opening out of reach. With nothing remembered
/// the default is centred. Nothing about the window's contents is an input.
pub(crate) fn stable_rect(
    remembered: Option<[f32; 4]>,
    screen: egui::Rect,
    default: [f32; 2],
    min: [f32; 2],
    max: [f32; 2],
) -> egui::Rect {
    let default = egui::vec2(
        clamp_side(default[0], min[0], max[0], screen.width()),
        clamp_side(default[1], min[1], max[1], screen.height()),
    );
    let Some([x, y, saved_w, saved_h]) = remembered else {
        return egui::Rect::from_center_size(screen.center(), default);
    };
    let clamped = egui::vec2(
        clamp_side(saved_w, min[0], max[0], screen.width()),
        clamp_side(saved_h, min[1], max[1], screen.height()),
    );
    // A size that is the default within a few points is not a choice the owner
    // made, so it opens at the default and centred wherever it was last left —
    // including an exact default saved at a moved origin, which used to keep the
    // origin because it compared equal to itself.
    if (clamped.x - default.x).abs() <= SIZE_SNAP && (clamped.y - default.y).abs() <= SIZE_SNAP {
        return egui::Rect::from_center_size(screen.center(), default);
    }
    let size = clamped;
    if size == egui::vec2(saved_w, saved_h) {
        egui::Rect::from_min_size(clamp_origin(egui::pos2(x, y), size, screen), size)
    } else {
        egui::Rect::from_center_size(screen.center(), size)
    }
}

/// Pulls a window of `size` back inside `screen`, keeping its top-left where it
/// was when it already fits. A screen smaller than the window wins.
fn clamp_origin(origin: egui::Pos2, size: egui::Vec2, screen: egui::Rect) -> egui::Pos2 {
    egui::pos2(
        origin.x.min(screen.max.x - size.x).max(screen.min.x),
        origin.y.min(screen.max.y - size.y).max(screen.min.y),
    )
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
/// The saved rect is normally the target, never the reported one: egui's rect
/// carries the frame and the title bar, so writing it back made the saved size
/// drift. After the forced frames, a reported rect that still differs from the
/// target is no longer fought: it is the user dragging an edge or egui ignoring
/// the forced size, and the actual outer rect is clamped and snapped like a
/// remembered one and recorded once, so the next open starts from there.
pub(crate) fn keep_window_rect(
    force: &mut RectForce,
    size: WindowSize,
    reported: Option<[f32; 4]>,
    target: egui::Rect,
    forcing: bool,
    screen: egui::Rect,
) -> [f32; 4] {
    let Some([x, y, width, height]) = reported else {
        return size.saved(target);
    };
    let area = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(width, height));
    let Some(actual) = force.observe(area, target, forcing) else {
        return size.saved(target);
    };
    let resized = size.open_rect(
        Some([actual.min.x, actual.min.y, actual.width(), actual.height()]),
        screen,
    );
    force.adopt_target(resized);
    size.saved(resized)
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

    #[test]
    fn an_exact_default_size_saved_off_centre_opens_centred() {
        let rect = probe().open_rect(Some([10.0, 20.0, 470.0, 540.0]), screen());
        assert_eq!(rect.size(), egui::vec2(470.0, 540.0));
        assert_eq!(
            rect.center(),
            screen().center(),
            "the default size at a moved origin did not recentre"
        );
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
        // bigger screen; the forced frames are what replace it.
        let tall = egui::Rect::from_min_size(target.min, egui::vec2(target.width(), 900.0));
        let mut open = true;
        let forcing = state.force.step(open, target);
        let window = sized_window("forced-probe", "forced", state.size, target, forcing)
            .default_rect(tall)
            .open(&mut open);
        let shown = window.show(ui.ctx(), |ui| {
            let content = bound_content(ui, target);
            ui.add_space((content - 40.0).max(20.0));
        });
        let _ = keep_window_rect(
            &mut state.force,
            state.size,
            window_rect(&shown),
            target,
            forcing,
            ui.ctx().content_rect(),
        );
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
                    force: RectForce::default(),
                    seen: None,
                },
            );
        for _ in 0..4 {
            harness.run();
        }
        let state = harness.state();
        let rect = state.seen.expect("the probe window was shown");
        let outer = state.force.outer_rect(rect);
        assert!(state.force.settled(), "the forced frames never ended");
        assert!(
            (outer.height() - 540.0).abs() <= 2.0,
            "the frame stayed at {} points tall",
            outer.height()
        );
        assert!((rect.width() - 470.0).abs() <= 2.0);
    }

    /// The saved rect of a target, as Layout would hold it.
    fn saved(rect: egui::Rect) -> [f32; 4] {
        [rect.min.x, rect.min.y, rect.width(), rect.height()]
    }

    #[test]
    fn opening_forces_exactly_two_frames() {
        let target = probe().open_rect(None, screen());
        let mut force = RectForce::default();
        assert!(
            force.step(true, target),
            "the first opening frame is forced"
        );
        assert!(
            force.step(true, target),
            "the second opening frame is forced"
        );
        assert!(!force.step(true, target), "the third frame is the user's");
        assert!(force.settled(), "the forced frames ended");
    }

    #[test]
    fn a_user_resize_after_the_forced_frames_is_not_overwritten() {
        let size = probe();
        let target = size.open_rect(None, screen());
        let mut force = RectForce::default();
        assert!(force.step(true, target));
        assert!(force.step(true, target));
        // The user drags the bottom-right edge further than the tolerance.
        let dragged = egui::Rect::from_min_size(target.min, target.size() + egui::vec2(60.0, 40.0));
        assert!(!force.step(true, target), "a drag re-armed the force");
        let keep = keep_window_rect(
            &mut force,
            size,
            Some(saved(dragged)),
            target,
            false,
            screen(),
        );
        assert_eq!(keep, saved(dragged), "the drag was overwritten");
        // The next frame's target comes from the layout, as in the app.
        let next = size.open_rect(Some(keep), screen());
        assert!(!force.step(true, next), "the kept size is fought");
        assert_eq!(
            keep_window_rect(
                &mut force,
                size,
                Some(saved(dragged)),
                next,
                false,
                screen()
            ),
            saved(dragged)
        );
    }

    #[test]
    fn reopening_forces_again() {
        let target = probe().open_rect(None, screen());
        let mut force = RectForce::default();
        assert!(force.step(true, target));
        assert!(force.step(true, target));
        assert!(!force.step(true, target));
        assert!(!force.step(false, target), "a closed frame forces nothing");
        assert!(force.step(true, target), "reopening forces again");
        assert!(force.step(true, target));
        assert!(!force.step(true, target));
    }

    #[test]
    fn a_changed_target_rearms_the_force() {
        let target = probe().open_rect(None, screen());
        let mut force = RectForce::default();
        assert!(force.step(true, target));
        assert!(force.step(true, target));
        assert!(!force.step(true, target));
        let moved = egui::Rect::from_min_size(target.min + egui::vec2(20.0, 30.0), target.size());
        assert!(force.step(true, moved), "a moved target is not fought");
        assert!(force.step(true, moved));
        assert!(!force.step(true, moved));
    }

    #[test]
    fn a_forced_size_egui_ignores_is_recorded_as_the_actual_rect() {
        let size = probe();
        let target = size.open_rect(None, screen());
        let mut force = RectForce::default();
        // egui ignores the fixed size and shows a frame forty points taller.
        let ignored = egui::Rect::from_min_size(target.min, target.size() + egui::vec2(0.0, 40.0));
        assert!(force.step(true, target));
        assert_eq!(
            keep_window_rect(
                &mut force,
                size,
                Some(saved(ignored)),
                target,
                true,
                screen()
            ),
            saved(target),
            "a forced frame keeps the target"
        );
        assert!(force.step(true, target));
        assert_eq!(
            keep_window_rect(
                &mut force,
                size,
                Some(saved(ignored)),
                target,
                true,
                screen()
            ),
            saved(target)
        );
        // The force is over: the actual rect is recorded once, not fought.
        assert!(!force.step(true, target));
        let keep = keep_window_rect(
            &mut force,
            size,
            Some(saved(ignored)),
            target,
            false,
            screen(),
        );
        assert_eq!(keep, saved(ignored), "the actual rect was not recorded");
        // The next open starts from it instead of showing the target again.
        let next = size.open_rect(Some(keep), screen());
        assert!(!force.step(true, next));
        assert_eq!(
            keep_window_rect(
                &mut force,
                size,
                Some(saved(ignored)),
                next,
                false,
                screen()
            ),
            saved(ignored)
        );
    }

    /// The dialogs this rule was extended to, and the key each stores under.
    fn remembered_dialogs() -> [(&'static str, WindowSize); 5] {
        [
            ("export", crate::windows::export::EXPORT_WINDOW),
            ("print", crate::windows::print::PRINT_WINDOW),
            ("film", crate::windows::film::FILM_WINDOW),
            ("workspaces", crate::windows::workspaces::WORKSPACES_WINDOW),
            ("frames", crate::windows::frames::FRAME_LIBRARY_WINDOW),
        ]
    }

    #[test]
    fn every_new_dialog_rect_round_trips_through_the_layout() {
        for (key, size) in remembered_dialogs() {
            let opened = size.open_rect(None, screen());
            let saved = size.saved(opened);
            let mut layout = crate::Layout::default();
            layout.windows.insert(key.to_owned(), saved);
            let json = serde_json::to_string(&layout).expect("the layout writes");
            let back: crate::Layout = serde_json::from_str(&json).expect("the layout reads");
            assert_eq!(back.windows.get(key).copied(), Some(saved), "{key}");
            assert_eq!(
                size.open_rect(back.windows.get(key).copied(), screen()),
                opened,
                "{key} did not reopen where it closed"
            );
        }
    }

    #[test]
    fn a_rect_from_a_larger_monitor_is_pulled_back_onto_the_screen() {
        let screen = screen();
        for (key, size) in remembered_dialogs() {
            let remembered = [
                5_000.0,
                4_000.0,
                size.default[0] + 40.0,
                size.default[1] + 40.0,
            ];
            let rect = size.open_rect(Some(remembered), screen);
            assert!(
                rect.min.x >= screen.min.x
                    && rect.min.y >= screen.min.y
                    && rect.max.x <= screen.max.x
                    && rect.max.y <= screen.max.y,
                "{key} opened out of reach: {rect:?}"
            );
        }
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
            (
                "profile",
                crate::windows::profile::PROFILE_WINDOW,
                [780.0, 620.0],
                [560.0, 620.0],
                [1040.0, 900.0],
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
