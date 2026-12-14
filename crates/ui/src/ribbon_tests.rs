//! Applicability, per-mode lists and the one-time adoption of new commands.

use super::*;

/// The commands of a list, separators left out.
fn actions(entries: &[RibbonEntry]) -> Vec<RibbonAction> {
    entries.iter().filter_map(|entry| entry.action()).collect()
}

fn stored(layout: &Layout, mode: Mode) -> Vec<String> {
    layout
        .ribbons
        .get(&mode)
        .map(|entry| entry.order.clone())
        .unwrap_or_default()
}

/// The owner's arrangement, which every fresh install must start from.
const CAM_ORDER: &[&str] = &[
    "new",
    "save",
    "open",
    "import",
    "undo",
    "redo",
    "separator",
    "move",
    "copy",
    "rotate",
    "mirror",
    "delete",
    "separator",
    "origins",
    "measure",
    "trim_line",
    "align",
    "oversize",
    "quick_part",
    "separator",
    "report",
    "stackup",
    "pour",
];
const CAM_HIDDEN: &str = concat!(
    "fit,fit_window,new_footprint,draw_flash,add_flash,add_text,",
    "add_polygon,add_circle,add_ellipse,add_arc,recognise,parts,",
    "film,find,save_as,export,print,workspaces,preferences",
);
const DFM_ORDER: &[&str] = &[
    "dfm",
    "checklist",
    "extract_nets",
    "net",
    "connect",
    "draw_trace",
    "trim_line",
    "via",
    "focus_copper",
    "focus_silk",
    "focus_mask",
];
const DFM_HIDDEN: &str = concat!(
    "new,save,open,import,origins,undo,redo,move,copy,rotate,",
    "mirror,delete,align,fit,fit_window,pour,draw_flash,recognise,",
    "parts,film,find,save_as,export,print,workspaces,preferences",
);
const PANEL_ORDER: &[&str] = &[
    "undo",
    "redo",
    "separator",
    "move",
    "copy",
    "rotate",
    "mirror",
    "delete",
    "separator",
    "origins",
    "measure",
    "align",
    "trim_line",
    "separator",
    "oversize",
    "quick_part",
    "new_aperture",
    "aperture_library",
    "separator",
    "build_panel",
    "place_tab",
    "select_tabs",
    "rotate_tabs",
    "delete_tabs",
];
const PANEL_HIDDEN: &str = concat!(
    "new,save,open,import,fit,fit_window,dfm,draw_flash,add_flash,",
    "add_text,add_polygon,add_circle,add_ellipse,add_arc,recognise,",
    "parts,film,find,save_as,export,print,workspaces,preferences",
);
const STENCIL_ORDER: &[&str] = &[
    "undo",
    "redo",
    "separator",
    "move",
    "copy",
    "rotate",
    "mirror",
    "delete",
    "separator",
    "origins",
    "measure",
    "align",
    "trim_line",
    "separator",
    "generate_paste",
    "collect_fiducials",
    "stencil_aperture",
    "aperture_library",
    "collect",
    "apply",
    "save_recipe",
    "labels",
];
const STENCIL_HIDDEN: &str = concat!(
    "new,save,open,import,fit,fit_window,new_aperture,",
    "fiducial_layer,draw_flash,add_flash,add_text,add_polygon,",
    "add_circle,add_ellipse,add_arc,recognise,parts,film,find,",
    "save_as,export,print,workspaces,preferences",
);

const FACTORIES: [(Mode, &[&str], &str); 4] = [
    (Mode::Cam, CAM_ORDER, CAM_HIDDEN),
    (Mode::Dfm, DFM_ORDER, DFM_HIDDEN),
    (Mode::Panelize, PANEL_ORDER, PANEL_HIDDEN),
    (Mode::Stencil, STENCIL_ORDER, STENCIL_HIDDEN),
];

fn owned(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|key| (*key).to_owned()).collect()
}

fn split_hidden(list: &str) -> Vec<&str> {
    list.split(',').filter(|key| !key.is_empty()).collect()
}

