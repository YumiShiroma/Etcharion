//! Tests for the editor module.

use super::*;
use crate::profile_book::ProfileBook;
use crate::template_library::TemplateLibrary;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn example_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/templates/rezonit-rigid.json")
}

fn example() -> Template {
    Template::read(&example_path()).expect("the example template is valid")
}

fn installed(template: Template) -> TemplateEntry {
    TemplateEntry {
        path: std::path::PathBuf::from(format!("{}.json", template.id)),
        id: template.id.clone(),
        name: template.name.clone(),
        template: Some(template),
        error: None,
    }
}

fn scratch(_name: &str) -> tempfile::TempDir {
    tempfile::tempdir().expect("a scratch folder")
}

/// A window drawn by the real body, with the state a test wants to change.
struct Probe {
    draft: Profile,
    creating: bool,
    entries: Vec<TemplateEntry>,
    template: String,
    level: Level,
    foil_um: u16,
    path: String,
    paste: bool,
    privacy: crate::privacy::Privacy,
    note: Option<String>,
    baseline: Option<String>,
    /// What the Choose… button answers, standing in for the file dialog.
    choose: Option<std::path::PathBuf>,
    confirm_delete: bool,
    remembered: Option<[f32; 4]>,
    force: RectForce,
    size: WindowSize,
    event: Event,
    seen: Option<[f32; 4]>,
}

fn probe() -> Probe {
    Probe {
        draft: Profile::empty("custom-1", "Custom 1"),
        creating: true,
        entries: Vec::new(),
        template: String::new(),
        level: Level::Basic,
        foil_um: 35,
        path: String::new(),
        paste: false,
        privacy: crate::privacy::Privacy::default(),
        note: None,
        baseline: None,
        choose: None,
        confirm_delete: false,
        remembered: None,
        force: RectForce::default(),
        size: PROFILE_WINDOW,
        event: Event::default(),
        seen: None,
    }
}

fn draw(ui: &mut egui::Ui, state: &mut Probe) {
    let localizer = etcharion_i18n::Localizer::new("en").expect("the test locale loads");
    let baseline = state.baseline.clone();
    let templates: Vec<Template> = state
        .entries
        .iter()
        .filter_map(|entry| entry.template.clone())
        .collect();
    let mut form = Form {
        draft: &mut state.draft,
        creating: state.creating,
        templates: &templates,
        entries: &state.entries,
        template_id: &mut state.template,
        level: &mut state.level,
        foil_um: &mut state.foil_um,
        import_path: &mut state.path,
        paste: &mut state.paste,
        privacy: &state.privacy,
        note: state.note.as_deref(),
        baseline: baseline.as_deref(),
        confirm_delete: &mut state.confirm_delete,
    };
    let (rect, event) = show(
        ui.ctx(),
        &localizer,
        Theme::Dark,
        &mut form,
        state.size,
        &mut state.force,
        state.remembered,
    );
    state.seen = Some(rect);
    state.event.close |= event.close;
    state.event.save |= event.save;
    state.event.choose |= event.choose;
    state.event.import |= event.import;
    state.event.fill |= event.fill;
    state.event.remove_profile |= event.remove_profile;
    if event.choose
        && let Some(path) = state.choose.clone()
    {
        state.path = path.display().to_string();
        state.note = None;
    }
    if event.delete.is_some() {
        state.event.delete = event.delete;
    }
}

fn harness(size: [f32; 2], state: Probe) -> Harness<'static, Probe> {
    Harness::builder()
        .with_size(size)
        .build_ui_state(draw, state)
}

fn area(harness: &Harness<'_, Probe>) -> egui::Rect {
    harness
        .ctx
        .memory(|memory| memory.area_rect(egui::Id::new(("floating-window", "dfm-profile"))))
        .expect("the profile window was shown")
}

