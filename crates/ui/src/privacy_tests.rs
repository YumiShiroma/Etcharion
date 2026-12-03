//! What the private-folder rule hides and what it leaves alone.

use super::*;

use crate::layout::Layout;

/// A folder unique to this test run, under the temporary directory.
fn scratch(_label: &str) -> tempfile::TempDir {
    tempfile::tempdir().expect("a scratch folder")
}

#[test]
fn a_private_folder_is_covered_but_a_sibling_with_a_prefix_is_not() {
    let dir = scratch("private-root");
    let root = dir.path().to_path_buf();
    let job = root.join("job");
    std::fs::create_dir_all(&job).expect("the test owns this folder");
    let inside = job.join("board.etchio");
    let sibling = root
        .with_file_name(format!(
            "{}-archive",
            root.file_name().unwrap().to_string_lossy()
        ))
        .join("board.etchio");
    let privacy = Privacy::new(false, vec![root.clone()]);

    assert!(privacy.covers(&root));
    assert!(privacy.covers(&inside));
    assert!(!privacy.covers(&sibling));
    // The redactor must respect the same component boundary: the sibling shares
    // the root's spelling but none of its components.
    let line = format!("opened {}", sibling.display());
    assert_eq!(privacy.redact(&line), line);
}

#[test]
fn a_private_path_leaves_the_recent_list_and_the_saved_layout() {
    let dir = scratch("layout-root");
    let root = dir.path().to_path_buf();
    std::fs::create_dir_all(&root).expect("the test owns this folder");
    let inside = root.join("job.etchio");
    let sibling = root
        .with_file_name(format!(
            "{}-archive",
            root.file_name().unwrap().to_string_lossy()
        ))
        .join("job.etchio");
    let privacy = Privacy::new(false, vec![root.clone()]);
    let layout = Layout {
        recent: vec![inside.display().to_string(), sibling.display().to_string()],
        import_folders: vec![inside.parent().unwrap().display().to_string()],
        project_folder: inside.parent().unwrap().display().to_string(),
        export_folder: inside.parent().unwrap().display().to_string(),
        ..Layout::default()
    };

    let text = layout.to_json(&privacy).expect("a layout serializes");
    assert!(
        !text.contains(&inside.display().to_string()),
        "the private path is in the layout: {text}"
    );
    assert!(
        text.contains(&sibling.display().to_string()),
        "the sibling was dropped: {text}"
    );
}

#[test]
fn a_private_path_in_a_stored_layout_is_removed_by_the_next_launch() {
    let dir = scratch("durable-root");
    let root = dir.path().to_path_buf();
    std::fs::create_dir_all(&root).expect("the test owns this folder");
    let path = root.join("layout.json");
    let inside = root.join("job.etchio");
    let privacy = Privacy::new(false, vec![root.clone()]);
    let mut layout = Layout::default();
    layout.recent.push(inside.display().to_string());
    layout.project_folder = root.display().to_string();
    // Write the file the way an earlier run did, before the path was private.
    std::fs::write(&path, serde_json::to_string(&layout).unwrap()).unwrap();

    let loaded = Layout::load_from(Some(&path), &privacy);

    assert!(
        loaded.recent.is_empty(),
        "the private path survived the read"
    );
    assert!(loaded.project_folder.is_empty());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        !text.contains(&root.display().to_string()),
        "the private path is still in layout.json: {text}"
    );
}

#[test]
fn no_recent_remembers_no_path_at_all() {
    let privacy = Privacy::new(true, Vec::new());
    assert!(!privacy.records());
    assert!(!privacy.may_remember(Path::new("/tmp/sample-job/board.etchio")));
    // A private root still records the paths outside it; only the flag stops
    // every path.
    let ordinary = Privacy::new(false, Vec::new());
    assert!(ordinary.may_remember(Path::new("/tmp/sample-job/board.etchio")));
}

#[test]
fn a_private_path_is_not_in_the_status_or_the_log_line() {
    let dir = scratch("text-root");
    let root = dir.path().to_path_buf();
    std::fs::create_dir_all(&root).expect("the test owns this folder");
    let path = root.join("sample-job.etchio");
    let privacy = Privacy::new(false, vec![root.clone()]);

    let status = format!("opened {}", privacy.display_path(&path, PRIVATE_JOB));
    let log = privacy.redact(&format!(
        "view: load failed, cannot read {}",
        path.display()
    ));
    let visible = path.display().to_string();

    assert!(!status.contains(&visible), "{status}");
    assert_eq!(status, "opened a private job");
    assert!(!log.contains(&visible), "{log}");
    assert!(log.contains(PRIVATE_JOB), "{log}");
}

#[cfg(not(windows))]
#[test]
fn both_separators_are_accepted_on_unix() {
    assert_eq!(
        roots_from("/tmp/one:/tmp/two;/tmp/three"),
        [
            PathBuf::from("/tmp/one"),
            PathBuf::from("/tmp/two"),
            PathBuf::from("/tmp/three"),
        ]
    );
}
