//! The features added to a panel: rails, seams, tabs, vents and marks.
//!
//! These are ordinary layers on the built board, so every function here adds
//! geometry and reports how many features it placed for the summary.

use super::*;

pub(super) fn add_fixtures(
    panel: &mut Board,
    spec: &PanelSpec,
    geometry: &Geometry,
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
        for point in points {
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point], &[]);
            fiducials += 1;
        }
        panel.push(layer);
    }

    let mut seams = 0;
    if spec.attachment == FrameAttachment::VScore {
        let mut layer = Layer::new("V-Score", LayerKind::Mechanical, LayerSide::None);
        for column in 1..i64::from(spec.columns) {
            let x = geometry.rail_x + column * (geometry.cell_w + geometry.gap) - geometry.gap / 2;
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(100_000),
                &[
                    Point::new(Nm::new(x), Nm::new(geometry.rail_y)),
                    Point::new(Nm::new(x), Nm::new(geometry.panel_h - geometry.rail_y)),
                ],
                &[],
            );
            seams += 1;
        }
        for row in 1..i64::from(spec.rows) {
            let y = geometry.rail_y + row * (geometry.cell_h + geometry.gap) - geometry.gap / 2;
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(100_000),
                &[
                    Point::new(Nm::new(geometry.rail_x), Nm::new(y)),
                    Point::new(Nm::new(geometry.panel_w - geometry.rail_x), Nm::new(y)),
                ],
                &[],
            );
            seams += 1;
        }
        // The array border is scored only where a rail has to break away.
        if geometry.rail_x > 0 {
            for x in [geometry.rail_x, geometry.panel_w - geometry.rail_x] {
                layer.add_object(
                    ObjectKind::Trace,
                    0,
                    Nm::new(100_000),
                    &[
                        Point::new(Nm::new(x), Nm::new(geometry.rail_y)),
                        Point::new(Nm::new(x), Nm::new(geometry.panel_h - geometry.rail_y)),
                    ],
                    &[],
                );
                seams += 1;
            }
        }
        if geometry.rail_y > 0 {
            for y in [geometry.rail_y, geometry.panel_h - geometry.rail_y] {
                layer.add_object(
                    ObjectKind::Trace,
                    0,
                    Nm::new(100_000),
                    &[
                        Point::new(Nm::new(geometry.rail_x), Nm::new(y)),
                        Point::new(Nm::new(geometry.panel_w - geometry.rail_x), Nm::new(y)),
                    ],
                    &[],
                );
                seams += 1;
            }
        }
        if seams > 0 {
            panel.push(layer);
        }
    }

    (fiducials, seams)
}

/// Adds a tab on every edge that has material beyond it.
///
/// The bridge length is the gap for a neighbour and the rail width at the
/// frame: one reach for both would run the tab into the board next door.
pub(super) fn add_tabs(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> usize {
    let width = mm(spec.tab_mm).get();
    if spec.attachment != FrameAttachment::Tabs || width <= 0 || spec.tabs_per_edge == 0 {
        return 0;
    }
    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);
    let mut layer = Layer::new("Tabs", LayerKind::Mechanical, LayerSide::None);
    let mut tabs = 0;
    for column in 0..columns {
        for row in 0..rows {
            let x = geometry.rail_x + column * (geometry.cell_w + geometry.gap);
            let y = geometry.rail_y + row * (geometry.cell_h + geometry.gap);
            for index in 1..=i64::from(spec.tabs_per_edge) {
                let along_y = y + geometry.cell_h * index / (i64::from(spec.tabs_per_edge) + 1);
                let along_x = x + geometry.cell_w * index / (i64::from(spec.tabs_per_edge) + 1);
                // Left: a neighbour across the gap, or the rail at the edge.
                if column > 0 && geometry.gap > 0 {
                    tabs += tab(
                        &mut layer,
                        x - geometry.gap,
                        along_y - width / 2,
                        x,
                        along_y + width / 2,
                    );
                } else if column == 0 && geometry.rail_x > 0 {
                    tabs += tab(
                        &mut layer,
                        x - geometry.rail_x,
                        along_y - width / 2,
                        x,
                        along_y + width / 2,
                    );
                }
                if column + 1 < columns && geometry.gap > 0 {
                    tabs += tab(
                        &mut layer,
                        x + geometry.cell_w,
                        along_y - width / 2,
                        x + geometry.cell_w + geometry.gap,
                        along_y + width / 2,
                    );
                } else if column + 1 == columns && geometry.rail_x > 0 {
                    tabs += tab(
                        &mut layer,
                        x + geometry.cell_w,
                        along_y - width / 2,
                        x + geometry.cell_w + geometry.rail_x,
                        along_y + width / 2,
                    );
                }
                if row > 0 && geometry.gap > 0 {
                    tabs += tab(
                        &mut layer,
                        along_x - width / 2,
                        y - geometry.gap,
                        along_x + width / 2,
                        y,
                    );
                } else if row == 0 && geometry.rail_y > 0 {
                    tabs += tab(
                        &mut layer,
                        along_x - width / 2,
                        y - geometry.rail_y,
                        along_x + width / 2,
                        y,
                    );
                }
                if row + 1 < rows && geometry.gap > 0 {
                    tabs += tab(
                        &mut layer,
                        along_x - width / 2,
                        y + geometry.cell_h,
                        along_x + width / 2,
                        y + geometry.cell_h + geometry.gap,
                    );
                } else if row + 1 == rows && geometry.rail_y > 0 {
                    tabs += tab(
                        &mut layer,
                        along_x - width / 2,
                        y + geometry.cell_h,
                        along_x + width / 2,
                        y + geometry.cell_h + geometry.rail_y,
                    );
                }
            }
        }
    }
    if tabs > 0 {
        panel.push(layer);
    }
    tabs
}

