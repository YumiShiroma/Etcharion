//! Watching the GPU surface and device, and leaving a line in the log.
//!
//! A Wayland window that is entirely black after suspend is not a rendering
//! bug that can be looked at afterwards: the artifacts are the startup log and
//! the state the next frame finds. This module records both.
//!
//! `egui-wgpu` 0.36 reports every non-`Success` surface acquisition through
//! [`egui_wgpu::WgpuConfiguration::on_surface_status`], and wgpu 30 reports a
//! lost device through [`wgpu::Device::set_device_lost_callback`]. Neither is
//! consumed by eframe 0.36.2, so the shell installs its own policy: the same
//! actions the default policy takes, plus a timestamp, frame number, adapter
//! and surface size on every failure. `Suboptimal` and `Success` are not sent
//! to the callback at all — that is the API's limitation, not a missing log.
//!
//! A detached watchdog writes one line when no frame has been produced for a
//! while. A suspend stops the thread with the rest of the process; the gap it
//! sees on resume is the evidence that the machine slept.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui;
use eframe::egui_wgpu::{self, RenderState, SurfaceErrorAction, wgpu};

use crate::startup;

/// How often the watchdog looks for a stuck frame loop.
const WATCHDOG_TICK: Duration = Duration::from_secs(2);

/// A gap this long is reported as a stuck frame loop.
const IDLE_NOTICE: Duration = Duration::from_secs(10);

/// How long a failure streak survives without another failure. Surface calls
/// arrive at frame rate, so half a second without one means the surface is
/// acquiring again, even though the API never tells us outright.
const STREAK_GAP_MS: u64 = 500;

/// One surface failure streak.
#[derive(Clone, Debug)]
struct Failure {
    status: &'static str,
    first_ms: u64,
    last_ms: u64,
    count: u32,
}

/// The last known state of the surface and the device.
pub(crate) struct GpuWatch {
    started: Instant,
    adapter: Mutex<Option<String>>,
    frame: AtomicU64,
    width: AtomicU32,
    height: AtomicU32,
    last_frame_ms: AtomicU64,
    /// The same frame on the wall clock, which keeps counting while the
    /// machine is suspended.
    last_wall_ms: AtomicU64,
    last_idle_notice_ms: AtomicU64,
    failure: Mutex<Option<Failure>>,
    lost: Mutex<Option<String>>,
    lost_reported: AtomicBool,
    recreate: AtomicBool,
    /// Whether the last frame ended with another one owed, so the watchdog can
    /// tell a stuck loop from an idle window.
    expecting: AtomicBool,
    watchdog: OnceLockContext,
}

/// A cell that is empty until `attach` has the egui context.
///
/// `OnceLock` would do, but this keeps the field type local and the attach
/// call explicit in tests.
#[derive(Default)]
struct OnceLockContext(Mutex<Option<egui::Context>>);

impl OnceLockContext {
    fn set(&self, ctx: egui::Context) {
        if let Ok(mut slot) = self.0.lock() {
            *slot = Some(ctx);
        }
    }

    fn get(&self) -> Option<egui::Context> {
        self.0.lock().ok().and_then(|slot| slot.clone())
    }
}

impl std::fmt::Debug for GpuWatch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GpuWatch")
            .field("frame", &self.frame.load(Ordering::Relaxed))
            .field("lost", &self.lost.lock().ok().and_then(|lost| lost.clone()))
            .finish_non_exhaustive()
    }
}

impl Default for GpuWatch {
    fn default() -> Self {
        Self::new()
    }
}

impl GpuWatch {
    /// A watch that has seen nothing yet.
    #[must_use]
    pub(crate) fn new() -> Self {
        let started = Instant::now();
        Self {
            started,
            adapter: Mutex::new(None),
            frame: AtomicU64::new(0),
            width: AtomicU32::new(0),
            height: AtomicU32::new(0),
            last_frame_ms: AtomicU64::new(0),
            last_wall_ms: AtomicU64::new(0),
            last_idle_notice_ms: AtomicU64::new(0),
            failure: Mutex::new(None),
            lost: Mutex::new(None),
            lost_reported: AtomicBool::new(false),
            recreate: AtomicBool::new(false),
            expecting: AtomicBool::new(false),
            watchdog: OnceLockContext::default(),
        }
    }

