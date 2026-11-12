//! Appending one layer's objects to another without losing their geometry.
//!
//! An object names its points, holes and bounds by index into its own layer, so
//! copying the objects alone leaves every one of them reading another object's
//! points. An importer that reads a layer's artwork and its pads in two passes,
//! as IPC-2581 does, hands the second pass to [`Layer::absorb`].

use crate::board::{HoleRange, Layer};

impl Layer {
    /// Appends another layer's objects, keeping their geometry addressed.
    ///
    /// The side tables travel with the objects and every offset moves by what
    /// this layer already holds, so a pad keeps the position it was read at
    /// instead of borrowing a neighbour's.
    pub fn absorb(&mut self, other: Self) {
        let points = self.points.len() as u32;
        let hole_ranges = self.hole_ranges.len() as u32;
        let holes = self.holes.len() as u32;
        let extents = self.object_extents.len() as u32;
        let objects = self.objects.len();

        self.points.extend(other.points);
        self.holes.extend(other.holes);
        self.object_extents.extend(other.object_extents);
        self.hole_ranges
            .extend(other.hole_ranges.into_iter().map(|range| HoleRange {
                start: range.start + holes,
                len: range.len,
            }));
        for (index, arcs) in other.region_arcs {
            self.region_arcs.insert(index + objects, arcs);
        }
        for mut object in other.objects {
            object.start += points;
            object.hole_start += hole_ranges;
            object.bounds_index += extents;
            self.objects.push(object);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{LayerKind, LayerSide, ObjectKind};
    use crate::geometry::Point;
    use crate::units::Nm;

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn an_absorbed_layer_keeps_every_object_on_its_own_points() {
        let mut host = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        host.add_object(ObjectKind::Trace, 10, Nm::new(100), &[point(0, 0)], &[]);

        let mut guest = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        guest.add_object(ObjectKind::Trace, 10, Nm::new(100), &[point(7, 7)], &[]);
        guest.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(9, 9)], &[]);

        host.absorb(guest);
        assert_eq!(host.len(), 3);
        for (object, expected) in host
            .objects
            .iter()
            .zip([point(0, 0), point(7, 7), point(9, 9)])
        {
            assert_eq!(host.object_points(object), &[expected]);
        }
        assert!(host.object_bounds(&host.objects[1]).is_some());
    }
}
