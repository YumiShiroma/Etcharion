use super::*;
use egui::{Key, Modifiers};

fn with(keys: &[Key], modifiers: Modifiers) -> Shortcuts {
    shortcuts(|key| keys.contains(&key), modifiers, false)
}

fn command() -> Modifiers {
    // egui-winit sets `command` from `ctrl` on Linux and Windows and from
    // `mac_cmd` on macOS; the helper mirrors a real press of that key.
    Modifiers {
        ctrl: cfg!(not(target_os = "macos")),
        mac_cmd: cfg!(target_os = "macos"),
        command: true,
        ..Modifiers::default()
    }
}

fn shift() -> Modifiers {
    Modifiers {
        shift: true,
        ..Modifiers::default()
    }
}

fn alt() -> Modifiers {
    Modifiers {
        alt: true,
        ..Modifiers::default()
    }
}

#[test]
fn the_restart_renderer_chord_does_not_collide_with_rotate() {
    // Ctrl+Shift+R is rotate-anticlockwise, so the escape hatch uses Alt.
    assert!(with(&[Key::R], command() | alt()).has(Shortcut::RestartRenderer));
    assert!(!with(&[Key::R], command() | shift()).has(Shortcut::RestartRenderer));
    assert!(with(&[Key::R], command() | shift()).has(Shortcut::RotateAnticlockwise));
}

#[test]
fn the_project_asks_for_two_palette_bindings() {
    // The reference implementation accepts both Ctrl+P and Ctrl+K.
    assert!(with(&[Key::P], command()).has(Shortcut::Palette));
    assert!(with(&[Key::K], command()).has(Shortcut::Palette));
    assert!(!with(&[Key::P], Modifiers::default()).has(Shortcut::Palette));
}

#[test]
fn help_and_escape_work_while_a_field_has_focus() {
    let pressed: &[Key] = &[Key::F1, Key::Escape];
    let keys = shortcuts(|key| pressed.contains(&key), Modifiers::default(), true);
    assert!(keys.has(Shortcut::Help));
    assert!(keys.has(Shortcut::CloseWindows));
    // Everything else is suppressed while typing.
    assert!(!keys.has(Shortcut::Fit));
}

#[test]
fn typing_suppresses_the_letter_bindings() {
    let keys = shortcuts(
        |key| matches!(key, Key::L | Key::M | Key::Delete | Key::Z),
        command(),
        true,
    );
    assert!(!keys.has(Shortcut::Labels));
    assert!(!keys.has(Shortcut::Measure));
    assert!(!keys.has(Shortcut::Delete));
    assert!(!keys.has(Shortcut::Undo));
}

#[test]
fn brackets_collapse_one_stack_at_a_time() {
    let left = with(&[Key::OpenBracket], Modifiers::default());
    assert!(left.has(Shortcut::LeftStack));
    assert!(!left.has(Shortcut::RightStack));

    let both = with(&[Key::OpenBracket, Key::CloseBracket], Modifiers::default());
    assert!(both.has(Shortcut::LeftStack));
    assert!(!both.has(Shortcut::RightStack));
}

#[test]
fn shift_changes_fit_zoom_rotate_and_nudge_not_the_key() {
    assert!(with(&[Key::F], Modifiers::default()).has(Shortcut::Fit));
    assert!(with(&[Key::F], shift()).has(Shortcut::FitWindow));
    assert!(with(&[Key::Z], command()).has(Shortcut::Undo));
    assert!(with(&[Key::U], command()).has(Shortcut::Redo));
    assert!(!with(&[Key::Z], command() | shift()).has(Shortcut::Redo));
    assert!(with(&[Key::R], command()).has(Shortcut::RotateClockwise));
    assert!(with(&[Key::R], command() | shift()).has(Shortcut::RotateAnticlockwise));
    assert!(with(&[Key::T], command()).has(Shortcut::MirrorX));
    assert!(with(&[Key::T], command() | shift()).has(Shortcut::MirrorY));
}

#[test]
fn preferences_open_with_the_command_comma() {
    assert!(with(&[Key::Comma], command()).has(Shortcut::Preferences));
    assert!(!with(&[Key::Comma], Modifiers::default()).has(Shortcut::Preferences));
}

