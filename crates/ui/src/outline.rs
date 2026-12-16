//! The contour of one board object, in millimetres.
//!
//! The selection and the finding marks draw an object's own geometry, not the
//! box around it: a box turns an obround pad into a rectangle and a bent trace
//! into a frame that the trace never touches. A flash keeps its aperture's
//! contour, a region and a polygon keep their ring, and a trace or an arc keeps
//! its polyline.
//!
//! Duplicate vertices are dropped here rather than in the model. An obround's
//! two cap arcs meet at the same apex point, and a zero-length segment between
//! the pair draws as a dot at the end of the pad, which reads as a dotted
//! remnant of an outline that is not there.

use etcharion_model::{Board, GraphicObject, Layer, ObjectKind, Point};
use etcharion_render::Hit;

/// Whether a ring is stroked back to its first point.
///
/// A trace and an arc are open: their last point is the end of the copper, not
/// a corner to close. Everything else is a closed aperture or region.
pub(crate) fn closed(kind: ObjectKind) -> bool {
    !matches!(kind, ObjectKind::Trace | ObjectKind::Arc)
}

/// The rings of one object in board millimetres, without repeated vertices.
///
/// A flash is placed by its centre, so its rings already carry the absolute
/// position. An empty ring is dropped; a single point is kept because a trace
/// can be a dot, which the mark draws as one.
pub(crate) fn rings(layer: &Layer, object: &GraphicObject) -> Vec<Vec<[f32; 2]>> {
    let outer = layer.object_rings(object);
    outer
        .iter()
        .map(Vec::as_slice)
        .chain(layer.object_holes(object))
        .filter_map(clean)
        .collect()
}

/// Drops repeated and closing vertices, then converts to millimetres.
fn clean(ring: &[Point]) -> Option<Vec<[f32; 2]>> {
    let mut points: Vec<Point> = Vec::with_capacity(ring.len());
    for point in ring {
        if points.last() != Some(point) {
            points.push(*point);
        }
    }
    while points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    (!points.is_empty()).then(|| {
        points
            .iter()
            .map(|point| [point.x.to_mm() as f32, point.y.to_mm() as f32])
            .collect()
    })
}

/// The outline segments of every selected object, moved by `shift`.
///
/// Every hit is outlined by its own geometry; there is no size at which the
/// selection collapses to one box around the set.
pub(crate) fn selection_segments(
    board: &Board,
    hits: &[Hit],
    shift: [f32; 2],
) -> Vec<([f32; 2], [f32; 2])> {
    let mut lines = Vec::new();
    for hit in hits {
        let Some(layer) = board.layers.get(hit.layer) else {
            continue;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            continue;
        };
        lines.extend(segments(layer, object, shift));
    }
    lines
}

