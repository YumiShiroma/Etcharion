//! The startup log: the one artefact a launch that dies must leave behind.
//!
//! A Windows GUI launch has no console: a loader failure, a missing driver or
//! a panic before the first frame leaves nothing on screen. This module writes
//! a short log, truncated at each launch, recording the build, the executable,
//! the working directory and each startup step. It never panics and never
//! fails the launch when the log itself cannot be written.
//!
//! The file is `%LOCALAPPDATA%\etcharion\startup.log` on Windows and
//! `$XDG_STATE_HOME/etcharion/startup.log` (or
//! `~/.local/state/etcharion/startup.log`) elsewhere. Every line is written and
//! flushed at once, so the panic hook's line reaches the disk before the
//! release profile unwinds.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

/// The open log, and the instant its relative timestamps count from.
struct Log {
    file: Option<std::fs::File>,
    started: Instant,
    /// Hides every private folder that a path or an error message carries.
    redactor: crate::privacy::Privacy,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

/// The log path for this platform, whether or not it can be written.
#[must_use]
pub fn path() -> PathBuf {
    state_folder()
        .unwrap_or_else(std::env::temp_dir)
        .join("etcharion")
        .join("startup.log")
}

/// The last `count` lines of the startup log, or `None` when it is missing.
///
/// The reader never opens the log for writing: a report is a look at the launch
/// that already happened, not a new launch.
#[must_use]
pub fn last_lines(count: usize) -> Option<Vec<String>> {
    last_lines_at(&path(), count)
}

/// The last `count` lines of the log at `path`, for tests and callers that
/// already hold the path.
pub(crate) fn last_lines_at(path: &Path, count: usize) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines().map(str::to_owned).collect::<Vec<_>>();
    let start = lines.len().saturating_sub(count);
    Some(lines.split_off(start))
}

#[cfg(windows)]
pub(crate) fn state_folder() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .map(|home| home.join("AppData").join("Local"))
        })
}

#[cfg(not(windows))]
pub(crate) fn state_folder() -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|home| home.join(".local").join("state"))
        })
}

/// Matches saved user settings to this build during Windows installation.
///
/// A compatible `layout.json` is kept as it is; an incompatible, older or
/// damaged one is overwritten with this build's defaults. Returns `kept`,
/// `reset`, `defaults` or `no-config`.
///
/// # Errors
///
/// Returns the path and the reason when the defaults could not be written.
pub fn adopt_installed_settings() -> Result<&'static str, String> {
    let Some(path) = crate::layout::config_path() else {
        return Ok("no-config");
    };
    crate::layout::Layout::adopt_installed_at(&path)
}

/// Starts a fresh log and records the launch that is about to happen.
///
/// The previous log is truncated: the file describes this launch, not a
/// history, and a crash loop would otherwise hide the newest failure at the
/// bottom of an ever-growing file.
pub fn begin(version: &str) {
    crate::files::ensure_projects_folder();
    begin_at(&path(), version);
}

