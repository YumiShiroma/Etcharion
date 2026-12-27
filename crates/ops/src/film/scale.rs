//! The film scale: every coordinate and every primitive size, per axis.
//!
//! A photoplot and the laminate both change the size of the film in parts per
//! million. Correcting that is not just moving object origins: a pad grows or
//! shrinks with the film, a trace gets wider or narrower, a hole moves and
//! changes its diameter, and a region's outline and holes both move. This pass
//! scales all of them about one datum, so the geometry exported from the board
//! is the geometry that will be etched after the plotter's error is removed.
//!
//! The model has no ellipse aperture and a stroke has one scalar width, so an
//! anisotropic scale uses the exact local axis factor when a shape's rotation
//! is a multiple of 90°, exact point scaling for outlines and macro polygons,
//! and the geometric mean for circles, radii and arbitrary rotations. With one
//! scale for both axes (the ordinary film measurement) every family scales
//! exactly.

use etcharion_model::{
    ApertureShape, ArcEdge, ArcSpec, Board, MacroShape, Nm, ObjectKind, ObjectSpec, Point,
};

use super::{Datum, FilmSpec, FilmSummary};
use crate::shapes::{ObjectScratch, rewrite_object};

/// The point the film scale pivots around.
pub(super) fn pivot(board: &Board, datum: Datum) -> Point {
    match datum {
        Datum::Origin => Point::new(Nm::ZERO, Nm::ZERO),
        Datum::BoardCentre => board
            .bounds()
            .map_or_else(|| Point::new(Nm::ZERO, Nm::ZERO), |bounds| bounds.centre()),
    }
}

/// Scales every layer around `pivot`, keeping apertures, widths and hints in step.
pub(super) fn scale_layers(
    board: &mut Board,
    spec: &FilmSpec,
    pivot: Point,
    summary: &mut FilmSummary,
) {
    if spec.scale_x_ppm == 0 && spec.scale_y_ppm == 0 {
        return;
    }
    let sx = 1.0 + spec.scale_x_ppm as f64 / 1_000_000.0;
    let sy = 1.0 + spec.scale_y_ppm as f64 / 1_000_000.0;
    let uniform = spec.scale_x_ppm == spec.scale_y_ppm;
    let mut scratch = ObjectScratch::default();
    for layer in &mut board.layers {
        for aperture in layer.apertures.values_mut() {
            aperture.shape = scale_shape(&aperture.shape, sx, sy);
        }
        let count = layer.objects.len();
        for index in 0..count {
            let object = layer.objects[index];
            if object.len == 0 {
                continue;
            }
            let source_arc = object.arc;
            let source_arcs = layer.region_arcs(index).to_vec();
            let width = scaled_width(object.kind, object.width, sx, sy);
            rewrite_object(
                layer,
                index,
                ObjectSpec {
                    kind: object.kind,
                    aperture: object.aperture,
                    width,
                    clear: object.clear,
                },
                |point| scaled_point(point, sx, sy, pivot),
                &mut scratch,
            );
            // An arc hint names a circle. A uniform scale keeps it a circle; an
            // anisotropic one turns the samples into an ellipse, so the hint is
            // dropped rather than left stale against the new points.
            let arc = source_arc.filter(|_| uniform).map(|spec| ArcSpec {
                centre: scaled_point(spec.centre, sx, sy, pivot),
                ..spec
            });
            layer.set_arc(index, arc);
            if uniform && !source_arcs.is_empty() {
                let edges = source_arcs
                    .into_iter()
                    .map(|edge| ArcEdge {
                        spec: ArcSpec {
                            centre: scaled_point(edge.spec.centre, sx, sy, pivot),
                            ..edge.spec
                        },
                        ..edge
                    })
                    .collect();
                layer.set_region_arcs(index, edges);
            }
            summary.objects += 1;
        }
    }
}

