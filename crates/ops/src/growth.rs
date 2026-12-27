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
        } => Some(grow_rectangle(
            *width,
            *height,
            *rotation,
            *corner,
            *mirror,
            *corner_size,
            offset_nm,
        )?),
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

/// Grows a styled rectangle; its corner offset follows the corner style.
fn grow_rectangle(
    width: Nm,
    height: Nm,
    rotation: etcharion_model::Deg,
    corner: etcharion_model::CornerStyle,
    mirror: etcharion_model::Mirror,
    corner_size: Nm,
    offset_nm: i64,
) -> Option<ApertureShape> {
    let twice = offset_nm * 2;
    let grown = |value: Nm| -> Option<Nm> {
        let result = value.get() + twice;
        (result > 0).then_some(Nm::new(result))
    };
    let corner_size = match corner {
        etcharion_model::CornerStyle::Square => corner_size,
        etcharion_model::CornerStyle::Round => {
            if corner_size.get() > 0 {
                Nm::new((corner_size.get() + offset_nm).max(0))
            } else {
                Nm::ZERO
            }
        }
        // A 45° chamfer cut grows by the normal offset projected back onto
        // the two sides: (2 - sqrt(2)) × offset.
        etcharion_model::CornerStyle::Chamfer => {
            if corner_size.get() > 0 {
                let cut =
                    corner_size.get() as f64 + offset_nm as f64 * (2.0 - std::f64::consts::SQRT_2);
                Nm::new(cut.round().max(0.0) as i64)
            } else {
                Nm::ZERO
            }
        }
    };
    Some(ApertureShape::Rectangle {
        width: grown(width)?,
        height: grown(height)?,
        rotation,
        corner,
        mirror,
        corner_size,
    })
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
    // A grid whose web closes is no longer a D-pack; refusing it lets the
    // caller report the shape instead of drawing overlapping pads.
    if gap_x.get() - twice <= 0 || gap_y.get() - twice <= 0 {
        return None;
    }
    Some(ApertureShape::DPack {
        width: grown_width,
        height: grown_height,
        gap_x: Nm::new(gap_x.get() - twice),
        gap_y: Nm::new(gap_y.get() - twice),
        columns,
        rows,
        corner: Nm::new((corner.get() + offset_nm).max(0)),
        rotation,
    })
}

/// Whether the offset of this shape is exact in its own parameters.
///
/// Circles, boxes, obrounds, rounded rectangles, polygons, D-packs and outlines
/// can be offset without losing geometry; home plates, donuts, thermals and
/// macros are reported by name instead of being approximated by an offset of
/// their parts.
pub(crate) fn is_simple(shape: &ApertureShape) -> bool {
    matches!(
        shape,
        ApertureShape::Circle { .. }
            | ApertureShape::Rectangle { .. }
            | ApertureShape::Obround { .. }
            | ApertureShape::RoundedRectangle { .. }
            | ApertureShape::Polygon { .. }
            | ApertureShape::DPack { .. }
            | ApertureShape::Outline { .. }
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
