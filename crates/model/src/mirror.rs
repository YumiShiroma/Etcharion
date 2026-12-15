//! Reflecting a pad's aperture across an axis.
//!
//! An edit mirror moves a flash's point but draws the pad from its aperture, so
//! the aperture has to reflect too. `Mirror::X` reflects x (x → −x) and
//! `Mirror::Y` reflects y (y → −y), matching the edit mirror's `horizontal`
//! flag: `false` is `Mirror::X`, `true` is `Mirror::Y`.

use crate::board::{ApertureShape, MacroShape, Mirror};
use crate::geometry::Point;
use crate::units::Deg;

impl ApertureShape {
    /// The same shape reflected across the axis `axis` stands for.
    ///
    /// `Mirror::X` reflects x (x → −x) and `Mirror::Y` reflects y (y → −y),
    /// matching the edit mirror's `horizontal == false` and `horizontal == true`.
    /// An angle is normalised so mirroring twice returns the original shape.
    #[must_use]
    pub fn mirrored(&self, axis: Mirror) -> Self {
        if axis == Mirror::None {
            return self.clone();
        }
        match self {
            Self::Circle { .. } | Self::Unsupported => self.clone(),
            Self::Rectangle {
                width,
                height,
                rotation,
                corner,
                mirror,
                corner_size,
            } => {
                let (mirror, rotation) = mirror_rectangle(axis, *rotation, *mirror);
                Self::Rectangle {
                    width: *width,
                    height: *height,
                    rotation,
                    corner: *corner,
                    mirror,
                    corner_size: *corner_size,
                }
            }
            Self::RoundedRectangle {
                width,
                height,
                radius,
                rotation,
            } => Self::RoundedRectangle {
                width: *width,
                height: *height,
                radius: *radius,
                rotation: reflected_rotation(axis, *rotation),
            },
            Self::Obround {
                width,
                height,
                rotation,
            } => Self::Obround {
                width: *width,
                height: *height,
                rotation: reflected_rotation(axis, *rotation),
            },
            Self::Polygon {
                diameter,
                vertices,
                rotation,
            } => Self::Polygon {
                diameter: *diameter,
                vertices: *vertices,
                rotation: reflected_rotation(axis, *rotation),
            },
            Self::Outline { points } => Self::Outline {
                points: mirror_points(points, axis),
            },
            Self::Macro { shapes } => Self::Macro {
                shapes: shapes.iter().map(|shape| shape.mirrored(axis)).collect(),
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
                rotation: reflected_rotation(axis, *rotation),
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
                rotation: reflected_rotation(axis, *rotation),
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
                rotation: reflected_rotation(axis, *rotation),
            },
            Self::HomePlate { .. } => mirror_home_plate(self, axis),
        }
    }
}

impl MacroShape {
    /// The same shape reflected across the axis `axis` stands for.
    #[must_use]
    pub fn mirrored(&self, axis: Mirror) -> Self {
        if axis == Mirror::None {
            return self.clone();
        }
        match self {
            Self::Circle { centre, diameter } => Self::Circle {
                centre: mirror_point(*centre, axis),
                diameter: *diameter,
            },
            Self::Rectangle {
                centre,
                width,
                height,
                rotation,
            } => Self::Rectangle {
                centre: mirror_point(*centre, axis),
                width: *width,
                height: *height,
                rotation: reflected_rotation(axis, *rotation),
            },
            Self::Polygon { points } => Self::Polygon {
                points: mirror_points(points, axis),
            },
        }
    }
}

/// Rebuilds a home plate with the angle its reflected right edge takes.
fn mirror_home_plate(shape: &ApertureShape, axis: Mirror) -> ApertureShape {
    let ApertureShape::HomePlate {
        width,
        height,
        cut,
        corner_radius,
        rotation,
        variant,
    } = shape
    else {
        return shape.clone();
    };
    ApertureShape::HomePlate {
        width: *width,
        height: *height,
        cut: *cut,
        corner_radius: *corner_radius,
        rotation: reflected_rotation(axis, *rotation),
        variant: *variant,
    }
}

/// Composes a rectangle's stored field mirror and rotation with an axis mirror.
///
/// The rectangle ring is `R(θ)·M_field·B`; reflecting it gives
/// `R(−θ+δ)·M'·B`, where `M'` is the combined field mirror and `δ` is the extra
/// half turn when `Mirror::X` meets field `Y` or `Mirror::Y` meets field `X`.
fn mirror_rectangle(axis: Mirror, rotation: Deg, mirror: Mirror) -> (Mirror, Deg) {
    let (mirror, extra) = match (axis, mirror) {
        (Mirror::X, Mirror::None) => (Mirror::X, 0.0),
        (Mirror::X, Mirror::X) => (Mirror::None, 0.0),
        (Mirror::X, Mirror::Y) => (Mirror::None, 180.0),
        (Mirror::Y, Mirror::None) => (Mirror::Y, 0.0),
        (Mirror::Y, Mirror::Y) => (Mirror::None, 0.0),
        (Mirror::Y, Mirror::X) => (Mirror::None, 180.0),
        (Mirror::None, _) => (mirror, 0.0),
    };
    (mirror, Deg::new(extra - rotation.get()).normalized())
}

/// The rotation of a horizontal-axis-symmetric ring after a reflection.
///
/// The canonical ring is symmetric across the horizontal axis, so reflecting
/// x (Mirror::X) gives `180° − θ` and reflecting y (Mirror::Y) gives `−θ`.
fn reflected_rotation(axis: Mirror, rotation: Deg) -> Deg {
    let degrees = match axis {
        Mirror::X => 180.0 - rotation.get(),
        Mirror::Y => -rotation.get(),
        Mirror::None => rotation.get(),
    };
    Deg::new(degrees).normalized()
}

/// Reflects every point of a ring across an axis.
fn mirror_points(points: &[Point], axis: Mirror) -> Vec<Point> {
    points
        .iter()
        .map(|point| mirror_point(*point, axis))
        .collect()
}

/// Reflects a point across an axis: x → −x for Mirror::X, y → −y for Mirror::Y.
fn mirror_point(point: Point, axis: Mirror) -> Point {
    match axis {
        Mirror::X => Point::new(-point.x, point.y),
        Mirror::Y => Point::new(point.x, -point.y),
        Mirror::None => point,
    }
}
