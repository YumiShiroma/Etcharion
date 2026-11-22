//! The features added to a panel: rails, seams, tabs, vents and marks.
//!
//! These are ordinary layers on the built board, so every function here adds
//! geometry and reports how many features it placed for the summary.

use super::*;

use etcharion_model::LayerColors;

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
    let width = mm(spec.rail_mm).get();
    let rail_x = if spec.rails.left_right() { width } else { 0 };
    let rail_y = if spec.rails.top_bottom() { width } else { 0 };
    let gap = mm(spec.gap_mm).get();
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for column in 0..i64::from(spec.columns) {
        let x = rail_x + column * (cell_w + gap);
        xs.push(x);
        xs.push(x + cell_w);
    }
    for row in 0..i64::from(spec.rows) {
        let y = rail_y + row * (cell_h + gap);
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
        let left = rail_x;
        let right = rail_x + i64::from(spec.columns) * (cell_w + gap) - gap;
        let bottom = rail_y;
        let top = rail_y + i64::from(spec.rows) * (cell_h + gap) - gap;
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
    let width = mm(spec.rail_mm).get();
    let rail_x = if spec.rails.left_right() { width } else { 0 };
    let rail_y = if spec.rails.top_bottom() { width } else { 0 };
    let gap = mm(spec.gap_mm).get();
    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);
    let mut lines = Vec::new();
    for column in 1..columns {
        let x = rail_x + column * (cell_w + gap) - gap / 2;
        lines.push(((x, 0), (x, panel_h)));
    }
    for row in 1..rows {
        let y = rail_y + row * (cell_h + gap) - gap / 2;
        lines.push(((0, y), (panel_w, y)));
    }
    lines.push(((rail_x, 0), (rail_x, panel_h)));
    lines.push(((panel_w - rail_x, 0), (panel_w - rail_x, panel_h)));
    lines.push(((0, rail_y), (panel_w, rail_y)));
    lines.push(((0, panel_h - rail_y), (panel_w, panel_h - rail_y)));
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
    lines.len()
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

pub(super) fn add_fixtures(
    panel: &mut Board,
    spec: &PanelSpec,
    geometry: &Geometry,
    stroke: Nm,
) -> (usize, usize) {
    let mut fiducials = 0;
    // The marks belong to the rail: on the panel's field they would be cut
    // away with the board they are meant to guide.
    let points = fiducial_points(spec, geometry.panel_w, geometry.panel_h);
    if !points.is_empty() {
        let diameter = mm(spec.fiducial_mm);
        let mut layer = Layer::new("Fiducials", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle { diameter },
            },
        );
        for &point in &points {
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point], &[]);
            fiducials += 1;
        }
        panel.push(layer);
    }
    if !points.is_empty() && spec.fiducial_mask_mm > 0.0 {
        let opening = mm(spec.fiducial_mask_mm);
        let mut layer = Layer::new("Fiducials_Mask", LayerKind::SolderMask, LayerSide::Top);
        layer.apertures.insert(
            11,
            Aperture {
                code: 11,
                shape: ApertureShape::Circle { diameter: opening },
            },
        );
        for &point in &points {
            layer.add_object(ObjectKind::Flash, 11, Nm::ZERO, &[point], &[]);
        }
        panel.push(layer);
    }

    let seams = match spec.attachment {
        FrameAttachment::VCut => add_scribe_layer(panel, spec, geometry, stroke),
        FrameAttachment::Mixed => add_seam_layer(panel, spec, geometry),
        FrameAttachment::Tabs => 0,
    };

    (fiducials, seams)
}