#[test]
fn the_file_bindings_need_the_command_key() {
    assert!(with(&[Key::S], command()).has(Shortcut::Save));
    assert!(with(&[Key::S], command() | shift()).has(Shortcut::SaveAs));
    assert!(with(&[Key::N], command()).has(Shortcut::NewProject));
    assert!(with(&[Key::I], command()).has(Shortcut::Import));
    assert!(with(&[Key::O], command()).has(Shortcut::OpenFile));
    assert!(!with(&[Key::S], Modifiers::default()).has(Shortcut::Save));
    assert!(!with(&[Key::O], Modifiers::default()).has(Shortcut::OpenFile));
}

#[test]
fn command_suppresses_the_edit_letters() {
    // Ctrl+R and Ctrl+X belong to other commands; rotating a pad instead
    // would be a surprise.
    assert!(!with(&[Key::X, Key::Y], command()).has(Shortcut::MirrorX));
    assert!(with(&[Key::R], command()).has(Shortcut::RotateClockwise));
    assert!(with(&[Key::T], command()).has(Shortcut::MirrorX));
}

/// Splits a reference row into the keys it presses and its modifiers.
fn parse(spec: &str) -> (Vec<egui::Key>, egui::Modifiers) {
    let mut modifiers = egui::Modifiers::default();
    let mut pressed = Vec::new();
    if spec == "+" {
        return (vec![egui::Key::Plus], modifiers);
    }
    for part in spec.split('+') {
        match part {
            "Ctrl" => {
                modifiers.ctrl = true;
                modifiers.command = true;
            }
            "Shift" => modifiers.shift = true,
            "Alt" => modifiers.alt = true,
            "←" => pressed.push(egui::Key::ArrowLeft),
            "→" => pressed.push(egui::Key::ArrowRight),
            "↑" => pressed.push(egui::Key::ArrowUp),
            "↓" => pressed.push(egui::Key::ArrowDown),
            other => pressed.push(
                egui::Key::from_name(other)
                    .unwrap_or_else(|| panic!("unknown key in {spec}: {other}")),
            ),
        }
    }
    (pressed, modifiers)
}

#[test]
fn the_reference_table_matches_the_resolver() {
    for binding in BINDINGS {
        for spec in binding.keys {
            let (pressed, modifiers) = parse(spec);
            let keys = shortcuts(|key| pressed.contains(&key), modifiers, false);
            assert!(
                keys.has(binding.shortcut),
                "{spec} does not produce {:?}",
                binding.shortcut
            );
            assert_eq!(
                keys.0.count_ones(),
                1,
                "{spec} produces more than one binding"
            );
        }
    }
}

#[test]
fn the_hand_took_p_and_h_centres_the_cursor() {
    assert!(with(&[Key::P], Modifiers::default()).has(Shortcut::PanTool));
    assert!(with(&[Key::H], Modifiers::default()).has(Shortcut::CentreCursor));
    assert!(
        !with(&[Key::H], Modifiers::default()).has(Shortcut::PanTool),
        "H still lands on the old binding"
    );
}

#[test]
fn move_and_measure_no_longer_share_a_key() {
    assert!(with(&[Key::M], Modifiers::default()).has(Shortcut::Move));
    assert!(!with(&[Key::M], Modifiers::default()).has(Shortcut::Measure));
    assert!(with(&[Key::M], shift()).has(Shortcut::Measure));
    assert!(with(&[Key::F1], shift()).has(Shortcut::Shortcuts));
    assert!(!with(&[Key::F1], shift()).has(Shortcut::Help));
    assert!(with(&[Key::F1], Modifiers::default()).has(Shortcut::Help));
}

#[test]
fn move_copy_and_find_follow_the_edit_menu() {
    assert!(with(&[Key::M], Modifiers::default()).has(Shortcut::Move));
    assert!(with(&[Key::C], Modifiers::default()).has(Shortcut::Copy));
    assert!(with(&[Key::F], command()).has(Shortcut::Find));
    assert!(!with(&[Key::F], Modifiers::default()).has(Shortcut::Find));
}

