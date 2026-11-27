//! Deciding whether a resume is repaired in place or by a new process.
//!
//! The frame path cannot observe a present: eframe ignores the result of
//! `paint_and_update_textures`, and `egui-wgpu` only reports non-`Success`
//! surface acquisitions. A resume that leaves a stale buffer therefore looks
//! exactly like a working frame. What the process *can* see is how long it was
//! not called, and whether a rebuild has already been tried. This module turns
//! that into the one decision the shell makes after a rebuild:
//!
//! - keep running, because there is nothing worth restarting for;
//! - start the same binary again on the project it came from;
//! - write the unsaved board beside the layout and start on that copy.
//!
//! The choice is a pure function over a [`Situation`], so the table is a test
//! rather than a habit. The restart is the honest answer precisely because the
//! process has no way to verify the compositor's buffer: a fresh device and a
//! fresh surface are outside every API eframe 0.36 exposes.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::ViewOptions;
use crate::privacy::PRIVATE_JOB;
use crate::startup;

/// Set on the process this module starts, and read once at launch.
///
/// It allows exactly one relaunch: the recovered process rebuilds on a second
/// resume and logs that it did, instead of spawning another copy for ever.
pub(crate) const RECOVERED_ENV: &str = "ETCHARION_RECOVERED";

/// The value that marks a recovery launch.
const MARKER: &str = "1";

/// Why the process stayed in place. The log line names it.
pub(crate) const ALREADY_RECOVERED: &str = "this process is the recovery relaunch";
/// Why the process stayed in place. The log line names it.
pub(crate) const ALREADY_ATTEMPTED: &str = "a relaunch was already attempted";
/// Why the process stayed in place. The log line names it.
pub(crate) const NO_BOARD: &str = "no board is open";
/// Why the process stayed in place. The log line names it.
pub(crate) const ENTRY_IN_PROGRESS: &str = "a modal entry has unsaved changes";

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
    /// This process was itself started by a recovery relaunch.
    pub(crate) recovered: bool,
    /// A relaunch has already been spawned by this process.
    pub(crate) attempted: bool,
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
/// A relaunch that was already tried wins over every other reason: a second
/// resume in the recovered process must not spawn another window. With no board
/// there is no work to protect, and with a modal entry over a dirty board that
/// has no file, writing and restarting would take the text being typed.
pub(crate) fn decide(situation: &Situation) -> Decision {
    if situation.attempted {
        Decision::Rebuild(ALREADY_ATTEMPTED)
    } else if situation.recovered {
        Decision::Rebuild(ALREADY_RECOVERED)
    } else if !situation.open {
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
        }
    }
}

/// What this process knows about restarting itself.
#[derive(Debug)]
pub(crate) struct Launch {
    /// The marker was set when this process started.
    pub(crate) recovered: bool,
    /// One child has been spawned, or one attempt has failed.
    pub(crate) attempted: bool,
    pub(crate) options: LaunchOptions,
}

impl Launch {
    /// Reads the marker and keeps the options the child will need.
    pub(crate) fn new(options: &ViewOptions) -> Self {
        let recovered = std::env::var_os(RECOVERED_ENV).is_some_and(|value| value == MARKER);
        if recovered {
            startup::note(
                "relaunch: this process is the recovery relaunch; a second resume rebuilds only",
            );
        }
        Self {
            recovered,
            attempted: false,
            options: LaunchOptions::from(options),
        }
    }

    /// Marks the one attempt this process may make; false afterwards.
    pub(crate) fn take_attempt(&mut self) -> bool {
        if self.attempted {
            false
        } else {
            self.attempted = true;
            true
        }
    }
}

/// The command that starts the same binary again on `path`.
pub(crate) fn command(path: &Path, options: &LaunchOptions) -> Command {
    let executable = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("etcharion"));
    let mut command = Command::new(executable);
    command
        .arg("view")
        .arg(path)
        .arg("--lang")
        .arg(&options.language)
        .env(RECOVERED_ENV, MARKER)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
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

/// Unix seconds, the timestamp in the recovery file's name.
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
            recovered: false,
            attempted: false,
        }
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
        // A board read from sources has no path at all; the copy is still the
        // only way to keep the edits.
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
    fn the_recovered_process_only_rebuilds() {
        let recovered = Situation {
            modified: true,
            recovered: true,
            ..situation(Some("/tmp/job/board.etchio"))
        };
        assert_eq!(decide(&recovered), Decision::Rebuild(ALREADY_RECOVERED));
    }

    #[test]
    fn a_modal_entry_over_an_unsaved_dirty_board_is_not_interrupted() {
        let typing = Situation {
            modified: true,
            typing: true,
            ..situation(None)
        };
        assert_eq!(decide(&typing), Decision::Rebuild(ENTRY_IN_PROGRESS));
        // The same modal over a saved path is not at risk: the copy is written
        // and the process starts again.
        let saved = Situation {
            modified: true,
            typing: true,
            ..situation(Some("/tmp/job/board.etchio"))
        };
        assert_eq!(decide(&saved), Decision::Recovery);
    }

    #[test]
    fn one_process_spawns_at_most_one_relaunch() {
        let options = ViewOptions::default();
        let mut launch = Launch {
            recovered: false,
            attempted: false,
            options: LaunchOptions::from(&options),
        };
        assert!(launch.take_attempt(), "the first resume may relaunch");
        assert!(
            !launch.take_attempt(),
            "a second resume in the same process must not spawn another window"
        );
        let second = Situation {
            attempted: launch.attempted,
            ..situation(Some("/tmp/job/board.etchio"))
        };
        assert_eq!(decide(&second), Decision::Rebuild(ALREADY_ATTEMPTED));
    }

    #[test]
    fn a_recovery_copy_is_named_beside_the_layout_and_opens() {
        let base = std::env::temp_dir().join(format!(
            "etcharion-recovery-{}-{}",
            std::process::id(),
            now_stamp()
        ));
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
        let command = command(Path::new("/tmp/job/board.etchio"), &options);
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args.first().map(String::as_str), Some("view"));
        assert_eq!(
            args.get(1).map(String::as_str),
            Some("/tmp/job/board.etchio")
        );
        assert!(args.iter().any(|arg| arg == "--lang"));
        assert!(command.get_envs().any(
            |(key, value)| key == RECOVERED_ENV && value == Some(std::ffi::OsStr::new(MARKER))
        ));
    }
}