    /// The policy installed as `WgpuConfiguration::on_surface_status`.
    ///
    /// It performs the default mapping, records it, and honours a recreation
    /// request from the recovery state machine. A recreation request is
    /// consumed once, so one escalation does not recreate the surface on every
    /// acquisition for ever.
    pub(crate) fn surface_policy(self: &Arc<Self>) -> SurfacePolicy {
        let watch = Arc::clone(self);
        Arc::new(move |status: &wgpu::CurrentSurfaceTexture| {
            let action = watch.note_surface(status);
            if watch.recreate.swap(false, Ordering::Relaxed) {
                watch.note("recovery", "escalating to RecreateSurface");
                SurfaceErrorAction::RecreateSurface
            } else {
                action
            }
        })
    }

    /// Names the adapter and starts watching `device.lost`.
    ///
    /// Called once, from `Shell::new`, after the device exists. The adapter
    /// line is written before any surface can fail, so every later line names
    /// the device that failed.
    pub(crate) fn attach(self: &Arc<Self>, render_state: &RenderState, ctx: egui::Context) {
        let info = render_state.adapter.get_info();
        let driver = if info.driver_info.is_empty() {
            info.driver.clone()
        } else {
            info.driver_info.clone()
        };
        let adapter = format!("{} [{:?}, {driver}]", info.name, info.backend);
        if let Ok(mut slot) = self.adapter.lock() {
            *slot = Some(adapter.clone());
        }
        self.watchdog.set(ctx.clone());
        self.note(&adapter, "watching surface acquisition and device loss");

        let watch = Arc::clone(self);
        render_state
            .device
            .set_device_lost_callback(move |reason, message| {
                let detail = message.trim().replace(['\n', '\r'], " / ");
                let line = if detail.is_empty() {
                    format!("{reason:?}")
                } else {
                    format!("{reason:?}: {detail}")
                };
                watch.record_loss(&line);
                if let Some(ctx) = watch.watchdog.get() {
                    // A frame may be needed to draw the overlay; the watchdog
                    // asks for one even when eframe is otherwise idle.
                    ctx.request_repaint();
                }
            });

        self.start_watchdog(ctx);
    }

    /// Counts one frame and records the surface size the UI asked for.
    pub(crate) fn tick(&self, ctx: &egui::Context) {
        self.frame.fetch_add(1, Ordering::Relaxed);
        let ppp = ctx.pixels_per_point();
        let rect = ctx.content_rect();
        self.width
            .store((rect.width() * ppp).max(0.0) as u32, Ordering::Relaxed);
        self.height
            .store((rect.height() * ppp).max(0.0) as u32, Ordering::Relaxed);
        self.last_frame_ms
            .store(self.elapsed_ms(), Ordering::Relaxed);
        self.last_wall_ms.store(wall_ms(), Ordering::Relaxed);
    }

    /// Records whether the frame that just ended asked for another.
    ///
    /// The watchdog uses this to distinguish a loop that owes a frame and has
    /// not produced one from an idle window that owes nothing: only the first
    /// is a stuck frame loop worth a log line and a wake.
    pub(crate) fn set_expecting(&self, expecting: bool) {
        self.expecting.store(expecting, Ordering::Relaxed);
    }

    /// Whether the last completed frame asked for another.
    #[must_use]
    pub(crate) fn expecting(&self) -> bool {
        self.expecting.load(Ordering::Relaxed)
    }

