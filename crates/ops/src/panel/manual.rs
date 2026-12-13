//! Manual cuts: a bridge that keeps a run of the outline uncut.
//!
//! Both this pass and the extra cut added beside it work in placed cell
//! coordinates: the origin is the lower-left corner of the box `cell_bounds`
//! gives after rotation, x runs right, y runs up, and the unit is millimetres.
//! The instance's own rotation is already inside that box, so a cell-local point
//! becomes a panel point by adding the cell origin alone; no second rotation is
//! applied here.
//!
//! A bridge is "do not cut here": the outline trace is split at the two ends of
//! the run and the piece between them is removed, so the router lifts instead
//! of cutting through. The pass runs before any feature is added, so the outline
//! it splits is the instance's own.

use super::*;

use etcharion_model::{GraphicObject, LayerColors, ObjectSpec};

/// How far a bridge's centre may sit off a segment and still land on it.
const BRIDGE_SNAP_NM: f64 = 20_000.0;

/// A remainder shorter than this is not a piece; it is a rounding artefact.
const MIN_PIECE_NM: f64 = 1.0;

/// The layer the manual extra cuts are drawn on.
///
/// It is an outline layer, so an export writes it as its own profile file, but
/// it is not a board outline: the scribe clipping and the bridge search both
/// skip it by name.
pub(super) const EXTRA_CUT_LAYER: &str = "Panel_Extra_Cut";

/// Stroke of an extra cut contour, in nanometres.
const EXTRA_CUT_STROKE_NM: i64 = 100_000;

/// Which cells a manual edit applies to.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cell {
    /// Every instance on the panel.
    #[default]
    All,
    /// One instance, by its index in `row * columns + column` order.
    Index(u32),
}

/// A run of a board's outline that stays uncut, in placed cell coordinates.
///
/// `at` lies on a straight outline trace and `length_mm` is the material left
/// whole, centred on it. The point has to be at least half the run from both
/// ends of its trace: a bridge at a corner or a junction is not a bridge.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bridge {
    /// Cells the bridge applies to.
    #[serde(default)]
    pub cell: Cell,
    /// Centre of the run, millimetres from the cell's lower-left corner.
    pub at: [f64; 2],
    /// Length left uncut, millimetres.
    pub length_mm: f64,
}

/// An extra cut in the band between the board edge and the cell frame.
///
/// The points are a polyline in placed cell coordinates; `closed` joins the last
/// point back to the first, so a rectangle is four points. The cut lands in the
/// gap or the rail, where the cell frame says nothing about the material.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtraCut {
    /// Cells the cut applies to.
    #[serde(default)]
    pub cell: Cell,
    /// Whether the last point joins the first.
    pub closed: bool,
    /// Contour points, millimetres from the cell's lower-left corner.
    pub points: Vec<[f64; 2]>,
}

/// The trace one bridge splits and the four points the split uses.
struct Run {
    layer: usize,
    object: usize,
    from: Point,
    gap_start: Point,
    gap_end: Point,
    to: Point,
}

/// Leaves a run of every selected cell's outline uncut.
///
/// Returns how many bridges were applied and how many found no trace they could
/// split; the second number is what the summary reports as skipped, so a bridge
/// on an arc, a region or a corner is visible rather than silently lost.
pub(super) fn apply_bridges(
    panel: &mut Board,
    spec: &PanelSpec,
    geometry: &Geometry,
) -> (usize, usize) {
    let mut applied = 0;
    let mut skipped = 0;
    for bridge in &spec.bridges {
        let cells = selected_cells(spec, bridge.cell);
        let length = mm(bridge.length_mm).get();
        if cells.is_empty() || length <= 0 {
            skipped += 1;
            continue;
        }
        for (column, row) in cells {
            let at = cell_point(geometry, column, row, bridge.at);
            if split_trace(panel, at, length) {
                applied += 1;
            } else {
                skipped += 1;
            }
        }
    }
    (applied, skipped)
}

/// The `(column, row)` of every cell a manual edit names.
///
/// An index outside the array selects nothing; the caller reports it as skipped
/// rather than clamping to a cell the owner did not ask for.
fn selected_cells(spec: &PanelSpec, cell: Cell) -> Vec<(i64, i64)> {
    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);
    match cell {
        Cell::All => (0..rows)
            .flat_map(|row| (0..columns).map(move |column| (column, row)))
            .collect(),
        Cell::Index(index) => {
            let index = i64::from(index);
            if index >= columns * rows {
                return Vec::new();
            }
            vec![(index % columns, index / columns)]
        }
    }
}

/// The lower-left corner of one cell, in panel nanometres.
fn cell_origin(geometry: &Geometry, column: i64, row: i64) -> (i64, i64) {
    (
        geometry.field_x + column * (geometry.cell_w + geometry.gap),
        geometry.field_y + row * (geometry.cell_h + geometry.gap),
    )
}

/// A cell-local millimetre point as a panel point.
///
/// Rotation needs no separate term: the cell box is the placed box, so the
/// origin already moved with the rotated instance.
fn cell_point(geometry: &Geometry, column: i64, row: i64, at: [f64; 2]) -> Point {
    let (x, y) = cell_origin(geometry, column, row);
    Point::new(Nm::new(x + mm(at[0]).get()), Nm::new(y + mm(at[1]).get()))
}