#[test]
fn every_mode_starts_from_the_owners_arrangement() {
    for (mode, order, hidden) in FACTORIES {
        let arrangement = factory(mode);
        assert_eq!(
            arrangement.order,
            owned(order),
            "{mode:?} stores the owner's factory order"
        );
        assert_eq!(
            arrangement.hidden,
            owned(&split_hidden(hidden)),
            "{mode:?} stores the owner's factory hidden set"
        );
        let listed: Vec<String> = default_order(mode)
            .iter()
            .map(|entry| entry.key().to_owned())
            .collect();
        assert_eq!(
            listed,
            owned(order),
            "{mode:?} draws the owner's factory order"
        );
    }
}

#[test]
fn the_factory_hidden_set_is_switched_off_on_a_fresh_install() {
    let layout = Layout::default();
    for (mode, order, hidden_list) in FACTORIES {
        let hidden_keys = split_hidden(hidden_list);
        let drawn: Vec<String> = actions(&actions_for(&layout, mode))
            .iter()
            .map(|entry| entry.key().to_owned())
            .collect();
        let expected: Vec<String> = order
            .iter()
            .filter(|key| **key != "separator" && !hidden_keys.contains(*key))
            .map(|key| (*key).to_owned())
            .collect();
        assert_eq!(drawn, expected, "{mode:?} draws the owner's visible set");
        for key in hidden_keys {
            let action = RibbonAction::from_key(key).expect("the hidden key is a command");
            assert!(hidden(&layout, mode, action), "{mode:?} draws {key}");
        }
        assert!(!is_customised(&layout), "{mode:?} looks hand-arranged");
    }
}

#[test]
fn a_stored_ribbon_written_before_the_factory_change_still_draws_itself() {
    // A file from before this change stored every applicable command, in the
    // old catalogue order, with nothing switched off.
    let before: Vec<RibbonEntry> = RibbonAction::ALL
        .into_iter()
        .filter(|action| action.applies(Mode::Cam))
        .map(RibbonEntry::Action)
        .collect();
    let mut layout = Layout::default();
    layout.ribbons.insert(
        Mode::Cam,
        RibbonArrangement {
            order: before.iter().map(|entry| entry.key().to_owned()).collect(),
            hidden: Vec::new(),
        },
    );
    layout.ribbon_seen = catalogue()
        .iter()
        .map(|action| action.key().to_owned())
        .collect();

    assert_ne!(before, default_order(Mode::Cam), "the factory moved on");
    assert!(!adopt(&mut layout), "a stored ribbon had nothing to adopt");
    assert_eq!(
        order(&layout, Mode::Cam),
        before,
        "the stored order was rewritten"
    );
    assert_eq!(
        actions(&actions_for(&layout, Mode::Cam)),
        actions(&before),
        "the stored ribbon no longer draws its own arrangement"
    );
    assert_ne!(
        actions(&actions_for(&Layout::default(), Mode::Cam)),
        actions(&before),
        "the fresh factory was not meant to match the old one"
    );
}

/// A layout whose four modes were saved before `missing` existed.
fn saved_without(missing: &[RibbonAction]) -> Layout {
    let mut layout = Layout::default();
    for mode in Mode::ALL {
        let order = default_order(mode)
            .into_iter()
            .filter_map(|entry| entry.action())
            .filter(|action| !missing.contains(action))
            .map(|action| action.key().to_owned())
            .collect();
        layout.ribbons.insert(
            mode,
            RibbonArrangement {
                order,
                hidden: factory(mode).hidden,
            },
        );
    }
    layout
}

#[test]
fn a_command_missing_from_every_order_is_adopted_once() {
    let build = RibbonAction::Tool(Tool::BuildPanel);
    let place = RibbonAction::Tool(Tool::PlaceTab);
    let mut layout = saved_without(&[build, place]);
    assert!(!actions(&actions_for(&layout, Mode::Panelize)).contains(&place));

    assert!(adopt(&mut layout), "the missing commands were adopted");
    let panel = actions(&actions_for(&layout, Mode::Panelize));
    assert!(panel.contains(&build), "Build panel is missing");
    assert!(panel.contains(&place), "Place tab is missing");
    assert_eq!(
        panel.iter().filter(|action| **action == place).count(),
        1,
        "each command is appended once"
    );
    assert!(
        !actions(&actions_for(&layout, Mode::Cam)).contains(&place),
        "Place tab applies to Panel only"
    );

    let after = order(&layout, Mode::Panelize);
    assert!(!adopt(&mut layout), "a second load changes nothing");
    assert_eq!(order(&layout, Mode::Panelize), after);
}

