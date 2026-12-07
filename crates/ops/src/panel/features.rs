//! The features added to a panel: rails, seams, tabs, vents and marks.
//!
//! These are ordinary layers on the built board, so every function here adds
//! geometry and reports how many features it placed for the summary.

use super::tabs::{Placement, bridge_ring_arcs, hole_offsets, waist_width};
use super::*;

use etcharion_model::LayerColors;

/// Stroke of a tab's contour on the drawing layer, in nanometres.
///
/// The body is a closed outline, not a fill: a thin boundary reads as the edge
/// of the remaining material and leaves the channel visibly open.
const TAB_CONTOUR_NM: i64 = 100_000;

/// D-code of a fiducial pad in each pad layer's own aperture table.
const FIDUCIAL_PAD_CODE: u32 = 10;

/// D-code of a fiducial's mask opening in each mask layer's table.
const FIDUCIAL_MASK_CODE: u32 = 11;

/// The V-cut lines: a full grid along every board edge, across the gaps.
///
/// A line stops at a cell corner only if the next cell shares the edge. With a
/// gap, the line runs through it: the scrap strip between two boards has to be
/// cut at both ends, or it stays connected to its neighbours and to the frame.
pub fn vcut_lines(
    spec: &PanelSpec,
    panel_w: i64,
    panel_h: i64,
    cell_w: i64,
    cell_h: i64,
) -> Vec<((i64, i64), (i64, i64))> {
    let geometry = Geometry::from_cells(spec, cell_w, cell_h, 0);
    let gap = geometry.gap;
    let (field_x, field_y) = (geometry.field_x, geometry.field_y);
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for column in 0..i64::from(spec.columns) {
        let x = field_x + column * (cell_w + gap);
        xs.push(x);
        xs.push(x + cell_w);
    }
    for row in 0..i64::from(spec.rows) {
        let y = field_y + row * (cell_h + gap);
        ys.push(y);
        ys.push(y + cell_h);
    }
    xs.sort_unstable();
    xs.dedup();
    ys.sort_unstable();
    ys.dedup();
    if spec.attachment == FrameAttachment::Mixed {
        // The outer border belongs to the route; scoring it as well would cut
        // the frame free of the tabs that are meant to hold it.
        let left = field_x;
        let right = field_x + i64::from(spec.columns) * (cell_w + gap) - gap;
        let bottom = field_y;
        let top = field_y + i64::from(spec.rows) * (cell_h + gap) - gap;
        xs.retain(|x| *x > left && *x < right);
        ys.retain(|y| *y > bottom && *y < top);
    }
    // The lines go through the process fields as well: a rail has to be cut
    // along the same straight line as the boards it frames, or it stays one
    // piece with them.
    let mut lines = Vec::with_capacity(xs.len() + ys.len());
    for x in xs {
        lines.push(((x, 0), (x, panel_h)));
    }
    for y in ys {
        lines.push(((0, y), (panel_w, y)));
    }
    lines
}

/// The V-cut scribe: gap centres and the field boundary, edge to edge.
///
/// A scribe is what the fabricator scores, so it runs down the middle of every
/// scrap strip and around the field, not along the board edge. The frame lines
/// sit on the field boundary: they cross the rails only when there are none and
/// the field reaches the panel edge.
pub fn scribe_lines(
    spec: &PanelSpec,
    panel_w: i64,
    panel_h: i64,
    cell_w: i64,
    cell_h: i64,
) -> Vec<((i64, i64), (i64, i64))> {
    let geometry = Geometry::from_cells(spec, cell_w, cell_h, 0);
    let (field_x, field_y, gap) = (geometry.field_x, geometry.field_y, geometry.gap);
    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);
    let mut lines = Vec::new();
    for column in 1..columns {
        let x = field_x + column * (cell_w + gap) - gap / 2;
        lines.push(((x, 0), (x, panel_h)));
    }
    for row in 1..rows {
        let y = field_y + row * (cell_h + gap) - gap / 2;
        lines.push(((0, y), (panel_w, y)));
    }
    lines.push(((field_x, 0), (field_x, panel_h)));
    lines.push(((panel_w - field_x, 0), (panel_w - field_x, panel_h)));
    lines.push(((0, field_y), (panel_w, field_y)));
    lines.push(((0, panel_h - field_y), (panel_w, panel_h - field_y)));
    lines
}