    /// Both clocks' interval since the last frame was ticked.
    ///
    /// Neither interval alone distinguishes a suspend from a background idle
    /// window: an idle process produces no frames, so both gaps grow together.
    /// The clocks only disagree when the machine was suspended, because the
    /// monotonic clock stops there and the wall clock keeps going.
    pub(crate) fn gap(&self) -> FrameGap {
        if self.frame.load(Ordering::Relaxed) == 0 {
            // The window has not painted yet: a slow first frame is startup,
            // not a suspend.
            return FrameGap::default();
        }
        let monotonic = self
            .elapsed_ms()
            .saturating_sub(self.last_frame_ms.load(Ordering::Relaxed));
        let wall = wall_ms().saturating_sub(self.last_wall_ms.load(Ordering::Relaxed));
        FrameGap {
            wall: Duration::from_millis(wall),
            monotonic: Duration::from_millis(monotonic),
        }
    }

    /// How long since the last frame was ticked, on the monotonic clock.
    ///
    /// The watchdog asks whether the loop is stuck, and a stuck loop advances
    /// this clock. A suspended machine does not; its gap is the resume line's
    /// business, not the watchdog's.
    pub(crate) fn idle_for(&self) -> Duration {
        self.gap().monotonic
    }

    /// The device-lost reason, reported to the shell exactly once.
    pub(crate) fn take_lost_event(&self) -> Option<String> {
        let lost = self.lost.lock().ok()?.clone()?;
        if self.lost_reported.swap(true, Ordering::Relaxed) {
            None
        } else {
            Some(lost)
        }
    }

    /// The reason the device was lost, if it was.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn device_lost(&self) -> Option<String> {
        self.lost.lock().ok().and_then(|lost| lost.clone())
    }

    /// Asks the surface policy to throw the surface away on the next attempt.
    pub(crate) fn request_recreate(&self) {
        self.recreate.store(true, Ordering::Relaxed);
    }

    /// How long the current failure streak has lasted, if it is still live.
    ///
    /// `None` is the closest the API gets to "a frame was acquired": the
    /// callback is not called for `Success`, so the streak is closed by the
    /// absence of failures for [`STREAK_GAP_MS`].
    pub(crate) fn failing_for_seconds(&self) -> Option<u64> {
        let now = self.elapsed_ms();
        let failure = self.failure.lock().ok()?.clone()?;
        if now.saturating_sub(failure.last_ms) > STREAK_GAP_MS {
            None
        } else {
            Some(now.saturating_sub(failure.first_ms) / 1000)
        }
    }

    /// The adapter tag the log uses.
    pub(crate) fn adapter(&self) -> String {
        self.adapter
            .lock()
            .ok()
            .and_then(|adapter| adapter.clone())
            .unwrap_or_else(|| "<adapter not yet known>".to_owned())
    }

    /// Writes one durable line with the adapter name.
    pub(crate) fn note(&self, context: &str, message: &str) {
        startup::note(&format!("gpu [{}] {context}: {message}", self.adapter()));
    }

    fn elapsed_ms(&self) -> u64 {
        self.started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64
    }

    fn record_loss(&self, line: &str) {
        if let Ok(mut lost) = self.lost.lock() {
            *lost = Some(line.to_owned());
        }
        self.lost_reported.store(false, Ordering::Relaxed);
        self.note(
            "device lost",
            &format!(
                "frame {}, surface {}x{}: {line}",
                self.frame.load(Ordering::Relaxed),
                self.width.load(Ordering::Relaxed),
                self.height.load(Ordering::Relaxed),
            ),
        );
    }

    fn note_surface(&self, status: &wgpu::CurrentSurfaceTexture) -> SurfaceErrorAction {
        let action = surface_action(status);
        let name = status_name(status);
        let now = self.elapsed_ms();
        let count = {
            let mut slot = match self.failure.lock() {
                Ok(slot) => slot,
                Err(_) => return action,
            };
            if slot
                .as_ref()
                .is_none_or(|failure| now.saturating_sub(failure.last_ms) > STREAK_GAP_MS)
            {
                *slot = Some(Failure {
                    status: name,
                    first_ms: now,
                    last_ms: now,
                    count: 0,
                });
            }
            if let Some(failure) = slot.as_mut() {
                failure.status = name;
                failure.last_ms = now;
                failure.count = failure.count.saturating_add(1);
                failure.count
            } else {
                0
            }
        };
        let failure = self.failure.lock().ok().and_then(|slot| slot.clone());
        let seconds = failure.as_ref().map_or(0.0, |failure| {
            (now.saturating_sub(failure.first_ms)) as f64 / 1000.0
        });
        // An occluded window acquires nothing by design; one line per streak
        // is the evidence, not one per hidden frame. Every other status is
        // logged on every attempt.
        if name != "Occluded" || count == 1 {
            self.note(
                "surface",
                &format!(
                    "frame {}, surface {}x{}: {} -> {} ({} in {seconds:.2} s)",
                    self.frame.load(Ordering::Relaxed),
                    self.width.load(Ordering::Relaxed),
                    self.height.load(Ordering::Relaxed),
                    name,
                    action_name(&action),
                    count,
                ),
            );
        }
        action
    }

    fn start_watchdog(self: &Arc<Self>, ctx: egui::Context) {
        let watch = Arc::clone(self);
        let spawned = std::thread::Builder::new()
            .name("gpu-watchdog".to_owned())
            .spawn(move || {
                loop {
                    std::thread::sleep(WATCHDOG_TICK);
                    let idle = watch.idle_for();
                    if idle < IDLE_NOTICE {
                        continue;
                    }
                    // An idle window owes no frame, so the gap is rest, not a
                    // stuck loop. Only a frame that was due and never came is
                    // worth waking; otherwise idle would tick at the watchdog's
                    // own rate and a resume rebuild would fire on nothing.
                    if !watch.expecting() {
                        continue;
                    }
                    let now = watch.elapsed_ms();
                    let last_notice = watch.last_idle_notice_ms.load(Ordering::Relaxed);
                    if now.saturating_sub(last_notice) < 30_000 {
                        continue;
                    }
                    watch.last_idle_notice_ms.store(now, Ordering::Relaxed);
                    watch.note(
                        "watchdog",
                        &format!(
                            "no frame for {:.1} s (frame {}, surface {}x{}); requesting a repaint",
                            idle.as_secs_f64(),
                            watch.frame.load(Ordering::Relaxed),
                            watch.width.load(Ordering::Relaxed),
                            watch.height.load(Ordering::Relaxed),
                        ),
                    );
                    ctx.request_repaint();
                }
            });
        if let Err(error) = spawned {
            startup::note(&format!("gpu: watchdog thread not started: {error}"));
        }
    }
}

