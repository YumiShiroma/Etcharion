//! What the etch does to one aperture shape.
//!
//! Copper grows by the undercut and a clear feature shrinks by it, and both are
//! applied to the aperture the object was drawn with. The shapes this module
//! does not know are reported by name rather than left silent.

use etcharion_model::ApertureShape;

pub(super) enum Shrunk {
    /// The same shape, smaller.
    Shape(ApertureShape),
    /// Nothing left of it.
    Gone,
    /// A shape the shrink does not know.
    Unsupported,
}

/// Shrinks an aperture shape by `amount` on every side.
///
/// This is the same offset arithmetic as growth with a negative offset: a
/// round corner loses `amount` of radius, a chamfer loses the normal offset
/// along its diagonal, a polygon's edges move in and an outline goes through
/// the kernel. Unsupported shapes are reported rather than approximated.
pub(super) fn shrink(shape: &ApertureShape, amount: i64) -> Shrunk {
    if !crate::growth::is_simple(shape) {
        return Shrunk::Unsupported;
    }
    match crate::growth::grow(shape, amount.checked_neg().unwrap_or(i64::MIN)) {
        Some(shape) => Shrunk::Shape(shape),
        None => Shrunk::Gone,
    }
}

/// The biggest compound of a kernel result, if there is one.
pub(super) fn name(shape: &ApertureShape) -> &'static str {
    match shape {
        ApertureShape::Circle { .. } => "circle",
        ApertureShape::Rectangle { .. } => "rectangle",
        ApertureShape::Obround { .. } => "obround",
        ApertureShape::RoundedRectangle { .. } => "rounded rectangle",
        ApertureShape::Polygon { .. } => "polygon",
        ApertureShape::Outline { .. } => "outline",
        ApertureShape::Macro { .. } => "macro",
        ApertureShape::Donut { .. } => "donut",
        ApertureShape::Thermal { .. } => "thermal",
        ApertureShape::DPack { .. } => "d-pack",
        ApertureShape::HomePlate { .. } => "home plate",
        ApertureShape::Unsupported => "unsupported",
    }
}

/// Grows an aperture shape by `offset_nm` on every side.
///
/// A shape the offset cannot express exactly stays as drawn and is reported by
/// name. A zero offset changes nothing.
pub(super) fn grow(shape: &ApertureShape, offset_nm: i64) -> Option<ApertureShape> {
    if offset_nm == 0 || !crate::growth::is_simple(shape) {
        return None;
    }
    crate::growth::grow(shape, offset_nm)
}
