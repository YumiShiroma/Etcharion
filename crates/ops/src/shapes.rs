//! Object geometry as rings.
//!
//! The boolean kernel speaks rings and knows nothing about objects, so this is
//! the adapter: regions pass their contour through, flashes push their aperture
//! outline out by the flash position. Traces are not converted — turning a
//! stroked polyline into an outline needs an offset, which is a separate
//! operation and is not implemented yet.

use etcharion_model::{GraphicObject, Layer, ObjectKind, Point, Ring};

/// Returns the rings of one object, positioned in board coordinates.
///
/// Returns an empty vector for traces, arcs, stroked polygons and any
/// aperture without an outline.
#[must_use]
pub fn object_rings(layer: &Layer, object: &GraphicObject) -> Vec<Ring> {
    match object.kind {
        ObjectKind::Region => {
            let points = layer.object_points(object);
            if points.len() < 3 {
                return Vec::new();
            }
            vec![points.to_vec()]
        }
        ObjectKind::Polygon => Vec::new(),
        ObjectKind::Flash => {
            let Some(centre) = layer.object_points(object).first().copied() else {
                return Vec::new();
            };
            let Some(aperture) = layer.apertures.get(&object.aperture) else {
                return Vec::new();
            };
            let Some(rings) = aperture.shape.outline() else {
                return Vec::new();
            };
            rings
                .into_iter()
                .map(|ring| {
                    ring.into_iter()
                        .map(|offset| Point::new(centre.x + offset.x, centre.y + offset.y))
                        .collect()
                })
                .collect()
        }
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
    use etcharion_model::{Aperture, ApertureShape, LayerKind, LayerSide, Nm};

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
