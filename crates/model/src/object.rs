//! The objects a layer holds and the extents computed for them.
//!
//! Split from `board.rs` so the layer and the object model can each stay under
//! the file limit; the re-exports in `lib.rs` keep one public path.

use crate::board::ObjectKind;
use crate::geometry::{BBox, Point};
use crate::units::Nm;

/// The exact circle an arc was sampled from.
///
/// The samples stay canonical — every consumer reads points — and this is what
/// they cannot express: where the centre is and which way the stroke turned. It
/// exists so an exported arc is an arc rather than a chain of chords, and the
/// writer checks the samples against it before trusting it.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct ArcSpec {
    /// Centre of the circle the stroke follows.
    pub centre: Point,
    /// True when the stroke turns clockwise from start to end.
    pub clockwise: bool,
}

/// An arc a region contour edge was sampled from.
///
/// A region is a ring of points, and an edge that came from `G02`/`G03` keeps
/// the circle it followed, so the writer can put the arc back instead of the
/// polyline. Display and picking use the samples; the writer checks the hint
/// against them, so a stale one costs nothing.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ArcEdge {
    /// Index of the edge's first point in the object's point list.
    pub edge: u32,
    /// Index of the arc's last point: the samples in between belong to it.
    pub to: u32,
    /// The circle the edge followed.
    pub spec: ArcSpec,
}

/// One primitive in a layer.
///
/// `start`/`len` index the owning layer's point buffer; `hole_start` and
/// `hole_count` index its hole ranges.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GraphicObject {
    /// Primitive kind.
    pub kind: ObjectKind,
    /// D-code, or zero when the object does not use an aperture.
    pub aperture: u32,
    /// Stroke width for traces and arcs.
    pub width: Nm,
    /// First point index in the layer buffer.
    pub start: usize,
    /// Number of points.
    pub len: usize,
    /// First hole-range index.
    pub hole_start: usize,
    /// Number of holes.
    pub hole_count: usize,
    /// True when the object was drawn with clear polarity.
    pub clear: bool,
    /// Index into the layer's cached extents.
    pub bounds_index: u32,
    /// Index into the layer's attribute pool plus one; zero means none.
    pub attributes: u32,
    /// The circle this arc was sampled from, when the reader knew one.
    ///
    /// Ignored for every kind but `Arc`, and checked against the points before
    /// it is written: a hint that no longer matches the samples is a hint left
    /// behind by an edit. See ADR 0011.
    pub arc: Option<ArcSpec>,
}

/// A cached axis-aligned extent.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Extent {
    /// Minimum x.
    pub min_x: i64,
    /// Minimum y.
    pub min_y: i64,
    /// Maximum x.
    pub max_x: i64,
    /// Maximum y.
    pub max_y: i64,
}

impl Extent {
    /// The extent of a point run, before any stroke width is added.
    ///
    /// The stroke is applied at query time, not here: the layer's own bounds
    /// are the geometry it was drawn at, while a pick or a cull needs the
    /// rectangle the ink covers.
    ///
    /// An empty run folds to [`Self::default`].
    #[must_use]
    pub fn of(points: &[Point]) -> Self {
        let mut iter = points.iter();
        let Some(first) = iter.next() else {
            return Self::default();
        };
        let mut extent = Self {
            min_x: first.x.get(),
            min_y: first.y.get(),
            max_x: first.x.get(),
            max_y: first.y.get(),
        };
        for point in iter {
            extent.min_x = extent.min_x.min(point.x.get());
            extent.min_y = extent.min_y.min(point.y.get());
            extent.max_x = extent.max_x.max(point.x.get());
            extent.max_y = extent.max_y.max(point.y.get());
        }
        extent
    }

    /// The extent as a box, or `None` when it holds no points.
    #[must_use]
    pub fn to_bbox(self) -> Option<BBox> {
        if self.min_x > self.max_x {
            return None;
        }
        BBox::new(
            Point::new(Nm::new(self.min_x), Nm::new(self.min_y)),
            Point::new(Nm::new(self.max_x), Nm::new(self.max_y)),
        )
        .ok()
    }

    /// The extent as a box, grown by `by` on every side.
    pub(crate) fn grown(self, by: i64) -> Option<BBox> {
        if self.min_x > self.max_x {
            return None;
        }
        BBox::new(
            Point::new(Nm::new(self.min_x - by), Nm::new(self.min_y - by)),
            Point::new(Nm::new(self.max_x + by), Nm::new(self.max_y + by)),
        )
        .ok()
    }
}