/// Splits one outline trace around `at`, leaving a gap of exactly `length`.
fn split_trace(panel: &mut Board, at: Point, length: i64) -> bool {
    let Some(run) = find_run(panel, at, length) else {
        return false;
    };
    let object = panel.layers[run.layer].objects[run.object];
    let spec = ObjectSpec {
        kind: ObjectKind::Trace,
        aperture: object.aperture,
        width: object.width,
        clear: object.clear,
    };
    panel.layers[run.layer].replace_object(run.object, spec, &[run.from, run.gap_start], &[]);
    panel.layers[run.layer].add_object(
        ObjectKind::Trace,
        object.aperture,
        object.width,
        &[run.gap_end, run.to],
        &[],
    );
    true
}

/// Finds the two-point outline trace whose run contains `at`.
///
/// Only a straight two-point trace can be bridged: an arc, a region or a corner
/// where two traces meet has no single direction to split along, so it is left
/// whole and the caller counts the bridge as skipped.
fn find_run(panel: &Board, at: Point, length: i64) -> Option<Run> {
    let half = length as f64 / 2.0;
    for (layer_index, layer) in panel.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Outline || is_frame_layer(&layer.name) {
            continue;
        }
        for (object_index, object) in layer.objects.iter().enumerate() {
            if object.kind != ObjectKind::Trace || object.len != 2 {
                continue;
            }
            if let Some(run) = run_on(layer_index, layer, object_index, object, at, half) {
                return Some(run);
            }
        }
    }
    None
}

/// The split points on one trace, or `None` when `at` does not lie on it.
fn run_on(
    layer_index: usize,
    layer: &Layer,
    object_index: usize,
    object: &GraphicObject,
    at: Point,
    half: f64,
) -> Option<Run> {
    let points = layer.object_points(object);
    let (p0, p1) = (points[0], points[1]);
    let (ax, ay) = (p0.x.get() as f64, p0.y.get() as f64);
    let (dx, dy) = (p1.x.get() as f64 - ax, p1.y.get() as f64 - ay);
    let length = dx.hypot(dy);
    if length < MIN_PIECE_NM {
        return None;
    }
    let (ux, uy) = (dx / length, dy / length);
    let (vx, vy) = (at.x.get() as f64 - ax, at.y.get() as f64 - ay);
    let along = vx * ux + vy * uy;
    let off = (vx * uy - vy * ux).abs();
    if off > BRIDGE_SNAP_NM || along < half || length - along < half {
        return None;
    }
    let centre = (ax + ux * along, ay + uy * along);
    let run = Run {
        layer: layer_index,
        object: object_index,
        from: p0,
        gap_start: nm_point(centre.0 - ux * half, centre.1 - uy * half),
        gap_end: nm_point(centre.0 + ux * half, centre.1 + uy * half),
        to: p1,
    };
    // A run that leaves nothing on one side is not a bridge: the point was an
    // endpoint, and the trace stays whole.
    if distance(&run.from, &run.gap_start) < MIN_PIECE_NM
        || distance(&run.gap_end, &run.to) < MIN_PIECE_NM
    {
        return None;
    }
    Some(run)
}

fn nm_point(x: f64, y: f64) -> Point {
    Point::new(Nm::new(x.round() as i64), Nm::new(y.round() as i64))
}

fn distance(a: &Point, b: &Point) -> f64 {
    let dx = (a.x.get() - b.x.get()) as f64;
    let dy = (a.y.get() - b.y.get()) as f64;
    dx.hypot(dy)
}

/// Whether a layer belongs to the panel's own frame rather than to a board.
pub(super) fn is_frame_layer(name: &str) -> bool {
    name == "Panel_Outline" || name == EXTRA_CUT_LAYER
}

/// Draws every manual extra cut on one new outline layer.
///
/// One layer for the whole array, objects in cell order: the slot in the gap
/// between two boards belongs to the band, and a separate layer per cell would
/// make the same file name five times. The panel size does not change; the band
/// already has room for the cut.
pub(super) fn apply_extra_cuts(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> usize {
    if spec.extra_cuts.is_empty() {
        return 0;
    }
    let columns = i64::from(spec.columns);
    let mut layer = Layer::new(EXTRA_CUT_LAYER, LayerKind::Outline, LayerSide::None);
    layer.colors = LayerColors::PANEL;
    let mut drawn = 0;
    for index in 0..(spec.columns * spec.rows) {
        let (column, row) = (
            i64::from(index) % columns.max(1),
            i64::from(index) / columns.max(1),
        );
        for cut in &spec.extra_cuts {
            if !selects(cut.cell, index) {
                continue;
            }
            let points = cut_points(geometry, column, row, cut);
            if points.len() < 2 {
                continue;
            }
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(EXTRA_CUT_STROKE_NM),
                &points,
                &[],
            );
            drawn += 1;
        }
    }
    if drawn > 0 {
        panel.push(layer);
    }
    drawn
}

/// Whether a manual edit names the cell at `index`.
fn selects(cell: Cell, index: u32) -> bool {
    match cell {
        Cell::All => true,
        Cell::Index(only) => only == index,
    }
}

/// The contour of one extra cut in panel nanometres, closed when asked.
fn cut_points(geometry: &Geometry, column: i64, row: i64, cut: &ExtraCut) -> Vec<Point> {
    let mut points = cut
        .points
        .iter()
        .map(|point| cell_point(geometry, column, row, *point))
        .collect::<Vec<_>>();
    if cut.closed && points.len() >= 3 && points.first() != points.last() {
        points.push(points[0]);
    }
    points
}