/// Adds a tab on every edge that has material beyond it.
///
/// The bridge length is the gap for a neighbour and the rail width at the
/// frame: one reach for both would run the tab into the board next door.
pub(super) fn add_tabs(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> Vec<Bridge> {
    let width = mm(spec.tab_mm).get();
    if !matches!(
        spec.attachment,
        FrameAttachment::Tabs | FrameAttachment::Mixed
    ) || width <= 0
        || spec.tabs_per_edge == 0
    {
        return Vec::new();
    }
    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);
    let mut layer = Layer::new("Mouse-bite", LayerKind::Other, LayerSide::None);
    layer.colors = LayerColors::PANEL;
    let mut tabs = Vec::new();
    for column in 0..columns {
        for row in 0..rows {
            let x = geometry.rail_x + column * (geometry.cell_w + geometry.gap);
            let y = geometry.rail_y + row * (geometry.cell_h + geometry.gap);
            for index in 1..=i64::from(spec.tabs_per_edge) {
                let along_y = y + geometry.cell_h * index / (i64::from(spec.tabs_per_edge) + 1);
                let along_x = x + geometry.cell_w * index / (i64::from(spec.tabs_per_edge) + 1);
                // An internal bridge is placed once, from the cell on the far
                // side of the gap; both cells drawing it made two tabs on one
                // spot and two rows of bites.
                if column == 0 {
                    if geometry.rail_x > 0 {
                        tabs.push(tab(
                            &mut layer,
                            x - geometry.rail_x,
                            along_y - width / 2,
                            x,
                            along_y + width / 2,
                            false,
                        ));
                    }
                } else if geometry.gap > 0 {
                    tabs.push(tab(
                        &mut layer,
                        x - geometry.gap,
                        along_y - width / 2,
                        x,
                        along_y + width / 2,
                        false,
                    ));
                }
                if column + 1 == columns && geometry.rail_x > 0 {
                    tabs.push(tab(
                        &mut layer,
                        x + geometry.cell_w,
                        along_y - width / 2,
                        x + geometry.cell_w + geometry.rail_x,
                        along_y + width / 2,
                        false,
                    ));
                }
                if row == 0 {
                    if geometry.rail_y > 0 {
                        tabs.push(tab(
                            &mut layer,
                            along_x - width / 2,
                            y - geometry.rail_y,
                            along_x + width / 2,
                            y,
                            true,
                        ));
                    }
                } else if geometry.gap > 0 {
                    tabs.push(tab(
                        &mut layer,
                        along_x - width / 2,
                        y - geometry.gap,
                        along_x + width / 2,
                        y,
                        true,
                    ));
                }
                if row + 1 == rows && geometry.rail_y > 0 {
                    tabs.push(tab(
                        &mut layer,
                        along_x - width / 2,
                        y + geometry.cell_h,
                        along_x + width / 2,
                        y + geometry.cell_h + geometry.rail_y,
                        true,
                    ));
                }
            }
        }
    }
    if !tabs.is_empty() {
        // The tab layer is a drawing of the break line, like the scribe, so it
        // reads over the artwork rather than under it.
        let above_copper = panel
            .layers
            .iter()
            .position(|layer| layer.kind() == LayerKind::Copper)
            .unwrap_or(0);
        panel.layers.insert(above_copper, layer);
    }
    tabs
}

/// One bridge, and which way its perforation rows run.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bridge {
    pub(super) x0: i64,
    pub(super) y0: i64,
    pub(super) x1: i64,
    pub(super) y1: i64,
    /// True when the bridge crosses a horizontal gap, so the holes run in x.
    pub(super) horizontal: bool,
}

/// How many tabs the build will place, for the live numbers.
pub(super) fn count_tabs(spec: &PanelSpec, geometry: &Geometry) -> usize {
    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);
    let per_edge = spec.tabs_per_edge as usize;
    let mut edges = 0;
    for column in 0..columns {
        for row in 0..rows {
            let left = if column == 0 {
                geometry.rail_x > 0
            } else {
                geometry.gap > 0
            };
            let right = column + 1 == columns && geometry.rail_x > 0;
            let bottom = if row == 0 {
                geometry.rail_y > 0
            } else {
                geometry.gap > 0
            };
            let top = row + 1 == rows && geometry.rail_y > 0;
            edges +=
                usize::from(left) + usize::from(right) + usize::from(bottom) + usize::from(top);
        }
    }
    edges * per_edge
}

/// Adds one bridge rectangle and returns its footprint.
pub(super) fn tab(
    layer: &mut Layer,
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
    horizontal: bool,
) -> Bridge {
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            Point::new(Nm::new(x0), Nm::new(y0)),
            Point::new(Nm::new(x1), Nm::new(y0)),
            Point::new(Nm::new(x1), Nm::new(y1)),
            Point::new(Nm::new(x0), Nm::new(y1)),
        ],
        &[],
    );
    Bridge {
        x0,
        y0,
        x1,
        y1,
        horizontal,
    }
}

