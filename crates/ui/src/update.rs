//! Update notifications from the optional helper's local cache.
//!
//! The interface itself has no network code. When the user turns the check on,
//! startup spawns the sibling `etcharion-update-check` helper at most once per
//! day and reads the small cache file it leaves. A newer version shows a quiet
//! top-bar badge that opens the release page in the browser; the badge is
//! recorded as seen per version so it does not nag.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use etcharion_update::UpdateCache;

use crate::*;

/// The helper binary's name beside the application executable.
#[cfg(windows)]
const HELPER_NAME: &str = "etcharion-update-check.exe";
/// The helper binary's name beside the application executable.
#[cfg(not(windows))]
const HELPER_NAME: &str = "etcharion-update-check";

/// A newer release worth a badge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UpdateNotice {
    /// Version without the leading `v`.
    pub(crate) version: String,
    /// Validated release page.
    pub(crate) url: String,
}

/// What the update check last saw and what it is still waiting for.
#[derive(Default)]
pub(crate) struct UpdateUi {
    /// A newer release found in the cache.
    pub(crate) available: Option<UpdateNotice>,
    /// Unix second of the last completed check in the cache.
    pub(crate) checked_at: Option<u64>,
    /// Result of a helper process running now.
    pub(crate) pending: Option<crossbeam_channel::Receiver<Option<UpdateCache>>>,
    /// A helper was spawned this session; one attempt is enough per launch.
    pub(crate) attempted: bool,
}

impl UpdateUi {
    /// The notice to draw, or `None` when checks are off or the version was seen.
    pub(crate) fn visible(&self, layout: &Layout) -> Option<&UpdateNotice> {
        if !layout.check_updates {
            return None;
        }
        let notice = self.available.as_ref()?;
        (notice.version != layout.seen_update).then_some(notice)
    }

    /// Reads the cache at `path` and fills the badge state.
    pub(crate) fn load_from(&mut self, path: Option<&Path>, current: &str, seen: &str) {
        let Some(cache) = path.and_then(etcharion_update::read_cache) else {
            self.checked_at = None;
            self.available = None;
            return;
        };
        self.checked_at = Some(cache.checked_at);
        self.available = notice_for(&cache, current, seen);
    }
}

/// The notice a cache earns for `current` when `seen` was already opened.
pub(crate) fn notice_for(cache: &UpdateCache, current: &str, seen: &str) -> Option<UpdateNotice> {
    if !cache.is_newer_than(current) || cache.latest_version == seen {
        return None;
    }
    Some(UpdateNotice {
        version: cache.latest_version.clone(),
        url: cache.release_url().to_owned(),
    })
}

/// Whether a check stamped `checked_at` should run at `now`.
///
/// An absent or stale cache is due; a fresh one is not. The rule is separate
/// from spawning so a test can pin the daily limit.
pub(crate) fn check_due(checked_at: Option<u64>, now: u64) -> bool {
    checked_at.is_none_or(|at| etcharion_update::is_due(at, now))
}

/// The helper path beside an executable path.
pub(crate) fn helper_path_for(exe: &Path) -> PathBuf {
    exe.parent().map_or_else(
        || PathBuf::from(HELPER_NAME),
        |folder| folder.join(HELPER_NAME),
    )
}

impl Shell {
    /// Loads the cached result and starts one helper check when enabled and due.
    pub(crate) fn prepare_updates(&mut self, ctx: &egui::Context) {
        if !self.layout.check_updates {
            return;
        }
        let cache_path = etcharion_update::cache_path();
        self.ui.update.load_from(
            cache_path.as_deref(),
            self.build_version,
            &self.layout.seen_update,
        );
        self.start_update_check(ctx);
    }

    /// Starts a helper check unless checks are off, one is running or one was
    /// already spawned this session.
    pub(crate) fn start_update_check(&mut self, ctx: &egui::Context) {
        if !self.layout.check_updates
            || self.ui.update.pending.is_some()
            || self.ui.update.attempted
        {
            return;
        }
        if !check_due(self.ui.update.checked_at, etcharion_update::now_unix()) {
            return;
        }
        self.spawn_update_helper(ctx);
    }

    fn spawn_update_helper(&mut self, ctx: &egui::Context) {
        let Some(helper) = helper_path() else {
            return;
        };
        let Some(cache_path) = etcharion_update::cache_path() else {
            return;
        };
        let Ok(mut child) = Command::new(helper)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
        self.ui.update.attempted = true;
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.ui.update.pending = Some(rx);
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("update-check".to_owned())
            .spawn(move || {
                let _ = child.wait();
                let cache = etcharion_update::read_cache(&cache_path);
                let _ = tx.send(cache);
                ctx.request_repaint();
            });
        if spawned.is_err() {
            self.ui.update.pending = None;
        }
    }