/// The scribe's stroke: the source profile's line width, else a thin constant.
pub(super) fn scribe_stroke(source: &Board) -> Nm {
    source
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Outline)
        .flat_map(|layer| &layer.objects)
        .map(|object| object.width)
        .find(|width| width.get() > 0)
        .unwrap_or(Nm::new(SCRIBE_STROKE_NM))
}

/// Adds the scribe layer above copper, so the score reads over the artwork.
fn add_scribe_layer(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry, stroke: Nm) -> usize {
    let lines = scribe_lines(
        spec,
        geometry.panel_w,
        geometry.panel_h,
        geometry.cell_w,
        geometry.cell_h,
    );
    let seams = lines.len();
    let lines = super::scribe::clip(panel, geometry, spec, lines);
    let mut layer = Layer::new("V-Cut", LayerKind::Other, LayerSide::None);
    layer.colors = LayerColors::PANEL;
    for ((x0, y0), (x1, y1)) in &lines {
        layer.add_object(
            ObjectKind::Trace,
            0,
            stroke,
            &[
                Point::new(Nm::new(*x0), Nm::new(*y0)),
                Point::new(Nm::new(*x1), Nm::new(*y1)),
            ],
            &[],
        );
    }
    let above_copper = panel
        .layers
        .iter()
        .position(|layer| layer.kind() == LayerKind::Copper)
        .unwrap_or(0);
    panel.layers.insert(above_copper, layer);
    seams
}

/// The mixed attachment still scores the board border and routes the frame.
fn add_seam_layer(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> usize {
    let lines = vcut_lines(
        spec,
        geometry.panel_w,
        geometry.panel_h,
        geometry.cell_w,
        geometry.cell_h,
    );
    let mut layer = Layer::new("V-Cut", LayerKind::Mechanical, LayerSide::None);
    for ((x0, y0), (x1, y1)) in &lines {
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[
                Point::new(Nm::new(*x0), Nm::new(*y0)),
                Point::new(Nm::new(*x1), Nm::new(*y1)),
            ],
            &[],
        );
    }
    if lines.is_empty() {
        return 0;
    }
    panel.push(layer);
    lines.len()
}

/// Which copper sides carry a fiducial pad and its mask opening.
///
/// A panel is populated and inspected from both sides, so the default puts a
/// mark on each outer copper layer; the inner layers never carry one.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FiducialSides {
    /// Top and bottom alike.
    #[default]
    Both,
    /// The top only.
    Top,
    /// The bottom only.
    Bottom,
}

impl FiducialSides {
    /// Whether this choice puts a mark on the given outer copper side.
    #[must_use]
    pub fn has(self, side: LayerSide) -> bool {
        matches!(
            (self, side),
            (Self::Both, LayerSide::Top | LayerSide::Bottom)
                | (Self::Top, LayerSide::Top)
                | (Self::Bottom, LayerSide::Bottom)
        )
    }

    /// How many outer sides this choice fills.
    #[must_use]
    pub fn count(self) -> usize {
        if self == Self::Both { 2 } else { 1 }
    }
}

/// What the fixture pass placed, for the summary and the live numbers.
pub(super) struct Fixtures {
    /// Fiducial positions: three or four, wherever the rails are.
    pub positions: usize,
    /// Copper pads flashed, one per position and chosen side.
    pub pads: usize,
    /// V-cut seam lines.
    pub seams: usize,
}

/// The pad and mask layer names of one outer side.
const fn fiducial_layer_names(side: LayerSide) -> (&'static str, &'static str) {
    match side {
        LayerSide::Bottom => ("Fiducials_Bottom", "Fiducials_Mask_Bottom"),
        _ => ("Fiducials", "Fiducials_Mask"),
    }
}

