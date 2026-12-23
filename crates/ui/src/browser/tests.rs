use super::*;

#[test]
fn sizes_read_in_the_familiar_units() {
    assert_eq!(size_text(512), "512 B");
    assert_eq!(size_text(184 * 1024), "184 KB");
    assert_eq!(size_text(3 * 1024 * 1024 / 2), "1.5 MB");
}

#[test]
fn the_folder_history_keeps_the_newest_six_without_repeats() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let root = scratch.path().to_path_buf();
    let folders = (0..8)
        .map(|step| {
            let dir = root.join(step.to_string());
            std::fs::create_dir_all(&dir).expect("the test owns this folder");
            dir
        })
        .collect::<Vec<_>>();
    let mut browser = Browser::default();
    let privacy = crate::privacy::Privacy::default();
    for dir in &folders {
        browser.visit(dir, &privacy);
    }
    assert_eq!(browser.history.len(), HISTORY_LIMIT);
    assert_eq!(browser.history[0], folders[7]);
    // Going back to a seen folder moves it up instead of adding a copy.
    browser.visit(&folders[4], &privacy);
    assert_eq!(browser.history[0], folders[4]);
    assert_eq!(browser.history.len(), HISTORY_LIMIT);
    // The folder on screen is not a jump, a removed one is dropped, and the
    // list honours its limit.
    browser.dir = Some(folders[4].clone());
    std::fs::remove_dir_all(&folders[7]).expect("the test owns this folder");
    let recent = browser.recent_folders(10, &privacy);
    assert!(recent.contains(&folders[6]));
    assert!(!recent.contains(&folders[4]));
    assert!(!recent.contains(&folders[7]));
    assert_eq!(browser.recent_folders(2, &privacy).len(), 2);
}

#[test]
fn folders_come_first_and_the_query_filters() {
    let entry = |name: &str, folder: bool| Entry {
        name: name.to_owned(),
        path: std::path::PathBuf::from(name),
        folder,
        size: 0,
        modified: None,
    };
    let entries = vec![
        entry("b.gbr", false),
        entry("drafts", true),
        entry("a.gbr", false),
        entry("archive", true),
    ];
    let all = filter_entries(&entries, "");
    let names = all
        .iter()
        .map(|entry| entry.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, ["archive", "drafts", "a.gbr", "b.gbr"]);

    let some = filter_entries(&entries, "ar");
    let names = some
        .iter()
        .map(|entry| entry.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, ["archive"]);
}

#[test]
fn the_suffix_filter_keeps_folders_and_matching_files() {
    let entry = |name: &str, folder: bool| Entry {
        name: name.to_owned(),
        path: std::path::PathBuf::from(name),
        folder,
        size: 0,
        modified: None,
    };
    let mut browser = Browser::default();
    browser.set_suffixes(Some(&["ipc", ".D356", "net", "txt"]));
    let kept = browser.keep_suffixes(vec![
        entry("board.ipc", false),
        entry("board.gbr", false),
        entry("board.D356", false),
        entry("drafts", true),
    ]);
    let names = kept
        .iter()
        .map(|entry| entry.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, ["board.ipc", "board.D356", "drafts"]);
}

#[test]
fn a_folder_is_read_without_hidden_files() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    std::fs::write(dir.join("pad.gbr"), "x").unwrap();
    std::fs::write(dir.join(".hidden"), "x").unwrap();
    std::fs::create_dir(dir.join("nested")).unwrap();

    let entries = read_entries(dir);
    let names = entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect::<Vec<_>>();
    assert!(names.contains(&"pad.gbr"));
    assert!(names.contains(&"nested"));
    assert!(!names.contains(&".hidden"));
}

#[test]
fn the_drive_list_comes_from_the_probed_letters() {
    let probes = ['A', 'c', 'Z'];
    assert_eq!(
        drive_roots(probes),
        [
            std::path::PathBuf::from("A:\\"),
            std::path::PathBuf::from("C:\\"),
            std::path::PathBuf::from("Z:\\"),
        ]
    );
    assert!(drive_roots(['1', '-']).is_empty());
    // At a volume root the up button offers places instead of a parent.
    assert_eq!(up_target(std::path::Path::new("/")), Up::Places);
    assert_eq!(
        up_target(std::path::Path::new("/tmp")),
        Up::Folder(std::path::PathBuf::from("/"))
    );
}

#[test]
fn a_timestamp_is_a_utc_date() {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    assert_eq!(stamp(time), "2023-11-14 22:13");
}

#[test]
fn file_clicks_select_a_range_and_toggle_one() {
    let entries = sample_entries();
    let mut selection = Vec::new();
    let mut anchor = None;
    click_file(
        &entries,
        &mut selection,
        &mut anchor,
        std::path::Path::new("b.gbr"),
        false,
        false,
    );
    assert_eq!(selection, [std::path::PathBuf::from("b.gbr")]);
    click_file(
        &entries,
        &mut selection,
        &mut anchor,
        std::path::Path::new("d.gbr"),
        false,
        true,
    );
    assert_eq!(
        selection,
        [
            std::path::PathBuf::from("b.gbr"),
            std::path::PathBuf::from("c.gbr"),
            std::path::PathBuf::from("d.gbr"),
        ]
    );
    click_file(
        &entries,
        &mut selection,
        &mut anchor,
        std::path::Path::new("a.gbr"),
        false,
        true,
    );
    assert_eq!(
        selection,
        [
            std::path::PathBuf::from("a.gbr"),
            std::path::PathBuf::from("b.gbr"),
        ]
    );
}

#[test]
fn file_clicks_toggle_one_and_include_a_folder_in_a_range() {
    let entries = sample_entries();
    let mut selection = vec![
        std::path::PathBuf::from("a.gbr"),
        std::path::PathBuf::from("b.gbr"),
    ];
    let mut anchor = Some(std::path::PathBuf::from("b.gbr"));
    click_file(
        &entries,
        &mut selection,
        &mut anchor,
        std::path::Path::new("c.gbr"),
        true,
        false,
    );
    click_file(
        &entries,
        &mut selection,
        &mut anchor,
        std::path::Path::new("c.gbr"),
        true,
        false,
    );
    assert_eq!(
        selection,
        [
            std::path::PathBuf::from("a.gbr"),
            std::path::PathBuf::from("b.gbr"),
        ]
    );
    click_file(
        &entries,
        &mut selection,
        &mut anchor,
        std::path::Path::new("d.gbr"),
        false,
        false,
    );
    assert_eq!(selection, [std::path::PathBuf::from("d.gbr")]);
    click_file(
        &entries,
        &mut selection,
        &mut anchor,
        std::path::Path::new("folder"),
        false,
        false,
    );
    click_file(
        &entries,
        &mut selection,
        &mut anchor,
        std::path::Path::new("b.gbr"),
        false,
        true,
    );
    assert_eq!(
        selection,
        [
            std::path::PathBuf::from("folder"),
            std::path::PathBuf::from("a.gbr"),
            std::path::PathBuf::from("b.gbr"),
        ]
    );
}

fn sample_entries() -> Vec<Entry> {
    let entry = |name: &str, folder: bool| Entry {
        name: name.to_owned(),
        path: std::path::PathBuf::from(name),
        folder,
        size: 0,
        modified: None,
    };
    vec![
        entry("folder", true),
        entry("a.gbr", false),
        entry("b.gbr", false),
        entry("c.gbr", false),
        entry("d.gbr", false),
    ]
}