    /// Takes the helper's result when its thread has finished.
    pub(crate) fn poll_update(&mut self) {
        let Some(rx) = self.ui.update.pending.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(cache) => {
                self.ui.update.pending = None;
                if let Some(cache) = cache {
                    self.ui.update.checked_at = Some(cache.checked_at);
                    self.ui.update.available =
                        notice_for(&cache, self.build_version, &self.layout.seen_update);
                }
            }
            Err(crossbeam_channel::TryRecvError::Empty) => {}
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                self.ui.update.pending = None;
            }
        }
    }

    /// The quiet top-bar badge for a newer release.
    pub(crate) fn update_badge(&mut self, ui: &mut egui::Ui) {
        let Some(notice) = self.ui.update.visible(&self.layout).cloned() else {
            return;
        };
        let label = self
            .localizer
            .tr_args("update-badge", &[("version", notice.version.clone())]);
        let theme = self.theme;
        let response = crate::widgets::bordered_button(
            ui,
            egui::Button::new(
                egui::RichText::new(label)
                    .size(10.5)
                    .monospace()
                    .color(theme.accent_strong()),
            )
            .fill(theme.accent_soft())
            .min_size(egui::vec2(0.0, 22.0)),
            egui::Stroke::new(1.0, theme.accent_line()),
            4,
        )
        .on_hover_text(self.localizer.tr("update-badge-hint"));
        if response.clicked() {
            ui.ctx()
                .open_url(egui::OpenUrl::new_tab(notice.url.clone()));
            self.layout.seen_update = notice.version.clone();
            self.ui.update.available = None;
        }
    }
}

/// The helper beside the current executable, or `None` when not installed.
fn helper_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let path = helper_path_for(&exe);
    path.is_file().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cache(version: &str, checked_at: u64) -> UpdateCache {
        UpdateCache {
            checked_at,
            latest_version: version.to_owned(),
            release_url: "https://github.com/YumiShiroma/Etcharion/releases/latest".to_owned(),
        }
    }

    #[test]
    fn a_newer_cache_version_becomes_a_badge_until_seen() {
        let newer = cache("0.1.2-0101", 500);
        let notice = notice_for(&newer, "0.1.1-2512", "").expect("a newer release");
        assert_eq!(notice.version, "0.1.2-0101");
        assert!(notice_for(&newer, "0.1.1-2512", "0.1.2-0101").is_none());
        assert!(notice_for(&newer, "0.1.2-0101", "").is_none());
        assert!(notice_for(&cache("0.0.9", 500), "0.1.1-2512", "").is_none());
    }

    #[test]
    fn the_cache_loads_from_the_injected_path_and_checks_are_off_by_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("update.json");
        etcharion_update::write_cache(&path, &cache("0.1.2-0101", 500)).unwrap();
        let mut ui = UpdateUi::default();
        ui.load_from(Some(&path), "0.1.1-2512", "");
        assert_eq!(ui.checked_at, Some(500));
        assert!(ui.available.is_some());

        let mut layout = Layout::default();
        assert!(!layout.check_updates);
        assert!(ui.visible(&layout).is_none(), "opt-in starts off");
        layout.check_updates = true;
        assert_eq!(
            ui.visible(&layout).map(|n| n.version.as_str()),
            Some("0.1.2-0101")
        );
        layout.seen_update = "0.1.2-0101".to_owned();
        assert!(ui.visible(&layout).is_none());
    }

    #[test]
    fn a_helper_path_is_a_sibling_of_the_executable() {
        let exe = Path::new("/opt/etcharion/bin/etcharion");
        assert_eq!(
            helper_path_for(exe),
            Path::new("/opt/etcharion/bin").join(HELPER_NAME)
        );
    }

    #[test]
    fn the_daily_interval_is_pinned() {
        assert!(check_due(None, 1_000));
        assert!(check_due(
            Some(1_000),
            1_000 + etcharion_update::CHECK_INTERVAL_SECS
        ));
        assert!(!check_due(Some(1_000), 1_000 + 60));
    }

    #[test]
    fn both_locales_carry_the_update_strings() {
        for locale in etcharion_i18n::AVAILABLE {
            let localizer = Localizer::new(locale).expect("the locale loads");
            for key in [
                "update-badge",
                "update-badge-hint",
                "prefs-updates",
                "prefs-updates-enable",
                "prefs-updates-hint",
                "prefs-updates-available",
                "prefs-updates-current",
            ] {
                assert!(localizer.has(key), "{locale}: {key} is missing");
            }
        }
    }
}
