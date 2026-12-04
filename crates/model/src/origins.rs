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
    /// Independent datum for the stencil job.
    ///
    /// Unlike the other optional origins it never follows `space`: it is absent
    /// until the operator sets it, and moving `space` leaves it where it was.
    Stencil,
}

/// The origins of one board.
///
/// `grid`, `film_box` and `panel_array` follow `space` until they are set on
/// their own; clearing one makes it follow again. `stencil` is the exception:
/// it belongs to the stencil job, is absent until set, and never follows
/// `space`. Clearing it makes the readout and the stencil export fall back to
/// `space` for display only.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Origins {
    space: Point,
    grid: Option<Point>,
    film_box: Option<Point>,
    panel_array: Option<Point>,
    stencil: Option<Point>,
}

impl Origins {
    /// The project origin.
    #[must_use]
    pub fn space(self) -> Point {
        self.space
    }

    /// The grid origin, or the space origin when it follows.
    ///
    /// The grid is the working datum: every other origin that was not set
    /// follows it, so moving the grid carries the film box, the panel array and
    /// the stencil with it.
    #[must_use]
    pub fn grid(self) -> Point {
        self.grid.unwrap_or(self.space)
    }

    /// The film box origin, or the grid origin when it follows.
    #[must_use]
    pub fn film_box(self) -> Point {
        self.film_box.unwrap_or_else(|| self.grid())
    }

    /// The panel array origin, or the grid origin when it follows.
    #[must_use]
    pub fn panel_array(self) -> Point {
        self.panel_array.unwrap_or_else(|| self.grid())
    }

    /// The stencil origin, or `None` while the operator has not set one.
    ///
    /// It is deliberately not `unwrap_or(space)`: the stencil job has no datum
    /// until the operator gives it one, and reading it as `space` would hide
    /// that the job still follows the project origin.
    #[must_use]
    pub fn stencil(self) -> Option<Point> {
        self.stencil
    }

    /// The datum the stencil job reads from: its own origin, else the grid.
    ///
    /// An unset stencil datum follows the grid, which itself follows `space`
    /// until the operator sets it; the job still has no origin of its own, so
    /// [`Self::stencil`] stays `None`.
    #[must_use]
    pub fn stencil_or_grid(self) -> Point {
        self.stencil.unwrap_or_else(|| self.grid())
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
            OriginKind::Stencil => self.stencil = point,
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
            OriginKind::Stencil => self.stencil.is_some(),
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

    #[test]
    fn the_other_origins_follow_the_grid() {
        let mut origins = Origins::default();
        origins.set(OriginKind::Space, Some(point(10, 20)));
        // Nothing is set: the grid and everything after it read from space.
        assert_eq!(origins.grid(), point(10, 20));
        assert_eq!(origins.film_box(), point(10, 20));
        assert_eq!(origins.panel_array(), point(10, 20));
        assert_eq!(origins.stencil_or_grid(), point(10, 20));
        // The grid is the working datum: setting it carries the rest.
        origins.set(OriginKind::Grid, Some(point(1, 2)));
        assert_eq!(origins.film_box(), point(1, 2));
        assert_eq!(origins.panel_array(), point(1, 2));
        assert_eq!(origins.stencil_or_grid(), point(1, 2));
        assert_eq!(origins.stencil(), None, "the job has no origin of its own");
        assert_eq!(origins.space(), point(10, 20), "space itself is untouched");
        // An explicit origin overrides the grid and stays there.
        origins.set(OriginKind::FilmBox, Some(point(3, 4)));
        origins.set(OriginKind::PanelArray, Some(point(5, 6)));
        origins.set(OriginKind::Stencil, Some(point(7, 8)));
        origins.set(OriginKind::Grid, Some(point(11, 12)));
        assert_eq!(origins.film_box(), point(3, 4));
        assert_eq!(origins.panel_array(), point(5, 6));
        assert_eq!(origins.stencil_or_grid(), point(7, 8));
        assert_eq!(origins.grid(), point(11, 12));
        // Clearing an override puts it back on the grid.
        origins.set(OriginKind::FilmBox, None);
        assert_eq!(origins.film_box(), point(11, 12));
    }

    #[test]
    fn each_origin_moves_alone() {
        let mut origins = Origins::default();
        origins.set(OriginKind::Space, Some(point(10, 20)));
        origins.set(OriginKind::Grid, Some(point(1, 2)));
        origins.set(OriginKind::FilmBox, Some(point(3, 4)));
        origins.set(OriginKind::PanelArray, Some(point(5, 6)));
        origins.set(OriginKind::Stencil, Some(point(7, 8)));

        // Moving the stencil datum moves nothing else.
        origins.set(OriginKind::Stencil, Some(point(70, 80)));
        assert_eq!(origins.space(), point(10, 20));
        assert_eq!(origins.grid(), point(1, 2));
        assert_eq!(origins.film_box(), point(3, 4));
        assert_eq!(origins.panel_array(), point(5, 6));

        // And moving the others leaves the stencil datum where it was.
        origins.set(OriginKind::Space, Some(point(100, 200)));
        origins.set(OriginKind::Grid, Some(point(11, 12)));
        origins.set(OriginKind::FilmBox, Some(point(13, 14)));
        origins.set(OriginKind::PanelArray, Some(point(15, 16)));
        assert_eq!(origins.stencil(), Some(point(70, 80)));
    }
}
