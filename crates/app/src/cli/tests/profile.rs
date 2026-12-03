//! `--profile` resolves the same book the window writes.

use etcharion_dfm::Profile;

fn store_with(dir: &std::path::Path, profile: &Profile) -> std::path::PathBuf {
    let path = dir.join("dfm-profiles.json");
    let book = serde_json::json!({
        "profiles": [serde_json::to_value(profile).unwrap()],
    });
    std::fs::write(&path, serde_json::to_string(&book).unwrap()).unwrap();
    path
}

#[test]
fn a_profile_in_the_store_resolves_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::empty("custom-1", "Shop");
    profile.validate().unwrap();
    let store = store_with(dir.path(), &profile);

    let loaded = crate::cli::load_profile_from("Shop", Some(&store)).expect("the store resolves");
    assert_eq!(loaded.id, "custom-1");
    assert_eq!(loaded.name, "Shop");
}

#[test]
fn a_missing_name_fails_with_the_store_path_named() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::empty("custom-1", "Shop");
    let store = store_with(dir.path(), &profile);

    let error = crate::cli::load_profile_from("missing", Some(&store)).unwrap_err();
    assert!(
        error.contains(&store.display().to_string()),
        "the store path is missing from {error}"
    );
    assert!(error.contains("--profile"), "{error}");
}