#[test]
fn the_trim_tool_is_applicable_where_there_is_a_source_board() {
    let trim = RibbonAction::Tool(Tool::Trim);
    for mode in [Mode::Cam, Mode::Dfm, Mode::Stencil, Mode::Panelize] {
        assert!(trim.applies(mode), "Trim is skipped in {mode:?}");
    }
    for mode in [Mode::Cam, Mode::Dfm, Mode::Stencil] {
        assert!(
            actions(&default_order(mode)).contains(&trim),
            "Trim is missing from the {mode:?} default"
        );
    }
}

#[test]
fn the_trim_row_lights_for_whichever_gesture_owns_the_click() {
    use crate::chrome::toolbar::armed_action;
    let trim = RibbonAction::Tool(Tool::Trim);
    for mode in TrimMode::ALL {
        assert!(
            armed_action(trim, Some(Armed::Pending(Pending::Trim(mode)))),
            "Trim is dark while its {mode:?} gesture is armed"
        );
    }
    assert!(
        armed_action(trim, Some(Armed::TrimObject)),
        "the object cut's form owns the click after its command ends"
    );
    assert!(!armed_action(trim, None), "Trim is lit with nothing armed");
    assert!(
        !armed_action(trim, Some(Armed::Move)),
        "another owner must not light Trim"
    );
}

#[test]
fn the_panel_tab_tools_are_in_the_panel_arrangement_by_default() {
    let layout = Layout::default();
    let panel = actions(&actions_for(&layout, Mode::Panelize));
    assert_eq!(
        &panel[panel.len() - 5..],
        &[
            RibbonAction::Tool(Tool::BuildPanel),
            RibbonAction::Tool(Tool::PlaceTab),
            RibbonAction::Tool(Tool::SelectTabs),
            RibbonAction::Tool(Tool::RotateTabs),
            RibbonAction::Tool(Tool::DeleteTabs),
        ]
    );
    assert!(
        !hidden(
            &layout,
            Mode::Panelize,
            RibbonAction::Tool(Tool::SelectTabs)
        ),
        "a fresh install can reach Select tabs"
    );
    assert_eq!(panel, actions(&default_order(Mode::Panelize)));
}

#[test]
fn the_panel_accepts_the_board_edits_it_stores() {
    for action in [
        RibbonAction::Tool(Tool::Move),
        RibbonAction::Copy,
        RibbonAction::Mirror,
        RibbonAction::Align,
        RibbonAction::Tool(Tool::Trim),
        RibbonAction::Oversize,
        RibbonAction::QuickPart,
    ] {
        assert!(
            action.applies(Mode::Panelize),
            "{} is refused in Panel",
            action.key()
        );
    }
    // Rotate and Delete arm the panel's own tab tools and stay.
    for action in [RibbonAction::Rotate, RibbonAction::Tool(Tool::Delete)] {
        assert!(action.applies(Mode::Panelize));
        assert!(
            actions(&default_order(Mode::Panelize)).contains(&action),
            "{} is missing from the Panel default",
            action.key()
        );
    }
    assert!(RibbonAction::Tool(Tool::BuildPanel).applies(Mode::Panelize));
    for action in [
        RibbonAction::Tool(Tool::Checklist),
        RibbonAction::Tool(Tool::ExtractNets),
        RibbonAction::Tool(Tool::Net),
        RibbonAction::Tool(Tool::Connect),
        RibbonAction::Tool(Tool::Via),
        RibbonAction::Tool(Tool::FocusCopper),
        RibbonAction::Tool(Tool::FocusSilk),
        RibbonAction::Tool(Tool::FocusMask),
        RibbonAction::Tool(Tool::DrawTrace),
    ] {
        assert!(
            !action.applies(Mode::Panelize),
            "{} is a DFM check and must stay skipped in Panel",
            action.key()
        );
        assert!(action.applies(Mode::Dfm), "{} left DFM", action.key());
    }
    for action in [
        RibbonAction::Tool(Tool::BuildPanel),
        RibbonAction::Tool(Tool::PlaceTab),
        RibbonAction::Tool(Tool::SelectTabs),
        RibbonAction::Tool(Tool::RotateTabs),
        RibbonAction::Tool(Tool::DeleteTabs),
    ] {
        assert!(
            !action.applies(Mode::Cam),
            "{} is a panel action and must stay skipped in CAM",
            action.key()
        );
    }
}