/// How many tabs the build will place, for the live numbers.
pub(super) fn count_tabs(spec: &PanelSpec, geometry: &Geometry) -> usize {
    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);
    let per_edge = spec.tabs_per_edge as usize;
    let mut edges = 0;
    for column in 0..columns {
        for row in 0..rows {
            let left = if column > 0 {
                geometry.gap > 0
            } else {
                geometry.rail_x > 0
            };
            let right = if column + 1 < columns {
                geometry.gap > 0
            } else {
                geometry.rail_x > 0
            };
            let bottom = if row > 0 {
                geometry.gap > 0
            } else {
                geometry.rail_y > 0
            };
            let top = if row + 1 < rows {
                geometry.gap > 0
            } else {
                geometry.rail_y > 0
            };
            edges +=
                usize::from(left) + usize::from(right) + usize::from(bottom) + usize::from(top);
        }
    }
    edges * per_edge
}

pub(super) fn tab(layer: &mut Layer, x0: i64, y0: i64, x1: i64, y1: i64) -> usize {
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
    1
}

/// Routes the array border out, leaving a bridge wherever a tab crosses it.
///
/// Without the route the rail is one piece with every board on the perimeter;
/// the tabs are what remains of that material after the cut.
pub(super) fn add_route(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> usize {
    if spec.attachment != FrameAttachment::Tabs
        || spec.tab_mm <= 0.0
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

/// Drills the break line of every tab.
pub(super) fn add_mouse_bites(panel: &mut Board, spec: &PanelSpec) -> usize {
    let diameter = mm(spec.mouse_bite_mm);
    if spec.attachment != FrameAttachment::Tabs
        || diameter.get() <= 0
        || spec.tab_mm <= 0.0
        || spec.tabs_per_edge == 0
    {
        return 0;
    }
    let Some(tabs) = panel
        .layers
        .iter()
        .find(|layer| layer.name == "Tabs")
        .cloned()
    else {
        return 0;
    };

    let mut layer = Layer::new("MouseBites", LayerKind::Drill, LayerSide::None);
    layer.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle { diameter },
        },
    );
    let spacing = (diameter.get() * 3 / 2).max(1);
    let mut bites = 0;
    for object in &tabs.objects {
        let points = tabs.object_points(object);
        let Some(ring) = points.first().zip(points.get(2)) else {
            continue;
        };
        let (x0, y0) = (ring.0.x.get(), ring.0.y.get());
        let (x1, y1) = (ring.1.x.get(), ring.1.y.get());
        // The break line is the short side of the tab rectangle.
        let (from, to) = if (x1 - x0).abs() < (y1 - y0).abs() {
            ((x0, y0), (x0, y1))
        } else {
            ((x0, y0), (x1, y0))
        };
        let length = (to.0 - from.0).abs().max((to.1 - from.1).abs());
        let count = (length / spacing).max(1);
        for step in 0..=count {
            let t = if count == 0 { 0 } else { step };
            let x = from.0 + (to.0 - from.0) * t / count.max(1);
            let y = from.1 + (to.1 - from.1) * t / count.max(1);
            layer.add_object(
                ObjectKind::Flash,
                1,
                Nm::ZERO,
                &[Point::new(Nm::new(x), Nm::new(y))],
                &[],
            );
            bites += 1;
        }
    }
    if bites > 0 {
        panel.push(layer);
    }
    bites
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
