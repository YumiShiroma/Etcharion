//! The state of the stencil aperture window.
//!
//! Split from the dialog: the dialog is the long part, this is the shape and the
//! fields the other windows read.

use etcharion_model::ApertureShape;

/// What the opening is built from.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PasteSelect {
    /// The selected copper pad, or every pad with its aperture.
    #[default]
    Graphic,
    /// Every pad of the part the selected pad belongs to.
    Footprint,
    /// A shape from the aperture library or a built-in preset.
    Library,
}

/// Which pads of a footprint are shown and written.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum ShowPads {
    /// The selected pad only.
    #[default]
    Single,
    /// Two pads side by side.
    PairX,
    /// Two pads one above the other.
    PairY,
    /// Four pads around the part centre.
    Quad,
}

/// How the pattern is derived from the source.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PasteCreation {
    /// The shape and dimensions in the fields.
    #[default]
    ChangeShape,
    /// The source shape grown by the compensation.
    Offset,
    /// The source shape scaled by a percentage.
    Scale,
    /// Heel and toe added along the long axis.
    HeelToe,
}

/// How many objects the opening covers in Graphic mode.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PasteScope {
    /// The selected pad only.
    #[default]
    Single,
    /// Every flash on the layer with the same aperture code.
    Aperture,
}

/// The shape of the opening.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PasteShape {
    /// A plain rectangle.
    #[default]
    Rectangle,
    /// A rounded rectangle.
    Rounded,
    /// A circle.
    Circle,
    /// A stadium.
    Obround,
}

impl PasteShape {
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Rectangle => "shape-rectangle",
            Self::Rounded => "shape-rounded",
            Self::Circle => "shape-circle",
            Self::Obround => "shape-obround",
        }
    }
}

/// The state of the stencil aperture window.
#[derive(Debug, Clone)]
pub(crate) struct StencilPasteUi {
    pub(crate) open: bool,
    /// The copper pads the command collected, primary first.
    ///
    /// The window owns this set: it is the only source of the opening, so a
    /// selection made before the command cannot seed it.
    pub(crate) pads: Vec<(usize, usize)>,
    pub(super) seeded: bool,
    pub(crate) select: PasteSelect,
    pub(crate) show: ShowPads,
    pub(crate) creation: PasteCreation,
    pub(crate) scope: PasteScope,
    pub(crate) shape: PasteShape,
    pub(crate) width_mm: f32,
    pub(crate) height_mm: f32,
    pub(crate) radius_mm: f32,
    pub(crate) angle_deg: f32,
    pub(crate) scale_percent: f32,
    pub(crate) heel_mm: f32,
    pub(crate) toe_mm: f32,
    pub(crate) base_w: f32,
    pub(crate) base_h: f32,
    pub(crate) compensation_mm: f32,
    pub(crate) left_mm: f32,
    pub(crate) right_mm: f32,
    pub(crate) up_mm: f32,
    pub(crate) down_mm: f32,
    pub(crate) symmetrical: bool,
    pub(crate) target: Option<usize>,
    pub(crate) new_name: String,
    /// Index into the library/preset list when Library is selected.
    pub(crate) library_index: usize,
    pub(super) library_shape: Option<ApertureShape>,
    /// A paste opening being edited: its layer and code.
    pub(super) editing: Option<(usize, u32)>,
    /// The shift already written into the edited objects, in nanometres.
    pub(super) applied_shift: (i64, i64),
}

impl Default for StencilPasteUi {
    fn default() -> Self {
        Self {
            open: false,
            pads: Vec::new(),
            seeded: false,
            select: PasteSelect::Graphic,
            show: ShowPads::Single,
            creation: PasteCreation::ChangeShape,
            scope: PasteScope::Single,
            shape: PasteShape::Rectangle,
            width_mm: 0.6,
            height_mm: 0.6,
            radius_mm: 0.1,
            angle_deg: 0.0,
            scale_percent: 100.0,
            heel_mm: 0.0,
            toe_mm: 0.0,
            base_w: 0.6,
            base_h: 0.6,
            compensation_mm: 0.0,
            left_mm: 0.0,
            right_mm: 0.0,
            up_mm: 0.0,
            down_mm: 0.0,
            symmetrical: true,
            target: None,
            new_name: "Stencil_1".to_owned(),
            library_index: 0,
            library_shape: None,
            editing: None,
            applied_shift: (0, 0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StencilPasteUi;

    #[test]
    fn a_fresh_window_holds_no_pads_and_no_edit_target() {
        let paste = StencilPasteUi::default();
        assert!(
            paste.pads.is_empty(),
            "a window without a collected set has no source"
        );
        assert!(paste.editing.is_none() && paste.applied_shift == (0, 0));
    }
}