/// Starts a fresh log at `path`, for tests that must not touch the real one.
fn begin_at(path: &Path, version: &str) {
    let file = prepare(path).and_then(|()| std::fs::File::create(path).ok());
    if let Ok(mut log) = LOG.lock() {
        *log = Some(Log {
            file,
            started: Instant::now(),
            redactor: crate::privacy::Privacy::from_env(false),
        });
    }
    note(&format!("etcharion {version}"));
    note(&format!("log: {}", path.display()));
    note(&format!(
        "exe: {}",
        std::env::current_exe().map_or_else(
            |error| format!("<unavailable: {error}>"),
            |path| path.display().to_string()
        )
    ));
    note(&format!(
        "cwd: {}",
        std::env::current_dir().map_or_else(
            |error| format!("<unavailable: {error}>"),
            |path| path.display().to_string()
        )
    ));
    note(&format!(
        "host: {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
}

/// Creates the log's folder, ignoring a filesystem that cannot hold it.
fn prepare(path: &Path) -> Option<()> {
    let parent = path.parent()?;
    std::fs::create_dir_all(parent).ok()
}

/// Appends one line, with the milliseconds since `begin`.
pub fn note(line: &str) {
    let Ok(mut log) = LOG.lock() else {
        return;
    };
    let Some(log) = log.as_mut() else {
        return;
    };
    let Some(file) = log.file.as_mut() else {
        return;
    };
    let elapsed = log.started.elapsed().as_millis();
    let line = log.redactor.redact(line);
    let _ = writeln!(file, "[+{elapsed} ms] {line}");
    let _ = file.flush();
}

/// Writes every adapter the loader exposed, one line each.
pub(crate) fn note_adapters(seen: &[etcharion_render::AdapterChoice]) {
    if seen.is_empty() {
        note("gpu: no adapters enumerated");
        return;
    }
    for adapter in seen {
        note(&format!("gpu: adapter {}", adapter.describe()));
    }
}

/// Writes where the layout came from and the theme and language it chose.
pub(crate) fn note_config(layout: &crate::layout::Layout, language: &str) {
    note(&format!(
        "config: {} (theme {}, language {language})",
        crate::layout::config_path()
            .map_or_else(|| "<default>".to_owned(), |path| path.display().to_string()),
        layout.theme
    ));
}

/// Records a failure whose `Display` is all there is (a `String` error).
pub fn message(context: &str, error: &str) {
    note(&format!("{context}: {error}"));
}

/// Records a failure and every `source` below it, outermost first.
pub fn failure(context: &str, error: &(dyn std::error::Error + 'static)) {
    let mut line = format!("{context}: {error}");
    let mut source = error.source();
    while let Some(cause) = source {
        let _ = write!(line, ": {cause}");
        source = cause.source();
    }
    note(&line);
}

/// Writes a panic line before the default hook prints it.
pub fn panic(info: &std::panic::PanicHookInfo<'_>) {
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("<non-string panic payload>");
    let location = info.location().map_or_else(
        || "<unknown location>".to_owned(),
        |location| {
            format!(
                "{}:{}:{}",
                location.file(),
                location.line(),
                location.column()
            )
        },
    );
    note(&format!("panic at {location}: {message}"));
}

/// Installs a hook that logs the panic, then runs the default hook.
///
/// The write and flush happen inside `panic`, before the default hook, so the
/// log exists before the release profile unwinds.
pub fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        panic(info);
        default(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Cause(&'static str);

    impl std::fmt::Display for Cause {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.pad(self.0)
        }
    }

    impl std::error::Error for Cause {}

    #[derive(Debug)]
    struct Outer(Cause);

    impl std::fmt::Display for Outer {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.pad("outer")
        }
    }

    impl std::error::Error for Outer {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            Some(&self.0)
        }
    }

    /// Each log line's message, without its `[+N ms]` prefix.
    ///
    /// The whole text also carries the working directory, which makes a
    /// substring search a test of where the checkout lives. Comparing whole
    /// messages keeps the assertions about the log's structure.
    fn steps(text: &str) -> Vec<&str> {
        text.lines()
            .map(|line| line.split_once("] ").map_or(line, |(_, step)| step))
            .collect()
    }

    #[test]
    fn the_log_is_truncated_and_keeps_the_whole_source_chain() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("startup.log");

        begin_at(&file, "first");
        note("one");
        begin_at(&file, "second");
        failure("window", &Outer(Cause("device lost")));
        let first = std::fs::read_to_string(&file).unwrap_or_default();
        let first_steps = steps(&first);
        assert_eq!(first_steps.first().copied(), Some("etcharion second"));
        assert!(!first_steps.contains(&"etcharion first"), "{first}");
        assert!(!first_steps.contains(&"one"), "{first}");
        assert!(
            first_steps.contains(&"window: outer: device lost"),
            "{first}"
        );

        begin_at(&file, "third");
        note("three");
        let second = std::fs::read_to_string(&file).unwrap_or_default();
        let second_steps = steps(&second);
        assert_eq!(second_steps.first().copied(), Some("etcharion third"));
        assert!(!second_steps.contains(&"etcharion second"), "{second}");
        assert!(second_steps.contains(&"three"), "{second}");
    }
}
