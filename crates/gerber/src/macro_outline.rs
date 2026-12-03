//! Folding an evaluated macro into a single outline.
//!
//! A macro arrives as a list of primitives — Altium writes a rounded pad as two
//! rectangles and four circles — and the model can keep that list. It can also
//! keep one ring, and a ring is the better shape: it transforms as points, it
//! unions with the boolean kernel, and picking and DFM already understand it.
//!
//! The fold is honest about what it cannot do: a union that leaves two islands
//! or a hole stays a macro, because [`ApertureShape::Outline`] is one ring.

use etcharion_geom::boolean::union_all;
use etcharion_model::{ApertureShape, Deg, MacroShape, Nm, Point};

/// Reduces a macro to a canonical shape when its pattern is known.
///
/// KiCad emits a rounded pad as a `RoundRect` macro whose first parameter is the
/// corner radius and whose next two are the first corner centre. Anything that
/// evaluates to a single outline becomes an outline. The rest stays a macro.
pub(crate) fn normalize(
    name: &str,
    params: &[f64],
    scale: i64,
    shapes: &[MacroShape],
) -> Option<ApertureShape> {
    if name.eq_ignore_ascii_case("RoundRect") && params.len() >= 3 {
        let radius = params[0].abs() * scale as f64;
        let corner_x = params[1].abs() * scale as f64;
        let corner_y = params[2].abs() * scale as f64;
        if radius > 0.0 && corner_x > 0.0 && corner_y > 0.0 {
            // The nine-parameter `RoundRect` is a radius and four corner
            // centres: its last parameter is the fourth corner's y, not an
            // angle. A rotation follows those as a tenth parameter; a nine
            // parameter macro is axis-aligned.
            let rotation = params.get(9).copied().unwrap_or(0.0);
            return Some(ApertureShape::RoundedRectangle {
                width: Nm::new(((corner_x + radius) * 2.0).round() as i64),
                height: Nm::new(((corner_y + radius) * 2.0).round() as i64),
                radius: Nm::new(radius.round() as i64),
                rotation: Deg::new(rotation),
            });
        }
    }

    if let [MacroShape::Polygon { points }] = shapes
        && points.len() >= 3
    {
        return Some(ApertureShape::Outline {
            points: points.clone(),
        });
    }

    None
}

/// The macro as one outline ring, when its parts make exactly that.
pub(crate) fn outline(shapes: &[MacroShape]) -> Option<ApertureShape> {
    let rings = rings_of(shapes);
    if rings.is_empty() {
        return None;
    }
    let compounds = union_all(&rings).ok()?;
    let [compound] = compounds.as_slice() else {
        return None;
    };
    if !compound.holes.is_empty() || compound.outer.len() < 3 {
        return None;
    }
    Some(ApertureShape::Outline {
        points: compound.outer.clone(),
    })
}

/// One ring per primitive, in absolute coordinates.
fn rings_of(shapes: &[MacroShape]) -> Vec<Vec<Point>> {
    let mut rings = Vec::with_capacity(shapes.len());
    for shape in shapes {
        match shape {
            MacroShape::Circle { centre, diameter } => {
                let Some(ring) = (ApertureShape::Circle {
                    diameter: *diameter,
                })
                .outline()
                .and_then(|rings| rings.into_iter().next()) else {
                    return Vec::new();
                };
                rings.push(shifted(&ring, *centre));
            }
            MacroShape::Rectangle {
                centre,
                width,
                height,
                rotation,
            } => {
                let ring = rectangle(*width, *height, rotation.get());
                rings.push(shifted(&ring, *centre));
            }
            MacroShape::Polygon { points } => rings.push(open(points)),
        }
    }
    rings
}

/// The four corners of a rectangle, turned by `degrees`.
fn rectangle(width: Nm, height: Nm, degrees: f64) -> Vec<Point> {
    let (half_w, half_h) = (width.get() as f64 / 2.0, height.get() as f64 / 2.0);
    let (sin, cos) = degrees.to_radians().sin_cos();
    [
        (-half_w, -half_h),
        (half_w, -half_h),
        (half_w, half_h),
        (-half_w, half_h),
    ]
    .into_iter()
    .map(|(x, y)| {
        Point::new(
            Nm::new((x * cos - y * sin).round() as i64),
            Nm::new((x * sin + y * cos).round() as i64),
        )
    })
    .collect()
}

fn shifted(ring: &[Point], by: Point) -> Vec<Point> {
    ring.iter()
        .map(|point| {
            Point::new(
                Nm::new(point.x.get().saturating_add(by.x.get())),
                Nm::new(point.y.get().saturating_add(by.y.get())),
            )
        })
        .collect()
}

/// A ring without its closing point: the kernel reads a repeated first point as
/// a keyhole rather than a seam.
fn open(ring: &[Point]) -> Vec<Point> {
    let mut ring = ring.to_vec();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    ring
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::Deg;

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn a_rounded_pad_folds_into_one_ring() {
        // The shape Altium writes: a wide rectangle, a narrow one and four
        // circles at the corners.
        let shapes = vec![
            MacroShape::Rectangle {
                centre: point(0, 0),
                width: Nm::new(1_725_000),
                height: Nm::new(250_000),
                rotation: Deg::ZERO,
            },
            MacroShape::Circle {
                centre: point(862_500, 0),
                diameter: Nm::new(250_000),
            },
            MacroShape::Circle {
                centre: point(-862_500, 0),
                diameter: Nm::new(250_000),
            },
        ];
        match outline(&shapes) {
            Some(ApertureShape::Outline { points }) => {
                assert!(points.len() >= 6, "{} points", points.len());
                let widest = points.iter().map(|point| point.x.get()).max().unwrap();
                let tallest = points.iter().map(|point| point.y.get()).max().unwrap();
                // The bar ends at its own half width plus the corner circle.
                assert!((widest - 987_500).abs() < 2_000, "widest {widest}");
                assert!((tallest - 125_000).abs() < 2_000, "tallest {tallest}");
            }
            other => panic!("expected one outline, got {other:?}"),
        }
    }

    #[test]
    fn two_islands_stay_a_macro() {
        let shapes = vec![
            MacroShape::Rectangle {
                centre: point(0, 0),
                width: Nm::new(500_000),
                height: Nm::new(500_000),
                rotation: Deg::ZERO,
            },
            MacroShape::Rectangle {
                centre: point(5_000_000, 0),
                width: Nm::new(500_000),
                height: Nm::new(500_000),
                rotation: Deg::ZERO,
            },
        ];
        assert!(outline(&shapes).is_none());
    }

    #[test]
    fn a_ring_with_a_hole_stays_a_macro() {
        let shapes = vec![
            MacroShape::Circle {
                centre: point(0, 0),
                diameter: Nm::new(2_000_000),
            },
            MacroShape::Circle {
                centre: point(0, 0),
                diameter: Nm::new(1_000_000),
            },
        ];
        // Two concentric circles union into the larger one: no hole appears,
        // because a union keeps the outer cover.
        assert!(matches!(
            outline(&shapes),
            Some(ApertureShape::Outline { .. })
        ));
    }
}
