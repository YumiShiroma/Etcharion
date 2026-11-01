//! Aperture geometry: rings, offsets and flash bounds.
//!
//! Kept out of `board.rs`, which is the largest file in the model crate: six
//! shape families share the same sampling and bounds rules, and the board types
//! only need the results.

use crate::ApertureShape;
use crate::board::{CIRCLE_SEGMENTS, CORNER_STEPS};
use crate::{Layer, MacroShape, Nm, Point, Ring};

impl ApertureShape {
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
            } => {
                let half_width = width.get() as f64 / 2.0;
                let half_height = height.get() as f64 / 2.0;
                Some(vec![rotate_ring(
                    vec![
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
                    rotation.get(),
                )])
            }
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
                (*vertices).max(3) as usize,
            )]),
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
fn circle_ring(diameter: Nm, rotation_deg: f64, count: usize) -> Ring {
    let radius = diameter.get() as f64 / 2.0;
    let start = rotation_deg.to_radians();
    (0..count)
        .map(|index| {
            let angle = start + std::f64::consts::TAU * index as f64 / count as f64;
            Point::new(
                Nm::new((radius * angle.cos()).round() as i64),
                Nm::new((radius * angle.sin()).round() as i64),
            )
        })
        .collect()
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

fn rotate_ring(ring: Ring, degrees: f64) -> Ring {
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
    use super::*;
    use crate::{Aperture, LayerKind, LayerSide, ObjectKind};

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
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
