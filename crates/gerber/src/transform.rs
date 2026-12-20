//! The `LM`, `LR` and `LS` transforms, and `SR` repetition.
//!
//! A Gerber file can move, turn, mirror and scale what follows: `%LR90*%` turns
//! the data ninety degrees, `%LMX*%` mirrors it, `%LS0.5*%` halves it, and
//! `%SRX2Y3I50J0*%` repeats the block that follows. They are rare — a modern
//! export bakes the transform into the coordinates — but a panelizer emits
//! `SR`, and a file that carries one is unreadable without it.

use etcharion_model::{ApertureShape, Deg, Layer, MacroShape, Mirror, Nm, ObjectKind, Point};

/// Mirror, turn and scale applied to every following object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Transform {
    /// Mirror about the Y axis, so x changes sign.
    pub mirror_x: bool,
    /// Mirror about the X axis, so y changes sign.
    pub mirror_y: bool,
    /// Counter-clockwise turn in degrees, about the origin.
    pub rotation: f64,
    /// Uniform scale along X.
    pub scale: f64,
    /// Scale along Y, which only an image-level `%SF*%` makes differ from X.
    pub scale_y: f64,
    /// Swap the axes, which `%AS*%` asks for.
    pub swap_axes: bool,
    /// Image offset, applied last.
    pub offset_x: i64,
    pub offset_y: i64,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            mirror_x: false,
            mirror_y: false,
            rotation: 0.0,
            scale: 1.0,
            scale_y: 1.0,
            swap_axes: false,
            offset_x: 0,
            offset_y: 0,
        }
    }
}

impl Transform {
    /// True when the transform leaves everything where it is.
    pub(crate) fn is_identity(&self) -> bool {
        !self.mirror_x
            && !self.mirror_y
            && self.rotation == 0.0
            && self.scale == 1.0
            && self.scale_y == 1.0
            && !self.swap_axes
            && self.offset_x == 0
            && self.offset_y == 0
    }

    /// A number that names this transform, for caching rebuilt apertures.
    pub(crate) fn key(&self) -> u64 {
        let mut key = u64::from(self.mirror_x) | (u64::from(self.mirror_y) << 1);
        key ^= self.rotation.to_bits().rotate_left(2);
        key ^= self.scale.to_bits().rotate_left(5);
        key ^= self.scale_y.to_bits().rotate_left(9);
        key ^= u64::from(self.swap_axes) << 13;
        key ^= (self.offset_x as u64).rotate_left(17) ^ (self.offset_y as u64).rotate_left(23);
        key
    }

    /// The same point under the transform.
    pub(crate) fn point(&self, point: Point) -> Point {
        // Mirror before rotation: a reflection reverses the sense of a turn.
        // Scale commutes with both, and the image offset comes last.
        let (mut x, mut y) = if self.swap_axes {
            (point.y.get() as f64, point.x.get() as f64)
        } else {
            (point.x.get() as f64, point.y.get() as f64)
        };
        if self.mirror_x {
            x = -x;
        }
        if self.mirror_y {
            y = -y;
        }
        if self.rotation != 0.0 {
            let (sin, cos) = self.rotation.to_radians().sin_cos();
            let (tx, ty) = (x * cos - y * sin, x * sin + y * cos);
            x = tx;
            y = ty;
        }
        x *= self.scale;
        y *= self.scale_y;
        Point::new(
            Nm::new((x.round() as i64).saturating_add(self.offset_x)),
            Nm::new((y.round() as i64).saturating_add(self.offset_y)),
        )
    }

    /// A local vector under the transform, without the image offset.
    ///
    /// A block aperture's points are relative to the flash that places them;
    /// the flash point already carries the offset, so applying it again would
    /// move the block by twice the image offset.
    pub(crate) fn vector(&self, point: Point) -> Point {
        let mut transform = *self;
        transform.offset_x = 0;
        transform.offset_y = 0;
        transform.point(point)
    }

    /// The rotation of a shape after this transform's mirror and turn.
    fn turned(&self, rotation: Deg) -> Deg {
        let mut angle = rotation.get();
        if self.mirror_x ^ self.mirror_y {
            angle = -angle;
        }
        if self.mirror_x && self.mirror_y {
            angle += 180.0;
        }
        Deg::new(angle + self.rotation)
    }

