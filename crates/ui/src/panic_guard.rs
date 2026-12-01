//! Turning a worker's panic into a report instead of a dead window.
//!
//! The tree runs the untrusted parsers, the writers and the long jobs on their
//! own threads. A panic there used to end the process — `panic = "abort"` in
//! the release profile made every `catch_unwind` dead code — so a malformed
//! Gerber could take the open board with it. The release profile now unwinds,
//! and every worker goes through [`guard`]: the panic is caught, the payload is
//! turned into one sentence, and the caller reports it where it reports any
//! other failure.

/// Runs `work`, turning a panic into the error sentence the caller reports.
///
/// `what` names the job in the sentence (`write`, `load`, `io`); the payload of
/// the panic is rendered when it is a string, and a non-string payload is named
/// by its type, because a panic message is a courtesy, not a contract.
pub(crate) fn guard<T>(what: &str, work: impl FnOnce() -> T) -> Result<T, String> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(value) => Ok(value),
        Err(payload) => Err(format!("{what} crashed: {}", message(payload))),
    }
}

/// The panic payload as one line.
fn message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        return (*text).to_owned();
    }
    if let Some(text) = payload.downcast_ref::<String>() {
        return text.clone();
    }
    "a non-string panic payload".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_becomes_a_sentence_with_the_job_in_it() {
        let error = guard("write", || panic!("disk on fire")).expect_err("the panic is caught");
        assert_eq!(error, "write crashed: disk on fire");
    }

    #[test]
    fn a_value_passes_through_untouched() {
        assert_eq!(guard("io", || 7).expect("no panic"), 7);
    }

    #[test]
    fn a_panic_without_a_message_is_still_named() {
        let error = guard("load", || std::panic::panic_any(9_u8)).expect_err("the panic is caught");
        assert_eq!(error, "load crashed: a non-string panic payload");
    }
}