#[test]
fn ctrl_f_finds_and_does_not_fit() {
    // The owner saw Ctrl+F fit the board instead of opening the search.
    let find = with(&[Key::F], command());
    assert!(find.has(Shortcut::Find));
    assert!(!find.has(Shortcut::Fit));

    let fit = with(&[Key::F], Modifiers::default());
    assert!(fit.has(Shortcut::Fit));
    assert!(!fit.has(Shortcut::Find));
}

#[test]
fn a_ctrl_only_report_is_still_ctrl() {
    // `Modifiers::command` is derived and was the only field read: a frame
    // that reported `ctrl` alone ran the plain `F` and never the search.
    let ctrl_only = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    let keys = with(&[Key::F], ctrl_only);
    assert!(keys.has(Shortcut::Find));
    assert!(!keys.has(Shortcut::Fit));
}

#[test]
fn a_command_binding_stops_when_ctrl_is_released() {
    // A source that reports the key as still down must not keep firing
    // Ctrl+F once Ctrl is up.
    let specs = parse_keys("Ctrl+F");
    assert_eq!(specs.len(), 1);
    assert!(specs[0].matches(&|key| key == Key::F, command()));
    assert!(!specs[0].matches(&|key| key == Key::F, Modifiers::default()));
    assert!(!specs[0].matches(&|_| false, command()));
}

#[test]
fn shift_l_is_part_references_and_bare_l_is_labels() {
    let refs = with(&[Key::L], shift());
    assert!(refs.has(Shortcut::PartReferences));
    assert!(!refs.has(Shortcut::Labels));

    let labels = with(&[Key::L], Modifiers::default());
    assert!(labels.has(Shortcut::Labels));
    assert!(!labels.has(Shortcut::PartReferences));
}

#[test]
fn an_extra_shift_does_not_fall_back_to_the_unmodified_binding() {
    let shifted = with(&[Key::Z], command() | shift());
    assert!(!shifted.has(Shortcut::Undo));

    let rotated = with(&[Key::R], command() | shift());
    assert!(rotated.has(Shortcut::RotateAnticlockwise));
    assert!(!rotated.has(Shortcut::RotateClockwise));
}

#[test]
fn super_is_a_held_modifier_even_when_the_spec_names_none() {
    let super_only = Modifiers {
        mac_cmd: true,
        ..Modifiers::default()
    };
    assert!(!with(&[Key::F], super_only).has(Shortcut::Fit));
}

#[test]
fn delete_does_not_accept_the_backspace_key() {
    assert!(with(&[Key::Delete], Modifiers::default()).has(Shortcut::Delete));
    assert!(!with(&[Key::Backspace], Modifiers::default()).has(Shortcut::Delete));
}

#[test]
fn tab_cycles_the_selection_in_both_directions() {
    assert!(with(&[Key::Tab], Modifiers::default()).has(Shortcut::CycleForward));
    assert!(with(&[Key::Tab], shift()).has(Shortcut::CycleBackward));
    assert!(!with(&[Key::Tab], Modifiers::default()).has(Shortcut::CycleBackward));
}

#[test]
fn arrows_nudge_and_the_operators_resize() {
    let keys = with(&[Key::ArrowLeft, Key::ArrowUp], Modifiers::default());
    assert!(keys.has(Shortcut::NudgeLeft));
    assert!(keys.has(Shortcut::NudgeUp));
    assert!(!keys.has(Shortcut::NudgeRight));
    assert!(with(&[Key::Equals], Modifiers::default()).has(Shortcut::Widen));
    assert!(with(&[Key::Plus], Modifiers::default()).has(Shortcut::Widen));
    assert!(with(&[Key::Minus], Modifiers::default()).has(Shortcut::Narrow));
}

#[test]
fn an_override_replaces_the_default_key() {
    let mut overrides = BTreeMap::new();
    overrides.insert(Shortcut::Fit.key().to_owned(), "G".to_owned());
    let g = shortcuts_with(&overrides, |key| key == Key::G, Modifiers::default(), false);
    assert!(g.has(Shortcut::Fit));
    let f = shortcuts_with(&overrides, |key| key == Key::F, Modifiers::default(), false);
    assert!(!f.has(Shortcut::Fit));
}

