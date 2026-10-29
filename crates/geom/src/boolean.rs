//! Boolean operations on rings.
//!
//! The kernel speaks rings, not apertures: that is the contract from ADR 0004,
//! and it is why a new aperture type never touches this file. Coordinates are
//! canonical nanometres, so the result is exact and reproducible; the overlay
//! engine works in integers for the same reason.
//!
//! A result is a list of [`Compound`]s, each an outer ring plus its holes,
//! because a boolean of two pads can leave a hole and flattening that would lose
//! information.

use etcharion_model::{BBox, Nm, Point, Ring};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay::Overlay;
use i_overlay::core::single::SingleIntOverlay;
use i_shape::int::IntPoint;
use thiserror::Error;

/// Which boolean to apply.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BooleanOp {
    /// Everything covered by either input.
    Union,
    /// What the subject covers and the clip does not.
    Subtract,
    /// What both cover.
    Intersect,
}

/// A filled area: one outer ring and the holes inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Compound {
    /// Outer ring, counter-clockwise.
    pub outer: Ring,
    /// Holes, clockwise.
    pub holes: Vec<Ring>,
}

/// A failure raised by the kernel.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum GeomError {
    /// A coordinate does not fit the kernel's integer range.
    #[error("coordinate {0} nm is outside the supported range")]
    OutOfRange(i64),
    /// The stroker refused the path.
    #[error("cannot stroke the path: {0}")]
    Stroke(String),
}

/// Expands a polyline into the area a round-capped stroke covers.
///
/// This is how a Gerber trace becomes geometry: the canonical model keeps the
/// centreline and the width, and a pour needs the copper the stroke actually
/// covers. Caps and joins are round, matching how the stroke is drawn.
///
/// # Errors
///
/// Returns [`GeomError`] for a coordinate outside the integer range or a path the
/// stroker rejects.
pub fn stroke(path: &[Point], width: Nm) -> Result<Vec<Compound>, GeomError> {
    use i_overlay::mesh::int::arc::ArcOptions;
    use i_overlay::mesh::int::stroke::offset::IntStrokeOffset;
    use i_overlay::mesh::int::style::{IntLineCap, IntLineJoin, IntStrokeStyle};

    let width = width.get();
    if width <= 1 || path.len() < 2 {
        return Ok(Vec::new());
    }

    let mut points = Vec::with_capacity(path.len());
    for point in path {
        points.push(IntPoint::new(
            narrow(point.x.get())?,
            narrow(point.y.get())?,
        ));
    }

    let mut style = IntStrokeStyle::new(narrow(width)?);
    let arc = ArcOptions::default();
    style.start_cap = IntLineCap::Round(arc);
    style.end_cap = IntLineCap::Round(arc);
    style.join = IntLineJoin::Round(arc);

    let shapes = points
        .stroke(&style, false)
        .map_err(|error| GeomError::Stroke(format!("{error:?}")))?;
    Ok(shapes.into_iter().filter_map(from_int).collect())
}

/// Applies a boolean to two ring sets.
///
/// # Errors
///
/// Returns [`GeomError::OutOfRange`] when a coordinate exceeds the kernel's
/// integer width. Boards are millimetres, so this only fires on nonsense input.
pub fn boolean(subject: &[Ring], clip: &[Ring], op: BooleanOp) -> Result<Vec<Compound>, GeomError> {
    let subject = to_int(subject)?;
    let clip = to_int(clip)?;

    let shapes = match op {
        // Union of the subject with nothing is the subject's own outline, with
        // overlapping contours resolved.
        BooleanOp::Union if clip.is_empty() => Overlay::from_subj(&subject).overlay(
            i_overlay::core::overlay_rule::OverlayRule::Subject,
            FillRule::NonZero,
        ),
        _ => {
            let rule = match op {
                BooleanOp::Union => i_overlay::core::overlay_rule::OverlayRule::Union,
                BooleanOp::Subtract => i_overlay::core::overlay_rule::OverlayRule::Difference,
                BooleanOp::Intersect => i_overlay::core::overlay_rule::OverlayRule::Intersect,
            };
            subject.overlay(&clip, rule, FillRule::NonZero)
        }
    };

    Ok(shapes.into_iter().filter_map(from_int).collect())
}

