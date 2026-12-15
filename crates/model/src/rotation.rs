//! Turning a pad's aperture with the board it sits on.
//!
//! A panel rotates a board by moving its points. A flash is drawn from its
//! aperture rather than from a point list, so the aperture has to turn too: a
//! rectangular pad whose opening stays axis-aligned no longer covers its own
//! copper, and the mask looks shifted or doubled.

use crate::board::{ApertureShape, MacroShape};
use crate::geometry::Point;
use crate::units::{Deg, Nm};

impl ApertureShape {
    /// The same shape turned by `quarter` right angles, counter-clockwise.
    ///
    /// The panel moves a board by rotating its points; a flash is drawn from
    /// its aperture, so the aperture has to turn with them or a pad changes
    /// shape under the mask opening that belongs to it. A spoke width is an
    /// angle, not a bearing: it does not turn.
    #[must_use]
    pub fn rotated(&self, quarter: i32) -> Self {
        let turn = |rotation: Deg| turn_angle(rotation, quarter);
        match self {
            Self::Circle { .. } | Self::Unsupported => self.clone(),
            Self::Rectangle {
                width,
                height,
                rotation,
                corner,
                mirror,
                corner_size,
            } => Self::Rectangle {
                width: *width,
                height: *height,
                rotation: turn(*rotation),
                corner: *corner,
                mirror: *mirror,
                corner_size: *corner_size,
            },
            Self::RoundedRectangle {
                width,
                height,
                radius,
                rotation,
            } => Self::RoundedRectangle {
                width: *width,
                height: *height,
                radius: *radius,
                rotation: turn(*rotation),
            },
            Self::Obround {
                width,
                height,
                rotation,
            } => Self::Obround {
                width: *width,
                height: *height,
                rotation: turn(*rotation),
            },
            Self::Polygon {
                diameter,
                vertices,
                rotation,
            } => Self::Polygon {
                diameter: *diameter,
                vertices: *vertices,
                rotation: turn(*rotation),
            },
            Self::Outline { points } => Self::Outline {
                points: points
                    .iter()
                    .map(|point| turn_point(*point, quarter))
                    .collect(),
            },
            Self::Macro { shapes } => Self::Macro {
                shapes: shapes.iter().map(|shape| shape.rotated(quarter)).collect(),
            },
            Self::Donut {
                width,
                height,
                thickness,
                rotation,
            } => Self::Donut {
                width: *width,
                height: *height,
                thickness: *thickness,
                rotation: turn(*rotation),
            },
            Self::Thermal {
                outer,
                inner,
                spokes,
                spoke_angle,
                gap,
                rotation,
            } => Self::Thermal {
                outer: *outer,
                inner: *inner,
                spokes: *spokes,
                spoke_angle: *spoke_angle,
                gap: *gap,
                rotation: turn(*rotation),
            },
            Self::DPack {
                width,
                height,
                gap_x,
                gap_y,
                columns,
                rows,
                corner,
                rotation,
            } => Self::DPack {
                width: *width,
                height: *height,
                gap_x: *gap_x,
                gap_y: *gap_y,
                columns: *columns,
                rows: *rows,
                corner: *corner,
                rotation: turn(*rotation),
            },
            Self::HomePlate {
                width,
                height,
                cut,
                corner_radius,
                rotation,
                variant,
            } => Self::HomePlate {
                width: *width,
                height: *height,
                cut: *cut,
                corner_radius: *corner_radius,
                rotation: turn(*rotation),
                variant: *variant,
            },
        }
    }
}

impl MacroShape {
    /// The same shape turned by `quarter` right angles, counter-clockwise.
    #[must_use]
    pub fn rotated(&self, quarter: i32) -> Self {
        let turn = |rotation: Deg| turn_angle(rotation, quarter);
        match self {
            Self::Circle { centre, diameter } => Self::Circle {
                centre: turn_point(*centre, quarter),
                diameter: *diameter,
            },
            Self::Rectangle {
                centre,
                width,
                height,
                rotation,
            } => Self::Rectangle {
                centre: turn_point(*centre, quarter),
                width: *width,
                height: *height,
                rotation: turn(*rotation),
            },
            Self::Polygon { points } => Self::Polygon {
                points: points
                    .iter()
                    .map(|point| turn_point(*point, quarter))
                    .collect(),
            },
        }
    }
}

/// Adds `quarter` right angles to an angle and normalises it into `[0, 360)`.
fn turn_angle(rotation: Deg, quarter: i32) -> Deg {
    Deg::new(rotation.get() + f64::from(quarter.rem_euclid(4)) * 90.0).normalized()
}

/// Turns a point around the origin by `quarter` right angles.
fn turn_point(point: Point, quarter: i32) -> Point {
    let (x, y) = (point.x.get(), point.y.get());
    let (x, y) = match quarter.rem_euclid(4) {
        1 => (-y, x),
        2 => (-x, -y),
        3 => (y, -x),
        _ => (x, y),
    };
    Point::new(Nm::new(x), Nm::new(y))
}

#[cfg(test)]
mod rotation_tests {
    use super::*;
    use crate::board::{CornerStyle, Mirror};

    fn rectangle(rotation: f64) -> ApertureShape {
        ApertureShape::Rectangle {
            width: Nm::new(6_000_000),
            height: Nm::new(4_000_000),
            rotation: Deg::new(rotation),
            corner: CornerStyle::Square,
            mirror: Mirror::None,
            corner_size: Nm::ZERO,
        }
    }

    #[test]
    fn a_quarter_turn_turns_a_rectangle_aperture() {
        let turned = rectangle(0.0).rotated(1);
        let ApertureShape::Rectangle {
            width,
            height,
            rotation,
            ..
        } = turned
        else {
            panic!("the shape changed");
        };
        assert_eq!(width, Nm::new(6_000_000));
        assert_eq!(height, Nm::new(4_000_000));
        assert!((rotation.get() - 90.0).abs() < 1e-9);
    }

    #[test]
    fn four_quarters_leave_the_shape_alone() {
        let ApertureShape::Rectangle { rotation, .. } = rectangle(10.0).rotated(4) else {
            panic!("the shape changed");
        };
        assert!((rotation.get() - 10.0).abs() < 1e-9);
    }

    #[test]
    fn an_outline_turns_around_the_flash_origin() {
        let shape = ApertureShape::Outline {
            points: vec![Point::new(Nm::new(1_000_000), Nm::ZERO)],
        };
        let ApertureShape::Outline { points } = shape.rotated(1) else {
            panic!("the shape changed");
        };
        assert_eq!(points[0], Point::new(Nm::ZERO, Nm::new(1_000_000)));
    }
}