#[test]
fn the_window_constants_are_the_mockups() {
    assert_eq!(PROFILE_WINDOW.default, [780.0, 620.0]);
    assert_eq!(PROFILE_WINDOW.min, [560.0, 620.0]);
    assert_eq!(PROFILE_WINDOW.max, [1040.0, 900.0]);
}

#[test]
fn opening_at_the_default_size_equals_the_constants() {
    let mut harness = harness([1000.0, 900.0], probe());
    for _ in 0..4 {
        harness.run();
    }
    let rect = area(&harness);
    assert!(
        (rect.width() - 780.0).abs() <= 2.0,
        "the width is {}",
        rect.width()
    );
    let saved = harness.state().seen.expect("the window was shown");
    assert!(
        (saved[2] - 780.0).abs() <= 2.0 && (saved[3] - 620.0).abs() <= 2.0,
        "Layout keeps {saved:?} instead of the constants"
    );
}

#[test]
fn the_two_columns_sit_side_by_side_at_the_default_width() {
    let mut harness = harness([1000.0, 900.0], probe());
    harness.run();
    let identity = harness.get_by_label("WHAT THIS PROFILE IS").rect();
    let checks = harness.get_by_label("What it will check").rect();
    assert!(identity.left() < checks.left(), "the columns did not split");
}

#[test]
fn the_narrow_window_stacks_and_does_not_widen() {
    let mut state = probe();
    state.remembered = Some([0.0, 0.0, 560.0, 620.0]);
    let mut harness = harness([560.0, 620.0], state);
    for _ in 0..4 {
        harness.run();
    }
    let rect = area(&harness);
    assert!(
        (rect.width() - 560.0).abs() <= 2.0,
        "a narrow window widened to {}",
        rect.width()
    );
    let saved = harness.state().seen.expect("the window was shown");
    assert!(
        (saved[2] - 560.0).abs() <= 2.0 && (saved[3] - 620.0).abs() <= 2.0,
        "Layout keeps {saved:?} instead of the minimum"
    );
    let identity = harness.get_by_label("WHAT THIS PROFILE IS").rect();
    let checks = harness.get_by_label("What it will check").rect();
    assert!(
        identity.bottom() <= checks.top(),
        "the identity column is not above the checks at 560"
    );
}

#[test]
fn changing_the_level_and_foil_changes_the_preview_not_the_draft() {
    let mut state = probe();
    state.entries = vec![installed(example())];
    state.template = "rezonit".to_owned();
    let mut harness = harness([1000.0, 900.0], state);
    harness.run();
    assert!(
        harness.query_all_by_label("0.200 mm").next().is_some(),
        "the Basic trace width is not in the summary"
    );
    harness.get_by_label("Advanced").click();
    harness.run();
    assert!(
        harness.query_all_by_label("0.150 mm").next().is_some(),
        "the Advanced trace width is not in the summary"
    );
    assert_eq!(
        harness.state().draft.trace_width_nm,
        0,
        "the preview wrote the draft"
    );
    harness.get_by_label("18 µm").click();
    harness.run();
    assert!(
        harness.query_all_by_label("0.100 mm").next().is_some(),
        "the 18 µm trace width is not in the summary"
    );
    assert_eq!(
        harness.state().draft.trace_width_nm,
        0,
        "the foil preview wrote the draft"
    );
}

#[test]
fn an_unset_limit_is_listed_as_not_checked() {
    let mut harness = harness([1000.0, 900.0], probe());
    harness.run();
    let shown = harness.query_all_by_label("not checked").count();
    assert_eq!(shown, 28, "an empty class-2 profile has 28 unset rows");
}

#[test]
fn a_missing_template_shows_its_note_in_the_template_group() {
    let mut state = probe();
    state.creating = false;
    state.draft = example().create_profile("mine", "Mine", Level::Advanced, 35, 2);
    let mut harness = harness([1000.0, 900.0], state);
    harness.run();
    assert!(
        harness
            .query_by_label_contains("no longer installed")
            .is_some(),
        "the template group does not say the template is gone"
    );
}