/// Flashes a circle at every point on a fresh layer of its own.
fn flash_circles(
    panel: &mut Board,
    name: &str,
    kind: LayerKind,
    side: LayerSide,
    points: &[Point],
    diameter: Nm,
    code: u32,
) -> usize {
    if points.is_empty() || diameter.get() <= 0 {
        return 0;
    }
    let mut layer = Layer::new(name, kind, side);
    layer.apertures.insert(
        code,
        Aperture {
            code,
            shape: ApertureShape::Circle { diameter },
        },
    );
    for &point in points {
        layer.add_object(ObjectKind::Flash, code, Nm::ZERO, &[point], &[]);
    }
    panel.push(layer);
    points.len()
}

pub(super) fn add_fixtures(
    panel: &mut Board,
    spec: &PanelSpec,
    geometry: &Geometry,
    stroke: Nm,
) -> Fixtures {
    // The marks belong to the rail: on the panel's field they would be cut
    // away with the board they are meant to guide.
    let points = fiducial_points(spec, geometry.panel_w, geometry.panel_h);
    let mut pads = 0;
    if !points.is_empty() {
        let diameter = mm(spec.fiducial_mm);
        for side in [LayerSide::Top, LayerSide::Bottom] {
            if !spec.fiducials.has(side) {
                continue;
            }
            let (pad_name, mask_name) = fiducial_layer_names(side);
            pads += flash_circles(
                panel,
                pad_name,
                LayerKind::Copper,
                side,
                &points,
                diameter,
                FIDUCIAL_PAD_CODE,
            );
            if spec.fiducial_mask_mm > 0.0 {
                flash_circles(
                    panel,
                    mask_name,
                    LayerKind::SolderMask,
                    side,
                    &points,
                    mm(spec.fiducial_mask_mm),
                    FIDUCIAL_MASK_CODE,
                );
            }
        }
    }

    let seams = match spec.attachment {
        FrameAttachment::VCut => add_scribe_layer(panel, spec, geometry, stroke),
        FrameAttachment::Mixed => add_seam_layer(panel, spec, geometry),
        FrameAttachment::Tabs => 0,
    };

    Fixtures {
        positions: points.len(),
        pads,
        seams,
    }
}

/// Draws the automatic bridges with the same template as a manual tab.
///
/// The build enumerates them from the grid, so the route, the hole rows and a
/// deletion all name the same `(instance, edge, index)` key.
pub(super) fn add_tabs(panel: &mut Board, tabs: &[GeneratedTab]) -> (usize, usize) {
    if tabs.is_empty() {
        return (0, 0);
    }
    let drawing = ensure_layer(panel, "Mouse-bite", LayerKind::Other);
    let drill = ensure_layer(panel, "Mouse-bite_Drill", LayerKind::Drill);
    let copper = copper_layers(panel);
    let mut holes = 0;
    for generated in tabs {
        holes += draw_bridge(panel, &generated.tab, &copper, drawing, drill);
    }
    (tabs.len(), holes)
}

/// The copper layer indices a keepout has to clear.
fn copper_layers(panel: &Board) -> Vec<usize> {
    panel
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
        .map(|(index, _)| index)
        .collect()
}

/// Draws one bridge: contour, edge rows and the copper-free strips around them.
///
/// The body is a closed polygon on the `Mouse-bite` drawing, not a filled
/// region, and is the same whether the rail behind it carries copper or not.
/// Its four corners carry concave fillets, so the outline reads as the boundary
/// of the material the router leaves between the channel walls. A keepout is a
/// strip on the outer side of each row, grown by [`TAB_KEEPOUT_MM`] from the
/// holes; it touches the bridge edge and never cuts the copper between rows.
fn draw_bridge(
    panel: &mut Board,
    tab: &Tab,
    copper: &[usize],
    drawing: usize,
    drill: usize,
) -> usize {
    let width = mm(tab.width_mm).get();
    let depth = mm(tab.depth_mm).get();
    if width <= 0 || depth <= 0 {
        return 0;
    }
    let placement = Placement::of(tab);
    let (body, arcs) = bridge_ring_arcs(tab);
    if body.len() < 3 {
        return 0;
    }
    let index = panel.layers[drawing].objects.len();
    panel.layers[drawing].add_object(ObjectKind::Polygon, 0, Nm::new(TAB_CONTOUR_NM), &body, &[]);
    // The waist and fillet samples carry the circles they came from, so the
    // Gerber writer puts G02/G03 back instead of chords.
    panel.layers[drawing].set_region_arcs(index, arcs);
    if tab.copper_free {
        for keepout in keepout_strips(tab, &placement) {
            for &index in copper {
                panel.layers[index].add_object_with_polarity(
                    ObjectKind::Region,
                    0,
                    Nm::ZERO,
                    &keepout,
                    &[],
                    true,
                );
            }
        }
    }
    place_holes(panel, tab, &placement, drawing, drill, width)
}