/// The edits a Stencil job needs on the paste it was made from.
const STENCIL_EDITS: [RibbonAction; 8] = [
    RibbonAction::Tool(Tool::Move),
    RibbonAction::Copy,
    RibbonAction::Rotate,
    RibbonAction::Mirror,
    RibbonAction::Tool(Tool::Delete),
    RibbonAction::Measure,
    RibbonAction::Align,
    RibbonAction::Origins,
];

#[test]
fn measure_is_not_a_dfm_ribbon_entry() {
    // DFM draws a checklist, not a measured distance; a factory reset must not
    // put the tool back. The predicate is only a hint for the factory.
    assert!(!RibbonAction::Measure.applies(Mode::Dfm));
    assert!(RibbonAction::Measure.applies(Mode::Cam));
    let dfm = actions(&default_order(Mode::Dfm));
    assert!(
        !dfm.contains(&RibbonAction::Measure),
        "the DFM factory still carries measure"
    );
}

#[test]
fn every_mode_runs_the_edits_that_touch_its_own_board() {
    let stencil = actions(&default_order(Mode::Stencil));
    for action in STENCIL_EDITS {
        assert!(
            action.applies(Mode::Stencil),
            "{} is skipped in Stencil",
            action.key()
        );
        assert!(
            stencil.contains(&action),
            "{} is missing from the Stencil default",
            action.key()
        );
        for mode in [Mode::Cam, Mode::Dfm] {
            // DFM is the one mode the measure hint leaves out.
            let skipped = action == RibbonAction::Measure && mode == Mode::Dfm;
            assert_eq!(
                action.applies(mode),
                !skipped,
                "{} applicability in {mode:?}",
                action.key()
            );
        }
    }
    // A command that inspects copper geometry keeps its skip note outside DFM.
    assert!(!RibbonAction::Tool(Tool::Checklist).applies(Mode::Stencil));
    assert!(!RibbonAction::Oversize.applies(Mode::Stencil));
    assert!(!RibbonAction::Tool(Tool::Stackup).applies(Mode::Stencil));
}

#[test]
fn an_older_panel_list_keeps_the_board_edits_it_saved() {
    // A Panel arrangement saved while its board was read-only keeps its order;
    // those rows edit the stored array now, so the table keeps them.
    let mut layout = Layout::default();
    layout.ribbons.insert(
        Mode::Panelize,
        RibbonArrangement {
            order: vec![
                "move".to_owned(),
                "copy".to_owned(),
                "mirror".to_owned(),
                "align".to_owned(),
                "trim_line".to_owned(),
                "rotate".to_owned(),
                "delete".to_owned(),
            ],
            hidden: Vec::new(),
        },
    );
    layout.ribbon_seen = catalogue()
        .iter()
        .map(|action| action.key().to_owned())
        .collect();

    adopt(&mut layout);
    let panel = actions(&actions_for(&layout, Mode::Panelize));
    for action in [
        RibbonAction::Tool(Tool::Move),
        RibbonAction::Copy,
        RibbonAction::Mirror,
        RibbonAction::Align,
        RibbonAction::Tool(Tool::Trim),
    ] {
        assert!(panel.contains(&action), "Panel dropped {}", action.key());
    }
    assert!(panel.contains(&RibbonAction::Rotate));
    assert!(panel.contains(&RibbonAction::Tool(Tool::Delete)));
}

#[test]
fn the_panel_row_reads_the_panel_list_not_a_shared_one() {
    let mut layout = Layout::default();
    let dfm = RibbonAction::Tool(Tool::Dfm);
    remove(&mut layout, Mode::Panelize, dfm);
    assert!(!actions(&actions_for(&layout, Mode::Panelize)).contains(&dfm));
    assert!(actions(&actions_for(&layout, Mode::Dfm)).contains(&dfm));
}

#[test]
fn place_tab_names_itself_in_both_locales_with_an_icon_from_the_set() {
    let action = RibbonAction::Tool(Tool::PlaceTab);
    assert!(catalogue().contains(&action));
    assert!(action.applies(Mode::Panelize));
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).expect("the test locale loads");
        for key in [action.label_key(), "tool-hint-place-tab", "tab-armed"] {
            assert!(localizer.has(key), "{locale} is missing {key}");
        }
    }
    assert!(
        Icon::ALL.contains(&action.icon()),
        "the ribbon draws a bundled icon"
    );
}

