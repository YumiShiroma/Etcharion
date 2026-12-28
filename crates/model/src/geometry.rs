//! Points and bounding boxes in canonical nanometres.
//!
//! A [`BBox`] cannot be built inverted: [`BBox::new`] is the only constructor
//! that takes arbitrary corners and it returns a [`GeometryError`] instead of
//! producing a box whose `max` is below its `min`.

use std::collections::HashMap;

use crate::board::CIRCLE_SEGMENTS;
use crate::units::Nm;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A point in canonical nanometres.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Point {
    /// Horizontal coordinate.
    pub x: Nm,
    /// Vertical coordinate.
    pub y: Nm,
}

impl Point {
    /// The origin.
    pub const ORIGIN: Self = Self {
        x: Nm::ZERO,
        y: Nm::ZERO,
    };

    /// Builds a point from two lengths.
    #[must_use]
    pub const fn new(x: Nm, y: Nm) -> Self {
        Self { x, y }
    }
}

/// Geometry errors raised while building canonical values.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum GeometryError {
    /// The corners of a bounding box were given in the wrong order.
    #[error("inverted bounding box: min ({min_x}, {min_y}) is below max ({max_x}, {max_y})")]
    InvertedBox {
        /// Minimum x, in nanometres.
        min_x: i64,
        /// Minimum y, in nanometres.
        min_y: i64,
        /// Maximum x, in nanometres.
        max_x: i64,
        /// Maximum y, in nanometres.
        max_y: i64,
    },
}

/// An axis-aligned bounding box.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BBox {
    min: Point,
    max: Point,
}

impl BBox {
    /// Builds a box from two corners.
    ///
    /// # Errors
    ///
    /// Returns [`GeometryError::InvertedBox`] when either maximum coordinate is
    /// below its minimum.
    pub fn new(min: Point, max: Point) -> Result<Self, GeometryError> {
        if max.x < min.x || max.y < min.y {
            return Err(GeometryError::InvertedBox {
                min_x: min.x.get(),
                min_y: min.y.get(),
                max_x: max.x.get(),
                max_y: max.y.get(),
            });
        }
        Ok(Self { min, max })
    }

    /// Builds the degenerate box of a single point.
    #[must_use]
    pub const fn from_point(point: Point) -> Self {
        Self {
            min: point,
            max: point,
        }
    }

    /// Builds the box covering a point run, or `None` when it is empty.
    #[must_use]
    pub fn of_points(points: &[Point]) -> Option<Self> {
        if points.is_empty() {
            return None;
        }
        crate::object::Extent::of(points).to_bbox()
    }

    /// Returns the lower corner.
    #[must_use]
    pub const fn min(&self) -> Point {
        self.min
    }

    /// Returns the upper corner.
    #[must_use]
    pub const fn max(&self) -> Point {
        self.max
    }

    /// Returns the width along x.
    #[must_use]
    pub fn width(&self) -> Nm {
        // A file may place two objects an `i64` apart; saturating keeps the
        // span reportable instead of panicking while a layer is measured.
        Nm::new(self.max.x.get().saturating_sub(self.min.x.get()))
    }

    /// Returns the height along y.
    #[must_use]
    pub fn height(&self) -> Nm {
        Nm::new(self.max.y.get().saturating_sub(self.min.y.get()))
    }

    /// Returns the centre.
    #[must_use]
    pub fn centre(&self) -> Point {
        // Widened before halving so the sum of two i64 coordinates cannot wrap.
        let x = (self.min.x.get() as i128 + self.max.x.get() as i128) / 2;
        let y = (self.min.y.get() as i128 + self.max.y.get() as i128) / 2;
        Point::new(Nm::new(x as i64), Nm::new(y as i64))
    }

    /// Reports whether the point lies inside the box, edges included.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.min.x
            && point.x <= self.max.x
            && point.y >= self.min.y
            && point.y <= self.max.y
    }

    /// Returns the smallest box covering both inputs.
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        Self {
            min: Point::new(
                Nm::new(self.min.x.get().min(other.min.x.get())),
                Nm::new(self.min.y.get().min(other.min.y.get())),
            ),
            max: Point::new(
                Nm::new(self.max.x.get().max(other.max.x.get())),
                Nm::new(self.max.y.get().max(other.max.y.get())),
            ),
        }
    }

    /// Expands the box by the same amount on every side.
    ///
    /// # Errors
    ///
    /// Returns [`GeometryError::InvertedBox`] when `by` is negative and large
    /// enough to invert the box.
    pub fn grown(&self, by: Nm) -> Result<Self, GeometryError> {
        Self::new(
            Point::new(
                Nm::new(self.min.x.get().saturating_sub(by.get())),
                Nm::new(self.min.y.get().saturating_sub(by.get())),
            ),
            Point::new(
                Nm::new(self.max.x.get().saturating_add(by.get())),
                Nm::new(self.max.y.get().saturating_add(by.get())),
            ),
        )
    }
}

