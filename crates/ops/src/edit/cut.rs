//! Cutting a trace so the two sides no longer touch.

use super::*;

/// Cuts `object` at the point nearest `at`, leaving a clear gap.
///
/// The gap is measured between the copper edges; the centreline ends are
/// separated by the gap plus the stroke width so the round caps do not touch.
/// The first part keeps the object index; the second is appended, so undo can
/// restore the first and truncate the second. A cut is only defined for a trace
/// or an arc, and the gap must leave at least two points on each side.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`], [`EditError::NoObject`] or
/// [`EditError::InvalidCut`].
pub fn cut_trace(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    object_index: usize,
    at: Point,
    gap: Nm,
) -> Result<usize, EditError> {
    if gap.get() <= 0 {
        return Err(EditError::InvalidCut);
    }
    let (layer, before) = capture_in(board, layer_index, object_index)?;
    if !matches!(before.object.kind, ObjectKind::Trace | ObjectKind::Arc) || before.points.len() < 2
    {
        return Err(EditError::InvalidCut);
    }
    let Some((segment, cut)) = nearest_segment(&before.points, at) else {
        return Err(EditError::InvalidCut);
    };
    // The requested gap is the empty distance between the copper edges, not
    // between the centreline ends: each round cap reaches half the stroke width
    // past its end, so the centreline ends must be `gap + width` apart.
    let cut_gap = gap.get().saturating_add(before.object.width.get().max(0));
    // A closed ring is opened, not split: cutting it once leaves one path that
    // starts after the gap and ends before it, all the way round the seam.
    if before.points.len() >= 3 && before.points.first() == before.points.last() {
        let opened =
            open_ring(&before.points, segment, cut, cut_gap).ok_or(EditError::InvalidCut)?;
        let base_len = layer.objects.len();
        let after = Snapshot {
            object: before.object,
            points: opened,
            holes: Vec::new(),
        };
        let layer = &mut board.layers[layer_index];
        after.restore(layer, object_index);
        history.push(Commit {
            label: "open ring".to_owned(),
            changes: vec![Change {
                layer: layer_index,
                object: object_index,
                before,
                after,
            }],
            base_len: vec![(layer_index, base_len)],
            ..Commit::default()
        });
        return Ok(1);
    }
    let (first, second) =
        split_points(&before.points, segment, cut, cut_gap).ok_or(EditError::InvalidCut)?;

    let base_len = layer.objects.len();
    let after = Snapshot {
        object: before.object,
        points: first,
        holes: Vec::new(),
    };
    let layer = &mut board.layers[layer_index];
    after.restore(layer, object_index);
    let appended = layer.add_object_with_polarity(
        before.object.kind,
        before.object.aperture,
        before.object.width,
        &second,
        &[],
        before.object.clear,
    );
    let appended_index = layer.objects.len() - 1;
    layer.assign_attributes(appended_index, before.object.attributes);

    history.push(Commit {
        label: "cut trace".to_owned(),
        changes: vec![Change {
            layer: layer_index,
            object: object_index,
            before,
            after,
        }],
        base_len: vec![(layer_index, base_len)],
        added: vec![Added {
            layer: layer_index,
            object: appended,
            points: second,
            holes: Vec::new(),
        }],
        ..Commit::default()
    });
    Ok(2)
}

/// Cuts a filled region along a line, leaving a gap as wide as `gap`.
///
/// The cut is a stroke of that width between `from` and `to`, extended past
/// both ends so it reaches the outline even when the clicks land inside the
/// region. The first piece keeps the object index and the rest are appended, so
/// undo restores the first and truncates the others.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`], [`EditError::NoObject`] or
/// [`EditError::InvalidCut`] when the object is not a region or the line does
/// not divide it into at least two pieces.
pub fn cut_region(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    object_index: usize,
    from: Point,
    to: Point,
    gap: Nm,
) -> Result<usize, EditError> {
    if gap.get() <= 0 {
        return Err(EditError::InvalidCut);
    }
    let (layer, before) = capture_in(board, layer_index, object_index)?;
    if before.object.kind != ObjectKind::Region || before.points.len() < 3 {
        return Err(EditError::InvalidCut);
    }
    let subject = region_rings(&before)?;
    let clip = cut_clip(&before.points, from, to, gap)?;
    let parts =
        etcharion_geom::boolean::boolean(&subject, &clip, etcharion_geom::BooleanOp::Subtract)
            .map_err(|_| EditError::InvalidCut)?;
    if parts.len() < 2 {
        // The line did not cross the region, or the gap swallowed an end.
        return Err(EditError::InvalidCut);
    }

    let base_len = layer.objects.len();
    let first = &parts[0];
    let after = Snapshot {
        object: before.object,
        points: first.outer.clone(),
        holes: first.holes.clone(),
    };
    let layer = &mut board.layers[layer_index];
    after.restore(layer, object_index);
    let mut added = Vec::with_capacity(parts.len() - 1);
    for part in &parts[1..] {
        let object = layer.add_object_with_polarity(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &part.outer,
            &part.holes.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            before.object.clear,
        );
        let index = layer.objects.len() - 1;
        layer.assign_attributes(index, before.object.attributes);
        added.push(Added {
            layer: layer_index,
            object,
            points: part.outer.clone(),
            holes: part.holes.clone(),
        });
    }
    history.push(Commit {
        label: "cut region".to_owned(),
        changes: vec![Change {
            layer: layer_index,
            object: object_index,
            before,
            after,
        }],
        base_len: vec![(layer_index, base_len)],
        added,
        ..Commit::default()
    });
    Ok(parts.len())
}

