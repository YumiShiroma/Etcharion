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

/// How far a press may sit off a cut path and still grab it.
pub const BRIDGE_GRAB: Nm = Nm::new(600_000);

/// How far a Delete click may sit from a bridge's centre.
pub const BRIDGE_DELETE: Nm = Nm::new(500_000);

/// Shortest run the Bridge tool keeps, in millimetres.
pub const BRIDGE_MIN_MM: f64 = 1.0;

/// Longest run the Bridge tool keeps, in millimetres.
pub const BRIDGE_MAX_MM: f64 = 20.0;

/// The panel's own frame layers, which are not a board edge.
///
/// `Panel_Rails` is mechanical and never an outline trace, but it is listed
/// beside the outline layers so a press on the frame can never name a cut path
/// by accident. `Panel_Ring` is an outline layer and is listed for the same
/// reason: it is the rail's inner edge, not a board's profile.
const FRAME_LAYERS: [&str; 5] = [
    "Panel_Outline",
    "Panel_Rails",
    "Panel_Ring",
    EXTRA_CUT_LAYER,
    "Panel_Inner_Border",
];

/// One straight outline trace under a press, in panel nanometres.
///
/// The anchor is the press projected onto the trace: the run is measured from
/// there, so the pointer may be a fraction of a millimetre off the cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CutPath {
    /// The trace's first end.
    pub from: Point,
    /// The trace's second end.
    pub to: Point,
    /// The press projected onto the trace, where the run begins.
    pub anchor: Point,
}

/// A run kept between a cut path's anchor and the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BridgeRun {
    /// The run's first end, on the trace.
    pub start: Point,
    /// The run's second end, on the trace.
    pub end: Point,
    /// The run's length, millimetres.
    pub length_mm: f64,
    /// The entry a release adds; `None` while the run is too short to keep.
    pub bridge: Option<Bridge>,
}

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
    let origin = geometry.origin(column, row);
    (origin.x.get(), origin.y.get())
}

/// A cell-local millimetre point as a panel point.
///
/// Rotation needs no separate term: the cell box is the placed box, so the
/// origin already moved with the rotated instance.
fn cell_point(geometry: &Geometry, column: i64, row: i64, at: [f64; 2]) -> Point {
    let (x, y) = cell_origin(geometry, column, row);
    Point::new(Nm::new(x + mm(at[0]).get()), Nm::new(y + mm(at[1]).get()))
}

/// The straight two-point outline trace nearest to `at`, within `grab`.
///
/// Only an instance's own outline is a cut path: an arc, a region and a corner
/// where two traces meet have no single direction to drag along, and the
/// panel's frame layers are not material. `None` is the answer for a gap
/// between traces as well, so the tool can say that nothing was grabbed.
#[must_use]
pub fn cut_path_at(panel: &Board, at: Point, grab: Nm) -> Option<CutPath> {
    let mut best: Option<(f64, CutPath)> = None;
    for layer in &panel.layers {
        if layer.kind() != LayerKind::Outline || FRAME_LAYERS.contains(&layer.name.as_str()) {
            continue;
        }
        for object in &layer.objects {
            if object.kind != ObjectKind::Trace || object.len != 2 {
                continue;
            }
            let points = layer.object_points(object);
            let (from, to) = (points[0], points[1]);
            let Some((ux, uy, length)) = direction(from, to) else {
                continue;
            };
            let along = projection(from, ux, uy, at).clamp(0.0, length);
            let anchor = along_point(from, ux, uy, along);
            let offset = distance(&at, &anchor);
            if offset > grab.get() as f64 {
                continue;
            }
            if best.as_ref().is_none_or(|(nearest, _)| offset < *nearest) {
                best = Some((offset, CutPath { from, to, anchor }));
            }
        }
    }
    best.map(|(_, path)| path)
}

