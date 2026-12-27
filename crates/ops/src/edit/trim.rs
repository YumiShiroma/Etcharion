//! Cutting every object that crosses a line, as one undo step.
//!
//! A trim line is a whole-board gesture: the operator draws one line and every
//! trace, arc and region it crosses is divided at that line. The pieces use the
//! same gap and the same helpers as [`cut_trace`](super::cut_trace) and
//! [`cut_region`](super::cut_region), but all of them are written into one
//! [`Commit`], so a single undo puts every original object back exactly as it
//! was. Kinds the cut commands cannot divide are counted in
//! [`TrimReport::skipped`] instead of being passed over in silence.

use super::cut::{cut_clip, line_crossings, region_rings, split_polyline};
use super::*;

/// What one trim line did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrimReport {
    /// Objects the line divided.
    pub objects: usize,
    /// Pieces those objects became.
    pub pieces: usize,
    /// Objects the line crossed but that cannot be divided.
    pub skipped: usize,
}

impl TrimReport {
    /// Whether the trim changed the board.
    #[must_use]
    pub const fn changed(&self) -> bool {
        self.objects > 0
    }
}

/// One object after the line crossed it.
struct Split {
    layer: usize,
    object: usize,
    before: Snapshot,
    pieces: Vec<Piece>,
}

/// One piece of a divided object.
struct Piece {
    points: Vec<Point>,
    holes: Vec<Vec<Point>>,
}

/// Trims every object on every layer that the line crosses.
///
/// This is the whole-board form of [`trim_line_on`]. The caller that has a
/// layer switch, such as the interface, uses the filtered form so a hidden
/// layer is left alone.
///
/// # Errors
///
/// Returns [`EditError::InvalidCut`] when `gap` is not positive.
pub fn trim_line(
    board: &mut Board,
    history: &mut History,
    from: Point,
    to: Point,
    gap: Nm,
) -> Result<TrimReport, EditError> {
    let layers: Vec<usize> = (0..board.layers.len()).collect();
    trim_line_on(board, history, from, to, gap, &layers)
}

/// Trims every object on `layers` that the line crosses, as one undo step.
///
/// A zero-length line changes nothing and records no history step. A region is
/// divided with the same boolean slit a manual region cut uses; a stroke is
/// divided at each crossing with the same gap. A kind the cut commands do not
/// accept, such as a polygon, is reported in [`TrimReport::skipped`] when the
/// line crosses it.
///
/// # Errors
///
/// Returns [`EditError::InvalidCut`] when `gap` is not positive.
pub fn trim_line_on(
    board: &mut Board,
    history: &mut History,
    from: Point,
    to: Point,
    gap: Nm,
    layers: &[usize],
) -> Result<TrimReport, EditError> {
    if gap.get() <= 0 {
        return Err(EditError::InvalidCut);
    }
    if line_length(from, to) < 1.0 {
        return Ok(TrimReport::default());
    }
    let (splits, skipped) = collect_splits(board, from, to, gap, layers);
    if splits.is_empty() {
        return Ok(TrimReport {
            objects: 0,
            pieces: 0,
            skipped,
        });
    }
    let report = write_splits(board, history, splits, skipped, "trim line");
    Ok(report)
}

