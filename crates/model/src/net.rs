//! Provenance of connectivity.
//!
//! The same-looking net map can mean two different things: a file that states
//! which copper belongs to which net, or numbers the extractor assigned by
//! geometry. A rule may rely on the first to prove a short; the second is only
//! a guess, because the extractor joins centre lines and cannot see every
//! junction the artwork expresses.

use serde::{Deserialize, Serialize};

/// Where the net numbers a rule run receives came from.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NetSource {
    /// The netlist extractor derived them from copper geometry.
    #[default]
    Extracted,
    /// A file carried them: IPC-2581, ODB++, or a project with net attributes.
    Imported,
}

impl NetSource {
    /// The word a report header prints.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Extracted => "extracted",
            Self::Imported => "imported",
        }
    }
}
