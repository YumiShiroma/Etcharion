//! Coordinate origins carried with a board.
//!
//! Gerber has no field for this: the origin is the coordinate zero, and an
//! exporter shifts coordinates around it. Altium and CAM350 both write the
//! artwork relative to the PCB origin, so a board can sit far from `(0, 0)`.
//! The project archive stores the origins explicitly; parsers start from zero.

use crate::geometry::Point;
use crate::units::Nm;

/// One origin a CAM operator can set.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum OriginKind {
    /// Reference for the project coordinates and panel placement.
    Space,
    /// Reference for grid spacing and grid snapping.
    Grid,
    /// Lower-left corner of the film box.
    FilmBox,
    /// Optional reference for panel placement.
    PanelArray,
}

/// The origins of one board.
///
/// `grid`, `film_box` and `panel_array` follow `space` until they are set on
/// their own; clearing one makes it follow again.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Origins {
    space: Point,
    grid: Option<Point>,
    film_box: Option<Point>,
    panel_array: Option<Point>,
}

impl Origins {
    /// The project origin.
    #[must_use]
    pub fn space(self) -> Point {
        self.space
    }

    /// The grid origin, or the space origin when it follows.
    #[must_use]
    pub fn grid(self) -> Point {
        self.grid.unwrap_or(self.space)
    }

    /// The film box origin, or the space origin when it follows.
    #[must_use]
    pub fn film_box(self) -> Point {
        self.film_box.unwrap_or(self.space)
    }

    /// The panel array origin, or the space origin when it follows.
    #[must_use]
    pub fn panel_array(self) -> Point {
        self.panel_array.unwrap_or(self.space)
    }

    /// A point as the operator reads it: its distance from the space origin.
    ///
    /// Reports and the window print these numbers; the artwork keeps absolute
    /// ones, so a datum moves the readout and never the geometry. A point left
    /// of or below the origin comes back negative, and the sign is part of the
    /// answer.
    #[must_use]
    pub fn read(self, point: Point) -> Point {
        Point::new(
            Nm::new(point.x.get() - self.space.x.get()),
            Nm::new(point.y.get() - self.space.y.get()),
        )
    }

    /// Sets one origin. `None` clears the override and follows space again.
    pub fn set(&mut self, kind: OriginKind, point: Option<Point>) {
        match kind {
            OriginKind::Space => {
                if let Some(point) = point {
                    self.space = point;
                }
            }
            OriginKind::Grid => self.grid = point,
            OriginKind::FilmBox => self.film_box = point,
            OriginKind::PanelArray => self.panel_array = point,
        }
    }

    /// Whether an origin was set explicitly, rather than following space.
    #[must_use]
    pub fn is_set(self, kind: OriginKind) -> bool {
        match kind {
            OriginKind::Space => true,
            OriginKind::Grid => self.grid.is_some(),
            OriginKind::FilmBox => self.film_box.is_some(),
            OriginKind::PanelArray => self.panel_array.is_some(),
        }
    }

    /// Clears every origin back to `(0, 0)`.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::Nm;

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn grid_follows_space_until_it_is_set() {
        let mut origins = Origins::default();
        origins.set(OriginKind::Space, Some(point(10, 20)));
        assert_eq!(origins.grid(), point(10, 20));
        origins.set(OriginKind::Grid, Some(point(1, 2)));
        assert_eq!(origins.grid(), point(1, 2));
        assert_eq!(origins.space(), point(10, 20));
        origins.set(OriginKind::Grid, None);
        assert_eq!(origins.grid(), point(10, 20));
    }

    #[test]
    fn a_point_is_read_as_its_distance_from_the_space_origin() {
        let mut origins = Origins::default();
        // The datum the owner's panel carries: the rail's inner edge.
        origins.set(OriginKind::Space, Some(point(0, 87_730_000)));
        assert_eq!(
            origins.read(point(31_610_000, 77_730_000)),
            point(31_610_000, -10_000_000)
        );
        // Zero is a datum like any other, and nothing moves under it.
        origins.reset();
        assert_eq!(
            origins.read(point(31_610_000, 77_730_000)),
            point(31_610_000, 77_730_000)
        );
    }
}
