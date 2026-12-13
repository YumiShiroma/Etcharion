//! The place pattern: one tab, repeated in the cells it names.
//!
//! A placement is stored in cell coordinates rather than panel millimetres, so
//! the same entry holds every board of the array. The build adds the cell's
//! origin to the local point and draws the tab the pattern describes; `Cell::All`
//! is the shape one click writes, and `Cell::Index` keeps one board only.

use super::*;

/// A hand-placed tab that repeats in the cells its `cell` names.
///
/// The point is stored in placed cell coordinates, so one click places the
/// same tab on every board: the build adds the cell's origin and the tab's own
/// geometry is identical in every cell. `Cell::All` is the default; a single
/// cell is the escape hatch for a tab one board needs and its neighbours do
/// not.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CellTab {
    /// Cells the tab repeats in.
    #[serde(default)]
    pub cell: Cell,
    /// Centre of the tab in placed cell millimetres.
    pub at: [f64; 2],
    /// Rotation of the tab about `at`, in degrees.
    pub angle_deg: f64,
    /// Tab length across the cut, millimetres.
    pub depth_mm: f64,
    /// Tab width along the cut, millimetres.
    pub width_mm: f64,
    /// Holes in the perforation row.
    pub holes: u32,
    /// Distance between hole centres, millimetres.
    pub pitch_mm: f64,
    /// Drill diameter, millimetres.
    pub hole_mm: f64,
    /// Whether the copper is cleared around the perforation.
    pub copper_free: bool,
    /// Which board edges carry a hole row.
    #[serde(default)]
    pub rows: TabRows,
}

/// One cell-pattern tab expanded into a cell, in panel millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellTabCopy {
    /// Index into `PanelSpec::cell_tabs`.
    pub pattern: usize,
    /// Index of the cell it lands in, `row * columns + column`.
    pub cell: u32,
    /// The tab as the build draws it.
    pub tab: Tab,
}

/// The cell boxes of a measured panel, in column-major order.
///
/// The orders agree with [`panel_cells`], so a cell index means the same thing
/// to the build, the interface and the specification.
pub(super) fn cell_boxes(geometry: &Geometry) -> Vec<BBox> {
    let mut cells = Vec::with_capacity((geometry.columns * geometry.rows) as usize);
    for column in 0..geometry.columns {
        for row in 0..geometry.rows {
            let origin = geometry.origin(column, row);
            if let Ok(cell) = BBox::new(
                origin,
                Point::new(
                    Nm::new(origin.x.get() + geometry.cell_w),
                    Nm::new(origin.y.get() + geometry.cell_h),
                ),
            ) {
                cells.push(cell);
            }
        }
    }
    cells
}

/// Every cell-pattern tab expanded into the cells it names.
///
/// The local point plus the cell's lower-left corner is the tab's place in the
/// panel; the rest of the geometry travels unchanged, which is what makes one
/// click place the same tab on every board.
#[must_use]
pub fn cell_tab_copies(spec: &PanelSpec, cells: &[BBox]) -> Vec<CellTabCopy> {
    let mut out = Vec::new();
    for (pattern, entry) in spec.cell_tabs.iter().enumerate() {
        for (cell, tab) in expand_entry(entry, cells) {
            out.push(CellTabCopy { pattern, cell, tab });
        }
    }
    out
}

/// One pattern expanded into the absolute tab of every cell it names.
///
/// The cell's lower-left corner is the only term the expansion adds: the
/// pattern's own geometry travels unchanged, so every copy is the same tab.
#[must_use]
pub fn expand_cell_tab(entry: &CellTab, cells: &[BBox]) -> Vec<Tab> {
    expand_entry(entry, cells)
        .into_iter()
        .map(|(_, tab)| tab)
        .collect()
}

/// One pattern with the index of each cell it lands in.
fn expand_entry(entry: &CellTab, cells: &[BBox]) -> Vec<(u32, Tab)> {
    cells
        .iter()
        .enumerate()
        .filter(|(cell, _)| names_cell(entry.cell, *cell as u32))
        .map(|(cell, bounds)| {
            (
                cell as u32,
                Tab {
                    at: [
                        (bounds.min().x.get() + mm(entry.at[0]).get()) as f64 / 1e6,
                        (bounds.min().y.get() + mm(entry.at[1]).get()) as f64 / 1e6,
                    ],
                    angle_deg: entry.angle_deg,
                    depth_mm: entry.depth_mm,
                    width_mm: entry.width_mm,
                    holes: entry.holes,
                    pitch_mm: entry.pitch_mm,
                    hole_mm: entry.hole_mm,
                    copper_free: entry.copper_free,
                    rows: entry.rows,
                },
            )
        })
        .collect()
}

/// The cell nearest a panel point, by distance to its box.
///
/// A click on a board's outline may sit a fraction of a millimetre outside the
/// cell box; the nearest cell is still the one the owner meant. `None` is
/// returned only when there is no cell at all.
#[must_use]
pub fn nearest_cell(cells: &[BBox], point: Point) -> Option<usize> {
    let distance = |cell: &BBox| {
        let dx = if point.x < cell.min().x {
            cell.min().x.get() - point.x.get()
        } else if point.x > cell.max().x {
            point.x.get() - cell.max().x.get()
        } else {
            0
        };
        let dy = if point.y < cell.min().y {
            cell.min().y.get() - point.y.get()
        } else if point.y > cell.max().y {
            point.y.get() - cell.max().y.get()
        } else {
            0
        };
        (dx * dx + dy * dy) as f64
    };
    cells
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))
        .map(|(index, _)| index)
}

/// Whether a cell selection names the cell at `index`.
pub(super) fn names_cell(cell: Cell, index: u32) -> bool {
    match cell {
        Cell::All => true,
        Cell::Index(only) => only == index,
    }
}

/// The cell a panel point falls in, with the point local to that cell.
///
/// `None` means the point is outside every cell and its band; a click on the
/// outermost rail names nothing rather than clamping to a board it did not
/// touch.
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
