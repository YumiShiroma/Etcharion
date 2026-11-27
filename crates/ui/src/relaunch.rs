//! Deciding whether a resume is repaired in place or by a new process.
//!
//! The frame path cannot observe a present: eframe ignores the result of
//! `paint_and_update_textures`, and `egui-wgpu` only reports non-`Success`
//! surface acquisitions. A resume that leaves a stale buffer therefore looks
//! exactly like a working frame. What the process *can* see is how long it was
//! not called, whether the window has focus, and whether a rebuild has already
//! been tried. This module turns that into the decisions the shell makes:
//!
//! - keep running, because there is nothing worth restarting for;
//! - wait out the first seconds after wake, when the compositor is not ready;
//! - start the same binary again on the project it came from;
//! - write the unsaved board beside the layout and start on that copy.
//!
//! The choice is a pure function over a [`Situation`], so the table is a test
//! rather than a habit. A restart is the honest answer precisely because the
//! process has no way to verify the compositor's buffer: a fresh device and a
//! fresh surface are outside every API eframe 0.36 exposes.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::ViewOptions;
use crate::privacy::PRIVATE_JOB;
use crate::startup;

/// Set on the process this module starts, and read once at launch.
///
/// The value is the Unix second of the suspend that caused the relaunch. It
/// identifies the suspend for the head-count in [`ledger_path`] and is what
/// makes the second, delayed attempt possible without allowing a loop.
pub(crate) const RECOVERED_ENV: &str = "ETCHARION_RECOVERED";

/// How long after a resume the compositor is given before a relaunch.
///
/// The owner's first relaunch happened within the first seconds after wake and
/// produced a second black window: the compositor was not ready. The wait is
/// driven by the frame clock, not a thread sleep, so focus and visibility are
/// read from the same viewport state the rest of the shell sees.
pub(crate) const SETTLE: Duration = Duration::from_secs(4);

/// How long a child started by a recovery may go without focus before it
/// starts one more process.
///
/// A dead presentation often never gains focus at all, which is the only
/// observation a black window offers.
pub(crate) const NO_FOCUS: Duration = Duration::from_secs(10);

/// How many relaunches one suspend may produce, counting the parent and the
/// child. A third process would only be another guess.
pub(crate) const MAX_RELAUNCHES: u8 = 2;

/// Why the process stayed in place. The log line names it.
pub(crate) const NO_BOARD: &str = "no board is open";
/// Why the process stayed in place. The log line names it.
pub(crate) const ENTRY_IN_PROGRESS: &str = "a modal entry has unsaved changes";
/// The cap that ends the chain.
pub(crate) const AT_CAP: &str = "two relaunches for this suspend";

/// Who asked for the relaunch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trigger {
    /// The resume/recovery path, which obeys the cap.
    Auto,
    /// The operator's View → Restart the renderer, which never does.
    Manual,
}

/// What the shell knows at the moment a resume is detected.
#[derive(Clone, Debug)]
pub(crate) struct Situation {
    /// A board is open, not the empty window of a bare launch.
    pub(crate) open: bool,
    /// The undo history has steps, which stands in for a dirty flag.
    pub(crate) modified: bool,
    /// The project this board was opened from or last saved to.
    pub(crate) path: Option<PathBuf>,
    /// A text field in a modal has the keyboard.
    pub(crate) typing: bool,
}

/// What to do after the rebuild that follows a resume.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    /// Keep drawing; the reason goes to the log and, for [`ENTRY_IN_PROGRESS`],
    /// to the status line.
    Rebuild(&'static str),
    /// Start again on this project.
    Path(PathBuf),
    /// Write the unsaved board beside the layout, then start on that copy.
    Recovery,
}

/// The table, in one place.
///
/// With no board there is no work to protect, and with a modal entry over a
/// dirty board that has no file, writing and restarting would take the text
/// being typed. The cap is not part of this decision: it is checked against
/// the ledger by the caller, so the manual action can skip it.
pub(crate) fn decide(situation: &Situation) -> Decision {
    if !situation.open {
        Decision::Rebuild(NO_BOARD)
    } else if situation.typing && situation.modified && situation.path.is_none() {
        Decision::Rebuild(ENTRY_IN_PROGRESS)
    } else if situation.modified {
        Decision::Recovery
    } else if let Some(path) = situation.path.as_ref() {
        Decision::Path(path.clone())
    } else {
        // A board read from sources that were never saved has nothing to
        // reopen; the copy is the only way to keep it.
        Decision::Recovery
    }
}

