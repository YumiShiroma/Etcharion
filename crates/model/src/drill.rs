//! Drill and mill tool metadata.
//!
//! Excellon headers describe tools, not layers: one file may mix plated vias
//! with non-plated mounting holes, and a routed mill shares the dialect. The
//! parser fills these per tool; the dock and the inspector read them.

use serde::{Deserialize, Serialize};

/// Plating of a drill tool.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Plating {
    /// The file does not say.
    #[default]
    Unknown,
    /// Plated through hole: a copper barrel.
    Plated,
    /// Non-plated through hole: bare laminate.
    NonPlated,
}

/// What a drill tool does.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrillKind {
    /// Stabbed round holes.
    #[default]
    Drill,
    /// A routed slot or milled path.
    Mill,
}

/// The fabrication class of a drill tool's hole.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HoleKind {
    /// The file does not say.
    #[default]
    Unknown,
    /// A via.
    Via,
    /// A component lead hole.
    Component,
    /// A plain through hole.
    Through,
}

/// One tool of a drill or mill file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrillTool {
    /// Plating.
    pub plating: Plating,
    /// Drill or mill.
    pub kind: DrillKind,
    /// Hole class.
    pub hole: HoleKind,
}