/// Turns a drag along `path` into the run the release would keep.
///
/// The pointer projects onto the path and clamps to its ends; the run keeps at
/// most [`BRIDGE_MAX_MM`] from the anchor and is `None` as a bridge while it is
/// shorter than [`BRIDGE_MIN_MM`]. The run itself is returned either way, so
/// the overlay and the status line can show a drag that is not a bridge yet.
#[must_use]
pub fn bridge_run(path: CutPath, pointer: Point, cells: &[BBox]) -> Option<BridgeRun> {
    let (ux, uy, length) = direction(path.from, path.to)?;
    let anchor = projection(path.from, ux, uy, path.anchor).clamp(0.0, length);
    let target = projection(path.from, ux, uy, pointer).clamp(0.0, length);
    let delta = target - anchor;
    let sign = if delta < 0.0 { -1.0 } else { 1.0 };
    let kept = delta.abs().min(mm(BRIDGE_MAX_MM).get() as f64);
    let end_along = anchor + sign * kept;
    let start = along_point(path.from, ux, uy, anchor);
    let end = along_point(path.from, ux, uy, end_along);
    let middle = along_point(path.from, ux, uy, (anchor + end_along) / 2.0);
    let length_mm = kept / 1e6;
    let bridge = (length_mm >= BRIDGE_MIN_MM)
        .then(|| cell_local(cells, middle))
        .flatten()
        .map(|(_, local)| Bridge {
            cell: Cell::All,
            at: local,
            length_mm,
        });
    Some(BridgeRun {
        start,
        end,
        length_mm,
        bridge,
    })
}

/// The cell a panel point falls in, with the point local to that cell.
///
/// Cells are in the column-major order [`panel_cells`](super::panel_cells)
/// gives; the local millimetres are what a [`Bridge`] stores, so the entry
/// repeats at the same place in every instance.
#[must_use]
pub fn cell_local(cells: &[BBox], point: Point) -> Option<(usize, [f64; 2])> {
    let index = cells.iter().position(|cell| cell.contains(point))?;
    let cell = cells[index];
    Some((
        index,
        [
            (point.x.get() - cell.min().x.get()) as f64 / 1e6,
            (point.y.get() - cell.min().y.get()) as f64 / 1e6,
        ],
    ))
}

/// The nearest bridge to a panel point, within `radius`.
///
/// A bridge is stored local to a cell, so it is compared where the build puts
/// it: once per cell it applies to.
#[must_use]
pub fn bridge_at(spec: &PanelSpec, cells: &[BBox], point: Point, radius: Nm) -> Option<usize> {
    nearest_bridge(&spec.bridges, cells, point, radius)
}

/// The index of the nearest bridge to a panel point, within `radius`.
fn nearest_bridge(bridges: &[Bridge], cells: &[BBox], point: Point, radius: Nm) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for (index, bridge) in bridges.iter().enumerate() {
        for (cell_index, cell) in cells.iter().enumerate() {
            if !selects(bridge.cell, cell_index as u32) {
                continue;
            }
            let position = Point::new(
                Nm::new(cell.min().x.get() + mm(bridge.at[0]).get()),
                Nm::new(cell.min().y.get() + mm(bridge.at[1]).get()),
            );
            let offset = distance(&point, &position);
            if offset > radius.get() as f64 {
                continue;
            }
            if best.as_ref().is_none_or(|(nearest, _)| offset < *nearest) {
                best = Some((offset, index));
            }
        }
    }
    best.map(|(_, index)| index)
}

/// Removes the bridge nearest to a panel point, returning it.
///
/// A Delete click names one bridge, not a set: a hand-drawn run has no stable
/// key to collect, and the nearest centre is what the click means.
pub fn take_bridge(
    bridges: &mut Vec<Bridge>,
    cells: &[BBox],
    point: Point,
    radius: Nm,
) -> Option<Bridge> {
    let index = nearest_bridge(bridges, cells, point, radius)?;
    Some(bridges.remove(index))
}

/// The unit direction and length of a trace, or `None` when it is a point.
fn direction(from: Point, to: Point) -> Option<(f64, f64, f64)> {
    let (dx, dy) = (
        (to.x.get() - from.x.get()) as f64,
        (to.y.get() - from.y.get()) as f64,
    );
    let length = dx.hypot(dy);
    (length >= MIN_PIECE_NM).then(|| (dx / length, dy / length, length))
}

/// How far along a unit direction a point projects, in nanometres.
fn projection(from: Point, ux: f64, uy: f64, point: Point) -> f64 {
    let (vx, vy) = (
        (point.x.get() - from.x.get()) as f64,
        (point.y.get() - from.y.get()) as f64,
    );
    vx * ux + vy * uy
}

/// The point `along` nanometres from `from` in a unit direction.
fn along_point(from: Point, ux: f64, uy: f64, along: f64) -> Point {
    nm_point(
        from.x.get() as f64 + ux * along,
        from.y.get() as f64 + uy * along,
    )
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
    name == "Panel_Outline" || name == "Panel_Ring" || name == EXTRA_CUT_LAYER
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