/// The four corners of each row's copper-free strip.
///
/// A row sits on the bridge edge, so its strip runs outwards into the board
/// copper by half a hole plus the margin. Its length is the hole span plus the
/// same margin at each end. The strip begins at the edge: the bridge between
/// two rows stays whole.
fn keepout_strips(tab: &Tab, placement: &Placement) -> Vec<[Point; 4]> {
    let width = mm(tab.width_mm).get();
    let depth = mm(tab.depth_mm).get();
    let diameter = mm(tab.hole_mm).get();
    let pitch = mm(tab.pitch_mm).get();
    let offsets = hole_offsets(tab.holes, pitch, diameter, width, waist_width(width, depth));
    if offsets.is_empty() || diameter <= 0 {
        return Vec::new();
    }
    let margin = mm(TAB_KEEPOUT_MM).get() as f64;
    let half_hole = diameter as f64 / 2.0;
    let along_lo = offsets[0] - half_hole - margin;
    let along_hi = offsets[offsets.len() - 1] + half_hole + margin;
    let mut strips = Vec::new();
    for row in tab.rows.offsets(tab.depth_mm) {
        let row = row * 1e6;
        if row.abs() <= f64::EPSILON {
            continue;
        }
        let edge = row.signum() * depth as f64 / 2.0;
        let into = half_hole + margin;
        let (across_lo, across_hi) = if row > 0.0 {
            (edge, edge + into)
        } else {
            (edge - into, edge)
        };
        strips.push([
            placement.point(along_lo, across_lo),
            placement.point(along_hi, across_lo),
            placement.point(along_hi, across_hi),
            placement.point(along_lo, across_hi),
        ]);
    }
    strips
}

/// Draws the outline of every rail the panel has.
///
/// A tab joins two physical outlines, so the rail's own edge has to exist even
/// when the rail carries no copper: the bridge anchors to this rectangle, not to
/// a fiducial fill. The layer is mechanical; it changes no copper and no hole.
pub(super) fn add_rail_outlines(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> usize {
    if !matches!(
        spec.attachment,
        FrameAttachment::Tabs | FrameAttachment::Mixed
    ) || (geometry.rail_x <= 0 && geometry.rail_y <= 0)
    {
        return 0;
    }
    let mut rails = Vec::new();
    if geometry.rail_x > 0 {
        rails.push((0, geometry.rail_x, 0, geometry.panel_h));
        rails.push((
            geometry.panel_w - geometry.rail_x,
            geometry.panel_w,
            0,
            geometry.panel_h,
        ));
    }
    if geometry.rail_y > 0 {
        rails.push((0, geometry.panel_w, 0, geometry.rail_y));
        rails.push((
            0,
            geometry.panel_w,
            geometry.panel_h - geometry.rail_y,
            geometry.panel_h,
        ));
    }
    if rails.is_empty() {
        return 0;
    }
    let mut layer = Layer::new("Panel_Rails", LayerKind::Mechanical, LayerSide::None);
    for (x0, x1, y0, y1) in &rails {
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[
                Point::new(Nm::new(*x0), Nm::new(*y0)),
                Point::new(Nm::new(*x1), Nm::new(*y0)),
                Point::new(Nm::new(*x1), Nm::new(*y1)),
                Point::new(Nm::new(*x0), Nm::new(*y1)),
                Point::new(Nm::new(*x0), Nm::new(*y0)),
            ],
            &[],
        );
    }
    let count = rails.len();
    panel.push(layer);
    count
}