#[test]
fn a_changed_name_turns_the_dirty_note_on() {
    let mut state = probe();
    state.baseline = Some(fingerprint(&state.draft, "", Level::Basic, 35));
    let mut harness = harness([1000.0, 900.0], state);
    harness.run();
    assert!(
        harness.query_by_label("Unsaved changes").is_none(),
        "an untouched window is dirty"
    );
    harness.state_mut().draft.name = "Other".to_owned();
    harness.run();
    assert!(
        harness.query_by_label("Unsaved changes").is_some(),
        "a changed name is not marked"
    );
}

#[test]
fn create_saves_through_one_store_write_and_cancel_does_not() {
    let mut state = probe();
    state.entries = vec![installed(example())];
    state.template = "rezonit".to_owned();
    state.level = Level::Advanced;
    let mut harness = harness([1000.0, 900.0], state);
    harness.run();
    harness.get_by_label("Cancel").click();
    harness.run();
    let event = harness.state().event.clone();
    assert!(event.close && !event.save, "Cancel did not close");

    harness.get_by_label("Create").click();
    harness.run();
    assert!(harness.state().event.save, "Create did not ask to save");
    let state = harness.state();
    let mut book = ProfileBook::default();
    let saved = commit(
        &mut book,
        &state.draft,
        true,
        &state.template,
        state.level,
        state.foil_um,
        &state
            .entries
            .iter()
            .filter_map(|entry| entry.template.clone())
            .collect::<Vec<_>>(),
    )
    .0;
    assert_eq!(saved.trace_width_nm, 150_000);
    assert!(book.get("custom-1").is_some(), "the store has no profile");
}

#[test]
fn escape_cancels_and_enter_saves_without_a_focused_field() {
    let mut cancel = harness([1000.0, 900.0], probe());
    cancel.key_press(egui::Key::Escape);
    cancel.run();
    assert!(cancel.state().event.close, "Escape did not cancel");

    let mut save = harness([1000.0, 900.0], probe());
    save.key_press(egui::Key::Enter);
    save.run();
    assert!(save.state().event.save, "Enter did not save");
}

#[test]
fn enter_does_not_save_while_a_text_field_has_focus() {
    let mut harness = harness([1000.0, 900.0], probe());
    harness.run();
    harness
        .query_all_by_role(egui::accesskit::Role::TextInput)
        .next()
        .expect("the name field is a text input")
        .click();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(
        !harness.state().event.save,
        "Enter saved while the name field was focused"
    );
}

#[test]
fn choosing_a_template_shows_its_name_and_imports_it() {
    let mut state = probe();
    state.choose = Some(example_path());
    let mut harness = harness([1000.0, 900.0], state);
    harness.run();
    harness.get_by_label("Choose…").click();
    harness.run();
    assert_eq!(
        harness.state().path,
        example_path().display().to_string(),
        "the stub action did not reach the import row"
    );
    assert!(
        harness.query_all_by_label("rezonit-rigid.json").count() == 1,
        "the chosen file name is not shown once"
    );
    assert!(
        harness.query_by_label_contains("/docs/").is_none(),
        "the row printed the path instead of the file name"
    );
    harness.get_by_label("Import…").click();
    harness.run();
    assert!(harness.state().event.import, "Import was not asked for");
    let mut library = TemplateLibrary::default();
    let target = scratch("choose");
    let id = library
        .import_into(
            std::path::Path::new(&harness.state().path),
            Some(target.path()),
        )
        .expect("the chosen template imports");
    assert_eq!(id, "rezonit");
    assert_eq!(library.templates.len(), 1);
}

#[test]
fn a_private_template_is_named_by_no_path() {
    let mut state = probe();
    state.privacy = crate::privacy::Privacy::new(false, vec!["/private/job".into()]);
    state.path = "/private/job/rezonit-rigid.json".to_owned();
    let mut harness = harness([1000.0, 900.0], state);
    harness.run();
    assert!(
        harness.query_by_label_contains("a private file").is_some(),
        "the private folder was not replaced by the neutral phrase"
    );
    assert!(
        harness.query_all_by_label("rezonit-rigid.json").count() == 0,
        "a private file name was shown"
    );
}

