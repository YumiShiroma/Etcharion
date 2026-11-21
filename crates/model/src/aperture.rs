//! Aperture geometry: rings, offsets and flash bounds.
//!
//! Kept out of `board.rs`, which is the largest file in the model crate: six
//! shape families share the same sampling and bounds rules, and the board types
//! only need the results.

use crate::ApertureShape;
use crate::board::{CIRCLE_SEGMENTS, CORNER_STEPS};
use crate::{Layer, MacroShape, Nm, Point, Ring};

mod home_plate;

impl ApertureShape {
    /// Checks the lengths a constructor cannot: none of them may be negative.
    ///
    /// Radii above their own limit keep the documented clamp in
    /// [`rounded_rectangle_ring`] and the home-plate helpers, so they are not
    /// rejected here. Outline and polygon points are coordinates, not sizes,
    /// and may be negative.
    ///
    /// # Errors
    ///
    /// Returns [`ApertureError::Negative`] naming the field and its value.
    pub fn validate(&self) -> Result<(), crate::ApertureError> {
        let mut lengths: Vec<(&'static str, Nm)> = Vec::new();
        match self {
            Self::Circle { diameter } => lengths.push(("diameter", *diameter)),
            Self::Rectangle {
                width,
                height,
                corner_size,
                ..
            } => lengths.extend([
                ("width", *width),
                ("height", *height),
                ("corner_size", *corner_size),
            ]),
            Self::RoundedRectangle {
                width,
                height,
                radius,
                ..
            } => lengths.extend([("width", *width), ("height", *height), ("radius", *radius)]),
            Self::Obround { width, height, .. } => {
                lengths.extend([("width", *width), ("height", *height)]);
            }
            Self::Polygon {
                diameter, vertices, ..
            } => {
                if *vertices > crate::MAX_APERTURE_VERTICES {
                    return Err(crate::ApertureError::Vertices {
                        count: *vertices,
                        limit: crate::MAX_APERTURE_VERTICES,
                    });
                }
                lengths.push(("diameter", *diameter));
            }
            Self::Outline { .. } | Self::Unsupported => {}
            Self::Macro { shapes } => {
                for shape in shapes {
                    match shape {
                        MacroShape::Circle { diameter, .. } => {
                            lengths.push(("diameter", *diameter));
                        }
                        MacroShape::Rectangle { width, height, .. } => {
                            lengths.extend([("width", *width), ("height", *height)]);
                        }
                        MacroShape::Polygon { .. } => {}
                    }
                }
            }
            Self::Donut {
                width,
                height,
                thickness,
                ..
            } => lengths.extend([
                ("width", *width),
                ("height", *height),
                ("thickness", *thickness),
            ]),
            Self::Thermal {
                outer, inner, gap, ..
            } => {
                lengths.extend([("outer", *outer), ("inner", *inner), ("gap", *gap)]);
            }
            Self::DPack {
                width,
                height,
                gap_x,
                gap_y,
                corner,
                ..
            } => lengths.extend([
                ("width", *width),
                ("height", *height),
                ("gap_x", *gap_x),
                ("gap_y", *gap_y),
                ("corner", *corner),
            ]),
            Self::HomePlate {
                width,
                height,
                cut,
                corner_radius,
                ..
            } => lengths.extend([
                ("width", *width),
                ("height", *height),
                ("cut", *cut),
                ("corner_radius", *corner_radius),
            ]),
        }
        for (key, value) in lengths {
            if value.get() < 0 {
                return Err(crate::ApertureError::Negative {
                    key,
                    value: value.get(),
                });
            }
        }
        Ok(())
    }

    /// Reduces the shape to closed rings.
    ///
    /// Returns `None` for an unsupported shape. The sampling constants are
    /// frozen by ADR 0004 because they decide the bytes of every outline macro.
    #[must_use]
    pub fn outline(&self) -> Option<Vec<Ring>> {
        match self {
            Self::Circle { diameter } => Some(vec![circle_ring(*diameter, 0.0, CIRCLE_SEGMENTS)]),
            Self::Rectangle {
                width,
                height,
                rotation,
                corner,
                mirror,
                corner_size,
            } => Some(vec![rectangle_styled(
                *width,
                *height,
                *corner,
                *mirror,
                *corner_size,
                rotation.get(),
            )]),
            Self::RoundedRectangle {
                width,
                height,
                radius,
                rotation,
            } => Some(vec![rotate_ring(
                rounded_rectangle_ring(*width, *height, *radius),
                rotation.get(),
            )]),
            Self::Obround {
                width,
                height,
                rotation,
            } => {
                let radius = Nm::new(width.get().min(height.get()) / 2);
                Some(vec![rotate_ring(
                    rounded_rectangle_ring(*width, *height, radius),
                    rotation.get(),
                )])
            }
            Self::Polygon {
                diameter,
                vertices,
                rotation,
            } => Some(vec![circle_ring(
                *diameter,
                rotation.get(),
                (*vertices).clamp(3, crate::MAX_APERTURE_VERTICES) as usize,
            )]),
            Self::Donut { .. }
            | Self::Thermal { .. }
            | Self::DPack { .. }
            | Self::HomePlate { .. } => extra_rings(self),
            Self::Outline { points } => {
                if points.len() < 3 {
                    None
                } else {
                    Some(vec![points.clone()])
                }
            }
            Self::Macro { shapes } => {
                let mut rings = Vec::new();
                for shape in shapes {
                    match shape {
                        MacroShape::Circle { centre, diameter } => {
                            let mut ring = circle_ring(*diameter, 0.0, CIRCLE_SEGMENTS);
                            for point in &mut ring {
                                *point = Point::new(point.x + centre.x, point.y + centre.y);
                            }
                            rings.push(ring);
                        }
                        MacroShape::Rectangle {
                            centre,
                            width,
                            height,
                            rotation,
                        } => {
                            let mut ring = rounded_rectangle_ring(*width, *height, Nm::ZERO);
                            let rotated = rotate_ring(ring.clone(), rotation.get());
                            ring.clear();
                            for point in rotated {
                                ring.push(Point::new(point.x + centre.x, point.y + centre.y));
                            }
                            rings.push(ring);
                        }
                        MacroShape::Polygon { points } => {
                            if points.len() >= 3 {
                                rings.push(points.clone());
                            }
                        }
                    }
                }
                if rings.is_empty() { None } else { Some(rings) }
            }
            Self::Unsupported => None,
        }
    }
}

/// Builds a regular polygon ring around the origin.
/// The band of a ring, cut into quads between the outer and the inner outline.
///
/// A ring has a hole, which one polygon cannot carry, so it is the outer boundary
/// and the inner one paired quad by quad. The reference draws the ring of a
/// rounded rectangle, not a circle, so both boundaries are rounded rectangles.
fn donut_rings(width: Nm, height: Nm, thickness: Nm, degrees: f64) -> Vec<Ring> {
    let thickness = thickness.get().max(1);
    let inner_width = (width.get() - 2 * thickness).max(2 * thickness);
    let inner_height = (height.get() - 2 * thickness).max(2 * thickness);
    let radius = (width.get().min(height.get()) / 6).max(thickness);
    let inner_radius = (radius - thickness).max(1);
    let outer = rounded_rectangle_ring(width, height, Nm::new(radius));
    let inner = rounded_rectangle_ring(
        Nm::new(inner_width),
        Nm::new(inner_height),
        Nm::new(inner_radius),
    );
    let count = outer.len().min(inner.len());
    (0..count)
        .map(|index| {
            let next = (index + 1) % count;
            rotate_ring(
                vec![outer[index], outer[next], inner[next], inner[index]],
                degrees,
            )
        })
        .collect()
}

/// The spoke sectors of a thermal relief.
///
/// The reference takes the spoke's angular width, not the gap: four spokes at 45°
/// leave four 45° gaps, which is what the photographs show.
fn thermal_rings(
    outer: Nm,
    inner: Nm,
    spokes: u32,
    spoke_angle: crate::Deg,
    degrees: f64,
) -> Vec<Ring> {
    let counts = spokes.max(2);
    let pitch = 360.0 / f64::from(counts);
    // A spoke wider than the pitch would merge the ring into a full circle.
    let width = spoke_angle.get().clamp(1.0, pitch * 0.95);
    let span = width / pitch;
    annulus_sectors(
        outer.get() as f64 / 2.0,
        outer.get() as f64 / 2.0,
        inner.get() as f64 / 2.0,
        inner.get() as f64 / 2.0,
        degrees,
        counts as usize,
        span,
    )
}

/// The pads of a D-pack, one ring each.
#[allow(clippy::too_many_arguments)]
fn dpack_rings(
    width: Nm,
    height: Nm,
    gap_x: Nm,
    gap_y: Nm,
    columns: u32,
    rows: u32,
    corner: Nm,
    degrees: f64,
) -> Vec<Ring> {
    let columns = columns.max(1);
    let rows = rows.max(1);
    let step_x = width.get() + gap_x.get();
    let step_y = height.get() + gap_y.get();
    let mut rings = Vec::new();
    for column in 0..columns {
        for row in 0..rows {
            let centre_x = i64::from(column) * step_x - (i64::from(columns) - 1) * step_x / 2;
            let centre_y = i64::from(row) * step_y - (i64::from(rows) - 1) * step_y / 2;
            rings.push(rotate_ring(
                dpack_pad(centre_x, centre_y, width.get(), height.get(), corner),
                degrees,
            ));
        }
    }
    rings
}

/// One pad: a square rectangle at zero corner, else four sampled arcs.
///
/// The radius is clamped to half the shorter side of this pad, so a value the
/// caller passed unclamped never reaches the arcs. Zero returns the old ring
/// unchanged, which is what keeps every existing payload byte for byte.
fn dpack_pad(centre_x: i64, centre_y: i64, width: i64, height: i64, corner: Nm) -> Ring {
    let radius = ApertureShape::clamp_dpack_corner(corner, Nm::new(width), Nm::new(height)).get();
    if radius == 0 {
        return rectangle_ring(centre_x, centre_y, width, height);
    }
    let half_width = width / 2;
    let half_height = height / 2;
    let corners = [
        (
            centre_x + half_width - radius,
            centre_y - half_height + radius,
            -90.0_f64,
        ),
        (
            centre_x + half_width - radius,
            centre_y + half_height - radius,
            0.0,
        ),
        (
            centre_x - half_width + radius,
            centre_y + half_height - radius,
            90.0,
        ),
        (
            centre_x - half_width + radius,
            centre_y - half_height + radius,
            180.0,
        ),
    ];
    let mut ring = Vec::with_capacity(corners.len() * CORNER_STEPS);
    for (corner_x, corner_y, start) in corners {
        for step in 0..CORNER_STEPS {
            let angle = (start + 90.0 * step as f64 / (CORNER_STEPS - 1) as f64).to_radians();
            ring.push(Point::new(
                Nm::new((corner_x as f64 + radius as f64 * angle.cos()).round() as i64),
                Nm::new((corner_y as f64 + radius as f64 * angle.sin()).round() as i64),
            ));
        }
    }
    clean_ring(ring)
}

/// The rings of the four families that are built from several parts.
fn extra_rings(shape: &ApertureShape) -> Option<Vec<Ring>> {
    match shape {
        ApertureShape::Donut {
            width,
            height,
            thickness,
            rotation,
        } => Some(donut_rings(*width, *height, *thickness, rotation.get())),
        ApertureShape::Thermal {
            outer,
            inner,
            spokes,
            spoke_angle,
            rotation,
            ..
        } => Some(thermal_rings(
            *outer,
            *inner,
            *spokes,
            *spoke_angle,
            rotation.get(),
        )),
        ApertureShape::DPack {
            width,
            height,
            gap_x,
            gap_y,
            columns,
            rows,
            corner,
            rotation,
        } => Some(dpack_rings(
            *width,
            *height,
            *gap_x,
            *gap_y,
            *columns,
            *rows,
            *corner,
            rotation.get(),
        )),
        ApertureShape::HomePlate {
            width,
            height,
            cut,
            corner_radius,
            rotation,
            variant,
        } => Some(vec![home_plate::home_plate_ring(
            *width,
            *height,
            *cut,
            *corner_radius,
            *variant,
            rotation.get(),
        )]),
        _ => None,
    }
}

/// Drops repeated and collinear vertices so a shaped edge stays a plain ring.
pub(super) fn clean_ring(ring: Ring) -> Ring {
    let mut points: Ring = Vec::with_capacity(ring.len());
    for point in ring {
        if points.last() != Some(&point) {
            points.push(point);
        }
    }
    while points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    loop {
        let count = points.len();
        if count < 3 {
            break;
        }
        let mut kept = Vec::with_capacity(count);
        for index in 0..count {
            let previous = points[(index + count - 1) % count];
            let current = points[index];
            let next = points[(index + 1) % count];
            let cross = (current.x.get() - previous.x.get()) * (next.y.get() - previous.y.get())
                - (current.y.get() - previous.y.get()) * (next.x.get() - previous.x.get());
            if cross != 0 {
                kept.push(current);
            }
        }
        if kept.len() == count {
            points = kept;
            break;
        }
        points = kept;
    }
    points
}

/// One rectangle ring at a centre, used by the grid aperture.
fn rectangle_ring(centre_x: i64, centre_y: i64, width: i64, height: i64) -> Ring {
    let half_width = width / 2;
    let half_height = height / 2;
    vec![
        Point::new(
            Nm::new(centre_x - half_width),
            Nm::new(centre_y - half_height),
        ),
        Point::new(
            Nm::new(centre_x + half_width),
            Nm::new(centre_y - half_height),
        ),
        Point::new(
            Nm::new(centre_x + half_width),
            Nm::new(centre_y + half_height),
        ),
        Point::new(
            Nm::new(centre_x - half_width),
            Nm::new(centre_y + half_height),
        ),
    ]
}

/// A rectangle as a ring: square, rounded or chamfered corners, mirrored, rotated.
fn rectangle_styled(
    width: Nm,
    height: Nm,
    corner: crate::CornerStyle,
    mirror: crate::Mirror,
    corner_size: Nm,
    degrees: f64,
) -> Ring {
    let half_width = width.get() as f64 / 2.0;
    let half_height = height.get() as f64 / 2.0;
    let shortest = half_width.min(half_height);
    let size = if corner_size.get() > 0 {
        (corner_size.get() as f64).min(shortest)
    } else {
        shortest / 3.0
    };
    let mut ring = match corner {
        crate::CornerStyle::Square => vec![
            Point::new(
                Nm::new((-half_width).round() as i64),
                Nm::new((-half_height).round() as i64),
            ),
            Point::new(
                Nm::new(half_width.round() as i64),
                Nm::new((-half_height).round() as i64),
            ),
            Point::new(
                Nm::new(half_width.round() as i64),
                Nm::new(half_height.round() as i64),
            ),
            Point::new(
                Nm::new((-half_width).round() as i64),
                Nm::new(half_height.round() as i64),
            ),
        ],
        crate::CornerStyle::Chamfer => {
            let cut = size;
            vec![
                Point::new(
                    Nm::new((-half_width + cut).round() as i64),
                    Nm::new((-half_height).round() as i64),
                ),
                Point::new(
                    Nm::new((half_width - cut).round() as i64),
                    Nm::new((-half_height).round() as i64),
                ),
                Point::new(
                    Nm::new(half_width.round() as i64),
                    Nm::new((-half_height + cut).round() as i64),
                ),
                Point::new(
                    Nm::new(half_width.round() as i64),
                    Nm::new((half_height - cut).round() as i64),
                ),
                Point::new(
                    Nm::new((half_width - cut).round() as i64),
                    Nm::new(half_height.round() as i64),
                ),
                Point::new(
                    Nm::new((-half_width + cut).round() as i64),
                    Nm::new(half_height.round() as i64),
                ),
                Point::new(
                    Nm::new((-half_width).round() as i64),
                    Nm::new((half_height - cut).round() as i64),
                ),
                Point::new(
                    Nm::new((-half_width).round() as i64),
                    Nm::new((-half_height + cut).round() as i64),
                ),
            ]
        }
        crate::CornerStyle::Round => {
            rounded_rectangle_ring(width, height, Nm::new(size.round() as i64))
        }
    };
    let mirrored = match mirror {
        crate::Mirror::None => ring,
        crate::Mirror::X => ring
            .into_iter()
            .map(|point| Point::new(Nm::new(-point.x.get()), point.y))
            .collect(),
        crate::Mirror::Y => ring
            .into_iter()
            .map(|point| Point::new(point.x, Nm::new(-point.y.get())))
            .collect(),
    };
    ring = mirrored;
    rotate_ring(ring, degrees)
}

/// A ring of annular sectors: a donut with no hole, drawn as the sectors that
/// fill it. Each sector is simply connected, which is what a filled polygon is.
fn annulus_sectors(
    outer_x: f64,
    outer_y: f64,
    inner_x: f64,
    inner_y: f64,
    degrees: f64,
    sectors: usize,
    span: f64,
) -> Vec<Ring> {
    let rotation = degrees.to_radians();
    let mut rings = Vec::with_capacity(sectors);
    let step = std::f64::consts::TAU / sectors as f64;
    for sector in 0..sectors {
        let start = sector as f64 * step;
        let end = start + step * span;
        let steps = 3;
        let mut ring = Vec::with_capacity(steps * 2 + 2);
        for index in 0..=steps {
            let angle = start + (end - start) * index as f64 / steps as f64 + rotation;
            ring.push(Point::new(
                Nm::new((outer_x * angle.cos()).round() as i64),
                Nm::new((outer_y * angle.sin()).round() as i64),
            ));
        }
        for index in (0..=steps).rev() {
            let angle = start + (end - start) * index as f64 / steps as f64 + rotation;
            ring.push(Point::new(
                Nm::new((inner_x * angle.cos()).round() as i64),
                Nm::new((inner_y * angle.sin()).round() as i64),
            ));
        }
        rings.push(ring);
    }
    rings
}

fn circle_ring(diameter: Nm, rotation_deg: f64, count: usize) -> Ring {
    crate::geometry::ring_at(
        Point::ORIGIN,
        diameter.get() as f64 / 2.0,
        count,
        rotation_deg.to_radians(),
    )
}

/// Builds a rounded rectangle ring in the reference corner order.
fn rounded_rectangle_ring(width: Nm, height: Nm, radius: Nm) -> Ring {
    let half_width = width.get() as f64 / 2.0;
    let half_height = height.get() as f64 / 2.0;
    let radius = radius
        .get()
        .clamp(0, width.get() / 2)
        .clamp(0, height.get() / 2) as f64;

    if radius == 0.0 {
        return vec![
            Point::new(
                Nm::new((-half_width).round() as i64),
                Nm::new((-half_height).round() as i64),
            ),
            Point::new(
                Nm::new(half_width.round() as i64),
                Nm::new((-half_height).round() as i64),
            ),
            Point::new(
                Nm::new(half_width.round() as i64),
                Nm::new(half_height.round() as i64),
            ),
            Point::new(
                Nm::new((-half_width).round() as i64),
                Nm::new(half_height.round() as i64),
            ),
        ];
    }

    let corners = [
        (half_width - radius, -half_height + radius, -90.0_f64),
        (half_width - radius, half_height - radius, 0.0),
        (-half_width + radius, half_height - radius, 90.0),
        (-half_width + radius, -half_height + radius, 180.0),
    ];

    let mut ring = Vec::with_capacity(corners.len() * CORNER_STEPS);
    for (centre_x, centre_y, start) in corners {
        for step in 0..CORNER_STEPS {
            let angle = (start + 90.0 * step as f64 / (CORNER_STEPS - 1) as f64).to_radians();
            ring.push(Point::new(
                Nm::new((centre_x + radius * angle.cos()).round() as i64),
                Nm::new((centre_y + radius * angle.sin()).round() as i64),
            ));
        }
    }
    ring
}

pub(super) fn rotate_ring(ring: Ring, degrees: f64) -> Ring {
    if degrees == 0.0 {
        return ring;
    }
    let angle = degrees.to_radians();
    let (sin, cos) = angle.sin_cos();
    ring.into_iter()
        .map(|point| {
            let x = point.x.get() as f64;
            let y = point.y.get() as f64;
            Point::new(
                Nm::new((x * cos - y * sin).round() as i64),
                Nm::new((x * sin + y * cos).round() as i64),
            )
        })
        .collect()
}

impl Layer {
    /// Bounds of the aperture behind a D-code, relative to the flash origin.
    ///
    /// The box is not necessarily symmetric. An outline or a macro is placed
    /// exactly as written, so its centre may sit away from the flash origin; a
    /// symmetric guess around that origin drew the selection frame half a pad
    /// away from the pad. Rectangles and circles stay symmetric for speed,
    /// which is what a board with a million pads needs.
    #[must_use]
    pub fn flash_bounds(&self, code: u32) -> Option<(Point, Point)> {
        let aperture = self.apertures.get(&code)?;
        let (min_x, min_y, max_x, max_y) = match &aperture.shape {
            ApertureShape::Circle { diameter } | ApertureShape::Polygon { diameter, .. } => {
                let half = diameter.get() / 2;
                (-half, -half, half, half)
            }
            ApertureShape::Rectangle { width, height, .. }
            | ApertureShape::RoundedRectangle { width, height, .. }
            | ApertureShape::Obround { width, height, .. } => {
                let half_width = width.get() / 2;
                let half_height = height.get() / 2;
                (-half_width, -half_height, half_width, half_height)
            }
            ApertureShape::Donut { .. }
            | ApertureShape::Thermal { .. }
            | ApertureShape::DPack { .. }
            | ApertureShape::HomePlate { .. } => {
                let rings = aperture.shape.outline()?;
                let first = rings.first()?.first()?;
                let mut bounds = (first.x.get(), first.y.get(), first.x.get(), first.y.get());
                for point in rings.iter().flatten() {
                    grow(&mut bounds, point.x.get(), point.y.get());
                }
                bounds
            }
            ApertureShape::Outline { points } => {
                let first = points.first()?;
                let mut bounds = (first.x.get(), first.y.get(), first.x.get(), first.y.get());
                for point in points {
                    grow(&mut bounds, point.x.get(), point.y.get());
                }
                bounds
            }
            ApertureShape::Macro { shapes } => {
                let first = shapes.first()?;
                let mut bounds = macro_shape_bounds(first);
                for shape in &shapes[1..] {
                    let (x0, y0, x1, y1) = macro_shape_bounds(shape);
                    grow(&mut bounds, x0, y0);
                    grow(&mut bounds, x1, y1);
                }
                bounds
            }
            ApertureShape::Unsupported => return None,
        };
        Some((
            Point::new(Nm::new(min_x), Nm::new(min_y)),
            Point::new(Nm::new(max_x), Nm::new(max_y)),
        ))
    }
}

/// Grows an integer box to include a point.
fn grow(bounds: &mut (i64, i64, i64, i64), x: i64, y: i64) {
    bounds.0 = bounds.0.min(x);
    bounds.1 = bounds.1.min(y);
    bounds.2 = bounds.2.max(x);
    bounds.3 = bounds.3.max(y);
}

/// Box of one macro primitive, relative to the flash origin.
fn macro_shape_bounds(shape: &MacroShape) -> (i64, i64, i64, i64) {
    match shape {
        MacroShape::Circle { centre, diameter } => {
            let half = diameter.get() / 2;
            (
                centre.x.get() - half,
                centre.y.get() - half,
                centre.x.get() + half,
                centre.y.get() + half,
            )
        }
        MacroShape::Rectangle {
            centre,
            width,
            height,
            rotation,
        } => {
            let half_width = width.get() as f64 / 2.0;
            let half_height = height.get() as f64 / 2.0;
            let (sin, cos) = rotation.get().to_radians().sin_cos();
            let cx = centre.x.get() as f64;
            let cy = centre.y.get() as f64;
            let mut bounds = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let x = cx + sx * half_width * cos - sy * half_height * sin;
                let y = cy + sx * half_width * sin + sy * half_height * cos;
                grow(&mut bounds, x.round() as i64, y.round() as i64);
            }
            bounds
        }
        MacroShape::Polygon { points } => {
            let Some(first) = points.first() else {
                return (0, 0, 0, 0);
            };
            let mut bounds = (first.x.get(), first.y.get(), first.x.get(), first.y.get());
            for point in points {
                grow(&mut bounds, point.x.get(), point.y.get());
            }
            bounds
        }
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn corners_and_mirror_change_the_rectangle_ring() {
        use crate::ApertureShape;
        let build = |corner, mirror| ApertureShape::Rectangle {
            width: Nm::new(2_000_000),
            height: Nm::new(1_000_000),
            rotation: crate::Deg::ZERO,
            corner,
            mirror,
            corner_size: Nm::ZERO,
        };
        let square = build(crate::CornerStyle::Square, crate::Mirror::None);
        assert_eq!(square.outline().unwrap()[0].len(), 4);
        let chamfer = build(crate::CornerStyle::Chamfer, crate::Mirror::None);
        assert_eq!(chamfer.outline().unwrap()[0].len(), 8);
        let round = build(crate::CornerStyle::Round, crate::Mirror::None);
        assert!(round.outline().unwrap()[0].len() > 8);

        let plain = chamfer.outline().unwrap()[0][0];
        let mirrored = build(crate::CornerStyle::Chamfer, crate::Mirror::X)
            .outline()
            .unwrap()[0][0];
        assert_eq!(mirrored.x, Nm::new(-plain.x.get()));
    }

    #[test]
    fn the_five_home_plates_differ() {
        use crate::{ApertureShape, HomePlateVariant as V};
        let points = |variant| {
            ApertureShape::HomePlate {
                width: Nm::new(2_000_000),
                height: Nm::new(1_000_000),
                cut: Nm::new(300_000),
                corner_radius: Nm::ZERO,
                rotation: crate::Deg::ZERO,
                variant,
            }
            .outline()
            .unwrap()[0]
                .len()
        };
        assert_eq!(points(V::Plain), 5, "a point on the right edge");
        assert_eq!(points(V::Inverted), 5, "a notch in the right edge");
        assert_eq!(points(V::Flat), 6, "a truncated point");
        assert!(points(V::Radius) > 5, "the point is sampled");
        assert!(points(V::RadiusInverted) > 5, "the notch is sampled");
    }

    #[test]
    fn the_extra_shapes_reduce_to_rings() {
        use crate::ApertureShape;

        let donut = ApertureShape::Donut {
            width: Nm::new(2_000_000),
            height: Nm::new(2_000_000),
            thickness: Nm::new(400_000),
            rotation: crate::Deg::ZERO,
        };
        let ring = donut.outline().unwrap();
        assert!(ring.len() >= 8, "the ring is cut into quads");
        assert!(
            ring.iter().all(|piece| piece.len() == 4),
            "each piece is a quad"
        );

        let thermal = ApertureShape::Thermal {
            outer: Nm::new(2_000_000),
            inner: Nm::new(1_200_000),
            spokes: 4,
            spoke_angle: crate::Deg::new(45.0),
            gap: Nm::new(300_000),
            rotation: crate::Deg::ZERO,
        };
        assert_eq!(thermal.outline().unwrap().len(), 4, "one sector per spoke");

        let grid = ApertureShape::DPack {
            width: Nm::new(500_000),
            height: Nm::new(400_000),
            gap_x: Nm::new(200_000),
            gap_y: Nm::new(200_000),
            columns: 3,
            rows: 2,
            corner: Nm::ZERO,
            rotation: crate::Deg::ZERO,
        };
        assert_eq!(grid.outline().unwrap().len(), 6, "3 × 2 pads");

        let plate = ApertureShape::HomePlate {
            width: Nm::new(2_000_000),
            height: Nm::new(1_000_000),
            cut: Nm::new(300_000),
            corner_radius: Nm::ZERO,
            rotation: crate::Deg::ZERO,
            variant: crate::HomePlateVariant::Plain,
        };
        assert_eq!(plate.outline().unwrap()[0].len(), 5);
    }
    use super::*;
    use crate::{Aperture, LayerKind, LayerSide, ObjectKind};

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn a_negative_aperture_size_is_refused_with_its_key() {
        let shape = ApertureShape::RoundedRectangle {
            width: Nm::new(1_000_000),
            height: Nm::new(800_000),
            radius: Nm::new(-5),
            rotation: crate::Deg::ZERO,
        };
        let error = shape.validate().expect_err("a negative radius");
        let text = error.to_string();
        assert!(text.contains("radius"), "{text}");
        assert!(text.contains("-5"), "{text}");
    }

    #[test]
    fn a_radius_above_half_the_side_keeps_its_documented_clamp() {
        let shape = ApertureShape::RoundedRectangle {
            width: Nm::new(1_000_000),
            height: Nm::new(800_000),
            radius: Nm::new(900_000),
            rotation: crate::Deg::ZERO,
        };
        shape.validate().expect("the clamp is documented");
    }

    #[test]
    fn an_offset_outline_keeps_its_own_bounds() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Outline {
                    points: vec![
                        point(0, 0),
                        point(1_000_000, 0),
                        point(1_000_000, 500_000),
                        point(0, 500_000),
                    ],
                },
            },
        );
        let object = layer.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[point(10_000_000, 10_000_000)],
            &[],
        );
        // The outline runs from the flash origin to its upper right, so the box
        // must not be mirrored around the centre.
        let bbox = layer.object_bounds_geometry(&object).unwrap();
        assert_eq!(bbox.min(), point(10_000_000, 10_000_000));
        assert_eq!(bbox.max(), point(11_000_000, 10_500_000));
    }

    #[test]
    fn an_offset_macro_primitive_keeps_its_own_bounds() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Macro {
                    shapes: vec![MacroShape::Circle {
                        centre: point(2_000_000, 0),
                        diameter: Nm::new(1_000_000),
                    }],
                },
            },
        );
        let object = layer.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[point(5_000_000, 5_000_000)],
            &[],
        );
        let bbox = layer.object_bounds_geometry(&object).unwrap();
        assert_eq!(bbox.min(), point(6_500_000, 4_500_000));
        assert_eq!(bbox.max(), point(7_500_000, 5_500_000));
    }
}