/// Routes the array border out, leaving a bridge wherever a tab crosses it.
///
/// Without the route the rail is one piece with every board on the perimeter;
/// the tabs are what remains of that material after the cut. A suppressed tab
/// is absent from `tabs`, so the route closes over where it was.
pub(super) fn add_route(
    panel: &mut Board,
    spec: &PanelSpec,
    geometry: &Geometry,
    tabs: &[GeneratedTab],
) -> usize {
    if !matches!(
        spec.attachment,
        FrameAttachment::Tabs | FrameAttachment::Mixed
    ) || spec.tab_mm <= 0.0
        || spec.tabs_per_edge == 0
        || (geometry.rail_x <= 0 && geometry.rail_y <= 0)
    {
        return 0;
    }
    let mut layer = Layer::new("Panel_Route", LayerKind::Mechanical, LayerSide::None);
    let mut cuts = 0;

    let left = geometry.field_x;
    let right = geometry.panel_w - geometry.field_x;
    let bottom = geometry.field_y;
    let top = geometry.panel_h - geometry.field_y;
    let half_x = (mm(spec.tab_mm).get() as f64).min(geometry.cell_w as f64) / 2.0;
    let half_y = (mm(spec.tab_mm).get() as f64).min(geometry.cell_h as f64) / 2.0;
    let mut along_x_top = Vec::new();
    let mut along_x_bottom = Vec::new();
    let mut along_y_left = Vec::new();
    let mut along_y_right = Vec::new();
    for generated in tabs {
        let (x, y) = (
            (generated.tab.at[0] * 1e6).round() as i64,
            (generated.tab.at[1] * 1e6).round() as i64,
        );
        match generated.key.edge {
            TabEdge::Top => along_x_top.push(x),
            TabEdge::Bottom => along_x_bottom.push(x),
            TabEdge::Left => along_y_left.push(y),
            TabEdge::Right => along_y_right.push(y),
        }
    }

    if geometry.rail_y > 0 {
        cuts += cut_edge(
            &mut layer,
            (left, top),
            (right, top),
            &along_x_top,
            half_x as i64,
        );
        cuts += cut_edge(
            &mut layer,
            (left, bottom),
            (right, bottom),
            &along_x_bottom,
            half_x as i64,
        );
    }
    if geometry.rail_x > 0 {
        cuts += cut_edge(
            &mut layer,
            (left, bottom),
            (left, top),
            &along_y_left,
            half_y as i64,
        );
        cuts += cut_edge(
            &mut layer,
            (right, bottom),
            (right, top),
            &along_y_right,
            half_y as i64,
        );
    }
    if cuts > 0 {
        panel.push(layer);
    }
    cuts
}

/// Draws one routed edge segment by segment, skipping the bridges.
pub(super) fn cut_edge(
    layer: &mut Layer,
    from: (i64, i64),
    to: (i64, i64),
    centres: &[i64],
    half: i64,
) -> usize {
    let horizontal = from.1 == to.1;
    let (start, end) = if horizontal {
        (from.0.min(to.0), from.0.max(to.0))
    } else {
        (from.1.min(to.1), from.1.max(to.1))
    };
    let fixed = if horizontal { from.1 } else { from.0 };
    let mut sorted = centres.to_vec();
    sorted.sort_unstable();
    let mut cuts = 0;
    let mut cursor = start;
    for centre in sorted {
        let gap_start = centre - half;
        if gap_start > cursor {
            cut_segment(layer, fixed, cursor, gap_start, horizontal);
            cuts += 1;
        }
        cursor = cursor.max(centre + half);
    }
    if cursor < end {
        cut_segment(layer, fixed, cursor, end, horizontal);
        cuts += 1;
    }
    cuts
}

pub(super) fn cut_segment(layer: &mut Layer, fixed: i64, start: i64, end: i64, horizontal: bool) {
    let (a, b) = if horizontal {
        (
            Point::new(Nm::new(start), Nm::new(fixed)),
            Point::new(Nm::new(end), Nm::new(fixed)),
        )
    } else {
        (
            Point::new(Nm::new(fixed), Nm::new(start)),
            Point::new(Nm::new(fixed), Nm::new(end)),
        )
    };
    layer.add_object(ObjectKind::Trace, 0, Nm::new(100_000), &[a, b], &[]);
}

