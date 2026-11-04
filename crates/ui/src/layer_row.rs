//! One row in the layer list.

use crate::*;

/// Everything the shell needs to describe one layer.
pub(crate) struct LayerRow {
    pub(crate) name: String,
    pub(crate) ty: etcharion_model::LayerType,
    pub(crate) side: etcharion_model::LayerSide,
    pub(crate) visible: bool,
    pub(crate) objects: usize,
    pub(crate) apertures: Vec<(u32, usize)>,
}

impl LayerRow {
    /// The coarse bucket, derived from the type.
    pub(crate) fn kind(&self) -> LayerKind {
        self.ty.kind()
    }

    /// Whether Stencil shows this layer: the two copper sides and the two
    /// paste masks, and nothing else.
    pub(crate) fn on_stencil(&self) -> bool {
        matches!(
            self.ty,
            etcharion_model::LayerType::Top
                | etcharion_model::LayerType::Bottom
                | etcharion_model::LayerType::PasteMaskTop
                | etcharion_model::LayerType::PasteMaskBottom
        )
    }
}

/// The visibility flags the board pass, picking and snapping share.
///
/// Stencil draws only its four layers, so the mask belongs here rather than in
/// each caller.
pub(crate) fn visible_flags(layers: &[LayerRow], mode: Mode) -> Vec<bool> {
    let stencil = mode == Mode::Stencil;
    layers
        .iter()
        .map(|layer| layer.visible && (!stencil || layer.on_stencil()))
        .collect()
}
