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
use i_overlay::i_float::int::angle::Angle;
use i_overlay::mesh::int::arc::ArcOptions;
use i_overlay::mesh::int::stroke::offset::IntStrokeOffset;
use i_overlay::mesh::int::style::{IntLineCap, IntLineJoin, IntStrokeStyle};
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

/// A joint fine enough that a corner of the growth reads as a corner.
const GROWTH_ARC: ArcOptions = ArcOptions {
    // A 64th of a turn: the stroker's default join, the tighter half of it.
    max_step: Angle::from_bits(1 << 28),
    rotation_precision: 32,
};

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
    stroke_with(path, width, ArcOptions::default())
}

/// Strokes a path with a chosen arc resolution.
///
/// A region's growth uses a finer fan than a trace does: its radius is the
/// growth itself, a few micrometres, and the default join would cut the corner
/// so coarsely that the area would come out visibly short.
fn stroke_with(path: &[Point], width: Nm, arc: ArcOptions) -> Result<Vec<Compound>, GeomError> {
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
    style.start_cap = IntLineCap::Round(arc);
    style.end_cap = IntLineCap::Round(arc);
    style.join = IntLineJoin::Round(arc);

    let shapes = points
        .stroke(&style, false)
        .map_err(|error| GeomError::Stroke(format!("{error:?}")))?;
    Ok(shapes.into_iter().filter_map(from_int).collect())
}

/// Grows a filled region by `offset` on every side.
///
/// The outward offset of a polygon is the sum of the polygon and a disc of the
/// same radius, and that is a stroke of the polygon's own boundary at double the
/// growth unioned back onto it: the stroke covers the ring the growth adds, its
/// round joins put the disc at every convex corner, and the union removes the
/// self-intersections the growth creates in concave ones.
///
/// Holes are not shrunk: a compound whose hole is narrower than the growth needs
/// the eroded form, which this kernel does not have yet.
///
/// # Errors
///
/// Returns [`GeomError`] when a coordinate or the stroke does not fit the
/// kernel's integer range.
pub fn grow(ring: &[Point], offset: Nm) -> Result<Vec<Compound>, GeomError> {
    let growth = offset.get();
    if growth <= 0 || ring.len() < 3 {
        return Ok(Vec::new());
    }
    let mut boundary = ring.to_vec();
    if boundary.first() == boundary.last() {
        boundary.pop();
    }
    // The union resolves by winding, so the ring must be counter-clockwise.
    if signed_area(&boundary) < 0 {
        boundary.reverse();
    }
    boundary.push(boundary[0]);

    let mut rings = vec![boundary[..boundary.len() - 1].to_vec()];
    for compound in stroke_with(&boundary, Nm::new(growth * 2), GROWTH_ARC)? {
        rings.push(compound.outer);
        rings.extend(compound.holes);
    }
    union_all(&rings)
}