#[test]
fn two_shortcuts_on_one_key_are_reported() {
    let mut overrides = BTreeMap::new();
    overrides.insert(Shortcut::Fit.key().to_owned(), "L".to_owned());
    let pairs = conflicts(&overrides);
    assert!(
        pairs.contains(&(Shortcut::Fit.key(), Shortcut::Labels.key())),
        "expected a Fit/Labels conflict, got {pairs:?}"
    );
}

#[test]
fn a_focused_text_field_keeps_delete_for_its_text() {
    let delete = |key| key == Key::Delete;
    assert!(
        shortcuts(delete, Modifiers::default(), false).has(Shortcut::Delete),
        "Delete removes the selection when no text field has the keyboard"
    );
    assert!(
        !shortcuts(delete, Modifiers::default(), true).has(Shortcut::Delete),
        "a focused text field keeps Delete for its own editing"
    );
}

#[test]
fn a_bad_binding_is_invalid_and_ignored() {
    assert!(!valid_text("Nope+Q"));
    let mut overrides = BTreeMap::new();
    overrides.insert(Shortcut::Fit.key().to_owned(), "Nope+Q".to_owned());
    let keys = shortcuts_with(&overrides, |_| true, Modifiers::default(), false);
    assert!(!keys.has(Shortcut::Fit));
}

#[test]
fn an_unbound_key_does_nothing() {
    assert_eq!(with(&[Key::Q], Modifiers::default()), Shortcuts::default());
}

#[test]
fn the_bindings_read_the_input_state_egui_produces() {
    use egui_kittest::Harness;

    // A key press is two events, down and up, and each is its own frame at
    // zero dt. The test records whether the binding fired in either frame.
    let mut harness = Harness::new_ui_state(
        |ui, seen: &mut (bool, bool)| {
            let typing = ui.ctx().egui_wants_keyboard_input();
            let keys = ui
                .ctx()
                .input(|input| shortcuts(|key| input.key_pressed(key), input.modifiers, typing));
            seen.0 |= keys.has(Shortcut::Labels);
            seen.1 |= keys.has(Shortcut::Narrow);
        },
        (false, false),
    );
    harness.run_steps(1);
    assert_eq!(*harness.state(), (false, false));

    harness.key_press(Key::L);
    harness.run_steps(2);
    assert_eq!(*harness.state(), (true, false));

    harness.key_press(Key::Minus);
    harness.run_steps(2);
    assert_eq!(*harness.state(), (true, true));
}

#[test]
fn a_focused_text_field_suppresses_the_letter_bindings() {
    use egui_kittest::Harness;

    let mut harness = Harness::new_ui_state(
        |ui, seen: &mut bool| {
            let mut text = String::from("search");
            let id = ui.make_persistent_id("search-field");
            ui.add(egui::TextEdit::singleline(&mut text).id(id));
            ui.memory_mut(|memory| memory.request_focus(id));
            let typing = ui.ctx().egui_wants_keyboard_input();
            let keys = ui
                .ctx()
                .input(|input| shortcuts(|key| input.key_pressed(key), input.modifiers, typing));
            *seen |= keys.has(Shortcut::Labels);
        },
        false,
    );
    harness.run();

    harness.key_press(Key::L);
    harness.run_steps(2);
    assert!(!*harness.state(), "a search box must not toggle labels");
}
#[test]
fn a_single_letter_is_a_valid_binding() {
    assert!(valid_text("g"));
}

fn key_event(key: Key, command: bool, shift: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            command,
            shift,
            ..Modifiers::default()
        },
    }
}

#[test]
fn a_captured_key_becomes_a_spec_that_resolves_back() {
    let Some(Capture::Bind(text)) = capture(&[key_event(Key::R, true, true)]) else {
        panic!("expected a binding");
    };
    assert_eq!(text, "Ctrl+Shift+R");
    let parsed = parse_keys(&text);
    assert_eq!(parsed.len(), 1);
    let both = Modifiers {
        command: true,
        shift: true,
        ..Modifiers::default()
    };
    let command_only = Modifiers {
        command: true,
        ..Modifiers::default()
    };
    assert!(parsed[0].matches(&|key| key == Key::R, both));
    assert!(!parsed[0].matches(&|key| key == Key::R, command_only));
}

#[test]
fn escape_cancels_a_capture() {
    assert_eq!(
        capture(&[key_event(Key::Escape, false, false)]),
        Some(Capture::Cancel)
    );
}

