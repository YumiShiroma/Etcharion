//! Tests for the summary module.

use super::*;

fn example() -> Template {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/templates/rezonit-rigid.json");
    Template::read(&path).expect("the example template is valid")
}

fn localizer() -> etcharion_i18n::Localizer {
    etcharion_i18n::Localizer::new("en").expect("the test locale loads")
}

#[test]
fn a_template_profile_counts_its_rows_by_source() {
    let profile = example().create_profile("mine", "Mine", Level::Advanced, 35, 2);
    let counts = counts(&profile);
    assert_eq!(counts.template, 17, "template rows");
    assert_eq!(counts.ipc, 1, "the IPC dielectric floor");
    assert_eq!(counts.manual, 0);
    assert_eq!(counts.unset, 11);
    assert_eq!(counts.total(), 29, "the editor's rows");
}

#[test]
fn an_empty_profile_counts_only_the_ipc_floor() {
    let mut empty = Profile::empty("empty", "Empty");
    empty.ipc_class = 2;
    empty.apply_ipc();
    let counts = counts(&empty);
    assert_eq!(counts.template, 0);
    assert_eq!(counts.ipc, 1, "class 2 gets 0.065 mm from IPC-6012F");
    assert_eq!(counts.unset, 28);
    assert_eq!(counts.checked(), 1);
}

#[test]
fn an_unset_row_reads_not_checked() {
    let empty = Profile::empty("empty", "Empty");
    let field = FIELDS
        .iter()
        .find(|field| field.key == "silk_text_height_nm")
        .expect("the text row exists");
    assert_eq!(
        value_text(&empty, field, &localizer()),
        "not checked",
        "an unset row must be listed, not omitted"
    );
}

#[test]
fn a_changed_level_changes_the_value_without_touching_the_draft() {
    let draft = Profile::empty("custom-1", "Custom 1");
    let templates = vec![example()];
    let basic = preview(&draft, &templates, "rezonit", Level::Basic, 35);
    let advanced = preview(&draft, &templates, "rezonit", Level::Advanced, 35);
    assert_eq!(basic.trace_width_nm, 200_000);
    assert_eq!(advanced.trace_width_nm, 150_000);
    assert_eq!(draft.trace_width_nm, 0, "the preview wrote the draft");
}

#[test]
fn the_template_group_names_the_level_and_foil() {
    let profile = example().create_profile("mine", "Mine", Level::Advanced, 35, 2);
    let text = origin_text(&localizer(), &profile, &[example()]);
    assert!(text.contains("Advanced"), "{text}");
    assert!(text.contains("35 µm"), "{text}");
}

#[test]
fn a_missing_template_is_named_as_no_longer_installed() {
    let profile = example().create_profile("mine", "Mine", Level::Advanced, 35, 2);
    let text = origin_text(&localizer(), &profile, &[]);
    assert!(text.contains("rezonit"), "{text}");
    assert!(text.contains("no longer installed"), "{text}");
}
