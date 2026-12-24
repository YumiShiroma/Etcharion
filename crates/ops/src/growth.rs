//! Growing an aperture shape by an offset.
//!
//! Two passes expand an aperture by a distance on every side: film
//! compensation grows copper by the etch undercut before it is plotted, and the
//! stencil builder grows a paste opening from its copper pad. The arithmetic per
//! shape lives here; a caller keeps only its own rule about which shapes it
//! grows and what it does with the corners.

use etcharion_model::{ApertureShape, Nm};

/// Grows an aperture shape by `offset_nm` on every side.
///
/// Returns `None` when a side would close, and for the shapes the kernel cannot
/// grow from their parameters (`Macro`, `Thermal`, `Unsupported`).
pub(crate) fn grow(shape: &ApertureShape, offset_nm: i64) -> Option<ApertureShape> {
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
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation,
        } => grow_polygon(*diameter, *vertices, *rotation, offset_nm),
        // A home plate is a rectangle with one cut corner: the plate grows, the
        // cut keeps its depth, and the outer corners keep their radius, which is
        // what the paste needs at the pad's end.
        ApertureShape::HomePlate {
            width,
            height,
            cut,
            corner_radius,
            rotation,
            variant,
        } => Some(ApertureShape::HomePlate {
            width: grown(*width)?,
            height: grown(*height)?,
            cut: *cut,
            corner_radius: *corner_radius,
            rotation: *rotation,
            variant: *variant,
        }),
        // A grid of pads grows pad by pad: the gaps between openings stay, so
        // the web of paste between them is what the expansion eats.
        ApertureShape::DPack {
            width,
            height,
            gap_x,
            gap_y,
            columns,
            rows,
            corner,
            rotation,
        } => grow_dpack(
            *width, *height, *gap_x, *gap_y, *columns, *rows, *corner, *rotation, offset_nm,
        ),
        // A ring: the outer edge and the wall both grow, so the hole shrinks.
        ApertureShape::Donut {
            width,
            height,
            thickness,
            rotation,
        } => Some(ApertureShape::Donut {
            width: grown(*width)?,
            height: grown(*height)?,
            thickness: Nm::new((thickness.get() + offset_nm).max(0)),
            rotation: *rotation,
        }),
        // An explicit outline is a ring, and a ring offsets with the kernel.
        // A zero expansion keeps the pad as drawn; a negative one erodes it.
        ApertureShape::Outline { points } => {
            if offset_nm == 0 {
                return Some(ApertureShape::Outline {
                    points: points.clone(),
                });
            }
            let mut islands = if offset_nm > 0 {
                etcharion_geom::grow(points, Nm::new(offset_nm))
            } else {
                etcharion_geom::shrink(points, Nm::new(offset_nm.checked_neg()?))
            }
            .ok()?;
            islands.sort_by_key(|island| std::cmp::Reverse(etcharion_geom::area(&island.outer)));
            Some(ApertureShape::Outline {
                points: islands.into_iter().next()?.outer,
            })
        }
        ApertureShape::Macro { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::Unsupported => None,
    }
}

/// Grows a grid pad by pad: the gaps shrink, the web between them is eaten.
#[allow(clippy::too_many_arguments)]
fn grow_dpack(
    width: Nm,
    height: Nm,
    gap_x: Nm,
    gap_y: Nm,
    columns: u32,
    rows: u32,
    corner: Nm,
    rotation: etcharion_model::Deg,
    offset_nm: i64,
) -> Option<ApertureShape> {
    let twice = offset_nm * 2;
    let grown = |value: Nm| -> Option<Nm> {
        let result = value.get() + twice;
        (result > 0).then_some(Nm::new(result))
    };
    let grown_width = grown(width)?;
    let grown_height = grown(height)?;
    if grown_width.get() + gap_x.get() <= twice {
        return None;
    }
    Some(ApertureShape::DPack {
        width: grown_width,
        height: grown_height,
        gap_x: Nm::new((gap_x.get() - twice).max(1)),
        gap_y: Nm::new((gap_y.get() - twice).max(1)),
        columns,
        rows,
        corner,
        rotation,
    })
}

/// Whether the shape's size is a plain width and height (or a diameter).
///
/// The film pass grows only these: a compound is reported by name instead of
/// being approximated by an offset of its parts.
pub(crate) fn is_simple(shape: &ApertureShape) -> bool {
    matches!(
        shape,
        ApertureShape::Circle { .. }
            | ApertureShape::Rectangle { .. }
            | ApertureShape::Obround { .. }
            | ApertureShape::RoundedRectangle { .. }
    )
}

/// A regular polygon keeps its vertex count, so its edges move out by the
/// expansion and its corners move out by more.
fn grow_polygon(
    diameter: Nm,
    vertices: u32,
    rotation: etcharion_model::Deg,
    expansion: i64,
) -> Option<ApertureShape> {
    let n = f64::from(vertices).max(3.0);
    let corners = expansion as f64 / (std::f64::consts::PI / n).cos();
    let grown = diameter.get() as f64 + 2.0 * corners;
    (grown > 0.0).then(|| ApertureShape::Polygon {
        diameter: Nm::new(grown.round() as i64),
        vertices,
        rotation,
    })
}