/// Whether the compositor has had its chance after a resume.
///
/// Both focus and visibility are required: a window the tiling compositor has
/// not placed or focused yet is exactly the one that must not be replaced.
pub(crate) fn settled(waited: Duration, focused: bool, visible: bool) -> bool {
    focused && visible && waited >= SETTLE
}

/// Whether a process started by a recovery has gone ten seconds without focus.
pub(crate) fn child_stuck(recovered: Option<u64>, saw_focus: bool, elapsed: Duration) -> bool {
    recovered.is_some() && !saw_focus && elapsed >= NO_FOCUS
}

/// The options worth carrying into the new process.
///
/// The board path comes from the decision, and `--frames` is deliberately not
/// carried: a measurement run must not turn into a window that outlives it.
#[derive(Clone, Debug)]
pub(crate) struct LaunchOptions {
    pub(crate) preference: etcharion_render::GpuPreference,
    pub(crate) language: String,
    pub(crate) vsync: bool,
    pub(crate) zoom: f32,
    pub(crate) labels: bool,
    pub(crate) no_recent: bool,
    /// The path this process was launched with, for a manual restart of an
    /// empty window.
    pub(crate) original_path: Option<PathBuf>,
}

impl From<&ViewOptions> for LaunchOptions {
    fn from(options: &ViewOptions) -> Self {
        Self {
            preference: options.preference,
            language: options.language.clone(),
            vsync: options.vsync,
            zoom: options.zoom,
            labels: options.labels,
            no_recent: options.no_recent,
            original_path: options.path.clone(),
        }
    }
}

/// A resume the shell is waiting out, and the target prepared for it.
#[derive(Debug)]
pub(crate) struct Wait {
    pub(crate) stamp: u64,
    pub(crate) at: Instant,
    pub(crate) focus_seen: bool,
}

/// Where the next relaunch would go.
#[derive(Debug)]
pub(crate) struct Pending {
    pub(crate) path: Option<PathBuf>,
    pub(crate) reason: &'static str,
}

/// What this process knows about restarting itself.
#[derive(Debug)]
pub(crate) struct Launch {
    /// The suspend this process was started for, from the environment.
    pub(crate) recovered: Option<u64>,
    /// When this process started, for the no-focus rule.
    pub(crate) started: Instant,
    /// Whether any frame since start found the window focused.
    pub(crate) saw_focus: bool,
    /// The no-focus rule has fired or been refused once.
    pub(crate) child_checked: bool,
    /// The resume being waited out, if any.
    pub(crate) wait: Option<Wait>,
    /// The relaunch prepared for that resume.
    pub(crate) pending: Option<Pending>,
    /// Set by the shortcut, consumed once by the frame.
    pub(crate) restart_request: bool,
    pub(crate) options: LaunchOptions,
}

impl Launch {
    /// Reads the marker and keeps the options the child will need.
    pub(crate) fn new(options: &ViewOptions) -> Self {
        let recovered = std::env::var(RECOVERED_ENV)
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok());
        if let Some(stamp) = recovered {
            startup::note(&format!(
                "relaunch: this process is the recovery relaunch for suspend {stamp}"
            ));
        }
        Self {
            recovered,
            started: Instant::now(),
            saw_focus: false,
            child_checked: false,
            wait: None,
            pending: None,
            restart_request: false,
            options: LaunchOptions::from(options),
        }
    }
}

/// The command that starts the same binary again on `path`.
pub(crate) fn command(path: Option<&Path>, options: &LaunchOptions, marker: u64) -> Command {
    let executable = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("etcharion"));
    let mut command = Command::new(executable);
    command
        .arg("view")
        .arg("--lang")
        .arg(&options.language)
        .env(RECOVERED_ENV, marker.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(path) = path {
        command.arg(path);
    }
    if options.preference != etcharion_render::GpuPreference::default() {
        command.arg("--gpu").arg(options.preference.to_string());
    }
    if !options.vsync {
        command.arg("--no-vsync");
    }
    if options.labels {
        command.arg("--labels");
    }
    if options.no_recent {
        command.arg("--no-recent");
    }
    if (options.zoom - 1.0).abs() > f32::EPSILON {
        command.arg("--zoom").arg(options.zoom.to_string());
    }
    command
}

/// One suspend's relaunch head-count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Counts {
    pub(crate) suspend: u64,
    pub(crate) relaunches: u8,
}

impl Counts {
    /// Reads `"<suspend> <count>"`, the ledger's whole content.
    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split_whitespace();
        let suspend = parts.next()?.parse().ok()?;
        let relaunches = parts.next()?.parse().ok()?;
        Some(Self {
            suspend,
            relaunches,
        })
    }

    fn text(self) -> String {
        format!("{} {}\n", self.suspend, self.relaunches)
    }
}