/// Removes the part of one trace or arc between its two bounding crossings.
///
/// The clicked point chooses the piece: the nearest intersection with a line
/// object on a visible layer on each side of it becomes the new end, and the
/// span between them is deleted. A piece with no crossing on one side is left
/// alone; the interface says so rather than cutting to an arbitrary point.
/// Regions keep their two-click slit; a flash has no centreline to trim.
///
/// # Errors
///
/// Returns [`EditError::InvalidCut`] when the layer or object does not exist
/// or the object is not a trace or an arc.
pub fn trim_span_on(
    board: &mut Board,
    history: &mut History,
    layer: usize,
    object: usize,
    at: Point,
    layers: &[usize],
) -> Result<TrimReport, EditError> {
    let Some(target) = board.layers.get(layer) else {
        return Err(EditError::NoLayer(layer));
    };
    let Some(record) = target.objects.get(object) else {
        return Err(EditError::NoObject { layer, object });
    };
    if !matches!(record.kind, ObjectKind::Trace | ObjectKind::Arc) {
        return Err(EditError::InvalidCut);
    }
    let points = target.object_points(record);
    if points.len() < 2 {
        return Ok(TrimReport::default());
    }
    let Some(click) = along_of(points, at) else {
        return Ok(TrimReport::default());
    };
    let bounds = span_bounds(board, layer, object, points, layers);
    // A click exactly on a crossing is not a span: the bounds must sit on
    // either side of the point, not under it.
    let margin = 1_000.0;
    let left = bounds
        .iter()
        .copied()
        .filter(|value| *value < click - margin)
        .fold(f64::NEG_INFINITY, f64::max);
    let right = bounds
        .iter()
        .copied()
        .filter(|value| *value > click + margin)
        .fold(f64::INFINITY, f64::min);
    if !left.is_finite() || !right.is_finite() {
        return Ok(TrimReport::default());
    }
    let mut pieces = Vec::new();
    let first = trim_until(points, left);
    if first.len() >= 2 {
        pieces.push(Piece {
            points: first,
            holes: Vec::new(),
        });
    }
    let second = trim_from(points, right);
    if second.len() >= 2 {
        pieces.push(Piece {
            points: second,
            holes: Vec::new(),
        });
    }
    if pieces.is_empty() {
        // The crossings are the object's own ends: the clicked span is the
        // whole object, so the trim removes it rather than recording nothing.
        let deleted = super::delete(board, history, layer, &[object])?;
        return Ok(TrimReport {
            objects: deleted,
            pieces: 0,
            skipped: 0,
        });
    }
    let Some(before) = Snapshot::capture(target, object) else {
        return Ok(TrimReport::default());
    };
    Ok(write_splits(
        board,
        history,
        vec![Split {
            layer,
            object,
            before,
            pieces,
        }],
        0,
        "trim segment",
    ))
}

/// The crossings of one object with the visible line objects around it.
fn span_bounds(
    board: &Board,
    layer: usize,
    object: usize,
    points: &[Point],
    layers: &[usize],
) -> Vec<f64> {
    let Some(target) = board.layers.get(layer) else {
        return Vec::new();
    };
    let Some(record) = target.objects.get(object) else {
        return Vec::new();
    };
    let Some(bounds_box) = target.object_bounds(record) else {
        return Vec::new();
    };
    let mut bounds = Vec::new();
    for (index, other) in board.layers.iter().enumerate() {
        if !layers.contains(&index) {
            continue;
        }
        for (object_index, other_object) in other.objects.iter().enumerate() {
            if index == layer && object_index == object {
                continue;
            }
            if !matches!(
                other_object.kind,
                ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Region | ObjectKind::Polygon
            ) {
                continue;
            }
            let Some(box_of_other) = other.object_bounds(other_object) else {
                continue;
            };
            if box_of_other.max().x.get() < bounds_box.min().x.get()
                || box_of_other.min().x.get() > bounds_box.max().x.get()
                || box_of_other.max().y.get() < bounds_box.min().y.get()
                || box_of_other.min().y.get() > bounds_box.max().y.get()
            {
                continue;
            }
            // A region's cutouts live in its holes, not its outer point run:
            // a V-cut seam crossing an opening is bounded by the opening, and
            // without these rings the trim would look unbounded.
            let outer = other.object_points(other_object);
            let holes = other.object_holes(other_object);
            for ring in std::iter::once(outer).chain(holes) {
                let closing = ring.len() >= 3 && ring.first() != ring.last();
                for pair in points.windows(2) {
                    for other_pair in ring.windows(2) {
                        if let Some(t) =
                            segment_parameter(pair[0], pair[1], other_pair[0], other_pair[1])
                        {
                            bounds.push(along_at(points, pair, t));
                        }
                    }
                    if closing {
                        let last = ring[ring.len() - 1];
                        if let Some(t) = segment_parameter(pair[0], pair[1], last, ring[0]) {
                            bounds.push(along_at(points, pair, t));
                        }
                    }
                }
            }
        }
    }
    bounds
}