fn scaled_point(point: Point, sx: f64, sy: f64, pivot: Point) -> Point {
    let x = pivot.x.get() as f64 + (point.x.get() - pivot.x.get()) as f64 * sx;
    let y = pivot.y.get() as f64 + (point.y.get() - pivot.y.get()) as f64 * sy;
    Point::new(Nm::new(x.round() as i64), Nm::new(y.round() as i64))
}

/// The size a dimension takes, keeping zero at zero and nonzero at least 1 nm.
fn scaled_dimension(value: Nm, scale: f64) -> Nm {
    if value.get() <= 0 {
        Nm::ZERO
    } else {
        Nm::new(((value.get() as f64) * scale).round().max(1.0) as i64)
    }
}

/// Stroke width is scalar in the model; uniform scale is exact, anisotropic
/// uses the geometric mean to preserve pen area.
fn scaled_width(kind: ObjectKind, width: Nm, sx: f64, sy: f64) -> Nm {
    if width.get() <= 0 {
        return width;
    }
    let scale = match kind {
        ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon => (sx * sy).sqrt(),
        _ => return width,
    };
    scaled_dimension(width, scale)
}

/// Local axis scales for a shape whose rotation is a multiple of 90 degrees.
///
/// Returns `None` when the rotation is arbitrary: an anisotropic map of a
/// rotated rectangle is a parallelogram, which the model cannot express as a
/// rectangle, so the caller uses the geometric mean instead.
fn local_scales(rotation: etcharion_model::Deg, sx: f64, sy: f64) -> Option<(f64, f64)> {
    let angle = rotation.get().rem_euclid(180.0);
    if angle.abs() < 1e-6 || (angle - 180.0).abs() < 1e-6 {
        Some((sx, sy))
    } else if (angle - 90.0).abs() < 1e-6 {
        Some((sy, sx))
    } else {
        None
    }
}

fn scales_for(rotation: etcharion_model::Deg, sx: f64, sy: f64) -> (f64, f64) {
    local_scales(rotation, sx, sy).unwrap_or_else(|| {
        let mean = (sx * sy).sqrt();
        (mean, mean)
    })
}

/// Scales one aperture shape about the flash origin.
fn scale_shape(shape: &ApertureShape, sx: f64, sy: f64) -> ApertureShape {
    let mean = (sx * sy).sqrt();
    if let Some(scaled) = scale_simple(shape, sx, sy, mean) {
        return scaled;
    }
    if let Some(scaled) = scale_extra(shape, sx, sy, mean) {
        return scaled;
    }
    match shape {
        ApertureShape::Outline { points } => ApertureShape::Outline {
            points: scale_points(points, sx, sy),
        },
        ApertureShape::Macro { shapes } => ApertureShape::Macro {
            shapes: scale_macro(shapes, sx, sy, mean),
        },
        _ => ApertureShape::Unsupported,
    }
}

/// The width-and-height families whose scale is a short parameter map.
fn scale_simple(shape: &ApertureShape, sx: f64, sy: f64, mean: f64) -> Option<ApertureShape> {
    Some(match shape {
        ApertureShape::Circle { diameter } => ApertureShape::Circle {
            diameter: scaled_dimension(*diameter, mean),
        },
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            corner,
            mirror,
            corner_size,
        } => {
            let (lx, ly) = scales_for(*rotation, sx, sy);
            ApertureShape::Rectangle {
                width: scaled_dimension(*width, lx),
                height: scaled_dimension(*height, ly),
                rotation: *rotation,
                corner: *corner,
                mirror: *mirror,
                corner_size: if corner_size.get() > 0 {
                    scaled_dimension(*corner_size, mean)
                } else {
                    Nm::ZERO
                },
            }
        }
        ApertureShape::Obround {
            width,
            height,
            rotation,
        } => {
            let (lx, ly) = scales_for(*rotation, sx, sy);
            ApertureShape::Obround {
                width: scaled_dimension(*width, lx),
                height: scaled_dimension(*height, ly),
                rotation: *rotation,
            }
        }
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } => {
            let (lx, ly) = scales_for(*rotation, sx, sy);
            ApertureShape::RoundedRectangle {
                width: scaled_dimension(*width, lx),
                height: scaled_dimension(*height, ly),
                radius: scaled_dimension(*radius, mean),
                rotation: *rotation,
            }
        }
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation,
        } => ApertureShape::Polygon {
            diameter: scaled_dimension(*diameter, mean),
            vertices: *vertices,
            rotation: *rotation,
        },
        _ => return None,
    })
}