    /// The same macro primitive under the transform.
    fn macro_shape(&self, shape: &MacroShape) -> MacroShape {
        let scale = |value: Nm| Nm::new((value.get() as f64 * self.scale).round() as i64);
        match shape {
            MacroShape::Circle { centre, diameter } => MacroShape::Circle {
                centre: self.vector(*centre),
                diameter: scale(*diameter),
            },
            MacroShape::Rectangle {
                centre,
                width,
                height,
                rotation,
            } => MacroShape::Rectangle {
                centre: self.vector(*centre),
                width: scale(*width),
                height: scale(*height),
                rotation: self.turned(*rotation),
            },
            MacroShape::Polygon { points } => MacroShape::Polygon {
                points: points.iter().map(|point| self.vector(*point)).collect(),
            },
        }
    }

    /// The same aperture under the transform, when the shape can carry it.
    ///
    /// A rectangle or an obround keeps a rotation and two sizes, so turning and
    /// scaling it is exact. A macro is a list of primitives of its own and is
    /// left alone: `None` says so.
    pub(crate) fn shape(&self, shape: &ApertureShape) -> Option<ApertureShape> {
        // A pad scales with one factor; two of them is a shear in disguise and
        // the model has no shape for it.
        if (self.scale - self.scale_y).abs() > f64::EPSILON {
            return None;
        }
        let scale = |value: Nm| Nm::new((value.get() as f64 * self.scale).round() as i64);
        let turned = |rotation: Deg| self.turned(rotation);
        Some(match shape {
            ApertureShape::Circle { diameter } => ApertureShape::Circle {
                diameter: scale(*diameter),
            },
            ApertureShape::Rectangle {
                width,
                height,
                rotation,
                corner,
                mirror,
                corner_size,
            } => {
                let mirror_x = self.mirror_x ^ matches!(mirror, Mirror::X);
                let mirror_y = self.mirror_y ^ matches!(mirror, Mirror::Y);
                let (combined, half_turn) = match (mirror_x, mirror_y) {
                    (false, false) => (Mirror::None, 0.0),
                    (true, false) => (Mirror::X, 0.0),
                    (false, true) => (Mirror::Y, 0.0),
                    (true, true) => (Mirror::None, 180.0),
                };
                ApertureShape::Rectangle {
                    width: scale(*width),
                    height: scale(*height),
                    rotation: Deg::new(turned(*rotation).get() + half_turn),
                    corner: *corner,
                    mirror: combined,
                    corner_size: scale(*corner_size),
                }
            }
            ApertureShape::RoundedRectangle {
                width,
                height,
                radius,
                rotation,
            } => ApertureShape::RoundedRectangle {
                width: scale(*width),
                height: scale(*height),
                radius: scale(*radius),
                rotation: turned(*rotation),
            },
            ApertureShape::Obround {
                width,
                height,
                rotation,
            } => ApertureShape::Obround {
                width: scale(*width),
                height: scale(*height),
                rotation: turned(*rotation),
            },
            ApertureShape::Polygon {
                diameter,
                vertices,
                rotation,
            } => ApertureShape::Polygon {
                diameter: scale(*diameter),
                vertices: *vertices,
                rotation: turned(*rotation),
            },
            ApertureShape::Donut {
                width,
                height,
                thickness,
                rotation,
            } => ApertureShape::Donut {
                width: scale(*width),
                height: scale(*height),
                thickness: scale(*thickness),
                rotation: turned(*rotation),
            },
            ApertureShape::Outline { points } => ApertureShape::Outline {
                points: points.iter().map(|point| self.vector(*point)).collect(),
            },
            // A macro is a list of primitives, and each one carries a centre, a
            // size and a rotation, so the list transforms primitive by
            // primitive. Altium's rounded pads arrive this way.
            ApertureShape::Macro { shapes } => ApertureShape::Macro {
                shapes: shapes.iter().map(|shape| self.macro_shape(shape)).collect(),
            },
            // Shapes the model already does not draw.
            ApertureShape::Thermal { .. }
            | ApertureShape::DPack { .. }
            | ApertureShape::HomePlate { .. }
            | ApertureShape::Unsupported => return None,
        })
    }
}

/// One step of a step-and-repeat block.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Repeat {
    /// Where the block starts in the object list.
    pub from: usize,
    /// Copies along X and Y, the original included.
    pub across: u32,
    pub down: u32,
    /// Spacing between copies.
    pub step_x: Nm,
    pub step_y: Nm,
}