/// The distance in nanometres from the start of a polyline to `at`.
fn along_of(points: &[Point], at: Point) -> Option<f64> {
    let mut best: Option<(f64, f64)> = None;
    let mut along = 0.0_f64;
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let dx = (b.x.get() - a.x.get()) as f64;
        let dy = (b.y.get() - a.y.get()) as f64;
        let length = dx.hypot(dy);
        if length <= 0.0 {
            continue;
        }
        let t = (((at.x.get() - a.x.get()) as f64 * dx + (at.y.get() - a.y.get()) as f64 * dy)
            / (length * length))
            .clamp(0.0, 1.0);
        let x = a.x.get() as f64 + dx * t;
        let y = a.y.get() as f64 + dy * t;
        let distance = (at.x.get() as f64 - x).powi(2) + (at.y.get() as f64 - y).powi(2);
        if best.is_none_or(|(_, current)| distance < current) {
            best = Some((along + length * t, distance));
        }
        along += length;
    }
    best.map(|(position, _)| position)
}

/// The distance from the start of the polyline to a crossing on `pair`.
fn along_at(points: &[Point], pair: &[Point], t: f64) -> f64 {
    debug_assert_eq!(pair.len(), 2);
    let mut along = 0.0_f64;
    for previous in points.windows(2) {
        let dx = (previous[1].x.get() - previous[0].x.get()) as f64;
        let dy = (previous[1].y.get() - previous[0].y.get()) as f64;
        let length = dx.hypot(dy);
        if previous[0] == pair[0] && previous[1] == pair[1] {
            return along + length * t;
        }
        along += length;
    }
    along
}

/// The points from the start up to `along`.
fn trim_until(points: &[Point], along: f64) -> Vec<Point> {
    let mut kept = vec![points[0]];
    let mut walked = 0.0_f64;
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let dx = (b.x.get() - a.x.get()) as f64;
        let dy = (b.y.get() - a.y.get()) as f64;
        let length = dx.hypot(dy);
        if length <= 0.0 {
            continue;
        }
        if along <= walked + length {
            let t = ((along - walked) / length).clamp(0.0, 1.0);
            let cut = Point::new(
                Nm::new((a.x.get() as f64 + dx * t).round() as i64),
                Nm::new((a.y.get() as f64 + dy * t).round() as i64),
            );
            if kept.last() != Some(&cut) {
                kept.push(cut);
            }
            return kept;
        }
        if kept.last() != Some(&b) {
            kept.push(b);
        }
        walked += length;
    }
    kept
}

/// The points from `along` to the end.
fn trim_from(points: &[Point], along: f64) -> Vec<Point> {
    let mut walked = 0.0_f64;
    let mut kept = Vec::new();
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let dx = (b.x.get() - a.x.get()) as f64;
        let dy = (b.y.get() - a.y.get()) as f64;
        let length = dx.hypot(dy);
        if along <= walked + length {
            let t = ((along - walked) / length).clamp(0.0, 1.0);
            let cut = Point::new(
                Nm::new((a.x.get() as f64 + dx * t).round() as i64),
                Nm::new((a.y.get() as f64 + dy * t).round() as i64),
            );
            kept.push(cut);
            if kept.last() != Some(&b) {
                kept.push(b);
            }
            return kept;
        }
        walked += length;
    }
    kept
}

/// The parameter along `a..b` where it meets `c..d`, if the two segments cross.
fn segment_parameter(a: Point, b: Point, c: Point, d: Point) -> Option<f64> {
    let rx = (b.x.get() - a.x.get()) as f64;
    let ry = (b.y.get() - a.y.get()) as f64;
    let sx = (d.x.get() - c.x.get()) as f64;
    let sy = (d.y.get() - c.y.get()) as f64;
    let denominator = rx * sy - ry * sx;
    if denominator.abs() < 1e-9 {
        return None;
    }
    let qx = (c.x.get() - a.x.get()) as f64;
    let qy = (c.y.get() - a.y.get()) as f64;
    let t = (qx * sy - qy * sx) / denominator;
    let u = (qx * ry - qy * rx) / denominator;
    let epsilon = 1e-9;
    if !(-epsilon..=1.0 + epsilon).contains(&t) || !(-epsilon..=1.0 + epsilon).contains(&u) {
        return None;
    }
    Some(t.clamp(0.0, 1.0))
}

