//! Parse failures.

use thiserror::Error;

/// Why a P-CAD ASCII file could not be read.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum PcadError {
    /// The banner line is missing or names another format.
    #[error("not a P-CAD ASCII file: {0}")]
    Banner(String),
    /// A `(` has no matching `)`.
    #[error("unbalanced parentheses at line {0}")]
    Unbalanced(usize),
    /// A quoted string runs to the end of the file.
    #[error("unterminated string at line {0}")]
    Unterminated(usize),
}
