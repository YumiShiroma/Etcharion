//! Tests for the editor module.

use super::*;
use crate::profile_book::ProfileBook;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// A window drawn by the real body, with the state a test wants to change.
struct Probe {
    draft: Profile,
    creating: bool,
    templates: Vec<Template>,
    template: String,
    level: Level,
    foil_um: u16,
    path: String,
    note: Option<String>,
    baseline: Option<String>,
    remembered: Option<[f32; 4]>,
    force: RectForce,
    size: WindowSize,
    event: Event,
    seen: Option<[f32; 4]>,
}

fn example() -> Template {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/templates/rezonit.json");
    Template::read(&path).expect("the example template is valid")
}

fn probe() -> Probe {
    Probe {
        draft: Profile::empty("custom-1", "Custom 1"),
        creating: true,
        templates: Vec::new(),
        template: String::new(),
        level: Level::Basic,
        foil_um: 35,
        path: String::new(),
        note: None,
        baseline: None,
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
    let mut form = Form {
        draft: &mut state.draft,
        creating: state.creating,
        templates: &state.templates,
        template_id: &mut state.template,
        level: &mut state.level,
        foil_um: &mut state.foil_um,
        import_path: &mut state.path,
        note: state.note.as_deref(),
        baseline: baseline.as_deref(),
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
    state.event.import |= event.import;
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
    state.templates = vec![example()];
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
    state.templates = vec![example()];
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
        &state.templates,
    );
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
