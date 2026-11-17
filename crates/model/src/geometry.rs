//! Points and bounding boxes in canonical nanometres.
//!
//! A [`BBox`] cannot be built inverted: [`BBox::new`] is the only constructor
//! that takes arbitrary corners and it returns a [`GeometryError`] instead of
//! producing a box whose `max` is below its `min`.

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
        self.max.x - self.min.x
    }

    /// Returns the height along y.
    #[must_use]
    pub fn height(&self) -> Nm {
        self.max.y - self.min.y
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
            Point::new(self.min.x - by, self.min.y - by),
            Point::new(self.max.x + by, self.max.y + by),
        )
    }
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
    fn centre_does_not_overflow() {
        let a = BBox::new(
            Point::new(Nm::new(i64::MAX - 2), Nm::new(0)),
            Point::new(Nm::new(i64::MAX), Nm::new(0)),
        )
        .unwrap();
        assert_eq!(a.centre().x, Nm::new(i64::MAX - 1));
    }
}