/// The region's outline and holes as one ring set the kernel can subtract from.
pub(super) fn region_rings(before: &Snapshot) -> Result<Vec<Vec<Point>>, EditError> {
    let refused = |_: etcharion_geom::GeomError| EditError::InvalidCut;
    let compound = if before.holes.is_empty() {
        etcharion_geom::boolean::union_all(std::slice::from_ref(&before.points)).map_err(refused)?
    } else {
        etcharion_geom::boolean::boolean(
            std::slice::from_ref(&before.points),
            &before.holes,
            etcharion_geom::BooleanOp::Subtract,
        )
        .map_err(refused)?
    };
    if compound.is_empty() {
        return Err(EditError::InvalidCut);
    }
    Ok(compound
        .iter()
        .flat_map(|part| std::iter::once(part.outer.clone()).chain(part.holes.iter().cloned()))
        .collect())
}

/// The stroke the cut removes, extended past the region on both sides.
pub(super) fn cut_clip(
    points: &[Point],
    from: Point,
    to: Point,
    gap: Nm,
) -> Result<Vec<Vec<Point>>, EditError> {
    let dx = (to.x.get() - from.x.get()) as f64;
    let dy = (to.y.get() - from.y.get()) as f64;
    let length = dx.hypot(dy);
    if length < 1.0 {
        return Err(EditError::InvalidCut);
    }
    // The slit must leave the region on both sides whichever way it runs, so
    // the extension is the region's own diagonal plus the gap: a click inside
    // the region then still produces a cut that crosses it.
    let extent = Extent::of(points);
    let diagonal =
        ((extent.max_x - extent.min_x) as f64).hypot((extent.max_y - extent.min_y) as f64);
    let reach = gap.get() as f64 + diagonal;
    let (ux, uy) = (dx / length, dy / length);
    let start = Point::new(
        Nm::new((from.x.get() as f64 - ux * reach).round() as i64),
        Nm::new((from.y.get() as f64 - uy * reach).round() as i64),
    );
    let end = Point::new(
        Nm::new((to.x.get() as f64 + ux * reach).round() as i64),
        Nm::new((to.y.get() as f64 + uy * reach).round() as i64),
    );
    let slit =
        etcharion_geom::boolean::stroke(&[start, end], gap).map_err(|_| EditError::InvalidCut)?;
    Ok(slit.into_iter().map(|part| part.outer).collect())
}

/// Opens a closed ring around a gap centred on `cut`.
///
/// The path starts just after the gap, runs on through the seam and stops just
/// before it, so the ring loses exactly the gap and nothing else.
fn open_ring(points: &[Point], segment: usize, cut: Point, gap: i64) -> Option<Vec<Point>> {
    let a = points[segment];
    let b = *points.get(segment + 1)?;
    let dx = (b.x.get() - a.x.get()) as f64;
    let dy = (b.y.get() - a.y.get()) as f64;
    let length = dx.hypot(dy);
    if length < 1.0 {
        return None;
    }
    let (ux, uy) = (dx / length, dy / length);
    let half = gap as f64 / 2.0;
    let clamp = |point: Point| {
        let along = ((point.x.get() - a.x.get()) as f64 * ux
            + (point.y.get() - a.y.get()) as f64 * uy)
            .clamp(0.0, length);
        Point::new(
            Nm::new((a.x.get() as f64 + ux * along).round() as i64),
            Nm::new((a.y.get() as f64 + uy * along).round() as i64),
        )
    };
    let left = clamp(Point::new(
        Nm::new((cut.x.get() as f64 - ux * half).round() as i64),
        Nm::new((cut.y.get() as f64 - uy * half).round() as i64),
    ));
    let right = clamp(Point::new(
        Nm::new((cut.x.get() as f64 + ux * half).round() as i64),
        Nm::new((cut.y.get() as f64 + uy * half).round() as i64),
    ));

    // The ring repeats its first point at the end; walk the unique vertices only.
    let unique = points.len() - 1;
    let mut opened = vec![right];
    for point in &points[segment + 1..unique] {
        push_unique(&mut opened, *point);
    }
    for point in &points[..=segment] {
        push_unique(&mut opened, *point);
    }
    push_unique(&mut opened, left);
    (opened.len() >= 2).then_some(opened)
}