/// The outline of one object as line segments, moved by `shift`.
///
/// The segments are what the overlay uploads; the highlight strokes the same
/// rings with the same closure rule, so the two never disagree about where an
/// object's edge is.
pub(crate) fn segments(
    layer: &Layer,
    object: &GraphicObject,
    shift: [f32; 2],
) -> Vec<([f32; 2], [f32; 2])> {
    let close = closed(object.kind);
    let mut lines = Vec::new();
    for ring in rings(layer, object) {
        let at = |point: [f32; 2]| [point[0] + shift[0], point[1] + shift[1]];
        for pair in ring.windows(2) {
            lines.push((at(pair[0]), at(pair[1])));
        }
        if close && ring.len() > 2 {
            lines.push((at(ring[ring.len() - 1]), at(ring[0])));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::View;
    use eframe::egui;
    use etcharion_model::{
        Aperture, ApertureShape, Board, Deg, LayerKind, LayerSide, Nm, ObjectKind,
    };

    fn point(x_mm: f64, y_mm: f64) -> Point {
        Point::new(
            Nm::new((x_mm * 1_000_000.0) as i64),
            Nm::new((y_mm * 1_000_000.0) as i64),
        )
    }

    fn flash_board(shape: ApertureShape) -> Board {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(10, Aperture { code: 10, shape });
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0.0, 0.0)], &[]);
        let mut board = Board::new();
        board.push(layer);
        board
    }

    /// Every vertex of the stroked outline, in millimetres.
    fn vertices(lines: &[([f32; 2], [f32; 2])]) -> Vec<[f32; 2]> {
        let mut all = Vec::new();
        for (a, b) in lines {
            all.push(*a);
            all.push(*b);
        }
        all
    }

    fn on_contour(lines: &[([f32; 2], [f32; 2])], shape: &ApertureShape) {
        let contour = shape.outline().expect("the aperture has a contour");
        for vertex in vertices(lines) {
            let point = Point::new(
                Nm::new((f64::from(vertex[0]) * 1_000_000.0).round() as i64),
                Nm::new((f64::from(vertex[1]) * 1_000_000.0).round() as i64),
            );
            assert!(
                contour
                    .iter()
                    .flatten()
                    .any(|candidate| *candidate == point),
                "{vertex:?} is not a vertex of the aperture contour"
            );
        }
    }

    fn no_zero_length(lines: &[([f32; 2], [f32; 2])]) {
        for (a, b) in lines {
            assert_ne!(a, b, "a repeated vertex would stroke as a dot");
        }
    }

    #[test]
    fn an_obround_flash_is_outlined_by_its_caps_not_by_its_box() {
        let shape = ApertureShape::Obround {
            width: Nm::new(3_000_000),
            height: Nm::new(1_500_000),
            rotation: Deg::ZERO,
        };
        let board = flash_board(shape.clone());
        let lines = segments(&board.layers[0], &board.layers[0].objects[0], [0.0, 0.0]);
        assert!(!lines.is_empty());
        on_contour(&lines, &shape);
        no_zero_length(&lines);
        for corner in [[-1.5, -0.75], [1.5, -0.75], [1.5, 0.75], [-1.5, 0.75]] {
            assert!(
                !vertices(&lines).contains(&corner),
                "the bounding-box corner {corner:?} is not on the pad"
            );
        }
    }

    #[test]
    fn a_rounded_rectangle_flash_is_outlined_by_its_contour() {
        let shape = ApertureShape::RoundedRectangle {
            width: Nm::new(2_000_000),
            height: Nm::new(1_000_000),
            radius: Nm::new(200_000),
            rotation: Deg::ZERO,
        };
        let board = flash_board(shape.clone());
        let lines = segments(&board.layers[0], &board.layers[0].objects[0], [0.0, 0.0]);
        on_contour(&lines, &shape);
        no_zero_length(&lines);
        assert!(
            !vertices(&lines).contains(&[1.0, 0.5]),
            "the bounding-box corner is not on the rounded pad"
        );
    }

    #[test]
    fn a_circle_flashes_a_closed_contour() {
        let shape = ApertureShape::Circle {
            diameter: Nm::new(2_000_000),
        };
        let board = flash_board(shape.clone());
        let lines = segments(&board.layers[0], &board.layers[0].objects[0], [0.0, 0.0]);
        on_contour(&lines, &shape);
        no_zero_length(&lines);
        let contour = shape.outline().unwrap()[0].len();
        assert_eq!(
            lines.len(),
            contour,
            "one segment per edge, including the edge back to the first point"
        );
        assert_eq!(lines.last().unwrap().1, lines[0].0, "the ring closes");
    }

    #[test]
    fn a_polygon_keeps_its_own_shape() {
        let shape = ApertureShape::Polygon {
            diameter: Nm::new(2_000_000),
            vertices: 6,
            rotation: Deg::ZERO,
        };
        let board = flash_board(shape.clone());
        let lines = segments(&board.layers[0], &board.layers[0].objects[0], [0.0, 0.0]);
        on_contour(&lines, &shape);
        no_zero_length(&lines);
        assert_eq!(lines.len(), 6, "six edges, six vertices");
        assert_eq!(lines.last().unwrap().1, lines[0].0, "the ring closes");
    }

    #[test]
    fn a_donut_keeps_its_ring_of_quads() {
        let shape = ApertureShape::Donut {
            width: Nm::new(2_000_000),
            height: Nm::new(2_000_000),
            thickness: Nm::new(400_000),
            rotation: Deg::ZERO,
        };
        let board = flash_board(shape.clone());
        let lines = segments(&board.layers[0], &board.layers[0].objects[0], [0.0, 0.0]);
        on_contour(&lines, &shape);
        no_zero_length(&lines);
        let quads = shape.outline().unwrap();
        assert!(
            lines.len() > 4 * 4,
            "the ring is many quads, not one frame: {} edges",
            lines.len()
        );
        assert_eq!(
            rings(&board.layers[0], &board.layers[0].objects[0]).len(),
            quads.len(),
            "every quad of the ring is kept"
        );
    }

    #[test]
    fn every_supported_flash_shape_outlines_its_contour() {
        let shapes = [
            ApertureShape::Rectangle {
                width: Nm::new(4_000_000),
                height: Nm::new(2_000_000),
                rotation: Deg::new(90.0),
                corner: etcharion_model::CornerStyle::Square,
                mirror: etcharion_model::Mirror::None,
                corner_size: Nm::ZERO,
            },
            ApertureShape::Rectangle {
                width: Nm::new(4_000_000),
                height: Nm::new(2_000_000),
                rotation: Deg::new(30.0),
                corner: etcharion_model::CornerStyle::Chamfer,
                mirror: etcharion_model::Mirror::X,
                corner_size: Nm::new(300_000),
            },
            ApertureShape::RoundedRectangle {
                width: Nm::new(4_000_000),
                height: Nm::new(2_000_000),
                radius: Nm::new(300_000),
                rotation: Deg::new(30.0),
            },
            ApertureShape::Obround {
                width: Nm::new(4_000_000),
                height: Nm::new(2_000_000),
                rotation: Deg::new(45.0),
            },
            ApertureShape::Polygon {
                diameter: Nm::new(3_000_000),
                vertices: 5,
                rotation: Deg::new(15.0),
            },
            ApertureShape::Outline {
                points: vec![
                    point(-1.0, -1.0),
                    point(2.0, -1.0),
                    point(2.0, 1.0),
                    point(-1.0, 1.0),
                ],
            },
            ApertureShape::Macro {
                shapes: vec![
                    etcharion_model::MacroShape::Circle {
                        centre: point(0.0, 1.0),
                        diameter: Nm::new(1_000_000),
                    },
                    etcharion_model::MacroShape::Rectangle {
                        centre: point(1.0, 0.0),
                        width: Nm::new(2_000_000),
                        height: Nm::new(1_000_000),
                        rotation: Deg::new(20.0),
                    },
                    etcharion_model::MacroShape::Polygon {
                        points: vec![point(-1.0, 0.0), point(0.0, 1.0), point(0.0, -1.0)],
                    },
                ],
            },
            ApertureShape::Donut {
                width: Nm::new(3_000_000),
                height: Nm::new(3_000_000),
                thickness: Nm::new(500_000),
                rotation: Deg::new(20.0),
            },
            ApertureShape::Thermal {
                outer: Nm::new(3_000_000),
                inner: Nm::new(2_000_000),
                spokes: 4,
                spoke_angle: Deg::new(45.0),
                gap: Nm::new(200_000),
                rotation: Deg::new(20.0),
            },
            ApertureShape::DPack {
                width: Nm::new(600_000),
                height: Nm::new(800_000),
                gap_x: Nm::new(200_000),
                gap_y: Nm::new(200_000),
                columns: 2,
                rows: 2,
                corner: Nm::new(100_000),
                rotation: Deg::new(30.0),
            },
            ApertureShape::HomePlate {
                width: Nm::new(3_000_000),
                height: Nm::new(2_000_000),
                cut: Nm::new(500_000),
                corner_radius: Nm::ZERO,
                rotation: Deg::new(20.0),
                variant: etcharion_model::HomePlateVariant::Plain,
            },
        ];
        for shape in shapes {
            let board = flash_board(shape.clone());
            let lines = segments(&board.layers[0], &board.layers[0].objects[0], [0.0, 0.0]);
            assert!(!lines.is_empty(), "{shape:?} has no selection outline");
            on_contour(&lines, &shape);
            no_zero_length(&lines);
        }
        let unsupported = flash_board(ApertureShape::Unsupported);
        assert!(
            segments(
                &unsupported.layers[0],
                &unsupported.layers[0].objects[0],
                [0.0, 0.0]
            )
            .is_empty(),
            "an unsupported aperture has no contour geometry to outline"
        );
    }

    #[test]
    fn a_region_with_a_hole_outlines_both_rings() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        let outer = [
            point(0.0, 0.0),
            point(4.0, 0.0),
            point(4.0, 4.0),
            point(0.0, 4.0),
        ];
        let hole = [
            point(1.0, 1.0),
            point(3.0, 1.0),
            point(3.0, 3.0),
            point(1.0, 3.0),
        ];
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &outer, &[&hole]);
        let lines = segments(&layer, &layer.objects[0], [0.0, 0.0]);
        assert_eq!(lines.len(), 8, "four outer edges and four hole edges");
        assert!(
            lines.contains(&([1.0, 1.0], [3.0, 1.0])),
            "the hole ring is outlined too"
        );
        assert_eq!(rings(&layer, &layer.objects[0]).len(), 2);
    }

    #[test]
    fn more_than_two_thousand_selected_objects_keep_their_own_outlines() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        const COUNT: usize = 2_100;
        for index in 0..COUNT {
            let x = index as f64 * 0.01;
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(100_000),
                &[point(x, 0.0), point(x, 0.5)],
                &[],
            );
        }
        let mut board = Board::new();
        board.push(layer);
        let hits = (0..COUNT)
            .map(|object| etcharion_render::Hit { layer: 0, object })
            .collect::<Vec<_>>();
        let lines = selection_segments(&board, &hits, [0.0, 0.0]);
        assert_eq!(lines.len(), COUNT, "one segment per selected trace");
        assert!(
            lines.len() > 4,
            "the selection did not collapse to one bounding box"
        );
        assert_eq!(lines[0], ([0.0, 0.0], [0.0, 0.5]));
        let last_x = (COUNT - 1) as f32 * 0.01;
        assert_eq!(
            lines[COUNT - 1],
            ([last_x, 0.0], [last_x, 0.5]),
            "the last object keeps its own outline"
        );
    }

    #[test]
    fn a_trace_is_outlined_by_its_polyline() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(0.0, 0.0), point(2.0, 0.0), point(2.0, 1.0)],
            &[],
        );
        let lines = segments(&layer, &layer.objects[0], [0.5, 0.0]);
        assert_eq!(
            lines,
            vec![([0.5, 0.0], [2.5, 0.0]), ([2.5, 0.0], [2.5, 1.0]),],
            "the move preview shifts the same polyline"
        );
    }
    #[test]
    fn a_concave_region_outline_tessellates_without_miter_spikes() {
        let ring = (0..24)
            .map(|i| {
                let a = i as f64 * std::f64::consts::TAU / 24.0;
                let r = if i % 2 == 0 { 10.0 } else { 1.0 };
                point(a.cos() * r, a.sin() * r)
            })
            .collect::<Vec<_>>();
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &ring, &[]);
        let mut board = Board::new();
        board.push(layer);
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 800.0));
        let view = View::new(
            etcharion_render::Camera {
                centre: [0.0, 0.0],
                scale: 4.0,
            },
            rect,
            1.0,
        );
        let shapes = crate::object_marks::highlight_shapes(
            &board,
            &[Hit {
                layer: 0,
                object: 0,
            }],
            &view,
            egui::Color32::YELLOW,
        );
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        let clip = rect.expand(50.0);
        let clipped = shapes
            .into_iter()
            .map(|shape| egui::epaint::ClippedShape {
                clip_rect: clip,
                shape,
            })
            .collect();
        for primitive in ctx.tessellate(clipped, 1.0) {
            if let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive {
                assert!(
                    mesh.vertices.iter().all(|v| clip.contains(v.pos)),
                    "a concave outline vertex escaped the view"
                );
            }
        }
    }
}