/// The same interval measured by both clocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FrameGap {
    /// Wall-clock interval, which keeps counting while the machine sleeps.
    pub(crate) wall: Duration,
    /// Monotonic interval, which stops while the machine sleeps on Linux.
    pub(crate) monotonic: Duration,
}

/// Milliseconds since the Unix epoch, saturating before 1970.
fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            since.as_millis().min(u128::from(u64::MAX)) as u64
        })
}

/// The type `WgpuConfiguration::on_surface_status` expects.
pub(crate) type SurfacePolicy =
    Arc<dyn Fn(&wgpu::CurrentSurfaceTexture) -> SurfaceErrorAction + Send + Sync>;

/// The default policy of `egui-wgpu` 0.36, kept deliberately identical.
///
/// `egui-wgpu`'s own default closure is replaced by [`GpuWatch::surface_policy`],
/// so this is the mapping that would otherwise run.
pub(crate) fn surface_action(status: &wgpu::CurrentSurfaceTexture) -> SurfaceErrorAction {
    match status {
        wgpu::CurrentSurfaceTexture::Outdated => SurfaceErrorAction::Reconfigure,
        wgpu::CurrentSurfaceTexture::Lost => SurfaceErrorAction::RecreateSurface,
        _ => SurfaceErrorAction::SkipFrame,
    }
}

