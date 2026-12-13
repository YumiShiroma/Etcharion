//! Manual cuts: the extra cut drawn in the band beside a board.
//!
//! The pass works in placed cell coordinates: the origin is the lower-left
//! corner of the box `cell_bounds` gives after rotation, x runs right, y runs
//! up, and the unit is millimetres. The instance's own rotation is already
//! inside that box, so a cell-local point becomes a panel point by adding the
//! cell origin alone; no second rotation is applied here.

use super::*;

use etcharion_model::LayerColors;

/// The layer the manual extra cuts are drawn on.
///
/// It is an outline layer, so an export writes it as its own profile file, but
/// it is not a board outline: the scribe clipping and the ring search both skip
/// it by name.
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