#[test]
fn an_untouched_path_shows_no_error_and_does_not_import() {
    let mut harness = harness([1000.0, 900.0], probe());
    harness.run();
    assert!(
        harness.query_by_label_contains("cannot read").is_none(),
        "an untouched import row printed a read error"
    );
    assert!(
        harness.query_by_label_contains("No file chosen").is_some(),
        "the row does not say that nothing is chosen yet"
    );
    harness.get_by_label("Import…").click();
    harness.run();
    assert!(
        !harness.state().event.import,
        "Import fired with an empty path"
    );
}

#[test]
fn the_empty_state_names_no_path_and_keeps_the_example_as_text() {
    let mut harness = harness([1000.0, 900.0], probe());
    harness.run();
    assert!(
        harness
            .query_by_label_contains(
                "No templates installed — import one, or start from an empty profile"
            )
            .is_some(),
        "the empty state does not offer the picker"
    );
    assert!(
        harness
            .query_by_label_contains("docs/templates/rezonit-rigid.json")
            .is_some(),
        "the example link is gone"
    );
    assert!(
        harness.query_by_label_contains("cannot read").is_none(),
        "the empty state carries an error line"
    );
}

#[test]
fn a_broken_template_file_is_listed_with_its_reason_and_cannot_be_chosen() {
    let path = std::path::PathBuf::from("/templates/rezonit-flex.json");
    let mut state = probe();
    state.entries = vec![TemplateEntry {
        path: path.clone(),
        id: String::new(),
        name: "rezonit-flex.json".to_owned(),
        template: None,
        error: Some("expected value at line 1 column 2".to_owned()),
    }];
    let mut harness = harness([1000.0, 900.0], state);
    harness.run();
    assert!(
        harness
            .query_by_label_contains("rezonit-flex.json — cannot read: expected value")
            .is_some(),
        "the broken file is hidden instead of listed with its reason"
    );
    assert!(
        harness.state().template.is_empty(),
        "a broken file became the chosen template"
    );
    harness.get_by_label("Delete").click();
    harness.run();
    assert_eq!(
        harness.state().event.delete,
        Some(path),
        "a broken file has no Delete action"
    );
}

#[test]
fn fill_from_template_is_offered_only_when_editing_with_a_template_chosen() {
    let mut creating = probe();
    creating.entries = vec![installed(example())];
    creating.template = "rezonit".to_owned();
    let mut creation = harness([1000.0, 900.0], creating);
    creation.run();
    assert!(
        creation.query_by_label("Fill from template…").is_none(),
        "the creation window offered a fill instead of creating"
    );

    let mut editing = probe();
    editing.creating = false;
    editing.entries = vec![installed(example())];
    editing.template = "rezonit".to_owned();
    let mut editing = harness([1000.0, 900.0], editing);
    editing.run();
    editing.get_by_label("Fill from template…").click();
    editing.run();
    assert!(editing.state().event.fill, "Fill was not asked for");
}

#[test]
fn a_column_keeps_at_least_the_scrollbar_width_clear() {
    let scroll = egui::style::ScrollStyle::floating();
    for viewport in [780.0, 560.0] {
        let content = column_width(viewport, &scroll);
        assert!(
            viewport - content >= scroll.bar_width,
            "at {viewport} the content is {content}, leaving less than the bar"
        );
    }
}

