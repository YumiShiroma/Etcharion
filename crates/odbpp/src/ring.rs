//! Splitting a fractured surface contour into simple rings.
//!
//! KiCad writes a copper pour with cutouts as one contour: each hole is joined
//! to its parent boundary by a doubled-back slit, so the path visits the slit's
//! ends twice. The triangulator cannot fill that weakly simple ring, so the
//! repeated vertex closes a loop that becomes a hole ring.

use std::collections::HashMap;

use etcharion_model::Point;

/// Splits a fractured surface contour into its outer ring and its holes.
///
/// The largest closed loop is the outer ring and every other loop, all of
/// opposite turn, becomes a hole. A ring with no repeated vertex, or one with
/// a same-turn loop, is left alone.
pub(crate) fn split_fractured_ring(points: &[Point]) -> Option<(Vec<Point>, Vec<Vec<Point>>)> {
    let mut ring: Vec<Point> = Vec::with_capacity(points.len());
    for &point in points {
        if ring.last() != Some(&point) {
            ring.push(point);
        }
    }
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    if ring.len() < 3 {
        return None;
    }

    let mut stack: Vec<Point> = Vec::with_capacity(ring.len());
    let mut at: HashMap<Point, usize> = HashMap::with_capacity(ring.len());
    let mut rings: Vec<Vec<Point>> = Vec::new();
    let mut repeated = false;
    for point in ring {
        if let Some(&index) = at.get(&point) {
            repeated = true;
            if index + 1 < stack.len() {
                let loop_ring = stack[index..].to_vec();
                if signed_ring_area(&loop_ring) != 0 {
                    rings.push(loop_ring);
                }
            }
            for removed in stack.drain(index + 1..) {
                at.remove(&removed);
            }
        } else {
            at.insert(point, stack.len());
            stack.push(point);
        }
    }
    if !repeated {
        return None;
    }
    if stack.len() >= 3 && signed_ring_area(&stack) != 0 {
        rings.push(stack);
    }
    if rings.len() < 2 {
        return None;
    }
    let mut outer_index = 0usize;
    let mut outer_area = signed_ring_area(&rings[0]).abs();
    for (index, ring) in rings.iter().enumerate().skip(1) {
        let area = signed_ring_area(ring).abs();
        if area > outer_area {
            outer_index = index;
            outer_area = area;
        }
    }
    let outer_turn = signed_ring_area(&rings[outer_index]).is_negative();
    let mut outer = None;
    let mut holes = Vec::with_capacity(rings.len() - 1);
    for (index, ring) in rings.into_iter().enumerate() {
        if index == outer_index {
            outer = Some(ring);
        } else if signed_ring_area(&ring).is_negative() == outer_turn {
            return None;
        } else {
            holes.push(ring);
        }
    }
    outer.map(|outer| (outer, holes))
}

/// Twice the signed area of a closed ring in square nanometres, widened so a
/// huge contour cannot overflow while the turn of a loop is compared.
fn signed_ring_area(ring: &[Point]) -> i128 {
    let mut sum = 0i128;
    let mut previous = match ring.last() {
        Some(point) => *point,
        None => return 0,
    };
    for &point in ring {
        sum += i128::from(previous.x.get()) * i128::from(point.y.get())
            - i128::from(point.x.get()) * i128::from(previous.y.get());
        previous = point;
    }
    sum
}