#[test]
fn the_move_entry_keeps_its_own_key_icon_and_hint() {
    let action = RibbonAction::Tool(Tool::Move);
    assert_eq!(action.key(), "move");
    assert_eq!(action.icon(), Icon::Move);
    assert_eq!(action.label_key(), "action-move");
    let localizer = crate::test_support::english();
    assert!(localizer.has("tool-hint-move"), "Move keeps its own hint");
    assert!(action.applies(Mode::Cam));
    assert!(action.applies(Mode::Dfm));
    assert_eq!(RibbonAction::from_key("move"), Some(action));

    let select = RibbonAction::Tool(Tool::SelectTabs);
    assert_eq!(select.key(), "select_tabs");
    assert_ne!(select.icon(), action.icon(), "Select tabs is not Move");
    assert_ne!(
        select.icon(),
        Icon::Move,
        "Select tabs draws its own cursor, not the move arrows"
    );
}

#[test]
fn a_legacy_move_key_stays_move_through_migration_and_adoption() {
    let mut layout = Layout {
        ribbon_order: vec!["move".to_owned()],
        ..Layout::default()
    };
    assert!(migrate(&mut layout));
    for mode in Mode::ALL {
        assert_eq!(
            actions(&order(&layout, mode)),
            vec![RibbonAction::Tool(Tool::Move)]
        );
    }
    assert!(adopt(&mut layout), "Select tabs is adopted into Panel");
    assert_eq!(
        RibbonAction::from_key("move"),
        Some(RibbonAction::Tool(Tool::Move)),
        "adoption must not rewrite the Move key"
    );
    assert!(!actions(&order(&layout, Mode::Cam)).contains(&RibbonAction::Tool(Tool::SelectTabs)));
}

#[test]
fn every_entry_has_a_unique_name_and_reads_back() {
    let mut keys = Vec::new();
    for action in RibbonAction::ALL {
        assert!(
            !keys.contains(&action.key()),
            "{} is used twice",
            action.key()
        );
        keys.push(action.key());
        assert_eq!(RibbonAction::from_key(action.key()), Some(action));
    }
    assert_eq!(keys.len(), RibbonAction::ALL.len());
    assert_eq!(RibbonAction::from_key("nonsense"), None);
}

#[test]
fn a_mode_without_an_arrangement_gets_its_own_factory_list() {
    let layout = Layout::default();
    let cam = actions(&actions_for(&layout, Mode::Cam));
    assert_eq!(cam[0], RibbonAction::New);
    assert!(cam.contains(&RibbonAction::QuickPart));
    assert!(!cam.contains(&RibbonAction::Tool(Tool::BuildPanel)));
    let panel = actions(&actions_for(&layout, Mode::Panelize));
    assert!(panel.contains(&RibbonAction::Tool(Tool::BuildPanel)));
    assert!(panel.contains(&RibbonAction::QuickPart));
    assert!(panel.contains(&RibbonAction::Tool(Tool::Trim)));
}

#[test]
fn changing_one_mode_leaves_the_other_three_alone() {
    let mut layout = Layout::default();
    remove(&mut layout, Mode::Cam, RibbonAction::Tool(Tool::Trim));
    add(&mut layout, Mode::Cam, RibbonAction::QuickPart);
    move_entry(&mut layout, Mode::Cam, RibbonAction::New, 3);
    let dfm = actions(&actions_for(&layout, Mode::Dfm));
    assert!(dfm.contains(&RibbonAction::Tool(Tool::Trim)));
    assert_eq!(
        order(&layout, Mode::Dfm),
        default_order(Mode::Dfm),
        "DFM followed CAM's edits"
    );
    assert!(!actions(&order(&layout, Mode::Cam)).contains(&RibbonAction::Tool(Tool::Trim)));
    assert_eq!(
        stored(&layout, Mode::Cam).len(),
        order(&layout, Mode::Cam).len()
    );
}

