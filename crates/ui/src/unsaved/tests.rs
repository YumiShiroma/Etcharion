//! The decisions behind the unsaved-edits question.

use super::*;

fn project() -> std::path::PathBuf {
    std::path::PathBuf::from("/work/next.etchio")
}

#[test]
fn a_dirty_board_turns_a_close_request_into_a_question() {
    assert_eq!(close_step(false), CloseStep::Allow);
    assert_eq!(close_step(true), CloseStep::Ask);
    assert_eq!(choice(Answer::Cancel, &PendingAction::Quit), Choice::Stay);
}

#[test]
fn save_and_quit_writes_then_closes() {
    let step = choice(Answer::Save, &PendingAction::Quit);
    assert_eq!(step, Choice::Save(AfterWrite::Quit));
    assert_eq!(
        write_finished(Ok(()), Some(AfterWrite::Quit)),
        Ok(Next::Close)
    );
}

#[test]
fn a_failed_write_keeps_the_window_open() {
    let failed = write_finished(Err("disk full".to_owned()), Some(AfterWrite::Quit));
    assert_eq!(failed, Err("disk full".to_owned()));
}

#[test]
fn opening_over_a_dirty_board_asks_and_cancel_keeps_the_board() {
    let action = PendingAction::Open(vec![project()]);
    assert_eq!(open_step(false), OpenStep::Start);
    assert_eq!(open_step(true), OpenStep::Ask);
    assert_eq!(choice(Answer::Cancel, &action), Choice::Stay);
}

#[test]
fn save_and_open_loads_only_after_the_write() {
    let action = PendingAction::Open(vec![project()]);
    assert_eq!(
        choice(Answer::Save, &action),
        Choice::Save(AfterWrite::Open(vec![project()]))
    );
    assert_eq!(
        write_finished(Ok(()), Some(AfterWrite::Open(vec![project()]))),
        Ok(Next::Open(vec![project()]))
    );
}

#[test]
fn new_on_a_dirty_board_asks_and_cancel_keeps_the_board() {
    assert_eq!(
        open_step(true),
        OpenStep::Ask,
        "a dirty board starts no new project"
    );
    assert_eq!(
        choice(Answer::Cancel, &PendingAction::New),
        Choice::Stay,
        "Cancel started an empty project"
    );
    assert_eq!(
        choice(Answer::Save, &PendingAction::New),
        Choice::Save(AfterWrite::New)
    );
    assert_eq!(write_finished(Ok(()), Some(AfterWrite::New)), Ok(Next::New));
}

#[test]
fn an_import_that_replaces_asks_and_cancel_keeps_the_board() {
    let action = PendingAction::Import(vec![project()]);
    assert_eq!(
        open_step(true),
        OpenStep::Ask,
        "a dirty board replaces without asking"
    );
    assert_eq!(
        choice(Answer::Cancel, &action),
        Choice::Stay,
        "Cancel replaced the board with an import"
    );
    assert_eq!(
        choice(Answer::Discard, &action),
        Choice::Import(vec![project()])
    );
    assert_eq!(
        write_finished(Ok(()), Some(AfterWrite::Import(vec![project()]))),
        Ok(Next::Import(vec![project()]))
    );
}

#[test]
fn opening_without_saving_leaves_a_recovery_copy() {
    use etcharion_model::{LayerKind, LayerSide};
    let dir = tempfile::tempdir().unwrap();
    let path = crate::relaunch::recovery_path_in(dir.path(), 61);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let source = etcharion_project::SourceFile {
        member: "board/000-top.gbr".to_owned(),
        name: "top".to_owned(),
        kind: LayerKind::Copper,
        side: LayerSide::Top,
        bytes:
            b"%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.100000*%\nG01*\nD10*\nX1000000Y1000000D03*\nM02*\n"
                .to_vec(),
    };
    let board = etcharion_project::parse_sources(std::slice::from_ref(&source));
    write_replacement_copy(&path, |path| {
        etcharion_project::write_board(path, "recovery", std::slice::from_ref(&source), &board)
            .map_err(|error| error.to_string())
    })
    .unwrap();
    assert!(path.exists(), "the board has a copy before it is replaced");
    assert_eq!(etcharion_project::read(&path).unwrap().title, "recovery");
}
