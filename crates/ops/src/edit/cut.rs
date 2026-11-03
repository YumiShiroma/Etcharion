//! Cutting a trace so the two sides no longer touch.

use super::*;

/// Cuts `object` at the point nearest `at`, leaving a gap.
///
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
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    let before = Snapshot::capture(layer, object_index).ok_or(EditError::NoObject {
        layer: layer_index,
        object: object_index,
    })?;
    if !matches!(before.object.kind, ObjectKind::Trace | ObjectKind::Arc) || before.points.len() < 2
    {
        return Err(EditError::InvalidCut);
    }
    let Some((segment, cut)) = nearest_segment(&before.points, at) else {
        return Err(EditError::InvalidCut);
    };
    // A closed ring is opened, not split: cutting it once leaves one path that
    // starts after the gap and ends before it, all the way round the seam.
    if before.points.len() >= 3 && before.points.first() == before.points.last() {
        let opened =
            open_ring(&before.points, segment, cut, gap.get()).ok_or(EditError::InvalidCut)?;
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
        split_points(&before.points, segment, cut, gap.get()).ok_or(EditError::InvalidCut)?;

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
        assert_eq!(first.last().map(|point| point.x.get()), Some(4_750_000));
        assert_eq!(second.first().map(|point| point.x.get()), Some(5_250_000));

        history.undo(&mut board).expect("undo");
        assert_eq!(board.layers[0].objects.len(), 1);
        let points = board.layers[0].object_points(&board.layers[0].objects[0]);
        assert_eq!(points.len(), 2);
        history.redo(&mut board).expect("redo");
        assert_eq!(board.layers[0].objects.len(), 2);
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
        assert_eq!(points.first().map(|point| point.x.get()), Some(5_250_000));
        assert_eq!(points.last().map(|point| point.x.get()), Some(4_750_000));

        history.undo(&mut board).expect("undo");
        let points = board.layers[0].object_points(&board.layers[0].objects[0]);
        assert_eq!(points.len(), 5);
        assert_eq!(points.first(), points.last(), "undo closes the ring again");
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