/// Routes the array border out, leaving a bridge wherever a tab crosses it.
///
/// Without the route the rail is one piece with every board on the perimeter;
/// the tabs are what remains of that material after the cut.
pub(super) fn add_route(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> usize {
    if !matches!(
        spec.attachment,
        FrameAttachment::Tabs | FrameAttachment::Mixed
    ) || spec.tab_mm <= 0.0
        || spec.tabs_per_edge == 0
        || (geometry.rail_x <= 0 && geometry.rail_y <= 0)
    {
        return 0;
    }
    let half = mm(spec.tab_mm).get() / 2;
    let mut layer = Layer::new("Panel_Route", LayerKind::Mechanical, LayerSide::None);
    let mut cuts = 0;

    let left = geometry.rail_x;
    let right = geometry.panel_w - geometry.rail_x;
    let bottom = geometry.rail_y;
    let top = geometry.panel_h - geometry.rail_y;
    let mut along_x_top = Vec::new();
    let mut along_x_bottom = Vec::new();
    let mut along_y_left = Vec::new();
    let mut along_y_right = Vec::new();
    for column in 0..i64::from(spec.columns) {
        let x = geometry.rail_x + column * (geometry.cell_w + geometry.gap);
        let centres = tab_centres(x, geometry.cell_w, spec.tabs_per_edge);
        along_x_top.extend(centres.iter().copied());
        along_x_bottom.extend(centres);
    }
    for row in 0..i64::from(spec.rows) {
        let y = geometry.rail_y + row * (geometry.cell_h + geometry.gap);
        let centres = tab_centres(y, geometry.cell_h, spec.tabs_per_edge);
        along_y_left.extend(centres.iter().copied());
        along_y_right.extend(centres);
    }

    if geometry.rail_y > 0 {
        cuts += cut_edge(&mut layer, (left, top), (right, top), &along_x_top, half);
        cuts += cut_edge(
            &mut layer,
            (left, bottom),
            (right, bottom),
            &along_x_bottom,
            half,
        );
    }
    if geometry.rail_x > 0 {
        cuts += cut_edge(&mut layer, (left, bottom), (left, top), &along_y_left, half);
        cuts += cut_edge(
            &mut layer,
            (right, bottom),
            (right, top),
            &along_y_right,
            half,
        );
    }
    if cuts > 0 {
        panel.push(layer);
    }
    cuts
}

/// Tab centres along one cell edge, evenly spaced and never at a corner.
pub(super) fn tab_centres(start: i64, span: i64, count: u32) -> Vec<i64> {
    let count = i64::from(count);
    (1..=count)
        .map(|index| start + span * index / (count + 1))
        .collect()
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

/// Perforates every tab across its centre line.
///
/// One row per tab, lying on the line through the tab's centre parallel to the
/// board edge it crosses: for a tab over a gap that is the gap centre, for a
/// tab to the rail the middle of the rail. The row is spread evenly over the
/// tab's width, so the holes stay inside the bridge. The same flashes go on
/// the `Mouse-bite` drawing and on a drill layer, so the viewer shows them and
/// the Excellon writer exports them as hits. A tab too narrow for the requested
/// count gets fewer holes rather than holes outside it.
pub(super) fn add_tab_holes(panel: &mut Board, spec: &PanelSpec, tabs: &[Bridge]) -> usize {
    let diameter = mm(spec.mouse_bite_mm);
    let Some(drawing) = panel
        .layers
        .iter()
        .position(|layer| layer.name == "Mouse-bite" && layer.kind() == LayerKind::Other)
    else {
        return 0;
    };
    if spec.tab_holes == 0 || diameter.get() <= 0 || tabs.is_empty() {
        return 0;
    }
    let mut drill = Layer::new("Mouse-bite_Drill", LayerKind::Drill, LayerSide::None);
    for layer in [&mut panel.layers[drawing], &mut drill] {
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle { diameter },
            },
        );
    }
    let mut holes = 0;
    for tab in tabs {
        let (start, span, fixed) = if tab.horizontal {
            (
                tab.x0.min(tab.x1),
                (tab.x1 - tab.x0).abs(),
                (tab.y0 + tab.y1) / 2,
            )
        } else {
            (
                tab.y0.min(tab.y1),
                (tab.y1 - tab.y0).abs(),
                (tab.x0 + tab.x1) / 2,
            )
        };
        let count = hole_count(span, diameter.get(), spec.tab_holes);
        if count == 0 {
            continue;
        }
        let pitch = span / (count as i64 + 1);
        for index in 1..=count as i64 {
            let along = start + pitch * index;
            let point = if tab.horizontal {
                Point::new(Nm::new(along), Nm::new(fixed))
            } else {
                Point::new(Nm::new(fixed), Nm::new(along))
            };
            panel.layers[drawing].add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point], &[]);
            drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point], &[]);
            holes += 1;
        }
    }
    if holes > 0 {
        panel.push(drill);
    }
    holes
}

/// How many of the requested holes fit across the bridge.
///
/// One diameter is kept at each end of the row, so a 3 mm tab takes five
/// 0.5 mm bites and a narrower one takes fewer.
fn hole_count(span: i64, diameter: i64, requested: u32) -> usize {
    if diameter <= 0 || span < diameter {
        return 0;
    }
    let fits = (span / diameter - 1).max(1);
    requested.min(fits as u32) as usize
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
                geometry.rail_x + column * (geometry.cell_w + geometry.gap) + geometry.cell_w / 2,
            ),
            Nm::new(geometry.rail_y + row * (geometry.cell_h + geometry.gap) + geometry.cell_h / 2),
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

