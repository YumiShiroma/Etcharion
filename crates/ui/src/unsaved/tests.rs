//! The decisions behind the unsaved-edits question.

use super::*;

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
