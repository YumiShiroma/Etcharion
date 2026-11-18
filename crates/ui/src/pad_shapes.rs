//! The pad under a pin, and the rectangle that pad covers.
//!
//! A frame is the union of the pads the pins sit on, so two questions are asked
//! here: which aperture a pin flashes, and what rectangle that aperture states.
//! The aperture is found through the pick index when the shell has one, and by a
//! walk over the copper flashes when the `parts --frames` command does not.
//!
//! An aperture that states its size answers with that size and rotation. A ring
//! of points — a Gerber outline macro, a regular polygon — answers with the
//! smallest rectangle that holds it: the axis-aligned box around a diamond is
//! not the diamond, and a pad turned 45° has to report its own side at 45° or a
//! pair of them unions into the upright square around the pair instead of the
//! band along it.

use etcharion_model::{ApertureShape, Board, LayerKind, LayerSide, ObjectKind, Point};
use etcharion_render::PickIndex;

/// The size a pad was drawn at and the rotation it carries.
///
/// Both numbers are needed: the rotation says where the pad points, and the
/// un-rotated size says how wide it is there. The long side is the width, so a
/// size always reads as `width × height` with the width the larger number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PadShape {
    /// Rotation, counter-clockwise degrees, in `(-90, 90]`.
    pub(crate) rotation: f64,
    /// Un-rotated full width, millimetres: the long side.
    pub(crate) width: f64,
    /// Un-rotated full height, millimetres.
    pub(crate) height: f64,
}

impl PadShape {
    /// Reads the rotation and the un-rotated size of an aperture.
    ///
    /// A rectangle, an obround and a home plate state the rotation outright. An
    /// outline and a regular polygon state it as a ring of points instead, and
    /// their smallest rectangle is the answer. A macro, a donut, a thermal and a
    /// D-pack keep the stored pad box: a macro that survives the parser's fold
    /// has several islands or a hole, which no single rectangle describes.
    pub(crate) fn of(shape: &ApertureShape) -> Option<Self> {
        match shape {
            ApertureShape::Rectangle {
                width,
                height,
                rotation,
                ..
            }
            | ApertureShape::RoundedRectangle {
                width,
                height,
                rotation,
                ..
            }
            | ApertureShape::Obround {
                width,
                height,
                rotation,
            }
            | ApertureShape::HomePlate {
                width,
                height,
                rotation,
                ..
            } => Some(Self {
                rotation: rotation.get(),
                width: width.to_mm(),
                height: height.to_mm(),
            }),
            ApertureShape::Outline { points } => {
                let ring = points
                    .iter()
                    .map(|point| (point.x.to_mm(), point.y.to_mm()))
                    .collect::<Vec<_>>();
                Self::of_ring(&ring)
            }
            ApertureShape::Polygon { .. } => {
                // The sampled ring is the polygon the model draws, so the
                // rectangle is measured on the same points and at any vertex
                // count rather than only the four-sided case.
                let rings = shape.outline()?;
                let ring = rings.first()?;
                let points = ring
                    .iter()
                    .map(|point| (point.x.to_mm(), point.y.to_mm()))
                    .collect::<Vec<_>>();
                Self::of_ring(&points)
            }
            _ => None,
        }
    }

    /// The pad as the smallest rectangle around its ring.
    fn of_ring(points: &[(f64, f64)]) -> Option<Self> {
        let rect = min_rect(points)?;
        Some(Self {
            rotation: rect.rotation,
            width: rect.width,
            height: rect.height,
        })
    }
}

/// The rectangle a ring of points covers.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect {
    /// Side along `rotation`, millimetres.
    width: f64,
    /// Side across `rotation`, millimetres.
    height: f64,
    /// Counter-clockwise degrees of the width side, in `(-90, 90]`.
    rotation: f64,
}

/// The smallest-area rectangle that holds every point of a ring.
///
/// The tightest rectangle always has one side collinear with an edge of the
/// convex hull, so the candidates are those edge directions and the answer is
/// the one with the least area. That is the rotating-calipers candidate set
/// without the calipers bookkeeping, which is the right trade for a pad's dozen
/// to hundred points.
fn min_rect(points: &[(f64, f64)]) -> Option<Rect> {
    let hull = hull(points);
    if hull.len() < 3 {
        return None;
    }
    let mut best: Option<(f64, Rect)> = None;
    for index in 0..hull.len() {
        let from = hull[index];
        let to = hull[(index + 1) % hull.len()];
        let (x, y) = (to.0 - from.0, to.1 - from.1);
        let length = x.hypot(y);
        if length <= 1e-9 {
            continue;
        }
        let (ux, uy) = (x / length, y / length);
        let (mut low_x, mut high_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut low_y, mut high_y) = (f64::INFINITY, f64::NEG_INFINITY);
        for point in &hull {
            let along = point.0 * ux + point.1 * uy;
            let across = point.1 * ux - point.0 * uy;
            low_x = low_x.min(along);
            high_x = high_x.max(along);
            low_y = low_y.min(across);
            high_y = high_y.max(across);
        }
        let rect = upright(high_x - low_x, high_y - low_y, uy.atan2(ux).to_degrees());
        let area = rect.width * rect.height;
        if best.is_none_or(|(best_area, _)| area < best_area - 1e-9) {
            best = Some((area, rect));
        }
    }
    best.map(|(_, rect)| rect)
}