/// Nearest point on a polyline and the segment it belongs to.
fn nearest_segment(points: &[Point], at: Point) -> Option<(usize, Point)> {
    let mut best: Option<(usize, Point, f64)> = None;
    for index in 0..points.len().saturating_sub(1) {
        let a = points[index];
        let b = points[index + 1];
        let dx = (b.x.get() - a.x.get()) as f64;
        let dy = (b.y.get() - a.y.get()) as f64;
        let length = dx.hypot(dy);
        if length < 1.0 {
            continue;
        }
        let t = (((at.x.get() - a.x.get()) as f64 * dx + (at.y.get() - a.y.get()) as f64 * dy)
            / (length * length))
            .clamp(0.0, 1.0);
        let x = a.x.get() as f64 + dx * t;
        let y = a.y.get() as f64 + dy * t;
        let distance = ((at.x.get() as f64 - x).powi(2) + (at.y.get() as f64 - y).powi(2)).sqrt();
        if best.is_none_or(|(_, _, current)| distance < current) {
            best = Some((
                index,
                Point::new(Nm::new(x.round() as i64), Nm::new(y.round() as i64)),
                distance,
            ));
        }
    }
    best.map(|(index, point, _)| (index, point))
}

/// Splits the point list around a gap centred on `cut`.
fn split_points(
    points: &[Point],
    segment: usize,
    cut: Point,
    gap: i64,
) -> Option<(Vec<Point>, Vec<Point>)> {
    let a = points[segment];
    let b = *points.get(segment + 1)?;
    let dx = (b.x.get() - a.x.get()) as f64;
    let dy = (b.y.get() - a.y.get()) as f64;
    let length = dx.hypot(dy);
    if length < 1.0 {
        return None;
    }
    let (ux, uy) = (dx / length, dy / length);
    let half = gap as f64 / 2.0;
    let clamp = |point: Point| {
        let along = ((point.x.get() - a.x.get()) as f64 * ux
            + (point.y.get() - a.y.get()) as f64 * uy)
            .clamp(0.0, length);
        Point::new(
            Nm::new((a.x.get() as f64 + ux * along).round() as i64),
            Nm::new((a.y.get() as f64 + uy * along).round() as i64),
        )
    };
    let left = clamp(Point::new(
        Nm::new((cut.x.get() as f64 - ux * half).round() as i64),
        Nm::new((cut.y.get() as f64 - uy * half).round() as i64),
    ));
    let right = clamp(Point::new(
        Nm::new((cut.x.get() as f64 + ux * half).round() as i64),
        Nm::new((cut.y.get() as f64 + uy * half).round() as i64),
    ));

    let mut first = points[..=segment].to_vec();
    push_unique(&mut first, left);
    let mut second = vec![right];
    for point in &points[segment + 1..] {
        push_unique(&mut second, *point);
    }
    if first.len() < 2 || second.len() < 2 || first.last() == second.first() {
        return None;
    }
    Some((first, second))
}

fn push_unique(points: &mut Vec<Point>, point: Point) {
    if points.last() != Some(&point) {
        points.push(point);
    }
}

/// Where a segment crosses the line `from`–`to`, in path order.
///
/// Returns the segment index, the position along it from 0 to 1, and the
/// rounded point. A crossing exactly on a vertex or a collinear run is left
/// out: a cut needs a segment to divide, and a vertex belongs to two.
pub(super) fn line_crossings(points: &[Point], from: Point, to: Point) -> Vec<(usize, f64, Point)> {
    let rx = (to.x.get() - from.x.get()) as f64;
    let ry = (to.y.get() - from.y.get()) as f64;
    if rx.hypot(ry) < 1.0 {
        return Vec::new();
    }
    let mut crossings = Vec::new();
    for segment in 0..points.len().saturating_sub(1) {
        let a = points[segment];
        let b = points[segment + 1];
        let sx = (b.x.get() - a.x.get()) as f64;
        let sy = (b.y.get() - a.y.get()) as f64;
        let denom = rx * sy - ry * sx;
        if denom.abs() < 1e-9 {
            continue;
        }
        let ax = (a.x.get() - from.x.get()) as f64;
        let ay = (a.y.get() - from.y.get()) as f64;
        let along = (ax * sy - ay * sx) / denom;
        let across = (ax * ry - ay * rx) / denom;
        // The line has to cross the segment, not merely point at it, and the
        // crossing has to sit on the drawn line.
        if !(-1e-9..=1.0 + 1e-9).contains(&along) || !(1e-9..1.0 - 1e-9).contains(&across) {
            continue;
        }
        let x = from.x.get() as f64 + rx * along;
        let y = from.y.get() as f64 + ry * along;
        crossings.push((
            segment,
            across,
            Point::new(Nm::new(x.round() as i64), Nm::new(y.round() as i64)),
        ));
    }
    crossings
}