/// Applies an operation in place of a single-layer union.
///
/// # Errors
///
/// Returns [`GeomError`] under the same conditions as [`boolean`].
pub fn union_all(rings: &[Ring]) -> Result<Vec<Compound>, GeomError> {
    boolean(rings, &[], BooleanOp::Union)
}

fn to_int(rings: &[Ring]) -> Result<Vec<Vec<IntPoint<i32>>>, GeomError> {
    let mut result = Vec::with_capacity(rings.len());
    for ring in rings {
        if ring.len() < 3 {
            continue;
        }
        let mut contour = Vec::with_capacity(ring.len());
        for point in ring {
            contour.push(IntPoint::new(
                narrow(point.x.get())?,
                narrow(point.y.get())?,
            ));
        }
        result.push(contour);
    }
    Ok(result)
}

fn narrow(value: i64) -> Result<i32, GeomError> {
    i32::try_from(value).map_err(|_| GeomError::OutOfRange(value))
}

fn from_int(shape: Vec<Vec<IntPoint<i32>>>) -> Option<Compound> {
    let mut contours = shape.into_iter().map(|contour| {
        contour
            .into_iter()
            .map(|point| Point::new(Nm::new(i64::from(point.x)), Nm::new(i64::from(point.y))))
            .collect::<Ring>()
    });

    let mut outer = normalize(contours.next()?);
    if outer.len() < 3 {
        return None;
    }
    // The overlay returns the outer ring first; make its winding canonical.
    if signed_area(&outer) < 0 {
        outer.reverse();
    }

    let holes = contours
        .filter_map(|hole| {
            let mut ring = normalize(hole);
            if ring.len() < 3 {
                return None;
            }
            if signed_area(&ring) > 0 {
                ring.reverse();
            }
            Some(ring)
        })
        .collect();

    Some(Compound { outer, holes })
}

/// Drops repeated points and rotates the ring to its smallest point.
fn normalize(mut ring: Ring) -> Ring {
    ring.dedup();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    if let Some(index) = ring
        .iter()
        .enumerate()
        .min_by_key(|(_, point)| (point.x.get(), point.y.get()))
        .map(|(index, _)| index)
    {
        ring.rotate_left(index);
    }
    ring
}

/// Twice the signed area; positive means counter-clockwise.
#[must_use]
pub fn signed_area(ring: &[Point]) -> i128 {
    let mut total: i128 = 0;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        total += i128::from(a.x.get()) * i128::from(b.y.get())
            - i128::from(b.x.get()) * i128::from(a.y.get());
    }
    total
}

/// Absolute area in square nanometres.
#[must_use]
pub fn area(ring: &[Point]) -> i128 {
    signed_area(ring).abs() / 2
}

