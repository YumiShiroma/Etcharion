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
        self.pieces > 0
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
    let report = write_splits(board, history, splits, skipped);
    Ok(report)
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
                    split_polyline(&before.points, from, to, gap.get())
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
        label: "trim line".to_owned(),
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