fn status_name(status: &wgpu::CurrentSurfaceTexture) -> &'static str {
    match status {
        wgpu::CurrentSurfaceTexture::Success(_) => "Success",
        wgpu::CurrentSurfaceTexture::Suboptimal(_) => "Suboptimal",
        wgpu::CurrentSurfaceTexture::Timeout => "Timeout",
        wgpu::CurrentSurfaceTexture::Occluded => "Occluded",
        wgpu::CurrentSurfaceTexture::Outdated => "Outdated",
        wgpu::CurrentSurfaceTexture::Lost => "Lost",
        wgpu::CurrentSurfaceTexture::Validation => "Validation",
    }
}

fn action_name(action: &SurfaceErrorAction) -> &'static str {
    match action {
        SurfaceErrorAction::SkipFrame => "skip frame",
        SurfaceErrorAction::Reconfigure => "reconfigure",
        SurfaceErrorAction::RecreateSurface => "recreate surface",
    }
}

/// Asks the device for the adapter's exact texture-format capabilities.
///
/// wgpu validates multisample counts against the WebGPU minimum set unless
/// this feature is enabled. The Vulkan adapter reports two samples for a
/// renderable format and the device then rejects a two-sample texture, so the
/// feature is requested whenever the adapter offers it; the canvas sample
/// ladder can then trust the reported set.
pub(crate) fn enable_adapter_formats(setup: &mut egui_wgpu::WgpuSetupCreateNew) {
    let base_descriptor = Arc::clone(&setup.device_descriptor);
    setup.device_descriptor = Arc::new(move |adapter: &wgpu::Adapter| {
        let mut descriptor = base_descriptor(adapter);
        let specific = wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
        if adapter.features().contains(specific) {
            descriptor.required_features |= specific;
        }
        descriptor
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_policy_repeats_the_egui_wgpu_default() {
        // A replaced policy that quietly changed a mapping would turn a
        // recoverable `Outdated` into a stuck black window.
        assert!(matches!(
            surface_action(&wgpu::CurrentSurfaceTexture::Outdated),
            SurfaceErrorAction::Reconfigure
        ));
        assert!(matches!(
            surface_action(&wgpu::CurrentSurfaceTexture::Lost),
            SurfaceErrorAction::RecreateSurface
        ));
        assert!(matches!(
            surface_action(&wgpu::CurrentSurfaceTexture::Occluded),
            SurfaceErrorAction::SkipFrame
        ));
        assert!(matches!(
            surface_action(&wgpu::CurrentSurfaceTexture::Timeout),
            SurfaceErrorAction::SkipFrame
        ));
    }

    #[test]
    fn a_lost_device_is_reported_once_and_keeps_its_reason() {
        let watch = GpuWatch::new();
        watch.record_loss("Unknown: VK_ERROR_DEVICE_LOST");
        assert_eq!(
            watch.take_lost_event().as_deref(),
            Some("Unknown: VK_ERROR_DEVICE_LOST")
        );
        assert_eq!(watch.take_lost_event(), None, "the shell saw it once");
        assert_eq!(
            watch.device_lost().as_deref(),
            Some("Unknown: VK_ERROR_DEVICE_LOST"),
            "the overlay and every later line still name the reason"
        );
    }

    #[test]
    fn a_failure_streak_closes_when_the_callbacks_stop() {
        let watch = GpuWatch::new();
        // No acquisition has been reported yet: not a live streak.
        assert_eq!(watch.failing_for_seconds(), None);
        watch.failure.lock().unwrap().replace(Failure {
            status: "Lost",
            first_ms: 0,
            last_ms: watch.elapsed_ms(),
            count: 2,
        });
        assert_eq!(
            watch.failing_for_seconds(),
            Some(watch.elapsed_ms() / 1000),
            "a fresh streak is live"
        );
        watch.failure.lock().unwrap().as_mut().unwrap().last_ms = 0;
        // The clock must be further than the gap away from that zero stamp.
        std::thread::sleep(Duration::from_millis(STREAK_GAP_MS + 20));
        assert_eq!(
            watch.failing_for_seconds(),
            None,
            "the absence of failures after 500 ms is the success signal"
        );
    }
}