/// Bounds of a set of compounds.
#[must_use]
pub fn bounds(compounds: &[Compound]) -> Option<BBox> {
    let mut result: Option<BBox> = None;
    for compound in compounds {
        for point in compound.outer.iter().chain(compound.holes.iter().flatten()) {
            let boxed = BBox::from_point(*point);
            result = Some(match result {
                Some(current) => current.union(&boxed),
                None => boxed,
            });
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn ring(points: &[(i64, i64)]) -> Ring {
        points
            .iter()
            .map(|(x, y)| Point::new(Nm::new(*x), Nm::new(*y)))
            .collect()
    }

    fn square(x: i64, y: i64, size: i64) -> Ring {
        ring(&[(x, y), (x + size, y), (x + size, y + size), (x, y + size)])
    }

    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(32))]

        #[test]
        fn every_boolean_is_deterministic_and_respects_area(
            ax in -1_000_000i64..1_000_000,
            ay in -1_000_000i64..1_000_000,
            a_size in 1i64..1_000_000,
            bx in -1_000_000i64..1_000_000,
            by in -1_000_000i64..1_000_000,
            b_size in 1i64..1_000_000,
        ) {
            let a = square(ax, ay, a_size);
            let b = square(bx, by, b_size);
            let a_area = area(&a);
            let b_area = area(&b);
            for op in [BooleanOp::Union, BooleanOp::Intersect, BooleanOp::Subtract] {
                let first = boolean(
                    std::slice::from_ref(&a),
                    std::slice::from_ref(&b),
                    op,
                )
                .expect("geometry");
                let second = boolean(
                    std::slice::from_ref(&a),
                    std::slice::from_ref(&b),
                    op,
                )
                .expect("geometry");
                prop_assert_eq!(&first, &second, "same input, different result: {:?}", op);

                let total: i128 = first
                    .iter()
                    .map(|compound| {
                        area(&compound.outer)
                            - compound.holes.iter().map(|hole| area(hole)).sum::<i128>()
                    })
                    .sum();
                match op {
                    BooleanOp::Union => prop_assert!(total >= a_area.max(b_area)),
                    BooleanOp::Intersect => prop_assert!(total <= a_area.min(b_area)),
                    BooleanOp::Subtract => prop_assert!(total <= a_area),
                }
            }
        }
    }

    #[test]
    fn union_of_offset_squares_is_one_compound() {
        let result = boolean(
            &[square(0, 0, 100)],
            &[square(50, 0, 100)],
            BooleanOp::Union,
        )
        .unwrap();
        assert_eq!(result.len(), 1);
        // 100x100 + 100x100 - 50x100 overlap.
        assert_eq!(area(&result[0].outer), 15_000);
    }

    #[test]
    fn subtraction_inside_leaves_a_hole() {
        let result = boolean(
            &[square(0, 0, 100)],
            &[square(25, 25, 50)],
            BooleanOp::Subtract,
        )
        .unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(area(&result[0].outer), 10_000);
        assert_eq!(result[0].holes.len(), 1);
        // Inner rings wind the other way.
        assert!(signed_area(&result[0].holes[0]) < 0);
    }

    #[test]
    fn intersection_is_the_overlap() {
        let result = boolean(
            &[square(0, 0, 100)],
            &[square(50, 50, 100)],
            BooleanOp::Intersect,
        )
        .unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(area(&result[0].outer), 2_500);
    }

    #[test]
    fn disjoint_union_keeps_both() {
        let result = boolean(&[square(0, 0, 10)], &[square(100, 0, 10)], BooleanOp::Union).unwrap();
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn a_subject_wide_union_collapses_overlaps() {
        let result = union_all(&[square(0, 0, 100), square(50, 50, 100)]).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(area(&result[0].outer), 17_500);
    }

    #[test]
    fn coordinates_outside_the_kernel_range_are_rejected() {
        let huge = ring(&[(0, 0), (i64::from(i32::MAX) + 10, 0), (0, 10)]);
        assert!(matches!(
            boolean(&[huge], &[], BooleanOp::Union),
            Err(GeomError::OutOfRange(_))
        ));
    }

    #[test]
    fn a_stroke_covers_the_trace_and_its_caps() {
        let path = [
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(10_000_000), Nm::new(0)),
        ];
        let compounds = stroke(&path, Nm::new(1_000_000)).unwrap();
        assert_eq!(compounds.len(), 1);

        let covered = area(&compounds[0].outer) as f64 / 1e12;
        // 10 mm of body plus two half-discs of radius 0.5 mm.
        let expected = 10.0 + std::f64::consts::PI * 0.25;
        // The round caps are polylines, so the area sits slightly inside the true circle.
        assert!((covered - expected).abs() < 0.1, "covered {covered}");
    }

    #[test]
    fn a_zero_width_trace_strokes_to_nothing() {
        let path = [
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(10), Nm::new(0)),
        ];
        assert!(stroke(&path, Nm::ZERO).unwrap().is_empty());
    }

    #[test]
    fn the_result_starts_at_its_smallest_point() {
        let result = boolean(&[square(10, 20, 10)], &[], BooleanOp::Union).unwrap();
        let first = result[0].outer[0];
        assert_eq!(first, Point::new(Nm::new(10), Nm::new(20)));
    }
}