/// Margin kept free of copper around a placed tab's bridge, in millimetres.
pub const TAB_KEEPOUT_MM: f64 = 0.25;

/// Adds the tabs the owner placed by hand: body, perforation and keepout.
///
/// The bridge body goes on the `Mouse-bite` drawing layer and the holes on
/// `Mouse-bite_Drill`, the drill layer the automatic perforation uses, so the
/// Excellon writer exports them without a panel-specific path. A copper-free
/// tab adds one clear region per copper layer, the body grown by
/// [`TAB_KEEPOUT_MM`] on every side.
pub(super) fn add_placed_tabs(panel: &mut Board, spec: &PanelSpec) -> (usize, usize) {
    if spec.placed_tabs.is_empty() {
        return (0, 0);
    }
    let drawing = ensure_layer(panel, "Mouse-bite", LayerKind::Other);
    let drill = ensure_layer(panel, "Mouse-bite_Drill", LayerKind::Drill);
    let copper = panel
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    let mut placed = 0;
    let mut holes = 0;
    for tab in &spec.placed_tabs {
        let width = mm(tab.width_mm).get();
        let depth = mm(tab.depth_mm).get();
        if width <= 0 || depth <= 0 {
            continue;
        }
        placed += 1;
        let placement = Placement::of(tab);
        let body = placement.rectangle(width as f64 / 2.0, depth as f64 / 2.0);
        panel.layers[drawing].add_object(ObjectKind::Region, 0, Nm::ZERO, &body, &[]);
        if tab.copper_free {
            let margin = mm(TAB_KEEPOUT_MM).get() as f64;
            let keepout =
                placement.rectangle(width as f64 / 2.0 + margin, depth as f64 / 2.0 + margin);
            for &index in &copper {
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
        holes += place_holes(panel, tab, &placement, drawing, drill, width);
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

/// Drills one tab's row on the drawing and the drill layer.
///
/// The row is centred on `at` and runs along the tab's width; a tab too narrow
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
    let offsets = hole_offsets(tab.holes, pitch, width);
    let count = offsets.len();
    let drawing_code = aperture_for(&mut panel.layers[drawing], diameter);
    let drill_code = aperture_for(&mut panel.layers[drill], diameter);
    for offset in offsets {
        let point = placement.point(offset, 0.0);
        panel.layers[drawing].add_object(ObjectKind::Flash, drawing_code, Nm::ZERO, &[point], &[]);
        panel.layers[drill].add_object(ObjectKind::Flash, drill_code, Nm::ZERO, &[point], &[]);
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

/// Offsets of the hole centres from the tab centre, in nanometres.
///
/// A hole may sit at most half a pitch beyond the half-width, because the row
/// is a break line and the bridge corner is trimmed to the first hole. Beyond
/// that the count is reduced one hole at a time; the pitch never changes.
fn hole_offsets(holes: u32, pitch: i64, width: i64) -> Vec<f64> {
    if holes == 0 || pitch <= 0 || width <= 0 {
        return Vec::new();
    }
    let limit = (width as f64 / 2.0 + pitch as f64 / 2.0).min(width as f64);
    let mut count = holes;
    while count > 1 && (count - 1) as f64 / 2.0 * pitch as f64 > limit {
        count -= 1;
    }
    (0..count)
        .map(|index| (f64::from(index) - f64::from(count - 1) / 2.0) * pitch as f64)
        .collect()
}

/// A placed tab's centre and unit axes, in nanometres.
struct Placement {
    centre: (f64, f64),
    /// Along the width, the direction the hole row runs.
    u: (f64, f64),
    /// Across the width, the direction the bridge spans.
    v: (f64, f64),
}

impl Placement {
    fn of(tab: &Tab) -> Self {
        let (sin, cos) = tab.angle_deg.to_radians().sin_cos();
        Self {
            centre: (mm(tab.at[0]).get() as f64, mm(tab.at[1]).get() as f64),
            u: (cos, sin),
            v: (-sin, cos),
        }
    }

    /// A point `along` the width and `across` the depth, rotated by the tab.
    fn point(&self, along: f64, across: f64) -> Point {
        let x = self.centre.0 + along * self.u.0 + across * self.v.0;
        let y = self.centre.1 + along * self.u.1 + across * self.v.1;
        Point::new(Nm::new(x.round() as i64), Nm::new(y.round() as i64))
    }

    /// A centred rectangle, counter-clockwise from the lower-left corner.
    fn rectangle(&self, half_width: f64, half_depth: f64) -> [Point; 4] {
        [
            self.point(-half_width, -half_depth),
            self.point(half_width, -half_depth),
            self.point(half_width, half_depth),
            self.point(-half_width, half_depth),
        ]
    }
}