#[test]
fn a_right_aligned_value_does_not_intersect_the_scrollbar() {
    for (screen, remembered) in [
        ([1000.0, 900.0], None),
        ([560.0, 620.0], Some([0.0, 0.0, 560.0, 620.0])),
    ] {
        let mut state = probe();
        state.remembered = remembered;
        let mut harness = harness(screen, state);
        for _ in 0..4 {
            harness.run();
        }
        let pane = area(&harness);
        let bar = harness
            .query_all_by_role(egui::accesskit::Role::ScrollBar)
            .map(|node| node.rect())
            .find(|rect| rect.center().x > pane.center().x)
            .expect("the right scroll bar is not in the accessibility tree");
        let value = harness
            .query_all_by_label("0.065 mm")
            .next()
            .expect("the dielectric value is not in the summary");
        if value.rect().center().y > bar.bottom() {
            value.scroll_to_me();
            harness.run();
        }
        let value = harness
            .query_all_by_label("0.065 mm")
            .next()
            .expect("the dielectric value left the summary")
            .rect();
        assert!(
            value.right() <= bar.left(),
            "the value ends at {} under a bar that starts at {}",
            value.right(),
            bar.left()
        );
    }
}

#[test]
fn the_three_level_chips_share_one_row() {
    let mut harness = harness([1000.0, 900.0], probe());
    harness.run();
    let centres: Vec<f32> = ["Basic", "Advanced", "Extreme"]
        .into_iter()
        .map(|label| harness.get_by_label(label).rect().center().y)
        .collect();
    let first = centres[0];
    assert!(
        centres.iter().all(|centre| (centre - first).abs() <= 1.0),
        "the level chips do not share a baseline: {centres:?}"
    );
}

#[test]
fn all_three_level_chips_stay_visible_at_the_minimum_width() {
    let mut state = probe();
    state.remembered = Some([0.0, 0.0, 560.0, 620.0]);
    let mut harness = harness([560.0, 620.0], state);
    for _ in 0..4 {
        harness.run();
    }
    let pane = area(&harness);
    for label in ["Basic", "Advanced", "Extreme"] {
        let rect = harness.get_by_label(label).rect();
        assert!(
            rect.width() > 0.0 && pane.contains_rect(rect),
            "{label} is clipped at the minimum width: {rect:?} outside {pane:?}"
        );
    }
}

#[test]
fn deleting_a_profile_asks_once_and_then_reports_it() {
    let mut state = probe();
    state.creating = false;
    let mut harness = harness([1000.0, 900.0], state);
    for _ in 0..4 {
        harness.run();
    }
    harness.get_by_label("Delete").click();
    harness.run();
    assert!(
        harness.state().confirm_delete,
        "the first click opens the question, not the deed"
    );
    harness.get_by_label("Delete").click();
    harness.run();
    assert!(
        harness.state().event.remove_profile,
        "the second click removes the profile"
    );
    assert!(
        !harness.state().confirm_delete,
        "the question closes when the profile goes"
    );
}

#[test]
fn a_single_level_template_has_no_empty_level_row() {
    let rigid = Template::read(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/templates/jlcpcb-rigid.json"),
    )
    .expect("the rigid example");
    let mut state = probe();
    state.entries = vec![installed(rigid)];
    state.template = "jlcpcb".to_owned();
    let mut harness = harness([1000.0, 900.0], state);
    harness.run();
    assert_eq!(harness.query_all_by_label("Basic").count(), 1);
    assert_eq!(
        harness.query_all_by_label("Advanced").count(),
        0,
        "an unpublished level was drawn as an empty row"
    );
    assert_eq!(harness.query_all_by_label("Extreme").count(), 0);
}

#[test]
fn the_board_type_is_a_chip_beside_the_level_and_the_values_show() {
    let flex = Template::read(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/templates/jlcpcb-flex.json"),
    )
    .expect("the flex example");
    let mut state = probe();
    state.entries = vec![installed(flex)];
    state.template = "jlcpcb-flex".to_owned();
    state.foil_um = 35;
    let mut harness = harness([1000.0, 900.0], state);
    harness.run();
    assert!(
        harness.query_by_label("flex").is_some(),
        "the board type is not shown as a chip"
    );
    assert!(
        harness.query_all_by_label("0.102 mm").next().is_some(),
        "the 1 oz flex trace width is not in the summary"
    );
}
