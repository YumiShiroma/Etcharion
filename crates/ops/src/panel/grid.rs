//! The panel grid and the transform of one instance into its cell.
//!
//! A cell is the source's own box after rotation, and an instance lands with
//! its rotated minimum on the cell origin. The grid is computed once and asked
//! for cell origins and pitches by every feature, so the ring, the tabs and the
//! live numbers cannot disagree about where a board sits.

use super::*;

/// The panel grid, computed once and reused by every feature.
pub(crate) struct Geometry {
    pub(super) cell_w: i64,
    pub(super) cell_h: i64,
    pub(super) gap: i64,
    /// Columns and rows of the array.
    pub(super) columns: i64,
    pub(super) rows: i64,
    /// Width of the routed ring channel, half the gap; zero outside the mode.
    pub(super) channel: i64,
    /// Extra pitch between the columns for an inner rail.
    pub(super) inner_x: i64,
    /// Extra pitch between the rows for an inner rail.
    pub(super) inner_y: i64,
    /// Routed channel between the field and the left/right rails.
    pub(super) moat_x: i64,
    /// Routed channel between the field and the top/bottom rails.
    pub(super) moat_y: i64,
    pub(super) rail_x: i64,
    pub(super) rail_y: i64,
    /// Where the board field starts, past the rail and its channel.
    pub(super) field_x: i64,
    pub(super) field_y: i64,
    pub(super) panel_w: i64,
    pub(super) panel_h: i64,
    pub(super) quarter: i32,
}

impl Geometry {
    /// The grid for one cell size, shared by the build and the live numbers.
    pub(crate) fn from_cells(spec: &PanelSpec, cell_w: i64, cell_h: i64, quarter: i32) -> Self {
        if spec.inner_rails.enabled() {
            return Self::rings(spec, cell_w, cell_h, quarter);
        }
        let gap = mm(spec.gap_mm).get();
        let width = mm(spec.rail_mm).get();
        let rail_x = if spec.rails.left_right() { width } else { 0 };
        let rail_y = if spec.rails.top_bottom() { width } else { 0 };
        // Only a routed attachment leaves a channel to the rail; a V-cut frame
        // is scored where the board meets it, with no gap to cross.
        let routed = matches!(
            spec.attachment,
            FrameAttachment::Tabs | FrameAttachment::Mixed
        );
        let rail_gap = if routed {
            mm(spec.rail_gap_mm).get()
        } else {
            0
        };
        let moat_x = if rail_x > 0 { rail_gap } else { 0 };
        let moat_y = if rail_y > 0 { rail_gap } else { 0 };
        let field_x = rail_x + moat_x;
        let field_y = rail_y + moat_y;
        let columns = i64::from(spec.columns);
        let rows = i64::from(spec.rows);
        let panel_w = cell_w * columns + gap * (columns - 1) + rail_x * 2 + moat_x * 2;
        let panel_h = cell_h * rows + gap * (rows - 1) + rail_y * 2 + moat_y * 2;
        Self {
            cell_w,
            cell_h,
            gap,
            columns,
            rows,
            channel: 0,
            inner_x: 0,
            inner_y: 0,
            moat_x,
            moat_y,
            rail_x,
            rail_y,
            field_x,
            field_y,
            panel_w,
            panel_h,
            quarter,
        }
    }

    /// The grid of the routed-ring topology: a channel around every board and
    /// the panel edge `g + rail` outside the array.
    ///
    /// `rail_gap_mm` plays no part: the channel is `g`, not a separate setting,
    /// and the ring itself is the rail's inner edge.
    fn rings(spec: &PanelSpec, cell_w: i64, cell_h: i64, quarter: i32) -> Self {
        let gap = mm(spec.gap_mm).get();
        let channel = gap / 2;
        let width = mm(spec.rail_mm).get();
        let rail_x = if spec.rails.left_right() { width } else { 0 };
        let rail_y = if spec.rails.top_bottom() { width } else { 0 };
        let inner = mm(spec.inner_rail_mm.clamp(0.0, MAX_INNER_RAIL_MM)).get();
        let columns = i64::from(spec.columns);
        let rows = i64::from(spec.rows);
        let inner_x = if spec.inner_rails.between_columns() {
            inner
        } else {
            0
        };
        let inner_y = if spec.inner_rails.between_rows() {
            inner
        } else {
            0
        };
        // Every side keeps the channel, rail or no rail: the ring lies in it.
        let panel_w = cell_w * columns
            + gap * (columns - 1)
            + inner_x * (columns - 1)
            + (channel + rail_x) * 2;
        let panel_h =
            cell_h * rows + gap * (rows - 1) + inner_y * (rows - 1) + (channel + rail_y) * 2;
        Self {
            cell_w,
            cell_h,
            gap,
            columns,
            rows,
            channel,
            inner_x,
            inner_y,
            moat_x: channel,
            moat_y: channel,
            rail_x,
            rail_y,
            field_x: rail_x + channel,
            field_y: rail_y + channel,
            panel_w,
            panel_h,
            quarter,
        }
    }

    /// The lower-left corner of one cell, in panel nanometres.
    pub(crate) fn origin(&self, column: i64, row: i64) -> Point {
        Point::new(
            Nm::new(self.field_x + column * (self.cell_w + self.gap + self.inner_x)),
            Nm::new(self.field_y + row * (self.cell_h + self.gap + self.inner_y)),
        )
    }

    /// Whether the panel carries a routed ring around every board.
    pub(crate) fn has_rings(&self) -> bool {
        self.channel > 0
    }
}

/// The smallest rotated corner of the source, so an instance's own minimum
/// lands on its grid origin.
pub(crate) fn placed_min(bounds: &BBox, pivot: Point, quarter: i32) -> Point {
    let corners = [
        bounds.min(),
        Point::new(bounds.max().x, bounds.min().y),
        bounds.max(),
        Point::new(bounds.min().x, bounds.max().y),
    ];
    let mut min_x = i64::MAX;
    let mut min_y = i64::MAX;
    for corner in corners {
        let rotated = rotate_point(corner, pivot, quarter);
        min_x = min_x.min(rotated.x.get());
        min_y = min_y.min(rotated.y.get());
    }
    Point::new(Nm::new(min_x), Nm::new(min_y))
}

/// Maps a source point of one instance to its panel position.
///
/// One source outline is read once and moved four times by the ring pass; the
/// transform has to match `place_instances` exactly, or a tab would sit on an
/// outline the build never drew.
pub(crate) fn instance_point(
    bounds: &BBox,
    geometry: &Geometry,
    column: i64,
    row: i64,
    point: Point,
) -> Point {
    let pivot = bounds.centre();
    let placed = placed_min(bounds, pivot, geometry.quarter);
    let origin = geometry.origin(column, row);
    let rotated = rotate_point(point, pivot, geometry.quarter);
    Point::new(
        Nm::new(rotated.x.get() + origin.x.get() - placed.x.get()),
        Nm::new(rotated.y.get() + origin.y.get() - placed.y.get()),
    )
}

pub(crate) fn rotate_point(point: Point, pivot: Point, quarter: i32) -> Point {
    let dx = point.x.get() - pivot.x.get();
    let dy = point.y.get() - pivot.y.get();
    let (x, y) = match quarter.rem_euclid(4) {
        1 => (-dy, dx),
        2 => (-dx, -dy),
        3 => (dy, -dx),
        _ => (dx, dy),
    };
    Point::new(Nm::new(pivot.x.get() + x), Nm::new(pivot.y.get() + y))
}