#[test]
fn a_legacy_shared_list_migrates_into_every_mode_once() {
    let mut layout = Layout {
        ribbon_order: vec!["report".to_owned(), "undo".to_owned()],
        ribbon_hidden: vec!["copy".to_owned()],
        ..Layout::default()
    };
    assert!(migrate(&mut layout));
    assert!(layout.ribbon_order.is_empty());
    assert!(layout.ribbon_hidden.is_empty());
    for mode in Mode::ALL {
        assert_eq!(
            actions(&order(&layout, mode))[..2],
            [RibbonAction::Report, RibbonAction::Tool(Tool::Undo)],
            "{mode:?} did not receive the legacy order"
        );
        assert!(hidden(&layout, mode, RibbonAction::Copy), "{mode:?}");
    }
    assert!(!migrate(&mut layout), "a migrated layout migrated again");
}

#[test]
fn adding_an_entry_twice_is_refused() {
    let mut layout = Layout::default();
    assert!(!add(
        &mut layout,
        Mode::Dfm,
        RibbonAction::Tool(Tool::Checklist)
    ));
    assert!(add(&mut layout, Mode::Dfm, RibbonAction::Oversize));
    assert!(!add(&mut layout, Mode::Dfm, RibbonAction::Oversize));
    assert_eq!(
        order(&layout, Mode::Dfm)
            .iter()
            .filter(|entry| entry.action() == Some(RibbonAction::Oversize))
            .count(),
        1
    );
}

#[test]
fn the_catalogue_is_the_union_and_every_list_is_a_subset() {
    let mut layout = Layout::default();
    add(&mut layout, Mode::Dfm, RibbonAction::Align);
    add(
        &mut layout,
        Mode::Stencil,
        RibbonAction::Tool(Tool::Stackup),
    );
    let listed = catalogue();
    assert_eq!(listed, RibbonAction::ALL.to_vec());
    for action in &listed {
        assert!(
            Mode::ALL.into_iter().any(|mode| {
                order(&layout, mode)
                    .iter()
                    .any(|entry| entry.action() == Some(*action))
                    || hidden(&layout, mode, *action)
            }),
            "{} is in no mode's list and in no ribbon",
            action.key()
        );
    }
    for mode in Mode::ALL {
        for action in actions(&order(&layout, mode)) {
            assert!(
                listed.contains(&action),
                "{mode:?} holds {} outside the catalogue",
                action.key()
            );
        }
    }
}

#[test]
fn a_mode_skips_a_command_it_lacks_without_dropping_it() {
    let mut layout = Layout::default();
    assert!(add(&mut layout, Mode::Dfm, RibbonAction::Oversize));
    let cam = actions(&actions_for(&layout, Mode::Cam));
    let dfm = actions(&actions_for(&layout, Mode::Dfm));
    assert!(cam.contains(&RibbonAction::Oversize));
    assert!(!dfm.contains(&RibbonAction::Oversize));
    assert!(actions(&order(&layout, Mode::Dfm)).contains(&RibbonAction::Oversize));
}

#[test]
fn a_hidden_entry_is_per_mode_and_survives_a_restart() {
    let mut layout = Layout::default();
    let trim = RibbonAction::Tool(Tool::Trim);
    remove(&mut layout, Mode::Cam, trim);
    assert!(hidden(&layout, Mode::Cam, trim));
    assert!(!hidden(&layout, Mode::Dfm, trim));
    let json = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&json).unwrap();
    assert!(!actions(&actions_for(&back, Mode::Cam)).contains(&trim));
    assert!(actions(&actions_for(&back, Mode::Dfm)).contains(&trim));
    assert!(is_customised(&back));
}

#[test]
fn reset_puts_every_mode_back_and_one_mode_alone() {
    let mut layout = Layout::default();
    remove(&mut layout, Mode::Cam, RibbonAction::Copy);
    remove(&mut layout, Mode::Dfm, RibbonAction::Tool(Tool::Checklist));
    reset_mode_unsaved(&mut layout, Mode::Cam);
    assert_eq!(order(&layout, Mode::Cam), default_order(Mode::Cam));
    assert_ne!(order(&layout, Mode::Dfm), default_order(Mode::Dfm));
    reset_unsaved(&mut layout);
    assert!(!is_customised(&layout));
    for mode in Mode::ALL {
        assert_eq!(order(&layout, mode), default_order(mode), "{mode:?}");
    }
}