/// Adds the panel edge where a rail actually exists.
///
/// A full rectangle is right when every side has a rail. With rails on only
/// one axis, the other sides are the board field itself: its own outlines say
/// where each board ends, and a straight frame there would run through air.
/// The rail ends still get their caps, so a top rail is a U open toward the
/// field and a side rail is the matching turned U.
pub(super) fn panel_outline(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) {
    let mut layer = Layer::new("Panel_Outline", LayerKind::Outline, LayerSide::None);
    let w = geometry.panel_w;
    let h = geometry.panel_h;
    let point = |x: i64, y: i64| Point::new(Nm::new(x), Nm::new(y));
    let mut add = |points: &[Point]| {
        layer.add_object(ObjectKind::Trace, 0, Nm::new(100_000), points, &[]);
    };
    let full =
        spec.attachment != FrameAttachment::VCut || (geometry.rail_x > 0 && geometry.rail_y > 0);
    if full {
        add(&[
            point(0, 0),
            point(w, 0),
            point(w, h),
            point(0, h),
            point(0, 0),
        ]);
    } else if geometry.rail_y > 0 {
        // Bottom and top rails: outer edge and end caps; the field side is the
        // V-cut seam, not a second outline.
        add(&[
            point(0, geometry.rail_y),
            point(0, 0),
            point(w, 0),
            point(w, geometry.rail_y),
        ]);
        add(&[
            point(0, h - geometry.rail_y),
            point(0, h),
            point(w, h),
            point(w, h - geometry.rail_y),
        ]);
    } else if geometry.rail_x > 0 {
        add(&[
            point(geometry.rail_x, 0),
            point(0, 0),
            point(0, h),
            point(geometry.rail_x, h),
        ]);
        add(&[
            point(w - geometry.rail_x, 0),
            point(w, 0),
            point(w, h),
            point(w - geometry.rail_x, h),
        ]);
    } else {
        return;
    }
    panel.push(layer);
}

/// Adds a rectangular inner border around every instance when the source board
/// is not rectangular, so a V-cut seam meets material on the whole cell edge.
///
/// Only a V-cut frame scores the array border, so only it needs a box: each
/// instance gets a closed rectangle, including the cells on the field boundary.
/// A mixed or tabs array is routed instead — its internal seams and its outer
/// border are milled — and a box side there would draw a second line exactly on
/// the board edge, across every tab that bridges the moat. A single instance has
/// no seam to meet, so it gets no border under any attachment.
///
/// Returns how many instances were boxed: zero for a rectangular board, a tabs
/// or mixed array, and any 1 × 1 panel.
pub(super) fn add_inner_borders(
    panel: &mut Board,
    source: &Board,
    spec: &PanelSpec,
    geometry: &Geometry,
) -> usize {
    if spec.attachment != FrameAttachment::VCut
        || spec.columns * spec.rows <= 1
        || source_is_rectangular(source)
    {
        return 0;
    }
    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);
    let mut layer = Layer::new("Panel_Inner_Border", LayerKind::Outline, LayerSide::None);
    let mut boxed = 0;
    for column in 0..columns {
        for row in 0..rows {
            let x = geometry.field_x + column * (geometry.cell_w + geometry.gap);
            let y = geometry.field_y + row * (geometry.cell_h + geometry.gap);
            let (x1, y1) = (x + geometry.cell_w, y + geometry.cell_h);
            let point = |px: i64, py: i64| Point::new(Nm::new(px), Nm::new(py));
            let (p0, p1) = (point(x, y), point(x1, y));
            let (p2, p3) = (point(x1, y1), point(x, y1));
            // A side on the panel edge with no rail is the board field's own
            // outline; a box there would draw a second frame through air.
            let left = column > 0 || geometry.rail_x > 0;
            let right = column < columns - 1 || geometry.rail_x > 0;
            let bottom = row > 0 || geometry.rail_y > 0;
            let top = row < rows - 1 || geometry.rail_y > 0;
            if left && right && bottom && top {
                layer.add_object(
                    ObjectKind::Trace,
                    0,
                    Nm::new(100_000),
                    &[p0, p1, p2, p3, p0],
                    &[],
                );
            } else {
                for (keep, from, to) in [
                    (bottom, p0, p1),
                    (top, p3, p2),
                    (left, p0, p3),
                    (right, p1, p2),
                ] {
                    if keep {
                        layer.add_object(ObjectKind::Trace, 0, Nm::new(100_000), &[from, to], &[]);
                    }
                }
            }
            boxed += 1;
        }
    }
    panel.push(layer);
    boxed
}