/// Samples `count` points of a circle about `centre`, starting at `start`
/// radians and running counter-clockwise.
///
/// Every coordinate is rounded to the nearest nanometre once, which is what
/// makes the ring independent of who asked for it. The aperture sampler and the
/// drawing tools share this function; the count is theirs to fix.
pub(crate) fn ring_at(centre: Point, radius_nm: f64, count: usize, start: f64) -> Vec<Point> {
    (0..count.max(1))
        .map(|index| {
            let angle = start + std::f64::consts::TAU * index as f64 / count.max(1) as f64;
            Point::new(
                Nm::new((centre.x.get() as f64 + radius_nm * angle.cos()).round() as i64),
                Nm::new((centre.y.get() as f64 + radius_nm * angle.sin()).round() as i64),
            )
        })
        .collect()
}

/// Samples a full circle as a closed ring.
///
/// The ring starts at angle 0 and runs counter-clockwise with
/// [`CIRCLE_SEGMENTS`] points, the count ADR 0004 freezes for every circle the
/// program draws. A non-positive radius still yields the points, so callers
/// validate the size before asking.
#[must_use]
pub fn circle_ring(centre: Point, radius: Nm) -> Vec<Point> {
    ring_at(centre, radius.get() as f64, CIRCLE_SEGMENTS, 0.0)
}

/// How many points an ellipse is sampled with.
///
/// A circle uses [`CIRCLE_SEGMENTS`]; an ellipse stretches that count by the
/// ratio of its longer axis to its shorter one, rounded up, so the arc length
/// between samples stays in the same range. The count is clamped to one to four
/// times the circle's, which caps a very thin ellipse and keeps the rule
/// deterministic: the same two radii always give the same ring.
#[must_use]
pub fn ellipse_segments(radius_x: Nm, radius_y: Nm) -> usize {
    let x = radius_x.get().unsigned_abs() as f64;
    let y = radius_y.get().unsigned_abs() as f64;
    if x == 0.0 || y == 0.0 {
        return CIRCLE_SEGMENTS;
    }
    let ratio = x.max(y) / x.min(y);
    ((CIRCLE_SEGMENTS as f64 * ratio).ceil() as usize).clamp(CIRCLE_SEGMENTS, CIRCLE_SEGMENTS * 4)
}

/// Samples an axis-aligned ellipse as a closed ring.
///
/// The points follow the circle's rule — start at angle 0, counter-clockwise,
/// rounded to the nanometre — with the count from [`ellipse_segments`].
#[must_use]
pub fn ellipse_ring(centre: Point, radius_x: Nm, radius_y: Nm) -> Vec<Point> {
    let count = ellipse_segments(radius_x, radius_y);
    let rx = radius_x.get() as f64;
    let ry = radius_y.get() as f64;
    (0..count)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / count as f64;
            Point::new(
                Nm::new((centre.x.get() as f64 + rx * angle.cos()).round() as i64),
                Nm::new((centre.y.get() as f64 + ry * angle.sin()).round() as i64),
            )
        })
        .collect()
}

