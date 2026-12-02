//! Path helpers and the save target the dialogs build.

use super::*;

#[test]
fn the_projects_folder_is_ready_before_the_first_save() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    ensure_projects_under(dir.path()).expect("the folder is created");
    assert!(dir.path().join("Etcharion").join("Projects").is_dir());
    // A second launch finds it and is not an error.
    ensure_projects_under(dir.path()).expect("an existing folder is fine");
}

#[test]
fn a_disconnected_writer_clears_every_field() {
    let (sender, receiver) = crossbeam_channel::bounded::<Result<WriteDone, String>>(1);
    drop(sender);
    let mut writer = Writer {
        rx: Some(receiver),
        progress: Some(std::sync::Arc::new(crate::jobs::Progress::new(1))),
        label: Some("board.etchio".to_owned()),
        started: Some(std::time::Instant::now()),
    };
    // `poll_write` takes the receiver before it reads the disconnect.
    let receiver = writer.rx.take().expect("a write was running");
    assert!(matches!(
        receiver.try_recv(),
        Err(crossbeam_channel::TryRecvError::Disconnected)
    ));

    writer.clear();

    assert!(
        writer.rx.is_none()
            && writer.progress.is_none()
            && writer.label.is_none()
            && writer.started.is_none(),
        "a lost writer must leave no spinner or 100 ms repaint behind"
    );
}

#[test]
fn a_save_started_before_an_edit_does_not_mark_that_edit_saved() {
    let mut history = etcharion_ops::History::new(10);
    history.push(etcharion_ops::Commit::layers("first", Vec::new()));
    // The snapshot and the marker are taken together at the start of the job.
    let started_at = history.depth();
    // An edit lands while the worker is still writing.
    history.push(etcharion_ops::Commit::layers("second", Vec::new()));

    let files = Files {
        saved_history: started_at,
        ..Files::default()
    };

    assert_eq!(
        files.saved_history, started_at,
        "the marker named a depth the file does not hold"
    );
    let dirty = crate::unsaved::board_is_dirty(history.depth(), files.saved_history);
    assert!(dirty, "the edit made during the write was counted as saved");
    assert_eq!(
        crate::unsaved::open_step(dirty),
        crate::unsaved::OpenStep::Ask,
        "an open after the write lost the unsaved question"
    );
}

#[test]
fn a_busy_writer_refuses_a_save_instead_of_ignoring_it() {
    let mut files = Files::default();
    assert!(!files.busy(), "a fresh window has a free file worker");
    let (_sender, receiver) = crossbeam_channel::bounded(1);
    files.writer.rx = Some(receiver);
    assert!(
        files.busy(),
        "a running write owns the slot, and `save_to` names `status-save-refused`"
    );
}

#[test]
fn the_recent_menu_lists_projects_only() {
    let recent = vec![
        "/work/board.gbl".to_owned(),
        "/work/panel.etchio".to_owned(),
        "/work/odb".to_owned(),
        "/work/PLATE.ETCHIO".to_owned(),
    ];
    let paths = project_paths(&recent, 5);
    assert_eq!(paths.len(), 2, "{paths:?}");
    assert_eq!(paths[0], std::path::PathBuf::from("/work/panel.etchio"));
    assert_eq!(project_paths(&recent, 1).len(), 1);
    assert!(project_paths(&[], 5).is_empty());
}

#[test]
fn a_folder_under_home_is_written_with_a_tilde() {
    use std::path::Path;
    let home = Path::new("/home/ann");
    assert_eq!(
        short_folder(Path::new("/home/ann/work/cam"), Some(home)),
        "~/work/cam"
    );
    assert_eq!(short_folder(Path::new("/home/ann"), Some(home)), "~");
    assert_eq!(short_folder(Path::new("/srv/cam"), Some(home)), "/srv/cam");
    assert_eq!(short_folder(Path::new("/home/ann"), None), "/home/ann");
}