#[test]
fn a_separator_inserts_between_commands_and_never_at_the_front() {
    let mut layout = Layout::default();
    layout.ribbons.insert(
        Mode::Dfm,
        RibbonArrangement {
            order: vec!["new".to_owned(), "save".to_owned(), "open".to_owned()],
            hidden: Vec::new(),
        },
    );
    assert!(
        !insert_separator(&mut layout, Mode::Dfm, Some(0)),
        "a leading separator is dropped again"
    );
    assert_eq!(
        order(&layout, Mode::Dfm),
        vec![
            RibbonEntry::Action(RibbonAction::New),
            RibbonEntry::Action(RibbonAction::Save),
            RibbonEntry::Action(RibbonAction::Open),
        ]
    );
    assert!(
        insert_separator(&mut layout, Mode::Dfm, None),
        "the catalogue puts one before the last command"
    );
    assert_eq!(order(&layout, Mode::Dfm)[2], RibbonEntry::Separator);
    assert!(
        !insert_separator(&mut layout, Mode::Dfm, Some(2)),
        "a second separator in a row collapses"
    );

    let mut one = Layout::default();
    one.ribbons.insert(
        Mode::Dfm,
        RibbonArrangement {
            order: vec!["new".to_owned()],
            hidden: Vec::new(),
        },
    );
    assert!(
        !insert_separator(&mut one, Mode::Dfm, None),
        "one command has nowhere to divide"
    );
}

#[test]
fn read_order_collapses_doubles_and_ends_a_stored_list_with_commands() {
    let mut layout = Layout::default();
    layout.ribbons.insert(
        Mode::Dfm,
        RibbonArrangement {
            order: vec![
                "separator".to_owned(),
                "save".to_owned(),
                "separator".to_owned(),
                "separator".to_owned(),
                "new".to_owned(),
                "separator".to_owned(),
            ],
            hidden: Vec::new(),
        },
    );
    assert_eq!(
        order(&layout, Mode::Dfm),
        vec![
            RibbonEntry::Action(RibbonAction::Save),
            RibbonEntry::Separator,
            RibbonEntry::Action(RibbonAction::New),
        ]
    );
}

#[test]
fn a_separator_moves_and_removes_like_a_command() {
    let mut layout = Layout::default();
    layout.ribbons.insert(
        Mode::Dfm,
        RibbonArrangement {
            order: vec!["new".to_owned(), "save".to_owned(), "open".to_owned()],
            hidden: Vec::new(),
        },
    );
    assert!(insert_separator(&mut layout, Mode::Dfm, Some(1)));
    assert_eq!(
        order(&layout, Mode::Dfm),
        vec![
            RibbonEntry::Action(RibbonAction::New),
            RibbonEntry::Separator,
            RibbonEntry::Action(RibbonAction::Save),
            RibbonEntry::Action(RibbonAction::Open),
        ]
    );
    assert!(
        move_index(&mut layout, Mode::Dfm, 1, 1),
        "the separator moved"
    );
    assert_eq!(
        order(&layout, Mode::Dfm),
        vec![
            RibbonEntry::Action(RibbonAction::New),
            RibbonEntry::Action(RibbonAction::Save),
            RibbonEntry::Separator,
            RibbonEntry::Action(RibbonAction::Open),
        ]
    );
    assert!(remove_at(&mut layout, Mode::Dfm, 2), "the divider went");
    assert_eq!(
        order(&layout, Mode::Dfm),
        vec![
            RibbonEntry::Action(RibbonAction::New),
            RibbonEntry::Action(RibbonAction::Save),
            RibbonEntry::Action(RibbonAction::Open),
        ]
    );
}

#[test]
fn a_removed_action_takes_a_dangling_separator_with_it() {
    let mut layout = Layout::default();
    layout.ribbons.insert(
        Mode::Dfm,
        RibbonArrangement {
            order: vec!["save".to_owned(), "separator".to_owned(), "new".to_owned()],
            hidden: Vec::new(),
        },
    );
    remove(&mut layout, Mode::Dfm, RibbonAction::New);
    assert_eq!(
        order(&layout, Mode::Dfm),
        vec![RibbonEntry::Action(RibbonAction::Save)],
        "the separator had nothing left to divide"
    );
}

