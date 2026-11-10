//! What the etch does to one aperture shape.
//!
//! Copper grows by the undercut and a clear feature shrinks by it, and both are
//! applied to the aperture the object was drawn with. The shapes this module
//! does not know are reported by name rather than left silent.

use etcharion_model::{ApertureShape, Nm};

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
/// A regular polygon keeps its vertex count, so its circumscribed diameter
/// falls by `2 × amount / cos(π / n)`: the edges move in by the amount, and the
/// corners move in more than that.
pub(super) fn shrink(shape: &ApertureShape, amount: i64) -> Shrunk {
    let smaller = |value: Nm| -> Option<Nm> {
        let result = value.get() - amount * 2;
        (result > 0).then_some(Nm::new(result))
    };
    match shape {
        ApertureShape::Circle { diameter } => smaller(*diameter).map_or(Shrunk::Gone, |diameter| {
            Shrunk::Shape(ApertureShape::Circle { diameter })
        }),
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            corner,
            mirror,
            corner_size,
        } => match (smaller(*width), smaller(*height)) {
            (Some(width), Some(height)) => Shrunk::Shape(ApertureShape::Rectangle {
                width,
                height,
                rotation: *rotation,
                corner: *corner,
                mirror: *mirror,
                corner_size: *corner_size,
            }),
            _ => Shrunk::Gone,
        },
        ApertureShape::Obround {
            width,
            height,
            rotation,
        } => match (smaller(*width), smaller(*height)) {
            (Some(width), Some(height)) => Shrunk::Shape(ApertureShape::Obround {
                width,
                height,
                rotation: *rotation,
            }),
            _ => Shrunk::Gone,
        },
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } => match (smaller(*width), smaller(*height)) {
            (Some(width), Some(height)) => Shrunk::Shape(ApertureShape::RoundedRectangle {
                width,
                height,
                radius: Nm::new((radius.get() - amount).max(0)),
                rotation: *rotation,
            }),
            _ => Shrunk::Gone,
        },
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation,
        } => {
            // The edges move in by `amount`; the corners of an n-gon move in by
            // `amount / cos(π / n)`.
            let n = f64::from(*vertices).max(3.0);
            let corners = amount as f64 / (std::f64::consts::PI / n).cos();
            let reduced = (diameter.get() as f64 - 2.0 * corners).round() as i64;
            if reduced > 0 {
                Shrunk::Shape(ApertureShape::Polygon {
                    diameter: Nm::new(reduced),
                    vertices: *vertices,
                    rotation: *rotation,
                })
            } else {
                Shrunk::Gone
            }
        }
        ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => Shrunk::Unsupported,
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

pub(super) fn grow(shape: &ApertureShape, offset_nm: i64) -> Option<ApertureShape> {
    if offset_nm == 0 {
        return None;
    }
    let twice = offset_nm * 2;
    let grown = |value: Nm| -> Option<Nm> {
        let result = value.get() + twice;
        (result > 0).then_some(Nm::new(result))
    };
    match shape {
        ApertureShape::Circle { diameter } => Some(ApertureShape::Circle {
            diameter: grown(*diameter)?,
        }),
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            corner,
            mirror,
            corner_size,
        } => Some(ApertureShape::Rectangle {
            width: grown(*width)?,
            height: grown(*height)?,
            rotation: *rotation,
            corner: *corner,
            mirror: *mirror,
            corner_size: *corner_size,
        }),
        ApertureShape::Obround {
            width,
            height,
            rotation,
        } => Some(ApertureShape::Obround {
            width: grown(*width)?,
            height: grown(*height)?,
            rotation: *rotation,
        }),
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } => Some(ApertureShape::RoundedRectangle {
            width: grown(*width)?,
            height: grown(*height)?,
            radius: Nm::new((radius.get() + offset_nm).max(0)),
            rotation: *rotation,
        }),
        ApertureShape::Polygon { .. }
        | ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => None,
    }
}