/// Walks the chosen layers and returns each object the line divides.
fn collect_splits(
    board: &Board,
    from: Point,
    to: Point,
    gap: Nm,
    layers: &[usize],
) -> (Vec<Split>, usize) {
    let mut splits = Vec::new();
    let mut skipped = 0;
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if !layers.contains(&layer_index) {
            continue;
        }
        for (object_index, object) in layer.objects.iter().enumerate() {
            let Some(before) = Snapshot::capture(layer, object_index) else {
                continue;
            };
            let pieces = match object.kind {
                ObjectKind::Trace | ObjectKind::Arc => {
                    split_polyline(&before.points, from, to, gap.get(), object.width.get())
                        .unwrap_or_default()
                        .into_iter()
                        .map(|points| Piece {
                            points,
                            holes: Vec::new(),
                        })
                        .collect::<Vec<_>>()
                }
                ObjectKind::Region => match split_region(&before, from, to, gap) {
                    Ok(Some(pieces)) => pieces,
                    Ok(None) => continue,
                    Err(_) => {
                        skipped += 1;
                        continue;
                    }
                },
                ObjectKind::Polygon => {
                    if !line_crossings(&before.points, from, to).is_empty() {
                        skipped += 1;
                    }
                    continue;
                }
                ObjectKind::Flash => continue,
            };
            if pieces.len() < 2 {
                continue;
            }
            splits.push(Split {
                layer: layer_index,
                object: object_index,
                before,
                pieces,
            });
        }
    }
    (splits, skipped)
}

/// Divides one filled region with the manual cut's slit.
fn split_region(
    before: &Snapshot,
    from: Point,
    to: Point,
    gap: Nm,
) -> Result<Option<Vec<Piece>>, EditError> {
    // One crossing would mean the line stops inside the region; the cut the
    // kernel can make is a line through it, with both ends outside.
    if line_crossings(&before.points, from, to).len() < 2 {
        return Ok(None);
    }
    let subject = region_rings(before)?;
    let clip = cut_clip(&before.points, from, to, gap)?;
    let parts =
        etcharion_geom::boolean::boolean(&subject, &clip, etcharion_geom::BooleanOp::Subtract)
            .map_err(|_| EditError::InvalidCut)?;
    if parts.len() < 2 {
        return Err(EditError::InvalidCut);
    }
    Ok(Some(
        parts
            .into_iter()
            .map(|part| Piece {
                points: part.outer,
                holes: part.holes,
            })
            .collect(),
    ))
}

/// Writes every split into the board and records one commit for all of them.
fn write_splits(
    board: &mut Board,
    history: &mut History,
    splits: Vec<Split>,
    skipped: usize,
    label: &str,
) -> TrimReport {
    let mut base_len: Vec<(usize, usize)> = Vec::new();
    for split in &splits {
        if !base_len.iter().any(|(layer, _)| *layer == split.layer) {
            base_len.push((split.layer, board.layers[split.layer].objects.len()));
        }
    }
    let mut changes = Vec::with_capacity(splits.len());
    let mut added = Vec::new();
    let mut pieces = 0;
    for split in splits {
        let mut pieces_of_object = split.pieces;
        let first = pieces_of_object.remove(0);
        let record = split.before.object;
        let after = Snapshot {
            object: record,
            points: first.points,
            holes: first.holes,
        };
        let layer = &mut board.layers[split.layer];
        after.restore(layer, split.object);
        for piece in pieces_of_object {
            let hole_refs = piece.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
            let object = layer.add_object_with_polarity(
                record.kind,
                record.aperture,
                record.width,
                &piece.points,
                &hole_refs,
                record.clear,
            );
            let index = layer.objects.len() - 1;
            layer.assign_attributes(index, record.attributes);
            added.push(Added {
                layer: split.layer,
                object,
                points: piece.points,
                holes: piece.holes,
            });
            pieces += 1;
        }
        pieces += 1;
        changes.push(Change {
            layer: split.layer,
            object: split.object,
            before: split.before,
            after,
        });
    }
    let objects = changes.len();
    history.push(Commit {
        label: label.to_owned(),
        changes,
        base_len,
        added,
        ..Commit::default()
    });
    TrimReport {
        objects,
        pieces,
        skipped,
    }
}

