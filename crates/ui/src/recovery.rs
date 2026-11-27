//! What to do after sleep, a lost surface or a lost GPU device.
//!
//! The shell sees a small number of events and must react exactly once to
//! each: rebuilding the board pass on every frame would cost a full scene
//! build, and doing nothing after a resume is the black window this module
//! exists to prevent. The mapping is a pure state machine so the sequence
//! focus lost → suspend → resume → device lost → rebuild is a test, not a
//! hope.
//!
//! The events are the ones eframe and wgpu can actually deliver:
//!
//! - focus is a transition of [`egui::ViewportInfo::focused`], because egui
//!   0.36 has no `WindowFocused` viewport event (only `Close`);
//! - sleep is a gap between frames long enough that the process was not just
//!   busy and the machine cannot have been drawing (see [`RESUME_GAP`]);
//! - surface trouble arrives through `WgpuConfiguration::on_surface_status`,
//!   which is only called for a non-`Success` acquisition;
//! - device loss arrives through `wgpu::Device::set_device_lost_callback`
//!   (wgpu 30 exposes a callback, not a `lost()` future).

use std::time::Duration;

/// How far the wall clock must run ahead of the monotonic clock to mean a
/// suspend.
///
/// Neither interval alone is evidence: a background window that owes no frame
/// produces no frames, so a ten-minute idle grows both clocks by ten minutes.
/// They only diverge when the machine slept, because Linux stops
/// `CLOCK_MONOTONIC` there while the wall clock keeps going. A minute of skew
/// is far beyond scheduler delay or a slow frame (tens of milliseconds), so it
/// can only be a suspended interval.
pub(crate) const SUSPEND_SKEW: Duration = Duration::from_secs(60);

/// The wall and monotonic gaps as the resume line reports them, or `None` for
/// an ordinary frame or a plain idle window.
pub(crate) fn resume_gap(wall: Duration, monotonic: Duration) -> Option<(u64, u64)> {
    (wall.saturating_sub(monotonic) >= SUSPEND_SKEW)
        .then_some((wall.as_secs(), monotonic.as_secs()))
}

/// How long a focused window may fail to acquire a surface before the shell
/// asks the integration to throw the surface away.
pub(crate) const PRESENT_GRACE: u64 = 10;

/// Something the frame path observed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// The window stopped being focused.
    FocusLost,
    /// The window became focused again.
    FocusGained,
    /// A frame gap says the process was suspended.
    Suspend,
    /// The process is drawing again after [`Event::Suspend`].
    Resume,
    /// Surface acquisitions have failed for this many seconds.
    PresentFailed { seconds: u64 },
    /// wgpu reported that the device is gone.
    DeviceLost(String),
    /// The operator or the overlay asked for a rebuild.
    Rebuild,
}

/// What the shell does about an [`Event`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// Nothing to do.
    Nothing,
    /// Ask egui for another frame.
    Repaint,
    /// Let `egui-wgpu` recreate the `wgpu::Surface` on the next acquisition.
    RecreateSurface,
    /// Rebuild `BoardGpu`, the label buffers and the glyph atlas, then repaint.
    RecreateResources,
    /// Draw the device-lost panel over the stage.
    ShowOverlay,
}

/// The recovery state, and the only place the actions are decided.
#[derive(Debug)]
pub(crate) struct Recovery {
    focused: bool,
    asleep: bool,
    lost: Option<String>,
    rebuilds: u32,
}

impl Default for Recovery {
    fn default() -> Self {
        Self {
            // A desktop window starts focused; the first `ui` frame corrects
            // this if the compositor says otherwise.
            focused: true,
            asleep: false,
            lost: None,
            rebuilds: 0,
        }
    }
}

impl Recovery {
    /// Folds one event in and returns the single action it calls for.
    ///
    /// The method is idempotent for events that arrive twice: a second
    /// `Resume` without a `Suspend` is not another rebuild, and a `Rebuild`
    /// that can never succeed is still one attempt per click.
    pub(crate) fn apply(&mut self, event: Event) -> Action {
        match event {
            Event::FocusLost => {
                self.focused = false;
                Action::Nothing
            }
            Event::FocusGained => {
                self.focused = true;
                if self.lost.is_some() {
                    // The overlay is already the honest answer; a rebuild
                    // cannot bring a dead device back inside eframe 0.36.
                    Action::ShowOverlay
                } else if self.asleep {
                    self.asleep = false;
                    Action::RecreateResources
                } else {
                    Action::Repaint
                }
            }
            Event::Suspend => {
                self.asleep = true;
                Action::Nothing
            }
            Event::Resume => {
                if self.asleep {
                    self.asleep = false;
                    if self.lost.is_some() {
                        Action::ShowOverlay
                    } else {
                        Action::RecreateResources
                    }
                } else {
                    Action::Nothing
                }
            }
            Event::PresentFailed { seconds } => {
                if self.focused && self.lost.is_none() && seconds >= PRESENT_GRACE {
                    Action::RecreateSurface
                } else {
                    Action::Nothing
                }
            }
            Event::DeviceLost(reason) => {
                self.lost = Some(reason);
                Action::ShowOverlay
            }
            Event::Rebuild => {
                self.rebuilds = self.rebuilds.saturating_add(1);
                Action::RecreateResources
            }
        }
    }