/// Shrinks a filled region by `offset` on every side.
///
/// Erosion is the growth of the complement, and the ring a boundary erodes is
/// the band of width `2 × offset` centred on that boundary: take the band away
/// and what is left is the region with its edge pulled in. Corners come out
/// rounded, which is what the physics says — the etchant eats with the same
/// radius in every direction.
///
/// # Errors
///
/// Returns [`GeomError`] when a coordinate or the stroke does not fit the
/// kernel's integer range.
pub fn shrink(ring: &[Point], offset: Nm) -> Result<Vec<Compound>, GeomError> {
    let erosion = offset.get();
    if erosion <= 0 || ring.len() < 3 {
        return Ok(Vec::new());
    }
    let mut boundary = ring.to_vec();
    if boundary.first() == boundary.last() {
        boundary.pop();
    }
    if signed_area(&boundary) < 0 {
        boundary.reverse();
    }
    boundary.push(boundary[0]);

    let mut clip = Vec::new();
    for compound in stroke_with(&boundary, Nm::new(erosion * 2), GROWTH_ARC)? {
        clip.push(compound.outer);
        clip.extend(compound.holes);
    }
    if clip.is_empty() {
        return Ok(Vec::new());
    }
    let subject = ring.to_vec();
    boolean(&[subject], &clip, BooleanOp::Subtract)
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

    #[test]
    fn growing_a_square_adds_the_ring_and_the_corners() {
        // One millimetre square, grown by a quarter: the area is 1 mm² + the
        // 4 × 0.25 mm ring + the four round corners, 2.196 mm² in all.
        let grown = grow(&square(0, 0, 1_000_000), Nm::new(250_000)).expect("grows");
        assert_eq!(grown.len(), 1, "one island");
        let area = area(&grown[0].outer) as f64 / 1e12;
        assert!((area - 2.196).abs() < 0.01, "area is {area}");
        let boxed = bounds(&grown).expect("bounds");
        assert_eq!(boxed.width().get(), 1_500_000);
        assert_eq!(boxed.height().get(), 1_500_000);
    }

    #[test]
    fn a_concave_corner_is_filled_rather_than_crossed() {
        // An L: the inner corner is concave, and the growth must fill it
        // instead of leaving the miter crossing itself.
        let l_shape = ring(&[
            (0, 0),
            (2_000_000, 0),
            (2_000_000, 1_000_000),
            (1_000_000, 1_000_000),
            (1_000_000, 2_000_000),
            (0, 2_000_000),
        ]);
        let grown = grow(&l_shape, Nm::new(300_000)).expect("grows");
        assert_eq!(grown.len(), 1, "the growth keeps one island");
        assert!(grown[0].holes.is_empty(), "and leaves no hole behind");
        let boxed = bounds(&grown).expect("bounds");
        assert_eq!(boxed.width().get(), 2_600_000, "300 µm a side");
        assert_eq!(boxed.height().get(), 2_600_000);
        // The perimeter ring is 1.8 mm²; the corners add their share of discs,
        // convex ones outward and the reflex one in the notch.
        let area = area(&grown[0].outer) as f64 / 1e12;
        assert!((5.0..5.8).contains(&area), "area is {area}");
    }

    #[test]
    fn a_gap_narrower_than_the_growth_closes() {
        // Two squares joined by a hairline: growing by more than half the gap
        // must weld them into one island.
        let dumbbell = ring(&[
            (0, 0),
            (1_000_000, 0),
            (1_000_000, 1_000_000),
            (2_000_000, 1_000_000),
            (2_000_000, 2_000_000),
            (1_000_000, 2_000_000),
            (1_000_000, 1_000_000),
        ]);
        let grown = grow(&dumbbell, Nm::new(200_000)).expect("grows");
        assert!(!grown.is_empty());
        assert!(grown[0].holes.is_empty(), "no sliver hole is left");
    }

    #[test]
    fn shrinking_a_square_pulls_the_edge_in() {
        // Half a millimetre square out of a one millimetre one. The inner side
        // of the band meets at a miter, so the corner stays sharp: the growth
        // rounds its corners and the erosion keeps them. At the radii a film
        // pass uses — micrometres — the difference is under a square micron a
        // corner, and a miter is what a plotter would draw for a straight edge.
        let shrunk = shrink(&square(0, 0, 1_000_000), Nm::new(250_000)).expect("shrinks");
        assert_eq!(shrunk.len(), 1, "one island");
        let boxed = bounds(&shrunk).expect("bounds");
        assert_eq!(boxed.width().get(), 500_000, "250 µm a side");
        assert_eq!(boxed.height().get(), 500_000);
        let area = area(&shrunk[0].outer) as f64 / 1e12;
        assert!((area - 0.25).abs() < 0.01, "area is {area}");
    }

    #[test]
    fn shrinking_past_the_width_erases_the_region() {
        // A square narrower than twice the erosion has nothing left.
        let sliver = ring(&[(0, 0), (400_000, 0), (400_000, 400_000), (0, 400_000)]);
        let gone = shrink(&sliver, Nm::new(300_000)).expect("shrinks");
        assert!(gone.is_empty(), "nothing survives: {gone:?}");
    }

    #[test]
    fn nothing_shrinks_by_nothing() {
        assert!(
            shrink(&square(0, 0, 1_000_000), Nm::ZERO)
                .expect("shrinks")
                .is_empty()
        );
    }

    #[test]
    fn nothing_grows_by_nothing() {
        assert!(
            grow(&square(0, 0, 1_000_000), Nm::ZERO)
                .expect("grows")
                .is_empty()
        );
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
