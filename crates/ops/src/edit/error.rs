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

impl EditError {
    /// The Fluent key that says the same thing in the interface language.
    ///
    /// The error's `Display` text is for a log; a status line is user-facing and
    /// must be localised, so the interface asks for this key and the arguments
    /// below instead of printing the English sentence.
    #[must_use]
    pub fn key(&self) -> &'static str {
        match self {
            Self::NoLayer(_) => "edit-error-no-layer",
            Self::NoObject { .. } => "edit-error-no-object",
            Self::EmptyLayerName => "edit-error-empty-layer-name",
            Self::DuplicateLayerName => "edit-error-duplicate-layer-name",
            Self::NoAperture { .. } => "edit-error-no-aperture",
            Self::EmptyReference => "edit-error-empty-reference",
            Self::DuplicateReference(_) => "edit-error-duplicate-reference",
            Self::NotAFlash { .. } => "edit-error-not-a-flash",
            Self::InvalidVia => "edit-error-invalid-via",
            Self::DrillCodeConflict { .. } => "edit-error-drill-code-conflict",
            Self::InvalidCut => "edit-error-invalid-cut",
            Self::NoPads => "edit-error-no-pads",
            Self::InvalidShape => "edit-error-invalid-shape",
        }
    }

    /// The arguments the message for [`Self::key`] names.
    ///
    /// Numbers are passed as text so no message is assembled by gluing
    /// translated fragments; the words and the number's place are Fluent's.
    #[must_use]
    pub fn args(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::NoLayer(layer) => vec![("layer", layer.to_string())],
            Self::NoObject { layer, object } => {
                vec![("layer", layer.to_string()), ("object", object.to_string())]
            }
            Self::NoAperture { layer, code } => {
                vec![("layer", layer.to_string()), ("code", code.to_string())]
            }
            Self::DuplicateReference(reference) => vec![("reference", reference.clone())],
            Self::DrillCodeConflict { code } => vec![("code", code.to_string())],
            Self::NotAFlash { layer, object } => {
                vec![("layer", layer.to_string()), ("object", object.to_string())]
            }
            Self::EmptyLayerName
            | Self::DuplicateLayerName
            | Self::EmptyReference
            | Self::InvalidVia
            | Self::InvalidCut
            | Self::NoPads
            | Self::InvalidShape => Vec::new(),
        }
    }
}