#[test]
fn a_separator_survives_a_restart_in_its_mode() {
    let mut layout = Layout::default();
    assert!(insert_separator(&mut layout, Mode::Dfm, Some(1)));
    let saved = order(&layout, Mode::Dfm);
    let text = serde_json::to_string(&layout).unwrap();
    let back: Layout = serde_json::from_str(&text).unwrap();
    assert_eq!(order(&back, Mode::Dfm), saved);
    assert_eq!(
        back.ribbons[&Mode::Dfm]
            .order
            .iter()
            .filter(|key| key.as_str() == "separator")
            .count(),
        saved
            .iter()
            .filter(|entry| **entry == RibbonEntry::Separator)
            .count()
    );
    assert!(
        !order(&back, Mode::Cam).contains(&RibbonEntry::Separator)
            || order(&back, Mode::Cam) == default_order(Mode::Cam),
        "another mode keeps its own arrangement"
    );
}

#[test]
fn a_row_changed_from_the_factory_order_is_marked() {
    let mut layout = Layout::default();
    assert!(!changed(&layout, Mode::Cam, RibbonAction::New));
    move_entry(&mut layout, Mode::Cam, RibbonAction::New, 2);
    assert!(changed(&layout, Mode::Cam, RibbonAction::New));
    add(&mut layout, Mode::Cam, RibbonAction::Tool(Tool::Stackup));
    // Stackup is in the CAM factory list, so the add is refused.
    assert!(!changed(
        &layout,
        Mode::Cam,
        RibbonAction::Tool(Tool::Stackup)
    ));
    add(&mut layout, Mode::Dfm, RibbonAction::Tool(Tool::BuildPanel));
    assert!(changed(
        &layout,
        Mode::Dfm,
        RibbonAction::Tool(Tool::BuildPanel)
    ));
}

#[test]
fn a_ribbon_reset_needs_confirmation_and_can_be_undone() {
    let mut layout = Layout::default();
    // A hand-arranged CAM list: move the first command, then add a divider.
    assert!(move_to(&mut layout, Mode::Cam, 0, 3));
    assert!(insert_separator(&mut layout, Mode::Cam, Some(2)));
    let before = order(&layout, Mode::Cam);
    assert_ne!(before, default_order(Mode::Cam), "the list was changed");

    let mut reset = RibbonReset::default();
    reset.ask(Mode::Cam);
    assert_eq!(reset.pending(), Some(Mode::Cam));
    assert_eq!(
        order(&layout, Mode::Cam),
        before,
        "asking must not touch the arrangement"
    );

    assert_eq!(reset.confirm(&mut layout), Some(Mode::Cam));
    assert_eq!(order(&layout, Mode::Cam), default_order(Mode::Cam));

    assert_eq!(reset.undo_available(), Some(Mode::Cam));
    assert_eq!(reset.undo(&mut layout), Some(Mode::Cam));
    assert_eq!(
        order(&layout, Mode::Cam),
        before,
        "Undo must put the hand-arranged list back exactly"
    );
}

#[test]
fn cancelling_a_ribbon_reset_leaves_the_list_alone() {
    let mut layout = Layout::default();
    assert!(move_to(&mut layout, Mode::Cam, 0, 3));
    let before = order(&layout, Mode::Cam);
    let mut reset = RibbonReset::default();
    reset.ask(Mode::Cam);
    reset.cancel();
    assert_eq!(reset.pending(), None);
    assert_eq!(reset.confirm(&mut layout), None, "a cancelled ask fired");
    assert_eq!(order(&layout, Mode::Cam), before);
}

#[test]
fn adopt_only_appends_and_never_moves_what_the_owner_placed() {
    let mut layout = Layout::default();
    // Take Copy out of CAM's stored list; every other command stays where the
    // factory put it and ribbon_seen is empty, as after an older file.
    let mut cam = default_order(Mode::Cam);
    cam.retain(|entry| entry.action() != Some(RibbonAction::Copy));
    layout.ribbons.insert(
        Mode::Cam,
        RibbonArrangement {
            order: cam.iter().map(|entry| entry.key().to_owned()).collect(),
            hidden: factory(Mode::Cam).hidden,
        },
    );
    let before = order(&layout, Mode::Cam);
    assert!(adopt(&mut layout), "Copy was appended");
    let after = order(&layout, Mode::Cam);
    assert_eq!(
        &after[..before.len()],
        &before[..],
        "adopt moved or dropped an entry the owner placed"
    );
    assert_eq!(
        after.last(),
        Some(&RibbonEntry::Action(RibbonAction::Copy)),
        "the missing command is appended, not inserted"
    );
}