/// Splits a fractured contour into its outer ring and its holes.
///
/// KiCad writes a copper pour with cutouts — and Gerber regions with the same
/// shape — as one contour where every hole is joined to the parent boundary by
/// a doubled-back slit, so the path visits the slit's ends twice. The largest
/// closed loop becomes the outer ring and every opposite-turn loop a hole. A
/// ring with no repeated vertex, or one with a same-turn loop, is left alone
/// as `None`.
#[must_use]
pub fn split_fractured_ring(points: &[Point]) -> Option<(Vec<Point>, Vec<Vec<Point>>)> {
    let mut ring: Vec<Point> = Vec::with_capacity(points.len());
    for &point in points {
        if ring.last() != Some(&point) {
            ring.push(point);
        }
    }
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    if ring.len() < 3 {
        return None;
    }

    let mut stack: Vec<Point> = Vec::with_capacity(ring.len());
    let mut at: HashMap<Point, usize> = HashMap::with_capacity(ring.len());
    let mut rings: Vec<Vec<Point>> = Vec::new();
    let mut repeated = false;
    for point in ring {
        if let Some(&index) = at.get(&point) {
            repeated = true;
            if index + 1 < stack.len() {
                let loop_ring = stack[index..].to_vec();
                if signed_ring_area(&loop_ring) != 0 {
                    rings.push(loop_ring);
                }
            }
            for removed in stack.drain(index + 1..) {
                at.remove(&removed);
            }
        } else {
            at.insert(point, stack.len());
            stack.push(point);
        }
    }
    if !repeated {
        return None;
    }
    if stack.len() >= 3 && signed_ring_area(&stack) != 0 {
        rings.push(stack);
    }
    if rings.len() < 2 {
        return None;
    }
    let mut outer_index = 0usize;
    let mut outer_area = signed_ring_area(&rings[0]).abs();
    for (index, ring) in rings.iter().enumerate().skip(1) {
        let area = signed_ring_area(ring).abs();
        if area > outer_area {
            outer_index = index;
            outer_area = area;
        }
    }
    let outer_turn = signed_ring_area(&rings[outer_index]).is_negative();
    let mut outer = None;
    let mut holes = Vec::with_capacity(rings.len() - 1);
    for (index, ring) in rings.into_iter().enumerate() {
        if index == outer_index {
            outer = Some(ring);
        } else if signed_ring_area(&ring).is_negative() == outer_turn {
            return None;
        } else {
            holes.push(ring);
        }
    }
    outer.map(|outer| (outer, holes))
}

/// Twice the signed area of a closed ring in square nanometres, widened so a
/// huge contour cannot overflow while the turn of a loop is compared.
fn signed_ring_area(ring: &[Point]) -> i128 {
    let mut sum = 0i128;
    let mut previous = match ring.last() {
        Some(point) => *point,
        None => return 0,
    };
    for &point in ring {
        sum += i128::from(previous.x.get()) * i128::from(point.y.get())
            - i128::from(point.x.get()) * i128::from(previous.y.get());
        previous = point;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn inverted_boxes_are_rejected() {
        assert_eq!(
            BBox::new(point(10, 0), point(0, 10)),
            Err(GeometryError::InvertedBox {
                min_x: 10,
                min_y: 0,
                max_x: 0,
                max_y: 10,
            })
        );
    }

    #[test]
    fn degenerate_boxes_are_allowed() {
        let bbox = BBox::from_point(point(3, 4));
        assert_eq!(bbox.width(), Nm::ZERO);
        assert!(bbox.contains(point(3, 4)));
    }

    #[test]
    fn union_covers_both_inputs() {
        let a = BBox::new(point(0, 0), point(10, 10)).unwrap();
        let b = BBox::new(point(-5, 5), point(2, 20)).unwrap();
        let u = a.union(&b);
        assert_eq!(u.min(), point(-5, 0));
        assert_eq!(u.max(), point(10, 20));
    }

    #[test]
    fn grown_round_trips() {
        let a = BBox::new(point(0, 0), point(10, 10)).unwrap();
        let g = a.grown(Nm::new(5)).unwrap();
        assert_eq!(g.min(), point(-5, -5));
        assert_eq!(g.max(), point(15, 15));
    }

    #[test]
    fn a_span_of_the_whole_i64_range_saturates_instead_of_panicking() {
        // A hostile file can put one object at i64::MIN and another at i64::MAX.
        // The difference is one more than i64 can hold; measuring the layer
        // must saturate rather than abort the reader.
        let a = BBox::new(
            Point::new(Nm::new(i64::MIN), Nm::new(i64::MIN)),
            Point::new(Nm::new(i64::MAX), Nm::new(i64::MAX)),
        )
        .expect("an ordered box");
        assert_eq!(a.width(), Nm::new(i64::MAX));
        assert_eq!(a.height(), Nm::new(i64::MAX));
        // Growing it by a stroke keeps the same saturated corners.
        let grown = a.grown(Nm::new(i64::MAX)).expect("still ordered");
        assert_eq!(grown.min().x, Nm::new(i64::MIN));
        assert_eq!(grown.max().x, Nm::new(i64::MAX));
    }

    #[test]
    fn centre_does_not_overflow() {
        let a = BBox::new(
            Point::new(Nm::new(i64::MAX - 2), Nm::new(0)),
            Point::new(Nm::new(i64::MAX), Nm::new(0)),
        )
        .unwrap();
        assert_eq!(a.centre().x, Nm::new(i64::MAX - 1));
    }
}
