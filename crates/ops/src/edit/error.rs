//! Errors raised by edit commands.

use thiserror::Error;

/// Errors raised by an edit.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum EditError {
    /// The layer does not exist.
    #[error("layer {0} does not exist")]
    NoLayer(usize),
    /// The object does not exist in the layer.
    #[error("object {object} does not exist in layer {layer}")]
    NoObject {
        /// Layer index.
        layer: usize,
        /// Object index.
        object: usize,
    },
    /// A layer name cannot be blank.
    #[error("a layer name cannot be empty")]
    EmptyLayerName,
    /// Two layers cannot share a name.
    #[error("another layer already has this name")]
    DuplicateLayerName,
    /// The aperture is not defined on the layer.
    #[error("aperture D{code} is not defined on layer {layer}")]
    NoAperture {
        /// Layer index.
        layer: usize,
        /// Aperture code.
        code: u32,
    },
    /// A component needs a designator.
    #[error("a component needs a designator")]
    EmptyReference,
    /// Two components cannot share a designator.
    #[error("another component already uses {0}")]
    DuplicateReference(String),
    /// A quick part is built from pads.
    #[error("object {object} on layer {layer} is not a pad")]
    NotAFlash {
        /// Layer index.
        layer: usize,
        /// Object index.
        object: usize,
    },
    /// A via needs copper, a drill layer and positive sizes.
    #[error("a via needs copper, a drill layer and positive sizes")]
    InvalidVia,
    /// A via would overwrite a drill tool that describes another hole.
    #[error("D{code} already names a different drill tool, so a via cannot reuse it")]
    DrillCodeConflict {
        /// The drill D-code the new via would have reused.
        code: u32,
    },
    /// A cut needs a trace and a gap that leaves two parts.
    #[error("a cut needs a trace and a gap that leaves two parts")]
    InvalidCut,
    /// A quick part needs at least one pad.
    #[error("a quick part needs at least one pad")]
    NoPads,
    /// A drawn circle, ellipse or arc has no usable geometry.
    #[error("the shape is degenerate: it needs a positive size and three non-collinear points")]
    InvalidShape,
}