impl Repeat {
    /// Copies every object of the block at each offset but the first.
    pub(crate) fn apply(&self, layer: &mut Layer) -> usize {
        let mut made = 0;
        let Some(block) = copy_of(layer, self.from) else {
            return 0;
        };
        for column in 0..self.across {
            for row in 0..self.down {
                if column == 0 && row == 0 {
                    continue;
                }
                let shift = (
                    self.step_x.get().saturating_mul(i64::from(column)),
                    self.step_y.get().saturating_mul(i64::from(row)),
                );
                for item in &block {
                    item.add_to(layer, shift);
                    made += 1;
                }
            }
        }
        made
    }
}

/// An object copied out of the layer, so it can be added again elsewhere.
struct Copy {
    kind: ObjectKind,
    aperture: u32,
    width: Nm,
    points: Vec<Point>,
    holes: Vec<Vec<Point>>,
    clear: bool,
    attributes: u32,
}

impl Copy {
    fn add_to(&self, layer: &mut Layer, shift: (i64, i64)) {
        let moved = |point: &Point| {
            Point::new(
                Nm::new(point.x.get().saturating_add(shift.0)),
                Nm::new(point.y.get().saturating_add(shift.1)),
            )
        };
        let points = self.points.iter().map(moved).collect::<Vec<_>>();
        let holes = self
            .holes
            .iter()
            .map(|ring| ring.iter().map(moved).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        layer.add_object_with_polarity(
            self.kind,
            self.aperture,
            self.width,
            &points,
            &holes.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            self.clear,
        );
        if let Some(object) = layer.objects.last_mut() {
            object.attributes = self.attributes;
        }
    }
}

fn copy_of(layer: &Layer, from: usize) -> Option<Vec<Copy>> {
    let objects = layer.objects.get(from..)?;
    Some(
        objects
            .iter()
            .map(|object| Copy {
                kind: object.kind,
                aperture: object.aperture,
                width: object.width,
                points: layer.object_points(object).to_vec(),
                holes: layer.object_holes(object).map(<[Point]>::to_vec).collect(),
                clear: object.clear,
                attributes: object.attributes,
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{LayerKind, LayerSide};

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn a_quarter_turn_moves_x_to_y() {
        let turn = Transform {
            rotation: 90.0,
            ..Transform::default()
        };
        assert_eq!(turn.point(point(1_000_000, 0)), point(0, 1_000_000));
    }

    #[test]
    fn a_mirror_sends_x_the_other_way() {
        let mirror = Transform {
            mirror_x: true,
            ..Transform::default()
        };
        assert_eq!(
            mirror.point(point(1_000_000, 500_000)),
            point(-1_000_000, 500_000)
        );
    }

    #[test]
    fn a_scale_grows_the_aperture_with_the_board() {
        let scale = Transform {
            scale: 2.0,
            scale_y: 2.0,
            ..Transform::default()
        };
        let shape = ApertureShape::Circle {
            diameter: Nm::new(500_000),
        };
        match scale.shape(&shape) {
            Some(ApertureShape::Circle { diameter }) => assert_eq!(diameter, Nm::new(1_000_000)),
            other => panic!("expected a circle, got {other:?}"),
        }
    }

    #[test]
    fn a_macro_pad_turns_with_the_board() {
        let turn = Transform {
            rotation: 90.0,
            ..Transform::default()
        };
        let shape = ApertureShape::Macro {
            shapes: vec![MacroShape::Rectangle {
                centre: point(1_000_000, 0),
                width: Nm::new(2_000_000),
                height: Nm::new(500_000),
                rotation: Deg::ZERO,
            }],
        };
        match turn.shape(&shape) {
            Some(ApertureShape::Macro { shapes }) => match &shapes[0] {
                MacroShape::Rectangle {
                    centre, rotation, ..
                } => {
                    assert_eq!(*centre, point(0, 1_000_000));
                    assert_eq!(rotation.get(), 90.0);
                }
                other => panic!("expected a rectangle, got {other:?}"),
            },
            other => panic!("expected a macro, got {other:?}"),
        }
    }

    #[test]
    fn a_repeat_adds_a_copy_for_each_offset_but_the_first() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.add_object_with_polarity(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[], false);
        let repeat = Repeat {
            from: 0,
            across: 2,
            down: 2,
            step_x: Nm::new(5_000_000),
            step_y: Nm::new(3_000_000),
        };
        assert_eq!(repeat.apply(&mut layer), 3);
        assert_eq!(layer.objects.len(), 4);
        let last = layer.object_points(&layer.objects[3]);
        assert_eq!(last, &[point(5_000_000, 3_000_000)]);
    }
}