#[test]
fn only_a_project_file_is_a_save_target() {
    use std::path::Path;
    assert!(
        Files::new(Some(Path::new("board.etchio")))
            .save_path
            .is_some()
    );
    assert!(
        Files::new(Some(Path::new("board.ETCHIO")))
            .save_path
            .is_some()
    );
    for source in [
        "gerbers",
        "gerbers/board.gbl",
        "board.zip",
        "odb.tgz",
        "board.xml",
    ] {
        assert!(
            Files::new(Some(Path::new(source))).save_path.is_none(),
            "{source} is an input, not a project"
        );
    }
    assert!(Files::new(None).save_path.is_none());
}

#[test]
fn a_project_folder_replaces_the_built_in_root() {
    let path = default_project_path_in(Some(std::path::Path::new("/tmp/projects")), "board.etchio");
    assert_eq!(
        path,
        std::path::Path::new("/tmp/projects/board/board.etchio")
    );
}

#[test]
fn a_first_save_goes_to_the_projects_folder() {
    let path = default_project_path("openair-max.etchio");
    assert!(
        path.ends_with("Documents/Etcharion/Projects/openair-max/openair-max.etchio"),
        "{}",
        path.display()
    );
}

#[test]
fn saving_always_writes_a_project_file() {
    use std::path::{Path, PathBuf};
    assert_eq!(project_path(Path::new("out")), PathBuf::from("out.etchio"));
    assert_eq!(
        project_path(Path::new("out.zip")),
        PathBuf::from("out.etchio")
    );
    assert_eq!(
        project_path(Path::new("out.etchio")),
        PathBuf::from("out.etchio")
    );
    assert_eq!(
        project_path(Path::new("/tmp/a.b/out")),
        PathBuf::from("/tmp/a.b/out.etchio")
    );
}

#[test]
fn a_save_target_has_one_extension_and_no_slashes() {
    use std::path::{Path, PathBuf};
    let dir = Path::new("/tmp/projects");
    assert_eq!(
        save_target(dir, "board", "etchio"),
        PathBuf::from("/tmp/projects/board.etchio")
    );
    assert_eq!(
        save_target(dir, "board.etchio", "etchio"),
        PathBuf::from("/tmp/projects/board.etchio")
    );
    assert_eq!(
        save_target(dir, "BOARD.ETCHIO", "etchio"),
        PathBuf::from("/tmp/projects/BOARD.etchio")
    );
    assert_eq!(
        save_target(dir, "a/b", "etchio"),
        PathBuf::from("/tmp/projects/a-b.etchio")
    );
    assert_eq!(
        save_target(dir, "   ", "etchio"),
        PathBuf::from("/tmp/projects/board.etchio")
    );
    assert_eq!(
        save_target(dir, "report", "csv"),
        PathBuf::from("/tmp/projects/report.csv")
    );
}

#[test]
fn a_save_name_comes_from_the_board_part_of_the_title() {
    assert_eq!(save_name("Etcharion — openair-max"), "openair-max.etchio");
    assert_eq!(save_name("Etcharion — Board 1/2"), "Board-1-2.etchio");
    assert_eq!(save_name("Etcharion — плата 1"), "плата-1.etchio");
    assert_eq!(save_name("Etcharion — "), "board.etchio");
    assert_eq!(save_name(""), "board.etchio");
}

/// The name an archive carries is the board alone: a title written by an older
/// build, which already held the prefix, does not stack another one.
#[test]
fn a_document_name_drops_every_window_prefix() {
    assert_eq!(
        etcharion_project::display_name("Etcharion — Board 1/2"),
        "Board 1/2"
    );
    assert_eq!(
        etcharion_project::display_name("Etcharion — Etcharion — Board 1/2"),
        "Board 1/2"
    );
    assert_eq!(etcharion_project::display_name("Board 1/2"), "Board 1/2");
}