/// The extra and compound families that are still parameters of the model.
fn scale_extra(shape: &ApertureShape, sx: f64, sy: f64, mean: f64) -> Option<ApertureShape> {
    Some(match shape {
        ApertureShape::HomePlate {
            width,
            height,
            cut,
            corner_radius,
            rotation,
            variant,
        } => {
            let (lx, ly) = scales_for(*rotation, sx, sy);
            ApertureShape::HomePlate {
                width: scaled_dimension(*width, lx),
                height: scaled_dimension(*height, ly),
                cut: scaled_dimension(*cut, mean),
                corner_radius: scaled_dimension(*corner_radius, mean),
                rotation: *rotation,
                variant: *variant,
            }
        }
        ApertureShape::DPack {
            width,
            height,
            gap_x,
            gap_y,
            columns,
            rows,
            corner,
            rotation,
        } => {
            let (lx, ly) = scales_for(*rotation, sx, sy);
            ApertureShape::DPack {
                width: scaled_dimension(*width, lx),
                height: scaled_dimension(*height, ly),
                gap_x: scaled_dimension(*gap_x, lx),
                gap_y: scaled_dimension(*gap_y, ly),
                columns: *columns,
                rows: *rows,
                corner: scaled_dimension(*corner, mean),
                rotation: *rotation,
            }
        }
        ApertureShape::Donut {
            width,
            height,
            thickness,
            rotation,
        } => {
            let (lx, ly) = scales_for(*rotation, sx, sy);
            ApertureShape::Donut {
                width: scaled_dimension(*width, lx),
                height: scaled_dimension(*height, ly),
                thickness: scaled_dimension(*thickness, mean),
                rotation: *rotation,
            }
        }
        ApertureShape::Thermal {
            outer,
            inner,
            spokes,
            spoke_angle,
            gap,
            rotation,
        } => ApertureShape::Thermal {
            outer: scaled_dimension(*outer, mean),
            inner: scaled_dimension(*inner, mean),
            spokes: *spokes,
            spoke_angle: *spoke_angle,
            gap: scaled_dimension(*gap, mean),
            rotation: *rotation,
        },
        _ => return None,
    })
}

fn scale_macro(shapes: &[MacroShape], sx: f64, sy: f64, mean: f64) -> Vec<MacroShape> {
    shapes
        .iter()
        .map(|part| match part {
            MacroShape::Circle { centre, diameter } => MacroShape::Circle {
                centre: scale_origin(*centre, sx, sy),
                diameter: scaled_dimension(*diameter, mean),
            },
            MacroShape::Rectangle {
                centre,
                width,
                height,
                rotation,
            } => {
                let (lx, ly) = scales_for(*rotation, sx, sy);
                MacroShape::Rectangle {
                    centre: scale_origin(*centre, sx, sy),
                    width: scaled_dimension(*width, lx),
                    height: scaled_dimension(*height, ly),
                    rotation: *rotation,
                }
            }
            MacroShape::Polygon { points } => MacroShape::Polygon {
                points: scale_points(points, sx, sy),
            },
        })
        .collect()
}

/// Points of an outline or macro polygon scale about the aperture's own origin.
fn scale_points(points: &[Point], sx: f64, sy: f64) -> Vec<Point> {
    points
        .iter()
        .map(|point| scale_origin(*point, sx, sy))
        .collect()
}

fn scale_origin(point: Point, sx: f64, sy: f64) -> Point {
    Point::new(
        Nm::new((point.x.get() as f64 * sx).round() as i64),
        Nm::new((point.y.get() as f64 * sy).round() as i64),
    )
}