/// Splits a stroked path at every place the line crosses it.
///
/// `gap` is the clear distance between the copper edges. The centreline ends
/// are separated by `gap + width`, because each round cap reaches half the
/// stroke width past its end; the resulting cut is the same geometry a manual
/// cut leaves. A closed ring is cut open at the first gap and the two pieces
/// that meet at its seam are joined, so one crossing opens the ring and two
/// divide it. Returns `None` when the line does not divide the path.
pub(super) fn split_polyline(
    points: &[Point],
    from: Point,
    to: Point,
    gap: i64,
    width: i64,
) -> Option<Vec<Vec<Point>>> {
    let crossings = line_crossings(points, from, to);
    if crossings.is_empty() || points.len() < 2 {
        return None;
    }
    let gap = gap.saturating_add(width.max(0));
    let mut pieces: Vec<Vec<Point>> = Vec::new();
    let mut current = vec![points[0]];
    let mut cursor = 0;
    for &(segment, across, _) in &crossings {
        while cursor < segment {
            cursor += 1;
            push_unique(&mut current, points[cursor]);
        }
        let (left, right) = gap_ends(points[segment], points[segment + 1], across, gap);
        push_unique(&mut current, left);
        if current.len() >= 2 {
            pieces.push(current);
        }
        current = vec![right];
    }
    while cursor + 1 < points.len() {
        cursor += 1;
        push_unique(&mut current, points[cursor]);
    }
    if current.len() >= 2 {
        pieces.push(current);
    }
    if points.len() >= 3 && points.first() == points.last() && pieces.len() >= 2 {
        // The seam is not a cut: the last piece ends where the first begins,
        // so the two are one path when the ring is walked round.
        let last = pieces.pop()?;
        let first = pieces.remove(0);
        let mut joined = last;
        if joined.last() == first.first() {
            joined.pop();
        }
        joined.extend(first);
        pieces.insert(0, joined);
    }
    (pieces.len() >= 2).then_some(pieces)
}