#[test]
fn shift_on_a_symbol_is_not_a_modifier() {
    let Some(Capture::Bind(text)) = capture(&[key_event(Key::Plus, false, true)]) else {
        panic!("expected a binding");
    };
    assert_eq!(text, "Plus");
}

#[test]
fn a_menu_hint_is_read_from_the_table_and_the_overrides() {
    // The menus used to spell "Ctrl+Z" out; a rebound key left them lying.
    let plain = BTreeMap::new();
    assert_eq!(label(Shortcut::Undo, &plain), "Ctrl+Z");
    assert_eq!(label(Shortcut::MirrorY, &plain), "Shift+Ctrl+T");
    assert_eq!(label(Shortcut::Delete, &plain), "Delete");

    let mut rebound = BTreeMap::new();
    rebound.insert("undo".to_owned(), "Ctrl+Shift+Z".to_owned());
    assert_eq!(label(Shortcut::Undo, &rebound), "Ctrl+Shift+Z");
    assert_eq!(label(Shortcut::Redo, &rebound), "Ctrl+U");
}

#[test]
fn the_reference_keeps_the_groups_of_the_table_in_order() {
    let groups = reference("", &BTreeMap::new(), |help: &str| help.to_owned());
    let names: Vec<&str> = groups.iter().map(|group| group.group).collect();
    assert_eq!(
        names,
        [
            "shortcut-group-file",
            "shortcut-group-view",
            "shortcut-group-tools",
            "shortcut-group-edit",
            "shortcut-group-windows",
        ]
    );
    let indexes: Vec<usize> = groups
        .iter()
        .flat_map(|group| group.rows.iter().map(|row| row.index))
        .collect();
    assert_eq!(indexes, (0..BINDINGS.len()).collect::<Vec<_>>());
}

#[test]
fn every_row_starts_the_action_at_one_x_and_ends_the_keys_at_one_x() {
    let narrow = RowColumns::for_width(360.0);
    let wide = RowColumns::for_width(900.0);
    assert!((narrow.action_x - wide.action_x).abs() < 1e-3);
    assert!((narrow.keys_width - KEY_COLUMN_WIDTH).abs() < 1e-3);
    assert!((wide.keys_width - KEY_COLUMN_WIDTH).abs() < 1e-3);
    assert!((wide.keys_right - (900.0 - 6.0)).abs() < 1e-3);
    assert!(narrow.action_right < narrow.keys_left);
    assert!(narrow.keys_left < narrow.keys_right);
}

#[test]
fn the_table_starts_with_the_first_groups_header() {
    let identity = |help: &str| help.to_owned();
    let groups = reference("", &BTreeMap::new(), identity);
    let lines = table_lines(&groups);
    assert_eq!(
        lines.first(),
        Some(&TableLine::Header("shortcut-group-file"))
    );
    for group in &groups {
        let at = lines
            .iter()
            .position(|line| *line == TableLine::Header(group.group))
            .expect("every shown group has a header");
        assert_eq!(lines[at + 1], TableLine::Row(&group.rows[0]));
    }
    let headers = lines
        .iter()
        .filter(|line| matches!(line, TableLine::Header(_)))
        .count();
    assert_eq!(headers, groups.len());
}

#[test]
fn a_row_carries_the_effective_keys_of_its_action() {
    let fit = BINDINGS
        .iter()
        .position(|binding| binding.shortcut == Shortcut::Fit)
        .expect("the table binds Fit");
    let mut overrides = BTreeMap::new();
    overrides.insert(Shortcut::Fit.key().to_owned(), "G".to_owned());
    let groups = reference("", &overrides, |help: &str| help.to_owned());
    let row = groups
        .iter()
        .flat_map(|group| &group.rows)
        .find(|row| row.index == fit)
        .expect("Fit is in the reference");
    assert_eq!(row.current, ["G"]);
    assert_eq!(row.default, ["F"]);
    assert!(row.rebound);

    let plain = reference("", &BTreeMap::new(), |help: &str| help.to_owned());
    let row = plain
        .iter()
        .flat_map(|group| &group.rows)
        .find(|row| row.index == fit)
        .expect("Fit is in the reference");
    assert_eq!(row.current, ["F"]);
    assert_eq!(row.default, ["F"]);
    assert!(!row.rebound);
}