    /// The reason the device was declared lost, if it was.
    pub(crate) fn device_lost(&self) -> Option<&str> {
        self.lost.as_deref()
    }

    /// How many rebuilds were asked for, for the overlay text and the log.
    pub(crate) fn rebuilds(&self) -> u32 {
        self.rebuilds
    }

    /// Whether the process is believed to be asleep or just woke up.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn asleep(&self) -> bool {
        self.asleep
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply_all(events: &[Event]) -> Vec<Action> {
        let mut recovery = Recovery::default();
        events
            .iter()
            .map(|event| recovery.apply(event.clone()))
            .collect()
    }

    #[test]
    fn a_long_idle_window_is_not_a_resume() {
        // Ten minutes in the background: no frames, so both clocks grew by
        // the same ten minutes. Neither gap alone may trigger recovery.
        assert_eq!(
            resume_gap(Duration::from_secs(600), Duration::from_secs(600)),
            None
        );
        // Just below the skew is still scheduler delay, not a suspend.
        assert_eq!(
            resume_gap(Duration::from_millis(59_900), Duration::ZERO),
            None
        );
    }

    #[test]
    fn a_suspend_is_the_wall_clock_running_while_the_monotonic_one_stopped() {
        // Ten minutes asleep, three seconds of it awake: the wall clock ran
        // 597 s ahead of the monotonic one.
        assert_eq!(
            resume_gap(Duration::from_secs(600), Duration::from_secs(3)),
            Some((600, 3))
        );
        // The threshold itself is enough.
        assert_eq!(
            resume_gap(Duration::from_secs(60), Duration::ZERO),
            Some((60, 0))
        );
        assert_eq!(
            resume_gap(Duration::from_secs(61), Duration::from_secs(1)),
            Some((61, 1))
        );
    }

    #[test]
    fn focus_lost_suspend_resume_device_lost_rebuild_is_one_sequence() {
        let mut recovery = Recovery::default();
        assert_eq!(recovery.apply(Event::FocusLost), Action::Nothing);
        assert_eq!(recovery.apply(Event::Suspend), Action::Nothing);
        // The resume rebuilds the board pass and the labels once.
        assert_eq!(recovery.apply(Event::Resume), Action::RecreateResources);
        assert_eq!(recovery.rebuilds(), 0);
        // A lost device cannot be painted; the next frame must say so.
        assert_eq!(
            recovery.apply(Event::DeviceLost("VK_ERROR_DEVICE_LOST".to_owned())),
            Action::ShowOverlay
        );
        assert_eq!(recovery.device_lost(), Some("VK_ERROR_DEVICE_LOST"));
        // The button retries the rebuild, and the reason stays until a new
        // launch, because wgpu never un-loses a device.
        assert_eq!(recovery.apply(Event::Rebuild), Action::RecreateResources);
        assert_eq!(recovery.rebuilds(), 1);
        assert!(recovery.device_lost().is_some());
    }

    #[test]
    fn a_second_resume_without_a_suspend_does_not_rebuild_again() {
        let mut recovery = Recovery::default();
        assert_eq!(recovery.apply(Event::Suspend), Action::Nothing);
        assert_eq!(recovery.apply(Event::Resume), Action::RecreateResources);
        // Every further frame that still reports a resumed window is not an
        // event: the caller only sends a transition, and even a duplicate does
        // not rebuild.
        assert_eq!(recovery.apply(Event::Resume), Action::Nothing);
        assert!(!recovery.asleep());
    }

    #[test]
    fn focus_regained_after_sleep_rebuilds_and_an_ordinary_focus_repaints() {
        assert_eq!(
            apply_all(&[Event::FocusLost, Event::Suspend, Event::FocusGained]),
            [Action::Nothing, Action::Nothing, Action::RecreateResources]
        );
        assert_eq!(
            apply_all(&[Event::FocusLost, Event::FocusGained]),
            [Action::Nothing, Action::Repaint]
        );
    }

    #[test]
    fn surface_failures_escalate_only_while_focused_and_after_the_grace() {
        assert_eq!(
            apply_all(&[Event::PresentFailed { seconds: 3 }]),
            [Action::Nothing]
        );
        assert_eq!(
            apply_all(&[Event::PresentFailed { seconds: 10 }]),
            [Action::RecreateSurface]
        );
        assert_eq!(
            apply_all(&[Event::FocusLost, Event::PresentFailed { seconds: 300 }]),
            [Action::Nothing, Action::Nothing]
        );
        // A lost device is a surface-independent answer: recreating the
        // surface cannot help and must not hide the overlay.
        assert_eq!(
            apply_all(&[
                Event::DeviceLost("lost".to_owned()),
                Event::PresentFailed { seconds: 60 }
            ]),
            [Action::ShowOverlay, Action::Nothing]
        );
    }

    #[test]
    fn a_resume_after_device_loss_keeps_the_overlay() {
        assert_eq!(
            apply_all(&[
                Event::Suspend,
                Event::DeviceLost("reason".to_owned()),
                Event::Resume,
                Event::FocusGained,
            ]),
            [
                Action::Nothing,
                Action::ShowOverlay,
                Action::ShowOverlay,
                Action::ShowOverlay
            ]
        );
    }
}
