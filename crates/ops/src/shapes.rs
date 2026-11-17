//! Object geometry as rings.
//!
//! The boolean kernel speaks rings and knows nothing about objects, so this is
//! the adapter: regions pass their contour through, flashes push their aperture
//! outline out by the flash position. Traces are not converted — turning a
//! stroked polyline into an outline needs an offset, which is a separate
//! operation and is not implemented yet.

use etcharion_model::{GraphicObject, Layer, ObjectKind, ObjectSpec, Point, Ring};

/// How many holes the borrowed view points at from the stack.
///
/// A region usually has none, and a pour's openings are few, so the array covers
/// the objects a pass meets; anything larger falls back to a vector.
const INLINE_HOLES: usize = 8;

/// Reused buffers for writing one object's geometry back to a layer.
///
/// A rewrite needs the points, the holes and the slice-of-slices the model call
/// takes. The vectors are cleared and refilled per object, so a pass over a
/// layer allocates once instead of three times per primitive.
#[derive(Default)]
pub(crate) struct ObjectScratch {
    points: Vec<Point>,
    holes: Vec<Vec<Point>>,
}

impl ObjectScratch {
    /// Copies one object's points and holes into the buffers, transforming
    /// every point.
    fn load(
        &mut self,
        layer: &Layer,
        object: &GraphicObject,
        mut transform: impl FnMut(Point) -> Point,
    ) {
        self.points.clear();
        self.points.extend(
            layer
                .object_points(object)
                .iter()
                .map(|point| transform(*point)),
        );

        let mut used = 0;
        for ring in layer.object_holes(object) {
            if used == self.holes.len() {
                self.holes.push(Vec::new());
            }
            let hole = &mut self.holes[used];
            hole.clear();
            hole.extend(ring.iter().map(|point| transform(*point)));
            used += 1;
        }
        self.holes.truncate(used);
    }

    /// The holes as the borrowed slices the model call takes.
    ///
    /// The slices point into a stack array, so a pass over a layer writes an
    /// object without touching the heap: the old vector was built once per
    /// primitive, and this scratch exists to avoid exactly that. An object with
    /// more holes than the array holds still gets a vector.
    fn slices(&self) -> HoleSlices<'_> {
        if self.holes.len() <= INLINE_HOLES {
            let mut views: [&[Point]; INLINE_HOLES] = [&[]; INLINE_HOLES];
            for (view, hole) in views.iter_mut().zip(&self.holes) {
                *view = hole;
            }
            HoleSlices::Inline {
                views,
                len: self.holes.len(),
            }
        } else {
            HoleSlices::Heap(self.holes.iter().map(Vec::as_slice).collect())
        }
    }
}

/// One object's holes as slices, borrowed from the scratch's own buffers.
enum HoleSlices<'a> {
    Inline {
        views: [&'a [Point]; INLINE_HOLES],
        len: usize,
    },
    Heap(Vec<&'a [Point]>),
}

impl HoleSlices<'_> {
    fn as_ref(&self) -> &[&[Point]] {
        match self {
            Self::Inline { views, len } => &views[..*len],
            Self::Heap(views) => views,
        }
    }
}

/// Replaces one object with a transformed copy of its own geometry.
///
/// The replacement keeps the caller's spec, so a pass can change the width or
/// the aperture while the points move.
pub(crate) fn rewrite_object(
    layer: &mut Layer,
    index: usize,
    spec: ObjectSpec,
    transform: impl FnMut(Point) -> Point,
    scratch: &mut ObjectScratch,
) {
    let Some(object) = layer.objects.get(index).copied() else {
        return;
    };
    scratch.load(layer, &object, transform);
    let holes = scratch.slices();
    layer.replace_object(index, spec, &scratch.points, holes.as_ref());
}

/// Appends a transformed copy of one object from `source` to another layer.
///
/// The attribute set id is inherited, because the target copies the pool the
/// source's ids point into.
pub(crate) fn append_object(
    source: &Layer,
    target: &mut Layer,
    object: &GraphicObject,
    transform: impl FnMut(Point) -> Point,
    scratch: &mut ObjectScratch,
) {
    scratch.load(source, object, transform);
    let holes = scratch.slices();
    target.add_object_with_polarity(
        object.kind,
        object.aperture,
        object.width,
        &scratch.points,
        holes.as_ref(),
        object.clear,
    );
    let index = target.objects.len() - 1;
    target.assign_attributes(index, object.attributes);
}

/// Returns the rings of one object, positioned in board coordinates.
///
/// Returns an empty vector for traces, arcs, stroked polygons and any
/// aperture without an outline.
#[must_use]
pub fn object_rings(layer: &Layer, object: &GraphicObject) -> Vec<Ring> {
    match object.kind {
        ObjectKind::Region => layer
            .object_rings(object)
            .into_iter()
            .filter(|ring| ring.len() >= 3)
            .collect(),
        ObjectKind::Polygon => Vec::new(),
        ObjectKind::Flash => layer.object_rings(object),
        ObjectKind::Trace | ObjectKind::Arc => {
            let points = layer.object_points(object);
            if object.width.get() <= 1 {
                return Vec::new();
            }
            match etcharion_geom::boolean::stroke(points, object.width) {
                Ok(compounds) => compounds
                    .into_iter()
                    .map(|compound| compound.outer)
                    .collect(),
                Err(_) => Vec::new(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, LayerKind, LayerSide, Nm, Point};

    #[test]
    fn a_region_passes_through() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        let ring = [
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(10), Nm::new(0)),
            Point::new(Nm::new(10), Nm::new(10)),
        ];
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &ring, &[]);
        let rings = object_rings(&layer, &layer.objects[0]);
        assert_eq!(rings, vec![ring.to_vec()]);
    }

    #[test]
    fn a_trace_is_stroked_into_rings() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(5_000_000), Nm::new(0)),
            ],
            &[],
        );
        let rings = object_rings(&layer, &layer.objects[0]);
        assert_eq!(rings.len(), 1);
        assert!(rings[0].len() >= 4);
    }

    #[test]
    fn a_flash_is_offset_by_its_position() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(5_000_000), Nm::new(0))],
            &[],
        );
        let rings = object_rings(&layer, &layer.objects[0]);
        assert_eq!(rings.len(), 1);
        assert_eq!(rings[0].len(), etcharion_model::CIRCLE_SEGMENTS);
        assert!(rings[0].iter().all(|point| point.x >= Nm::new(4_400_000)));
    }
}