/// The length of the drawn line in nanometres.
fn line_length(from: Point, to: Point) -> f64 {
    ((to.x.get() - from.x.get()) as f64).hypot((to.y.get() - from.y.get()) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::LayerSide;

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    fn trace(layer: &mut Layer, y: i64) {
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0, y), point(10_000_000, y)],
            &[],
        );
    }

    fn points_of(layer: &Layer, index: usize) -> Vec<Point> {
        layer.object_points(&layer.objects[index]).to_vec()
    }

    #[test]
    fn a_clicked_span_between_two_guides_is_removed() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        trace(&mut layer, 5_000_000);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(3_000_000, 0), point(3_000_000, 10_000_000)],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(7_000_000, 0), point(7_000_000, 10_000_000)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(8);
        let report = trim_span_on(
            &mut board,
            &mut history,
            0,
            0,
            point(5_000_000, 5_000_000),
            &[0],
        )
        .expect("trim span");
        assert_eq!(report.objects, 1);
        assert_eq!(report.pieces, 2, "the middle became two ends");
        assert_eq!(
            board.layers[0].objects.len(),
            4,
            "three objects became four"
        );
        assert_eq!(history.depth(), 1, "one span is one undo step");
        let ends = points_of(&board.layers[0], 0);
        assert_eq!(ends[0], point(0, 5_000_000));
        assert_eq!(*ends.last().expect("an end"), point(3_000_000, 5_000_000));
        let rest = points_of(&board.layers[0], 3);
        assert_eq!(rest[0], point(7_000_000, 5_000_000));
        assert_eq!(*rest.last().expect("an end"), point(10_000_000, 5_000_000));

        history.undo(&mut board).expect("undo");
        assert_eq!(board.layers[0].objects.len(), 3);
        assert_eq!(
            points_of(&board.layers[0], 0),
            [point(0, 5_000_000), point(10_000_000, 5_000_000)]
        );
    }

    #[test]
    fn a_cutout_hole_bounds_the_span_of_a_seam() {
        let mut layer = Layer::new("V-Cut", LayerKind::Other, LayerSide::None);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(0, 5_000_000), point(12_000_000, 5_000_000)],
            &[],
        );
        let outer = [
            point(0, 0),
            point(11_000_000, 0),
            point(11_000_000, 10_000_000),
            point(0, 10_000_000),
        ];
        let hole = [
            point(4_000_000, 4_000_000),
            point(8_000_000, 4_000_000),
            point(8_000_000, 6_000_000),
            point(4_000_000, 6_000_000),
        ];
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &outer, &[&hole]);
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(8);
        let report = trim_span_on(
            &mut board,
            &mut history,
            0,
            0,
            point(6_000_000, 5_000_000),
            &[0],
        )
        .expect("trim span");
        assert_eq!(report.pieces, 2);
        let left = points_of(&board.layers[0], 0);
        let right = points_of(&board.layers[0], 2);
        assert_eq!(*left.last().expect("an end"), point(4_000_000, 5_000_000));
        assert_eq!(right[0], point(8_000_000, 5_000_000));
    }

    #[test]
    fn a_span_bounded_only_by_the_ends_removes_the_object() {
        let mut layer = Layer::new("V-Cut", LayerKind::Other, LayerSide::None);
        trace(&mut layer, 5_000_000);
        for x in [0, 10_000_000] {
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(100_000),
                &[point(x, 0), point(x, 10_000_000)],
                &[],
            );
        }
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(8);
        let report = trim_span_on(
            &mut board,
            &mut history,
            0,
            0,
            point(5_000_000, 5_000_000),
            &[0],
        )
        .expect("trim span");
        assert_eq!(report.objects, 1);
        assert_eq!(report.pieces, 0, "the whole object went");
        assert!(report.changed());
        assert!(points_of(&board.layers[0], 0).is_empty());
        assert_eq!(history.depth(), 1);
        history.undo(&mut board).expect("undo");
        assert_eq!(
            points_of(&board.layers[0], 0),
            [point(0, 5_000_000), point(10_000_000, 5_000_000)]
        );
    }

    #[test]
    fn a_span_needs_a_crossing_on_both_sides() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        trace(&mut layer, 5_000_000);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(3_000_000, 0), point(3_000_000, 10_000_000)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(8);
        let report = trim_span_on(
            &mut board,
            &mut history,
            0,
            0,
            point(5_000_000, 5_000_000),
            &[0],
        )
        .expect("trim span");
        assert_eq!(report, TrimReport::default());
        assert_eq!(history.depth(), 0, "nothing was recorded");
    }

    #[test]
    fn two_traces_crossed_by_a_line_become_four_pieces_in_one_step() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        trace(&mut layer, 0);
        trace(&mut layer, 5_000_000);
        let originals = [points_of(&layer, 0), points_of(&layer, 1)];
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(8);
        let report = trim_line(
            &mut board,
            &mut history,
            point(5_000_000, -2_000_000),
            point(5_000_000, 7_000_000),
            Nm::new(200_000),
        )
        .expect("trim");
        assert_eq!(report.objects, 2, "both traces were divided");
        assert_eq!(report.pieces, 4, "each trace became two pieces");
        assert_eq!(board.layers[0].objects.len(), 4);
        assert_eq!(history.depth(), 1, "one trim is one undo step");

        history.undo(&mut board).expect("undo");
        assert_eq!(board.layers[0].objects.len(), 2);
        assert_eq!(points_of(&board.layers[0], 0), originals[0]);
        assert_eq!(points_of(&board.layers[0], 1), originals[1]);
        assert_eq!(history.redo_depth(), 1);
    }

    #[test]
    fn a_trace_that_does_not_cross_is_untouched() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0, 0), point(4_000_000, 0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(4);
        let report = trim_line(
            &mut board,
            &mut history,
            point(5_000_000, -1_000_000),
            point(5_000_000, 1_000_000),
            Nm::new(200_000),
        )
        .expect("trim");
        assert!(!report.changed());
        assert_eq!(board.layers[0].objects.len(), 1);
        assert_eq!(history.depth(), 0, "an untouched board records no step");
        assert_eq!(points_of(&board.layers[0], 0).len(), 2);
    }

    #[test]
    fn a_region_through_the_line_is_split_and_undoes() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                point(0, 0),
                point(10_000_000, 0),
                point(10_000_000, 10_000_000),
                point(0, 10_000_000),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(4);
        let report = trim_line(
            &mut board,
            &mut history,
            point(5_000_000, -1_000_000),
            point(5_000_000, 11_000_000),
            Nm::new(200_000),
        )
        .expect("trim");
        assert_eq!(report.skipped, 0, "the cut machinery divides a region");
        assert_eq!(report.pieces, 2);
        assert_eq!(board.layers[0].objects.len(), 2);
        history.undo(&mut board).expect("undo");
        assert_eq!(board.layers[0].objects.len(), 1);
        assert_eq!(points_of(&board.layers[0], 0).len(), 4);
    }

    #[test]
    fn a_thick_trace_keeps_the_clear_gap_between_its_caps() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(1_000_000),
            &[point(0, 0), point(10_000_000, 0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(4);
        let report = trim_line(
            &mut board,
            &mut history,
            point(5_000_000, -2_000_000),
            point(5_000_000, 2_000_000),
            Nm::new(200_000),
        )
        .expect("trim");
        assert_eq!(report.pieces, 2);
        let left = points_of(&board.layers[0], 0);
        let right = points_of(&board.layers[0], 1);
        let left_end = left.last().expect("left end").x.get();
        let right_start = right.first().expect("right start").x.get();
        // The 1 mm strokes have 0.5 mm radius caps: the centreline ends sit
        // 1.2 mm apart, leaving the requested 0.2 mm clear gap between them.
        assert_eq!(left_end, 4_400_000);
        assert_eq!(right_start, 5_600_000);
        assert_eq!(right_start - left_end - 1_000_000, 200_000);
        assert!(
            right_start - 1_000_000 / 2 > left_end + 1_000_000 / 2,
            "the copper caps do not overlap"
        );
    }

    #[test]
    fn a_polygon_the_line_crosses_is_reported_as_skipped() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Polygon,
            0,
            Nm::new(100_000),
            &[
                point(0, 0),
                point(10_000_000, 0),
                point(10_000_000, 10_000_000),
                point(0, 10_000_000),
                point(0, 0),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(4);
        let report = trim_line(
            &mut board,
            &mut history,
            point(5_000_000, -1_000_000),
            point(5_000_000, 11_000_000),
            Nm::new(200_000),
        )
        .expect("trim");
        assert_eq!(report.skipped, 1, "the polygon is named, not passed over");
        assert!(!report.changed());
        assert_eq!(history.depth(), 0);
    }

    #[test]
    fn a_zero_length_line_does_nothing() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        trace(&mut layer, 0);
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(4);
        let report = trim_line(
            &mut board,
            &mut history,
            point(5_000_000, 0),
            point(5_000_000, 0),
            Nm::new(200_000),
        )
        .expect("trim");
        assert_eq!(report, TrimReport::default());
        assert_eq!(board.layers[0].objects.len(), 1);
        assert_eq!(history.depth(), 0);
    }
}