/// The rectangle with its long side named `width`, its angle in `(-90, 90]`.
///
/// A side and its opposite are one line, so the angle is folded by 180°; a
/// square repeats every quarter turn, so its angle is folded by 90° and taken to
/// the nearest one, which makes a diamond answer 45° and an upright pad 0°.
fn upright(mut width: f64, mut height: f64, mut rotation: f64) -> Rect {
    if width < height {
        std::mem::swap(&mut width, &mut height);
        rotation += 90.0;
    }
    rotation = rotation.rem_euclid(180.0);
    if rotation > 90.0 {
        rotation -= 180.0;
    }
    if (width - height).abs() <= 1e-9 {
        rotation = rotation.rem_euclid(90.0);
        if rotation > 45.0 {
            rotation -= 90.0;
        }
    }
    Rect {
        width,
        height,
        rotation,
    }
}

/// The convex hull of a ring, counter-clockwise, by monotone chain.
fn hull(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|left, right| left.0.total_cmp(&right.0).then(left.1.total_cmp(&right.1)));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let mut lower: Vec<(f64, f64)> = Vec::with_capacity(sorted.len());
    for &point in &sorted {
        while lower.len() >= 2
            && cross(lower[lower.len() - 2], lower[lower.len() - 1], point) <= 0.0
        {
            lower.pop();
        }
        lower.push(point);
    }
    let mut upper: Vec<(f64, f64)> = Vec::with_capacity(sorted.len());
    for &point in sorted.iter().rev() {
        while upper.len() >= 2
            && cross(upper[upper.len() - 2], upper[upper.len() - 1], point) <= 0.0
        {
            upper.pop();
        }
        upper.push(point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Twice the signed area of the triangle `origin, first, second`.
fn cross(origin: (f64, f64), first: (f64, f64), second: (f64, f64)) -> f64 {
    (first.0 - origin.0) * (second.1 - origin.1) - (first.1 - origin.1) * (second.0 - origin.0)
}

/// The pads a part's pins sit on, asked one pin at a time.
///
/// Picking already keeps a spatial index of every object, so a pin does not walk
/// the board: the flash under the pin is the pad. The ODB reader and a quick part
/// both leave that flash at the pin centre, which is why the frame can be
/// measured from the pins at all. Without an index — the command line has none —
/// the same question is answered by one walk over the copper flashes.
pub(crate) struct PadShapes<'a> {
    board: &'a Board,
    index: Option<&'a PickIndex>,
    visible: Vec<bool>,
}

impl<'a> PadShapes<'a> {
    /// Looks the pads up in a board, through an index when it has one.
    pub(crate) fn new(board: &'a Board, index: Option<&'a PickIndex>) -> Self {
        // A frame follows its part whether or not the copper is shown, so every
        // layer answers here.
        Self {
            board,
            index,
            visible: vec![true; board.layers.len()],
        }
    }

    /// The pad under a pin, preferring copper on the part's own side.
    pub(crate) fn at(&self, pin: Point, side: LayerSide) -> Option<PadShape> {
        match self.index {
            Some(index) => self.indexed(index, pin, side),
            None => self.scanned(pin, side),
        }
    }

    /// The pad under a pin, through the pick index.
    fn indexed(&self, index: &PickIndex, pin: Point, side: LayerSide) -> Option<PadShape> {
        // One nanometre either way keeps a point query clear of a degenerate
        // envelope without reaching a neighbouring pad.
        let low = Point::new(
            etcharion_model::Nm::new(pin.x.get() - 1),
            etcharion_model::Nm::new(pin.y.get() - 1),
        );
        let high = Point::new(
            etcharion_model::Nm::new(pin.x.get() + 1),
            etcharion_model::Nm::new(pin.y.get() + 1),
        );
        let hits = index.query(
            self.board,
            low,
            high,
            &self.visible,
            Some(ObjectKind::Flash),
            32,
        );
        let mut other = None;
        for hit in hits {
            let Some(layer) = self.board.layers.get(hit.layer) else {
                continue;
            };
            let Some(object) = layer.objects.get(hit.object) else {
                continue;
            };
            let Some(shape) = layer
                .apertures
                .get(&object.aperture)
                .and_then(|aperture| PadShape::of(&aperture.shape))
            else {
                continue;
            };
            if layer.kind() != LayerKind::Copper {
                continue;
            }
            if layer.side == side {
                return Some(shape);
            }
            other.get_or_insert(shape);
        }
        other
    }

    /// The pad under a pin, by walking the copper flashes.
    ///
    /// The containment test is the one the index answers with: the flash's
    /// bounds reach a nanometre either side of the pin. Only an aperture that
    /// states a pad is read, so the walk does not build a box for every trace.
    fn scanned(&self, pin: Point, side: LayerSide) -> Option<PadShape> {
        let low_x = pin.x.get() - 1;
        let low_y = pin.y.get() - 1;
        let high_x = pin.x.get() + 1;
        let high_y = pin.y.get() + 1;
        let mut other = None;
        for layer in &self.board.layers {
            if layer.kind() != LayerKind::Copper {
                continue;
            }
            for object in &layer.objects {
                if object.kind != ObjectKind::Flash {
                    continue;
                }
                let Some(shape) = layer
                    .apertures
                    .get(&object.aperture)
                    .and_then(|aperture| PadShape::of(&aperture.shape))
                else {
                    continue;
                };
                let Some(bounds) = layer.object_bounds_geometry(object) else {
                    continue;
                };
                if bounds.max().x.get() < low_x
                    || bounds.min().x.get() > high_x
                    || bounds.max().y.get() < low_y
                    || bounds.min().y.get() > high_y
                {
                    continue;
                }
                if layer.side == side {
                    return Some(shape);
                }
                other.get_or_insert(shape);
            }
        }
        other
    }
}

#[cfg(test)]
mod tests {
    use etcharion_model::{ApertureShape, CornerStyle, Deg, Mirror, Nm, Point};

    use super::*;

    /// A ring of points, in nanometres, from millimetre pairs.
    fn ring(points: &[(f64, f64)]) -> Vec<Point> {
        points
            .iter()
            .map(|&(x, y)| {
                Point::new(
                    Nm::new((x * 1e6).round() as i64),
                    Nm::new((y * 1e6).round() as i64),
                )
            })
            .collect()
    }

    #[test]
    fn an_outline_diamond_states_its_own_side_at_45_degrees() {
        // A diamond whose half diagonal is 0.375·√2 mm: its side is 0.75 mm, and
        // the upright box around it would be 1.0607 mm across.
        let half = 0.375 * std::f64::consts::SQRT_2;
        let shape = ApertureShape::Outline {
            points: ring(&[(half, 0.0), (0.0, half), (-half, 0.0), (0.0, -half)]),
        };
        let pad = PadShape::of(&shape).unwrap();
        let side = (half.hypot(0.0) * 2.0) * std::f64::consts::FRAC_1_SQRT_2;
        assert!(
            (pad.width - side).abs() < 1e-6,
            "the width is {}",
            pad.width
        );
        assert!(
            (pad.height - side).abs() < 1e-6,
            "the height is {}",
            pad.height
        );
        assert!((pad.rotation - 45.0).abs() < 1e-9, "{}", pad.rotation);
        assert!(
            (pad.width - 2.0 * half).abs() > 1e-3,
            "the axis-aligned box answered"
        );
    }

    #[test]
    fn an_upright_outline_rectangle_is_the_rectangle_aperture() {
        let outline = ApertureShape::Outline {
            points: ring(&[
                (-0.7, -0.3),
                (0.7, -0.3),
                (0.7, 0.3),
                (-0.7, 0.3),
                (-0.7, -0.3),
            ]),
        };
        let stated = ApertureShape::Rectangle {
            width: Nm::new(1_400_000),
            height: Nm::new(600_000),
            rotation: Deg::ZERO,
            corner: CornerStyle::Square,
            mirror: Mirror::None,
            corner_size: Nm::ZERO,
        };
        assert_eq!(PadShape::of(&outline), PadShape::of(&stated));
    }

    #[test]
    fn a_rotated_outline_rectangle_keeps_its_long_side_as_the_width() {
        // The 1.5 × 0.35 mm stadium `DA202` flashes, as an outline at 135°.
        let (sin, cos) = 135_f64.to_radians().sin_cos();
        let turn = |x: f64, y: f64| (x * cos - y * sin, x * sin + y * cos);
        let corners = [
            (-0.75, -0.175),
            (0.75, -0.175),
            (0.75, 0.175),
            (-0.75, 0.175),
        ]
        .map(|(x, y)| turn(x, y));
        let pad = PadShape::of(&ApertureShape::Outline {
            points: ring(&corners),
        })
        .unwrap();
        assert!((pad.width - 1.5).abs() < 1e-6, "the width is {}", pad.width);
        assert!(
            (pad.height - 0.35).abs() < 1e-6,
            "the height is {}",
            pad.height
        );
        assert!((pad.rotation.abs() - 45.0).abs() < 1e-9, "{}", pad.rotation);
    }

    #[test]
    fn a_polygon_ring_is_measured_at_any_vertex_count() {
        // A regular hexagon of 2 mm circumscribed diameter reaches 2 mm across
        // its points and √3 mm across its flats; the old reader answered the
        // diameter both ways. Its rectangle repeats every 60°, so only the size
        // is pinned here.
        let shape = ApertureShape::Polygon {
            diameter: Nm::new(2_000_000),
            vertices: 6,
            rotation: Deg::ZERO,
        };
        let pad = PadShape::of(&shape).unwrap();
        assert!((pad.width - 2.0).abs() < 1e-5, "the width is {}", pad.width);
        assert!(
            (pad.height - 3.0_f64.sqrt()).abs() < 1e-5,
            "the height is {}",
            pad.height
        );
    }
}
