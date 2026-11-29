//! Reading artwork from an operator's datum.
//!
//! A Gerber file stores absolute coordinates and no datum, so an exporter that
//! respects a datum writes the artwork moved by `-datum`: the chosen point
//! becomes `(0, 0)` and every object keeps its shape. The copy keeps apertures,
//! attributes, holes and the arc hints, so a shifted stencil writes the same
//! bytes as the original apart from its coordinates.

use etcharion_model::{ArcEdge, ArcSpec, Layer, Point};

/// A copy of `layer` whose coordinates are read from `datum`.
///
/// The layer itself is left untouched: export does not edit the board.
#[must_use]
pub fn read_from(layer: &Layer, datum: Point) -> Layer {
    let shift = |point: Point| Point::new(point.x - datum.x, point.y - datum.y);
    let mut out = Layer::with_type(layer.name.clone(), layer.ty, layer.side);
    out.colors = layer.colors;
    out.polarity = layer.polarity;
    out.apertures = layer.apertures.clone();
    out.drill_tools = layer.drill_tools.clone();
    out.attributes = layer.attributes.clone();
    out.attribute_sets = layer.attribute_sets.clone();

    for (index, object) in layer.objects.iter().enumerate() {
        let points = layer
            .object_points(object)
            .iter()
            .copied()
            .map(shift)
            .collect::<Vec<_>>();
        let holes = layer
            .object_holes(object)
            .map(|hole| hole.iter().copied().map(shift).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        let rings = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        out.add_object_with_polarity(
            object.kind,
            object.aperture,
            object.width,
            &points,
            &rings,
            object.clear,
        );
        let added = out.objects.len() - 1;
        out.assign_attributes(added, object.attributes);
        if let Some(arc) = object.arc {
            out.set_arc(
                added,
                Some(ArcSpec {
                    centre: shift(arc.centre),
                    ..arc
                }),
            );
        }
        let region = layer.region_arcs(index);
        if !region.is_empty() {
            let edges = region
                .iter()
                .map(|edge| ArcEdge {
                    spec: ArcSpec {
                        centre: shift(edge.spec.centre),
                        ..edge.spec
                    },
                    ..*edge
                })
                .collect();
            out.set_region_arcs(added, edges);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{LayerKind, LayerSide, Nm, ObjectKind};

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    fn paste() -> Layer {
        let mut layer = Layer::new("F_Paste", LayerKind::Paste, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(10_000_000, 20_000_000), point(15_000_000, 25_000_000)],
            &[],
        );
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                point(30_000_000, 40_000_000),
                point(40_000_000, 40_000_000),
                point(40_000_000, 50_000_000),
            ],
            &[&[
                point(32_000_000, 42_000_000),
                point(34_000_000, 42_000_000),
                point(34_000_000, 44_000_000),
            ]],
        );
        layer
    }

    #[test]
    fn reading_from_a_datum_moves_every_point_and_hole() {
        let layer = paste();
        let moved = read_from(&layer, point(10_000_000, 20_000_000));
        assert_eq!(moved.objects.len(), 2);
        assert_eq!(
            moved.object_points(&moved.objects[0]),
            &[point(0, 0), point(5_000_000, 5_000_000)]
        );
        assert_eq!(
            moved.object_points(&moved.objects[1]),
            &[
                point(20_000_000, 20_000_000),
                point(30_000_000, 20_000_000),
                point(30_000_000, 30_000_000),
            ]
        );
        let hole = moved
            .object_holes(&moved.objects[1])
            .next()
            .expect("the hole survives");
        assert_eq!(hole[0], point(22_000_000, 22_000_000));
        // The source is untouched: export copies, it does not edit.
        assert_eq!(
            layer.object_points(&layer.objects[0])[0],
            point(10_000_000, 20_000_000)
        );
    }

    #[test]
    fn reading_from_zero_keeps_the_geometry() {
        let layer = paste();
        let same = read_from(&layer, Point::ORIGIN);
        assert_eq!(
            same.object_points(&same.objects[0]),
            layer.object_points(&layer.objects[0])
        );
        assert_eq!(same.apertures, layer.apertures);
        assert_eq!(same.attributes, layer.attributes);
    }
}
