//! Turning and mirroring a pad's aperture with the board it sits on.
//!
//! A panel or edit rotates or mirrors a board by moving its points. A flash is
//! drawn from its aperture rather than from a point list, so the aperture has
//! to turn or reflect too: a rectangular pad whose opening stays axis-aligned
//! no longer covers its own copper, and the mask looks shifted or doubled.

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
    use crate::board::{CornerStyle, HomePlateVariant, MacroShape, Mirror};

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

    fn chamfered(rotation: f64) -> ApertureShape {
        ApertureShape::Rectangle {
            width: Nm::new(6_000_000),
            height: Nm::new(4_000_000),
            rotation: Deg::new(rotation),
            corner: CornerStyle::Chamfer,
            mirror: Mirror::None,
            corner_size: Nm::new(1_000_000),
        }
    }

    fn outline_points(shape: &ApertureShape) -> Vec<(i64, i64)> {
        shape
            .outline()
            .expect("the shape has a ring")
            .into_iter()
            .flatten()
            .map(|point| (point.x.get(), point.y.get()))
            .collect()
    }

    fn sorted(mut points: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
        points.sort_unstable();
        points
    }

    fn ring_set(shape: &ApertureShape) -> Vec<(i64, i64)> {
        sorted(outline_points(shape))
    }

    fn reflected_set(shape: &ApertureShape, axis: Mirror) -> Vec<(i64, i64)> {
        sorted(
            outline_points(shape)
                .into_iter()
                .map(|(x, y)| match axis {
                    Mirror::X => (-x, y),
                    Mirror::Y => (x, -y),
                    Mirror::None => (x, y),
                })
                .collect(),
        )
    }

    fn rotation_of(shape: &ApertureShape) -> f64 {
        match shape {
            ApertureShape::Rectangle { rotation, .. }
            | ApertureShape::RoundedRectangle { rotation, .. }
            | ApertureShape::Obround { rotation, .. }
            | ApertureShape::Polygon { rotation, .. }
            | ApertureShape::Donut { rotation, .. }
            | ApertureShape::Thermal { rotation, .. }
            | ApertureShape::DPack { rotation, .. }
            | ApertureShape::HomePlate { rotation, .. } => rotation.get(),
            _ => panic!("the shape has no rotation"),
        }
    }

    #[test]
    fn a_mirrored_chamfered_rectangle_matches_the_reflected_outline() {
        for rotation in [0.0, 30.0] {
            let shape = chamfered(rotation);
            for axis in [Mirror::X, Mirror::Y] {
                let mirrored = shape.mirrored(axis);
                assert_eq!(
                    ring_set(&mirrored),
                    reflected_set(&shape, axis),
                    "rotation {rotation}, axis {axis:?}"
                );
                assert_eq!(
                    mirrored.mirrored(axis),
                    shape,
                    "a double mirror must return the original rectangle"
                );
            }
            let both = shape.mirrored(Mirror::X).mirrored(Mirror::Y);
            let expected = sorted(
                outline_points(&shape)
                    .into_iter()
                    .map(|(x, y)| (-x, -y))
                    .collect(),
            );
            assert_eq!(ring_set(&both), expected, "x then y is a half turn");

            let mut field = chamfered(rotation);
            if let ApertureShape::Rectangle { mirror, .. } = &mut field {
                *mirror = Mirror::Y;
            }
            for axis in [Mirror::X, Mirror::Y] {
                assert_eq!(
                    ring_set(&field.mirrored(axis)),
                    reflected_set(&field, axis),
                    "field Y, rotation {rotation}, axis {axis:?}"
                );
            }
        }
    }

    #[test]
    fn a_home_plate_cut_flips_to_the_mirrored_side() {
        let plate = ApertureShape::HomePlate {
            width: Nm::new(4_000_000),
            height: Nm::new(2_000_000),
            cut: Nm::new(1_000_000),
            corner_radius: Nm::ZERO,
            rotation: Deg::ZERO,
            variant: HomePlateVariant::Plain,
        };
        let original = plate.outline().expect("plate ring").remove(0);
        assert!(original.contains(&Point::new(Nm::new(2_000_000), Nm::ZERO)));
        let flipped = plate.mirrored(Mirror::X);
        assert_eq!(flipped.mirrored(Mirror::X), plate);
        let ring = flipped.outline().expect("mirrored plate ring").remove(0);
        assert!(ring.contains(&Point::new(Nm::new(-2_000_000), Nm::ZERO)));
        assert!(!ring.contains(&Point::new(Nm::new(2_000_000), Nm::ZERO)));
    }

    #[test]
    fn a_polygon_triangle_mirrors_to_the_other_side() {
        let triangle = ApertureShape::Polygon {
            diameter: Nm::new(4_000_000),
            vertices: 3,
            rotation: Deg::ZERO,
        };
        let original = triangle.outline().expect("triangle ring").remove(0);
        assert!(original.contains(&Point::new(Nm::new(2_000_000), Nm::ZERO)));
        let mirrored = triangle.mirrored(Mirror::X);
        assert_eq!(mirrored.mirrored(Mirror::X), triangle);
        let ring = mirrored
            .outline()
            .expect("mirrored triangle ring")
            .remove(0);
        assert!(ring.contains(&Point::new(Nm::new(-2_000_000), Nm::ZERO)));
        assert!(!ring.contains(&Point::new(Nm::new(2_000_000), Nm::ZERO)));
        assert_eq!(triangle.mirrored(Mirror::Y), triangle);
    }

    #[test]
    fn an_outline_and_macro_negate_points_on_the_mirrored_axis() {
        let outline = ApertureShape::Outline {
            points: vec![
                Point::new(Nm::new(1_000_000), Nm::new(2_000_000)),
                Point::new(Nm::new(-3_000_000), Nm::new(-4_000_000)),
                Point::new(Nm::new(5_000_000), Nm::new(6_000_000)),
            ],
        };
        let ApertureShape::Outline { points: across_x } = outline.mirrored(Mirror::X) else {
            panic!("the outline changed family");
        };
        assert_eq!(
            across_x,
            vec![
                Point::new(Nm::new(-1_000_000), Nm::new(2_000_000)),
                Point::new(Nm::new(3_000_000), Nm::new(-4_000_000)),
                Point::new(Nm::new(-5_000_000), Nm::new(6_000_000)),
            ]
        );
        let ApertureShape::Outline { points: across_y } = outline.mirrored(Mirror::Y) else {
            panic!("the outline changed family");
        };
        assert_eq!(
            across_y,
            vec![
                Point::new(Nm::new(1_000_000), Nm::new(-2_000_000)),
                Point::new(Nm::new(-3_000_000), Nm::new(4_000_000)),
                Point::new(Nm::new(5_000_000), Nm::new(-6_000_000)),
            ]
        );
        assert_eq!(outline.mirrored(Mirror::X).mirrored(Mirror::X), outline);

        let macro_shape = ApertureShape::Macro {
            shapes: vec![
                MacroShape::Circle {
                    centre: Point::new(Nm::new(1_000_000), Nm::new(2_000_000)),
                    diameter: Nm::new(1_000_000),
                },
                MacroShape::Rectangle {
                    centre: Point::new(Nm::new(3_000_000), Nm::new(-4_000_000)),
                    width: Nm::new(2_000_000),
                    height: Nm::new(1_000_000),
                    rotation: Deg::new(30.0),
                },
                MacroShape::Polygon {
                    points: vec![
                        Point::new(Nm::new(1_000_000), Nm::new(2_000_000)),
                        Point::new(Nm::new(-3_000_000), Nm::new(4_000_000)),
                        Point::new(Nm::new(5_000_000), Nm::new(-6_000_000)),
                    ],
                },
            ],
        };
        let ApertureShape::Macro { shapes: across_x } = macro_shape.mirrored(Mirror::X) else {
            panic!("the macro changed family");
        };
        assert_eq!(
            across_x[0],
            MacroShape::Circle {
                centre: Point::new(Nm::new(-1_000_000), Nm::new(2_000_000)),
                diameter: Nm::new(1_000_000),
            }
        );
        assert_eq!(
            across_x[1],
            MacroShape::Rectangle {
                centre: Point::new(Nm::new(-3_000_000), Nm::new(-4_000_000)),
                width: Nm::new(2_000_000),
                height: Nm::new(1_000_000),
                rotation: Deg::new(150.0),
            }
        );
        assert_eq!(
            across_x[2],
            MacroShape::Polygon {
                points: vec![
                    Point::new(Nm::new(-1_000_000), Nm::new(2_000_000)),
                    Point::new(Nm::new(3_000_000), Nm::new(4_000_000)),
                    Point::new(Nm::new(-5_000_000), Nm::new(-6_000_000)),
                ],
            }
        );
        let ApertureShape::Macro { shapes: across_y } = macro_shape.mirrored(Mirror::Y) else {
            panic!("the macro changed family");
        };
        assert_eq!(
            across_y[0],
            MacroShape::Circle {
                centre: Point::new(Nm::new(1_000_000), Nm::new(-2_000_000)),
                diameter: Nm::new(1_000_000),
            }
        );
        assert_eq!(
            across_y[1],
            MacroShape::Rectangle {
                centre: Point::new(Nm::new(3_000_000), Nm::new(4_000_000)),
                width: Nm::new(2_000_000),
                height: Nm::new(1_000_000),
                rotation: Deg::new(330.0),
            }
        );
        assert_eq!(
            across_y[2],
            MacroShape::Polygon {
                points: vec![
                    Point::new(Nm::new(1_000_000), Nm::new(-2_000_000)),
                    Point::new(Nm::new(-3_000_000), Nm::new(-4_000_000)),
                    Point::new(Nm::new(5_000_000), Nm::new(6_000_000)),
                ],
            }
        );
        assert_eq!(
            macro_shape.mirrored(Mirror::X).mirrored(Mirror::X),
            macro_shape
        );
    }

    #[test]
    fn every_rotation_shape_follows_the_canonical_mirror_rule() {
        for angle in [0.0, 30.0] {
            let rotation = Deg::new(angle);
            let shapes = [
                ApertureShape::RoundedRectangle {
                    width: Nm::new(6_000_000),
                    height: Nm::new(4_000_000),
                    radius: Nm::new(500_000),
                    rotation,
                },
                ApertureShape::Obround {
                    width: Nm::new(6_000_000),
                    height: Nm::new(4_000_000),
                    rotation,
                },
                ApertureShape::Polygon {
                    diameter: Nm::new(6_000_000),
                    vertices: 5,
                    rotation,
                },
                ApertureShape::Donut {
                    width: Nm::new(6_000_000),
                    height: Nm::new(4_000_000),
                    thickness: Nm::new(500_000),
                    rotation,
                },
                ApertureShape::Thermal {
                    outer: Nm::new(6_000_000),
                    inner: Nm::new(4_000_000),
                    spokes: 4,
                    spoke_angle: Deg::new(30.0),
                    gap: Nm::new(200_000),
                    rotation,
                },
                ApertureShape::DPack {
                    width: Nm::new(1_000_000),
                    height: Nm::new(2_000_000),
                    gap_x: Nm::new(200_000),
                    gap_y: Nm::new(200_000),
                    columns: 2,
                    rows: 3,
                    corner: Nm::new(100_000),
                    rotation,
                },
                ApertureShape::HomePlate {
                    width: Nm::new(4_000_000),
                    height: Nm::new(2_000_000),
                    cut: Nm::new(500_000),
                    corner_radius: Nm::ZERO,
                    rotation,
                    variant: HomePlateVariant::Plain,
                },
            ];
            let expected_x = (180.0 - angle).rem_euclid(360.0);
            let expected_y = (-angle).rem_euclid(360.0);
            for shape in shapes {
                let across_x = shape.mirrored(Mirror::X);
                assert!(
                    (rotation_of(&across_x) - expected_x).abs() < 1e-9,
                    "{shape:?} mirrored x gave {}",
                    rotation_of(&across_x)
                );
                assert_eq!(across_x.mirrored(Mirror::X), shape);
                let across_y = shape.mirrored(Mirror::Y);
                assert!(
                    (rotation_of(&across_y) - expected_y).abs() < 1e-9,
                    "{shape:?} mirrored y gave {}",
                    rotation_of(&across_y)
                );
                assert_eq!(across_y.mirrored(Mirror::Y), shape);
            }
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