/// The two ends of the gap centred at `across` on a segment.
fn gap_ends(a: Point, b: Point, across: f64, gap: i64) -> (Point, Point) {
    let dx = (b.x.get() - a.x.get()) as f64;
    let dy = (b.y.get() - a.y.get()) as f64;
    let length = dx.hypot(dy);
    if length < 1.0 {
        return (a, b);
    }
    let half = gap as f64 / 2.0 / length;
    let at = |t: f64| {
        Point::new(
            Nm::new((a.x.get() as f64 + dx * t).round() as i64),
            Nm::new((a.y.get() as f64 + dy * t).round() as i64),
        )
    };
    (
        at((across - half).clamp(0.0, 1.0)),
        at((across + half).clamp(0.0, 1.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::LayerSide;

    #[test]
    fn a_trace_is_cut_with_a_gap_and_undoes() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::ZERO),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let before_bounds = board.layers[0].bounds();
        let before_points = board.layers[0]
            .object_points(&board.layers[0].objects[0])
            .to_vec();
        assert!(before_bounds.is_some());
        let mut history = History::new(4);
        cut_trace(
            &mut board,
            &mut history,
            0,
            0,
            Point::new(Nm::new(5_000_000), Nm::ZERO),
            Nm::new(500_000),
        )
        .expect("cut");
        assert_eq!(board.layers[0].objects.len(), 2);
        let first = board.layers[0].object_points(&board.layers[0].objects[0]);
        let second = board.layers[0].object_points(&board.layers[0].objects[1]);
        assert_eq!(first.last().map(|point| point.x.get()), Some(4_650_000));
        assert_eq!(second.first().map(|point| point.x.get()), Some(5_350_000));
        // 500 µm of clear copper gap between the 200 µm round caps.
        let left = first.last().unwrap().x.get();
        let right = second.first().unwrap().x.get();
        assert_eq!(right - left - 200_000, 500_000);

        history.undo(&mut board).expect("undo");
        assert_eq!(board.layers[0].objects.len(), 1);
        let points = board.layers[0].object_points(&board.layers[0].objects[0]);
        assert_eq!(points.len(), 2);
        assert_eq!(
            points.to_vec(),
            before_points,
            "the undo restores the trace exactly"
        );
        assert_eq!(history.depth(), 0, "one cut is one undo step");
        assert_eq!(
            board.layers[0].bounds(),
            before_bounds,
            "the undone piece keeps the bounds it had before the cut"
        );
        assert!(
            board.layers[0]
                .objects
                .iter()
                .all(|object| board.layers[0].object_bounds(object).is_some()),
            "every restored object can be picked and painted"
        );
        history.redo(&mut board).expect("redo");
        assert_eq!(board.layers[0].objects.len(), 2);
        assert!(
            board.layers[0]
                .objects
                .iter()
                .all(|object| board.layers[0].object_bounds(object).is_some())
        );
    }

    #[test]
    fn a_closed_ring_is_opened_at_the_cut_and_undoes() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::new(10_000_000)),
                Point::new(Nm::ZERO, Nm::new(10_000_000)),
                Point::new(Nm::ZERO, Nm::ZERO),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(4);
        cut_trace(
            &mut board,
            &mut history,
            0,
            0,
            Point::new(Nm::new(5_000_000), Nm::ZERO),
            Nm::new(500_000),
        )
        .expect("cut");
        assert_eq!(
            board.layers[0].objects.len(),
            1,
            "a ring opens, it does not split"
        );
        let points = board.layers[0].object_points(&board.layers[0].objects[0]);
        assert_eq!(
            points.len(),
            6,
            "the gap ends, four corners, then round the seam"
        );
        assert_ne!(points.first(), points.last(), "the ring no longer closes");
        assert_eq!(points.first().map(|point| point.x.get()), Some(5_350_000));
        assert_eq!(points.last().map(|point| point.x.get()), Some(4_650_000));

        history.undo(&mut board).expect("undo");
        let points = board.layers[0].object_points(&board.layers[0].objects[0]);
        assert_eq!(points.len(), 5);
        assert_eq!(points.first(), points.last(), "undo closes the ring again");
    }

    #[test]
    fn a_region_is_cut_in_two_and_undoes() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::new(10_000_000)),
                Point::new(Nm::ZERO, Nm::new(10_000_000)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(4);
        let parts = cut_region(
            &mut board,
            &mut history,
            0,
            0,
            Point::new(Nm::new(5_000_000), Nm::new(1_000_000)),
            Point::new(Nm::new(5_000_000), Nm::new(9_000_000)),
            Nm::new(500_000),
        )
        .expect("cut");
        assert_eq!(parts, 2);
        assert_eq!(board.layers[0].objects.len(), 2, "one region becomes two");
        let left = board.layers[0].object_bounds_geometry(&board.layers[0].objects[0]);
        let right = board.layers[0].object_bounds_geometry(&board.layers[0].objects[1]);
        let (left, right) = (left.expect("left"), right.expect("right"));
        assert!(
            left.max().x.get() <= 4_760_000,
            "the gap starts before the line"
        );
        assert!(right.min().x.get() >= 5_240_000, "and ends after it");

        history.undo(&mut board).expect("undo");
        assert_eq!(board.layers[0].objects.len(), 1);
        let points = board.layers[0].object_points(&board.layers[0].objects[0]);
        assert_eq!(points.len(), 4, "the square is whole again");
    }

    #[test]
    fn a_cut_outside_the_region_is_refused() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::new(10_000_000)),
                Point::new(Nm::ZERO, Nm::new(10_000_000)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(2);
        assert!(matches!(
            cut_region(
                &mut board,
                &mut history,
                0,
                0,
                Point::new(Nm::new(20_000_000), Nm::new(20_000_000)),
                Point::new(Nm::new(21_000_000), Nm::new(21_000_000)),
                Nm::new(200_000),
            ),
            Err(EditError::InvalidCut)
        ));
    }

    #[test]
    fn a_flash_cannot_be_cut() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Flash,
            0,
            Nm::ZERO,
            &[Point::new(Nm::ZERO, Nm::ZERO)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(2);
        assert!(matches!(
            cut_trace(
                &mut board,
                &mut history,
                0,
                0,
                Point::new(Nm::ZERO, Nm::ZERO),
                Nm::new(200_000)
            ),
            Err(EditError::InvalidCut)
        ));
    }
}