/// The small file beside the layout that counts this suspend's relaunches.
pub(crate) fn ledger_path() -> Option<PathBuf> {
    Some(
        startup::state_folder()?
            .join("etcharion")
            .join("relaunch.count"),
    )
}

/// The ledger, read from `path`.
pub(crate) fn read_ledger(path: &Path) -> Option<Counts> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| Counts::parse(&text))
}

/// Whether `suspend` may produce another relaunch.
///
/// A manual restart is never refused. An automatic one is refused once the
/// ledger names the same suspend and already counts [`MAX_RELAUNCHES`].
pub(crate) fn allowed(trigger: Trigger, path: &Path, suspend: u64) -> bool {
    if trigger == Trigger::Manual {
        return true;
    }
    match read_ledger(path) {
        Some(counts) if counts.suspend == suspend => counts.relaunches < MAX_RELAUNCHES,
        _ => true,
    }
}

/// Records one automatic relaunch for `suspend`, saturating at the cap.
pub(crate) fn record(path: &Path, suspend: u64) -> Option<Counts> {
    let relaunches = match read_ledger(path) {
        Some(counts) if counts.suspend == suspend => counts.relaunches.saturating_add(1),
        _ => 1,
    };
    let counts = Counts {
        suspend,
        relaunches: relaunches.min(MAX_RELAUNCHES),
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, counts.text());
    Some(counts)
}

/// The file name a recovery copy gets.
pub(crate) fn recovery_name(stamp: u64) -> String {
    format!("recovery-{stamp}.etchio")
}

/// A recovery copy under `base`, the folder `startup::path` already uses.
pub(crate) fn recovery_path_in(base: &Path, stamp: u64) -> PathBuf {
    base.join("etcharion").join(recovery_name(stamp))
}

/// The recovery copy for this state folder, if the session has one.
pub(crate) fn recovery_path(stamp: u64) -> Option<PathBuf> {
    Some(recovery_path_in(&startup::state_folder()?, stamp))
}

/// Unix seconds, the timestamp in the recovery file's name and the marker.
pub(crate) fn now_stamp() -> u64 {
    crate::now_secs()
}