/// True when every border point lies on the edge of the border's own box.
///
/// A circle, an L or any other outline has points inside that box, and a
/// V-cut seam would cut through air there. A board with no border layer has
/// nothing to cut, so it is treated as fine.
pub(super) fn source_is_rectangular(source: &Board) -> bool {
    let Some(border) = source
        .layers
        .iter()
        .find(|layer| layer.kind() == LayerKind::Outline)
    else {
        return true;
    };
    let Some(bounds) = border.bounds() else {
        return true;
    };
    // One micrometre: a Gerber outline is exact to the nanometre, but a
    // rounded corner sampled by a parser can sit a rounding step inside.
    let tolerance = 1_000;
    for object in &border.objects {
        for point in border.object_points(object) {
            let on_x = (point.x.get() - bounds.min().x.get()).abs() <= tolerance
                || (point.x.get() - bounds.max().x.get()).abs() <= tolerance;
            let on_y = (point.y.get() - bounds.min().y.get()).abs() <= tolerance
                || (point.y.get() - bounds.max().y.get()).abs() <= tolerance;
            if !on_x && !on_y {
                return false;
            }
        }
    }
    true
}

pub(super) fn add_vents(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> usize {
    let diameter = mm(spec.vent_mm);
    if diameter.get() <= 0
        || spec.vents_per_rail == 0
        || (geometry.rail_x <= 0 && geometry.rail_y <= 0)
    {
        return 0;
    }
    let mut layer = Layer::new("Vents", LayerKind::Drill, LayerSide::None);
    layer.apertures.insert(
        2,
        Aperture {
            code: 2,
            shape: ApertureShape::Circle { diameter },
        },
    );
    let mut vents = 0;
    let count = i64::from(spec.vents_per_rail);
    let mut hole = |x: i64, y: i64| {
        layer.add_object(
            ObjectKind::Flash,
            2,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
        vents += 1;
    };
    for index in 1..=count {
        if geometry.rail_y > 0 {
            let x = geometry.panel_w * index / (count + 1);
            hole(x, geometry.rail_y / 2);
            hole(x, geometry.panel_h - geometry.rail_y / 2);
        }
        if geometry.rail_x > 0 {
            let y = geometry.panel_h * index / (count + 1);
            hole(geometry.rail_x / 2, y);
            hole(geometry.panel_w - geometry.rail_x / 2, y);
        }
    }
    if vents > 0 {
        panel.push(layer);
    }
    vents
}

pub(super) fn add_bad_markers(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> usize {
    if spec.bad_instances.is_empty() {
        return 0;
    }
    let arm = mm(2.0).get();
    let mut layer = Layer::new("BadBoards", LayerKind::Mechanical, LayerSide::None);
    let mut marked = 0;
    for index in &spec.bad_instances {
        let column = i64::try_from(*index).unwrap_or(0) % i64::from(spec.columns).max(1);
        let row = i64::try_from(*index).unwrap_or(0) / i64::from(spec.columns).max(1);
        if row >= i64::from(spec.rows) {
            continue;
        }
        let centre = Point::new(
            Nm::new(
                geometry.field_x + column * (geometry.cell_w + geometry.gap) + geometry.cell_w / 2,
            ),
            Nm::new(
                geometry.field_y + row * (geometry.cell_h + geometry.gap) + geometry.cell_h / 2,
            ),
        );
        for (dx, dy) in [(arm, arm), (arm, -arm)] {
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(150_000),
                &[
                    Point::new(Nm::new(centre.x.get() - dx), Nm::new(centre.y.get() - dy)),
                    Point::new(Nm::new(centre.x.get() + dx), Nm::new(centre.y.get() + dy)),
                ],
                &[],
            );
        }
        marked += 1;
    }
    if marked > 0 {
        panel.push(layer);
    }
    marked
}

/// Margin kept free of copper around a hole row, in millimetres.
///
/// The owner's correction puts it at 0.3: enough for a clean route, and applied
/// only around the perforation, never around the whole bridge.
pub const TAB_KEEPOUT_MM: f64 = 0.3;

/// Adds the tabs the owner placed by hand with the same template as the
/// automatic ones.
pub(super) fn add_placed_tabs(panel: &mut Board, spec: &PanelSpec) -> (usize, usize) {
    if spec.placed_tabs.is_empty() {
        return (0, 0);
    }
    let drawing = ensure_layer(panel, "Mouse-bite", LayerKind::Other);
    let drill = ensure_layer(panel, "Mouse-bite_Drill", LayerKind::Drill);
    let copper = copper_layers(panel);
    let mut placed = 0;
    let mut holes = 0;
    for tab in &spec.placed_tabs {
        if mm(tab.width_mm).get() <= 0 || mm(tab.depth_mm).get() <= 0 {
            continue;
        }
        placed += 1;
        holes += draw_bridge(panel, tab, &copper, drawing, drill);
    }
    (placed, holes)
}

/// Finds a layer by name and kind, adding it when the panel has none.
///
/// A drawing layer is inserted above the first copper layer, as the automatic
/// tab layer is; a drill layer goes at the end, where the writers look.
fn ensure_layer(panel: &mut Board, name: &str, kind: LayerKind) -> usize {
    if let Some(index) = panel
        .layers
        .iter()
        .position(|layer| layer.name == name && layer.kind() == kind)
    {
        return index;
    }
    let mut layer = Layer::new(name, kind, LayerSide::None);
    if kind == LayerKind::Other {
        layer.colors = LayerColors::PANEL;
        let above = panel
            .layers
            .iter()
            .position(|layer| layer.kind() == LayerKind::Copper)
            .unwrap_or(panel.layers.len());
        panel.layers.insert(above, layer);
        return above;
    }
    panel.push(layer);
    panel.layers.len() - 1
}

/// Drills every row of one tab on the drawing and the drill layer.
///
/// A row is centred along the width and sits on a board edge; a tab too narrow
/// for the requested count is drilled with fewer holes rather than a squeezed
/// pitch, so the owner's spacing survives on the surviving holes.
fn place_holes(
    panel: &mut Board,
    tab: &Tab,
    placement: &Placement,
    drawing: usize,
    drill: usize,
    width: i64,
) -> usize {
    if tab.holes == 0 || tab.hole_mm <= 0.0 || tab.pitch_mm <= 0.0 {
        return 0;
    }
    let diameter = mm(tab.hole_mm);
    let pitch = mm(tab.pitch_mm).get();
    let offsets = hole_offsets(
        tab.holes,
        pitch,
        diameter.get(),
        width,
        waist_width(width, mm(tab.depth_mm).get()),
    );
    if offsets.is_empty() {
        return 0;
    }
    let drawing_code = aperture_for(&mut panel.layers[drawing], diameter);
    let drill_code = aperture_for(&mut panel.layers[drill], diameter);
    let mut count = 0;
    for row in tab.rows.offsets(tab.depth_mm) {
        for offset in &offsets {
            let point = placement.point(*offset, row * 1e6);
            panel.layers[drawing].add_object(
                ObjectKind::Flash,
                drawing_code,
                Nm::ZERO,
                &[point],
                &[],
            );
            panel.layers[drill].add_object(ObjectKind::Flash, drill_code, Nm::ZERO, &[point], &[]);
            count += 1;
        }
    }
    count
}

/// Reuses an existing circle of this diameter, or allocates a code for it.
fn aperture_for(layer: &mut Layer, diameter: Nm) -> u32 {
    if let Some((code, _)) = layer.apertures.iter().find(|(_, aperture)| {
        matches!(aperture.shape, ApertureShape::Circle { diameter: size } if size == diameter)
    }) {
        return *code;
    }
    layer.alloc_aperture(ApertureShape::Circle { diameter })
}
