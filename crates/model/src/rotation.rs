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
        self.rotated_by(f64::from(quarter.rem_euclid(4)) * 90.0)
    }

    /// The same shape turned by an arbitrary angle in degrees, counter-clockwise.
    ///
    /// Shapes with a rotation field add to it and normalise into `[0, 360)`;
    /// outlines and macro polygons turn their points around the flash origin.
    /// A non-finite angle leaves the shape untouched.
    #[must_use]
    pub fn rotated_by(&self, degrees: f64) -> Self {
        if !degrees.is_finite() {
            return self.clone();
        }
        let quarter = whole_quarters(degrees);
        let turn = |rotation: Deg| match quarter {
            Some(quarter) => turn_angle(rotation, quarter),
            None => Deg::new(rotation.get() + degrees).normalized(),
        };
        let rotate_point = |point: Point| match quarter {
            Some(quarter) => turn_point(point, quarter),
            None => turn_point_degrees(point, degrees),
        };
        let mut turned = self.clone();
        match &mut turned {
            Self::Circle { .. } | Self::Unsupported => {}
            Self::Rectangle { rotation, .. }
            | Self::RoundedRectangle { rotation, .. }
            | Self::Obround { rotation, .. }
            | Self::Polygon { rotation, .. }
            | Self::Donut { rotation, .. }
            | Self::Thermal { rotation, .. }
            | Self::DPack { rotation, .. }
            | Self::HomePlate { rotation, .. } => *rotation = turn(*rotation),
            Self::Outline { points } => {
                *points = points.iter().map(|point| rotate_point(*point)).collect();
            }
            Self::Macro { shapes } => {
                *shapes = shapes
                    .iter()
                    .map(|shape| shape.rotated_by(degrees))
                    .collect();
            }
        }
        turned
    }
}

impl MacroShape {
    /// The same shape turned by `quarter` right angles, counter-clockwise.
    #[must_use]
    pub fn rotated(&self, quarter: i32) -> Self {
        self.rotated_by(f64::from(quarter.rem_euclid(4)) * 90.0)
    }

    /// The same shape turned by an arbitrary angle in degrees around the flash
    /// origin.
    #[must_use]
    pub fn rotated_by(&self, degrees: f64) -> Self {
        if !degrees.is_finite() {
            return self.clone();
        }
        let quarter = whole_quarters(degrees);
        let turn = |rotation: Deg| match quarter {
            Some(quarter) => turn_angle(rotation, quarter),
            None => Deg::new(rotation.get() + degrees).normalized(),
        };
        let rotate_point = |point: Point| match quarter {
            Some(quarter) => turn_point(point, quarter),
            None => turn_point_degrees(point, degrees),
        };
        match self {
            Self::Circle { centre, diameter } => Self::Circle {
                centre: rotate_point(*centre),
                diameter: *diameter,
            },
            Self::Rectangle {
                centre,
                width,
                height,
                rotation,
            } => Self::Rectangle {
                centre: rotate_point(*centre),
                width: *width,
                height: *height,
                rotation: turn(*rotation),
            },
            Self::Polygon { points } => Self::Polygon {
                points: points.iter().map(|point| rotate_point(*point)).collect(),
            },
        }
    }
}

/// The whole quarter turns an angle names, when it is a multiple of 90°.
fn whole_quarters(degrees: f64) -> Option<i32> {
    let turns = (degrees / 90.0).round();
    (turns.is_finite() && (degrees - turns * 90.0).abs() <= 1e-9).then_some(turns as i32)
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

/// Turns a point around the origin by any angle in degrees, rounding to nm.
fn turn_point_degrees(point: Point, degrees: f64) -> Point {
    let angle = degrees.to_radians();
    let (sin, cos) = angle.sin_cos();
    let x = point.x.get() as f64;
    let y = point.y.get() as f64;
    Point::new(
        Nm::new((x * cos - y * sin).round() as i64),
        Nm::new((x * sin + y * cos).round() as i64),
    )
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
    #[test]
    fn an_arbitrary_angle_turns_a_rectangle_by_its_degrees() {
        let turned = rectangle(10.0).rotated_by(35.0);
        assert!((rotation_of(&turned) - 45.0).abs() < 1e-9);
        let backwards = rectangle(10.0).rotated_by(-30.0);
        assert!((rotation_of(&backwards) - 340.0).abs() < 1e-9);
    }

    #[test]
    fn an_outline_turns_by_any_angle_around_the_origin() {
        let shape = ApertureShape::Outline {
            points: vec![Point::new(Nm::new(1_000_000), Nm::ZERO)],
        };
        let ApertureShape::Outline { points } = shape.rotated_by(30.0) else {
            panic!("the shape changed");
        };
        assert_eq!(points[0].x.get(), 866_025);
        assert_eq!(points[0].y.get(), 500_000);
        let ApertureShape::Outline { points } = shape.rotated_by(90.0) else {
            panic!("the shape changed");
        };
        assert_eq!(points[0], Point::new(Nm::ZERO, Nm::new(1_000_000)));
    }

    #[test]
    fn a_macro_turns_its_centres_rotations_and_polygons() {
        let macro_shape = ApertureShape::Macro {
            shapes: vec![
                MacroShape::Circle {
                    centre: Point::new(Nm::new(1_000_000), Nm::ZERO),
                    diameter: Nm::new(1_000_000),
                },
                MacroShape::Rectangle {
                    centre: Point::new(Nm::new(1_000_000), Nm::ZERO),
                    width: Nm::new(2_000_000),
                    height: Nm::new(1_000_000),
                    rotation: Deg::new(10.0),
                },
                MacroShape::Polygon {
                    points: vec![Point::new(Nm::new(1_000_000), Nm::ZERO)],
                },
            ],
        };
        let ApertureShape::Macro { shapes } = macro_shape.rotated_by(30.0) else {
            panic!("the macro changed family");
        };
        let MacroShape::Circle { centre, .. } = &shapes[0] else {
            panic!("the first shape changed family");
        };
        assert_eq!(centre.x.get(), 866_025);
        assert_eq!(centre.y.get(), 500_000);
        let MacroShape::Rectangle {
            centre, rotation, ..
        } = &shapes[1]
        else {
            panic!("the second shape changed family");
        };
        assert_eq!(centre.x.get(), 866_025);
        assert_eq!(centre.y.get(), 500_000);
        assert!((rotation.get() - 40.0).abs() < 1e-9);
        let MacroShape::Polygon { points } = &shapes[2] else {
            panic!("the third shape changed family");
        };
        assert_eq!(points[0].x.get(), 866_025);
        assert_eq!(points[0].y.get(), 500_000);
    }

    #[test]
    fn rotated_by_a_right_angle_matches_the_quarter_turn() {
        for shape in [
            rectangle(10.0),
            ApertureShape::Outline {
                points: vec![Point::new(Nm::new(1_000_000), Nm::new(2_000_000))],
            },
            ApertureShape::Macro {
                shapes: vec![MacroShape::Rectangle {
                    centre: Point::new(Nm::new(1_000_000), Nm::new(2_000_000)),
                    width: Nm::new(2_000_000),
                    height: Nm::new(1_000_000),
                    rotation: Deg::new(10.0),
                }],
            },
        ] {
            assert_eq!(shape.rotated(1), shape.rotated_by(90.0));
        }
        assert_eq!(rectangle(0.0), rectangle(0.0).rotated_by(f64::NAN));
    }
}