/// A path as a log line may show it.
pub(crate) fn shown(path: &Path, privacy: &crate::privacy::Privacy) -> String {
    privacy.display_path(path, PRIVATE_JOB)
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{LayerKind, LayerSide};

    fn situation(path: Option<&str>) -> Situation {
        Situation {
            open: true,
            modified: false,
            path: path.map(PathBuf::from),
            typing: false,
        }
    }

    fn scratch(label: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "etcharion-{label}-{}-{}",
            std::process::id(),
            now_stamp()
        ));
        std::fs::create_dir_all(&folder).expect("the test owns this folder");
        folder
    }

    #[test]
    fn an_unmodified_board_relaunches_on_the_path_it_came_from() {
        let path = "/tmp/job/board.etchio";
        assert_eq!(
            decide(&situation(Some(path))),
            Decision::Path(PathBuf::from(path))
        );
    }

    #[test]
    fn a_modified_board_asks_for_a_recovery_copy() {
        let modified = Situation {
            modified: true,
            ..situation(Some("/tmp/job/board.etchio"))
        };
        assert_eq!(decide(&modified), Decision::Recovery);
        let unsaved = Situation {
            modified: true,
            ..situation(None)
        };
        assert_eq!(decide(&unsaved), Decision::Recovery);
    }

    #[test]
    fn an_empty_window_is_not_restarted() {
        let empty = Situation {
            open: false,
            ..situation(None)
        };
        assert_eq!(decide(&empty), Decision::Rebuild(NO_BOARD));
    }

    #[test]
    fn a_modal_entry_over_an_unsaved_dirty_board_is_not_interrupted() {
        let typing = Situation {
            modified: true,
            typing: true,
            ..situation(None)
        };
        assert_eq!(decide(&typing), Decision::Rebuild(ENTRY_IN_PROGRESS));
        let saved = Situation {
            modified: true,
            typing: true,
            ..situation(Some("/tmp/job/board.etchio"))
        };
        assert_eq!(decide(&saved), Decision::Recovery);
    }

    #[test]
    fn a_relaunch_waits_for_focus_and_the_settle_delay() {
        // Three seconds after wake, even a focused window is too early: the
        // first relaunch produced a second black window exactly there.
        assert!(!settled(Duration::from_secs(3), true, true));
        // Five seconds and focus is the tested lower edge the shell uses.
        assert!(settled(Duration::from_secs(5), true, true));
        // Focus without visibility, or visibility without focus, is not enough.
        assert!(!settled(Duration::from_secs(5), true, false));
        assert!(!settled(Duration::from_secs(5), false, true));
    }

    #[test]
    fn a_resume_while_unfocused_rebuilds_without_relaunching() {
        // The gap is a real suspend, so the shell rebuilds immediately.
        assert!(
            crate::recovery::resume_gap(Duration::from_secs(600), Duration::from_secs(3)).is_some()
        );
        // But the relaunch waits for focus, however long it has been.
        assert!(!settled(Duration::from_secs(10), false, true));
        assert!(!settled(Duration::from_secs(10), true, false));
        assert!(settled(Duration::from_secs(5), true, true));
    }

    #[test]
    fn a_child_relaunches_after_ten_seconds_without_focus() {
        let recovered = Some(61);
        assert!(!child_stuck(recovered, false, Duration::from_secs(9)));
        assert!(child_stuck(recovered, false, NO_FOCUS));
        // A window that gained focus is a working presentation, whatever the
        // board does later.
        assert!(!child_stuck(recovered, true, Duration::from_secs(30)));
        // An ordinary process has no recovered marker and no such rule.
        assert!(!child_stuck(None, false, Duration::from_secs(30)));
    }

    #[test]
    fn two_relaunches_are_allowed_per_suspend_and_the_third_is_not() {
        let folder = scratch("ledger");
        let path = folder.join("relaunch.count");
        assert!(allowed(Trigger::Auto, &path, 61));
        assert_eq!(record(&path, 61).map(|counts| counts.relaunches), Some(1));
        assert!(allowed(Trigger::Auto, &path, 61));
        assert_eq!(record(&path, 61).map(|counts| counts.relaunches), Some(2));
        assert!(
            !allowed(Trigger::Auto, &path, 61),
            "the parent and child have both had their attempt"
        );
        // A later suspend is a new chain.
        assert!(allowed(Trigger::Auto, &path, 62));
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn the_manual_restart_ignores_the_cap() {
        let folder = scratch("manual");
        let path = folder.join("relaunch.count");
        record(&path, 61);
        record(&path, 61);
        assert!(!allowed(Trigger::Auto, &path, 61));
        assert!(
            allowed(Trigger::Manual, &path, 61),
            "the operator's escape hatch cannot be blocked by the guard"
        );
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_recovery_copy_is_named_beside_the_layout_and_opens() {
        let base = scratch("recovery");
        let path = recovery_path_in(&base, 61);
        assert_eq!(
            path.file_name().and_then(std::ffi::OsStr::to_str),
            Some("recovery-61.etchio")
        );
        assert_eq!(path.parent(), Some(base.join("etcharion").as_path()));
        std::fs::create_dir_all(path.parent().unwrap()).expect("the test owns this folder");
        let source = etcharion_project::SourceFile {
            member: "board/000-top.gbr".to_owned(),
            name: "top".to_owned(),
            kind: LayerKind::Copper,
            side: LayerSide::Top,
            bytes: b"%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.100000*%\nG01*\nD10*\nX1000000Y1000000D03*\nM02*\n"
                .to_vec(),
        };
        let board = etcharion_project::parse_sources(std::slice::from_ref(&source));
        assert!(!board.layers.is_empty(), "the fixture parses");
        etcharion_project::write_board(&path, "recovery", std::slice::from_ref(&source), &board)
            .expect("the copy is a project");
        let read = etcharion_project::read(&path).expect("the copy opens");
        assert!(
            !read.board.layers.is_empty(),
            "the copy has the board's layer"
        );
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn the_child_gets_the_path_and_the_marker() {
        let options = LaunchOptions::from(&ViewOptions::default());
        let command = command(Some(Path::new("/tmp/job/board.etchio")), &options, 61);
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args.first().map(String::as_str), Some("view"));
        assert!(
            args.iter().any(|arg| arg == "/tmp/job/board.etchio"),
            "the path is one argument: {args:?}"
        );
        assert!(args.iter().any(|arg| arg == "--lang"));
        assert!(
            command
                .get_envs()
                .any(|(key, value)| key == RECOVERED_ENV
                    && value == Some(std::ffi::OsStr::new("61")))
        );
    }

    #[test]
    fn an_empty_window_can_still_be_restarted_by_hand() {
        let options = LaunchOptions::from(&ViewOptions::default());
        let command = command(None, &options, 61);
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args.first().map(String::as_str), Some("view"));
        assert!(
            !args.iter().any(|arg| arg.starts_with("/tmp")),
            "no path is invented for an empty window"
        );
    }
}