#[test]
fn a_search_matches_the_action_name() {
    let english = crate::test_support::english();
    let groups = reference("save", &BTreeMap::new(), |help| english.tr(help));
    let helps: Vec<&str> = groups
        .iter()
        .flat_map(|group| &group.rows)
        .map(|row| BINDINGS[row.index].help)
        .collect();
    assert!(helps.contains(&"help-save"), "{helps:?}");
    assert!(helps.contains(&"action-save-as"), "{helps:?}");
    assert!(!helps.contains(&"help-rotate-cw"), "{helps:?}");
    assert!(!helps.contains(&"help-rotate-ccw"), "{helps:?}");
}

#[test]
fn the_rotate_bindings_have_their_own_descriptions_in_both_locales() {
    let binding = |shortcut| {
        BINDINGS
            .iter()
            .find(|binding| binding.shortcut == shortcut)
            .expect("the rotate binding is in the table")
    };
    let clockwise = binding(Shortcut::RotateClockwise);
    let anticlockwise = binding(Shortcut::RotateAnticlockwise);
    assert_eq!(clockwise.help, "help-rotate-cw");
    assert_eq!(anticlockwise.help, "help-rotate-ccw");
    for locale in ["en", "ru"] {
        let localizer = etcharion_i18n::Localizer::new(locale).expect("the test locale loads");
        assert!(
            localizer.has(clockwise.help),
            "{locale} lacks clockwise help"
        );
        assert!(
            localizer.has(anticlockwise.help),
            "{locale} lacks anticlockwise help"
        );
        assert_ne!(
            localizer.tr(clockwise.help),
            localizer.tr(anticlockwise.help),
            "{locale} gives both directions one sentence"
        );
    }
}

#[test]
fn a_search_matches_a_key_of_the_action() {
    let shortcuts = BINDINGS
        .iter()
        .position(|binding| binding.shortcut == Shortcut::Shortcuts)
        .expect("the table binds Shift+F1");
    let groups = reference("shift+f1", &BTreeMap::new(), |help: &str| help.to_owned());
    let indexes: Vec<usize> = groups
        .iter()
        .flat_map(|group| group.rows.iter().map(|row| row.index))
        .collect();
    assert_eq!(indexes, [shortcuts]);

    let none = reference("no such chord", &BTreeMap::new(), |help: &str| {
        help.to_owned()
    });
    assert!(none.is_empty());
}

#[test]
fn a_duplicated_chord_marks_both_actions() {
    let mut overrides = BTreeMap::new();
    overrides.insert(Shortcut::Fit.key().to_owned(), "L".to_owned());
    let groups = reference("", &overrides, |help: &str| help.to_owned());
    let row = |shortcut: Shortcut| {
        groups
            .iter()
            .flat_map(|group| &group.rows)
            .find(|row| BINDINGS[row.index].shortcut == shortcut)
            .expect("the action is in the reference")
    };
    assert_eq!(row(Shortcut::Fit).conflict, Some(Shortcut::Labels.key()));
    assert_eq!(row(Shortcut::Labels).conflict, Some(Shortcut::Fit.key()));
    assert_eq!(row(Shortcut::Fit).current, ["L"]);
}

#[test]
fn an_override_that_names_no_action_is_ignored() {
    let identity = |help: &str| help.to_owned();
    let mut stale = BTreeMap::new();
    stale.insert("no_such_action".to_owned(), "Q".to_owned());
    assert_eq!(
        reference("", &stale, identity),
        reference("", &BTreeMap::new(), identity)
    );
}

#[test]
fn an_override_equal_to_the_default_is_not_a_change() {
    let fit = BINDINGS
        .iter()
        .position(|binding| binding.shortcut == Shortcut::Fit)
        .expect("the table binds Fit");
    let mut overrides = BTreeMap::new();
    overrides.insert(Shortcut::Fit.key().to_owned(), "F".to_owned());
    let groups = reference("", &overrides, |help: &str| help.to_owned());
    let row = groups
        .iter()
        .flat_map(|group| &group.rows)
        .find(|row| row.index == fit)
        .expect("Fit is in the reference");
    assert_eq!(row.current, row.default);
    assert!(!row.rebound);
}
