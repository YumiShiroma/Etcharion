//! Panelization.
//!
//! A panel is an ordinary board: instances are transformed copies of the source
//! layers, and fabrication features — rails, fiducials, V-score seams, tabs,
//! mouse bites, vents, bad-board marks — are added as normal geometry. Nothing
//! downstream needs a panel-aware code path, which is the same decision the
//! reference implementation made.

use etcharion_model::{
    Aperture, ApertureShape, BBox, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// How to array a board.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PanelSpec {
    /// Columns of instances.
    pub columns: u32,
    /// Rows of instances.
    pub rows: u32,
    /// Gap between instances, millimetres.
    pub gap_mm: f64,
    /// Rail width around the array, millimetres; zero disables rails.
    pub rail_mm: f64,
    /// Fiducial diameter, millimetres; zero disables fiducials.
    pub fiducial_mm: f64,
    /// Draw V-score seams on the gaps.
    pub v_score: bool,
    /// Width of a tab bridging an instance to the rail or its neighbour, in
    /// millimetres; zero disables tabs.
    #[serde(default)]
    pub tab_mm: f64,
    /// Tabs per instance edge.
    #[serde(default)]
    pub tabs_per_edge: u32,
    /// Mouse-bite drill diameter, millimetres; zero disables them.
    #[serde(default)]
    pub mouse_bite_mm: f64,
    /// Rotate every instance by this angle; a multiple of 90.
    #[serde(default)]
    pub rotation_deg: f64,
    /// Instances marked as bad, by index in column-major order.
    #[serde(default)]
    pub bad_instances: Vec<usize>,
    /// Vent hole diameter in the rails, millimetres; zero disables vents.
    #[serde(default)]
    pub vent_mm: f64,
    /// Vent holes per rail.
    #[serde(default)]
    pub vents_per_rail: u32,
}

impl Default for PanelSpec {
    fn default() -> Self {
        Self {
            columns: 2,
            rows: 2,
            gap_mm: 3.0,
            rail_mm: 5.0,
            fiducial_mm: 1.0,
            v_score: true,
            tab_mm: 0.0,
            tabs_per_edge: 0,
            mouse_bite_mm: 0.0,
            rotation_deg: 0.0,
            bad_instances: Vec::new(),
            vent_mm: 0.0,
            vents_per_rail: 0,
        }
    }
}

/// What a panel produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelSummary {
    /// Instances placed.
    pub instances: usize,
    /// Fiducials added.
    pub fiducials: usize,
    /// V-score seams.
    pub seams: usize,
    /// Tabs bridging instances and rails.
    pub tabs: usize,
    /// Mouse-bite holes.
    pub mouse_bites: usize,
    /// Vent holes in the rails.
    pub vents: usize,
    /// Instances marked as bad.
    pub marked: usize,
    /// Instances that got a rectangular inner border because the source board
    /// is not rectangular.
    pub boxed: usize,
    /// Panel size, in nanometres.
    pub width_nm: i64,
    /// Panel height, in nanometres.
    pub height_nm: i64,
}

/// A failure while building a panel.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum PanelError {
    /// The source board has no geometry to array.
    #[error("the source board is empty")]
    EmptySource,
    /// A count or size would produce a degenerate panel.
    #[error("panel dimensions must be positive")]
    InvalidSpec,
    /// Rotation must be a multiple of 90 degrees, so apertures stay axis-aligned.
    #[error("rotation must be a multiple of 90 degrees")]
    InvalidRotation,
}

/// The panel's shape before it exists, for the settings panel's live numbers.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PanelMetrics {
    /// Instances the spec places.
    pub instances: usize,
    /// One cell, across the columns, in nanometres.
    pub cell_w_nm: i64,
    /// One cell, across the rows, in nanometres.
    pub cell_h_nm: i64,
    /// Panel width, in nanometres.
    pub panel_w_nm: i64,
    /// Panel height, in nanometres.
    pub panel_h_nm: i64,
    /// V-score seams the spec draws.
    pub seams: usize,
    /// Fiducials the spec adds.
    pub fiducials: usize,
    /// Whether the outline forces an inner border around every cell.
    pub boxed: bool,
}

/// The panel grid, computed once and reused by every feature.
struct Geometry {
    cell_w: i64,
    cell_h: i64,
    gap: i64,
    rail: i64,
    panel_w: i64,
    panel_h: i64,
    quarter: i32,
}

/// Computes the panel's shape without building it.
///
/// The settings panel shows the size, the seams, the fiducials and whether the
/// outline needs boxing before the user asks for a build; the numbers come from
/// the same grid the build uses, so they cannot disagree with it.
///
/// # Errors
///
/// Returns [`PanelError`] when the source is empty or the specification is
/// degenerate.
pub fn measure_panel(board: &Board, spec: &PanelSpec) -> Result<PanelMetrics, PanelError> {
    let geometry = measure(board, spec)?;
    let seams = if spec.v_score && geometry.gap > 0 {
        i64::from(spec.columns).saturating_sub(1) as usize
            + i64::from(spec.rows).saturating_sub(1) as usize
    } else {
        0
    };
    Ok(PanelMetrics {
        instances: (i64::from(spec.columns) * i64::from(spec.rows)) as usize,
        cell_w_nm: geometry.cell_w,
        cell_h_nm: geometry.cell_h,
        panel_w_nm: geometry.panel_w,
        panel_h_nm: geometry.panel_h,
        seams,
        fiducials: if spec.fiducial_mm > 0.0 { 3 } else { 0 },
        boxed: spec.v_score && !source_is_rectangular(board),
    })
}

/// Builds a panel from a source board.
///
/// # Errors
///
/// Returns [`PanelError`] when the source is empty, the specification is
/// degenerate, or the rotation is not a multiple of 90 degrees.
pub fn panelize(source: &Board, spec: &PanelSpec) -> Result<(Board, PanelSummary), PanelError> {
    let geometry = measure(source, spec)?;
    let mut panel = place_instances(source, spec, &geometry);
    // A V-score cut wants material along the whole cell edge; a board with a
    // curved or notched outline has none, so it is boxed first.
    let boxed = add_inner_borders(&mut panel, source, spec, &geometry);
    let (fiducials, seams) = add_fixtures(&mut panel, spec, &geometry);
    let tabs = add_tabs(&mut panel, spec, &geometry);
    let mouse_bites = add_mouse_bites(&mut panel, spec);
    let vents = add_vents(&mut panel, spec, &geometry);
    let marked = add_bad_markers(&mut panel, spec, &geometry);

    Ok((
        panel,
        PanelSummary {
            instances: (i64::from(spec.columns) * i64::from(spec.rows)) as usize,
            fiducials,
            seams,
            tabs,
            mouse_bites,
            vents,
            marked,
            boxed,
            width_nm: geometry.panel_w,
            height_nm: geometry.panel_h,
        },
    ))
}

/// Adds a rectangular inner border around every instance when the source board
/// is not rectangular, so a V-score seam meets material on the whole cell edge.
///
/// Returns how many instances were boxed: zero for a rectangular board or when
/// V-score is off, because there is no straight cut to protect.
fn add_inner_borders(
    panel: &mut Board,
    source: &Board,
    spec: &PanelSpec,
    geometry: &Geometry,
) -> usize {
    if !spec.v_score || source_is_rectangular(source) {
        return 0;
    }
    let mut layer = Layer::new("Panel_Inner_Border", LayerKind::Outline, LayerSide::None);
    let mut boxed = 0;
    for column in 0..i64::from(spec.columns) {
        for row in 0..i64::from(spec.rows) {
            let x = geometry.rail + column * (geometry.cell_w + geometry.gap);
            let y = geometry.rail + row * (geometry.cell_h + geometry.gap);
            let points = [
                Point::new(Nm::new(x), Nm::new(y)),
                Point::new(Nm::new(x + geometry.cell_w), Nm::new(y)),
                Point::new(Nm::new(x + geometry.cell_w), Nm::new(y + geometry.cell_h)),
                Point::new(Nm::new(x), Nm::new(y + geometry.cell_h)),
                Point::new(Nm::new(x), Nm::new(y)),
            ];
            layer.add_object(ObjectKind::Trace, 0, Nm::new(100_000), &points, &[]);
            boxed += 1;
        }
    }
    if boxed > 0 {
        panel.push(layer);
    }
    boxed
}

/// True when every border point lies on the edge of the border's own box.
///
/// A circle, an L or any other outline has points inside that box, and a
/// V-score seam would cut through air there. A board with no border layer has
/// nothing to cut, so it is treated as fine.
fn source_is_rectangular(source: &Board) -> bool {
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

fn measure(source: &Board, spec: &PanelSpec) -> Result<Geometry, PanelError> {
    if spec.columns == 0 || spec.rows == 0 || spec.gap_mm < 0.0 || spec.rail_mm < 0.0 {
        return Err(PanelError::InvalidSpec);
    }
    let bounds = source.bounds().ok_or(PanelError::EmptySource)?;
    let quarter = quarter_turns(spec.rotation_deg)?;
    let (cell_w, cell_h) = if quarter % 2 == 0 {
        (bounds.width().get(), bounds.height().get())
    } else {
        (bounds.height().get(), bounds.width().get())
    };

    let gap = mm(spec.gap_mm).get();
    let rail = mm(spec.rail_mm).get();
    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);
    let panel_w = cell_w * columns + gap * (columns - 1) + rail * 2;
    let panel_h = cell_h * rows + gap * (rows - 1) + rail * 2;

    Ok(Geometry {
        cell_w,
        cell_h,
        gap,
        rail,
        panel_w,
        panel_h,
        quarter,
    })
}

fn quarter_turns(degrees: f64) -> Result<i32, PanelError> {
    if degrees.rem_euclid(90.0) > f64::EPSILON {
        return Err(PanelError::InvalidRotation);
    }
    Ok((degrees / 90.0).round() as i32)
}

fn place_instances(source: &Board, spec: &PanelSpec, geometry: &Geometry) -> Board {
    let pivot = source
        .bounds()
        .map_or(Point::ORIGIN, |bounds| bounds.centre());
    let mut panel = Board::new();
    for column in 0..i64::from(spec.columns) {
        for row in 0..i64::from(spec.rows) {
            let mut copies: Vec<Layer> = Vec::with_capacity(source.layers.len());
            for layer in &source.layers {
                let mut copy = layer.clone();
                copy.name = format!("{}.c{column}r{row}", layer.name);
                rotate_layer(&mut copy, pivot, geometry.quarter);
                copies.push(copy);
            }

            let origin = Point::new(
                Nm::new(geometry.rail + column * (geometry.cell_w + geometry.gap)),
                Nm::new(geometry.rail + row * (geometry.cell_h + geometry.gap)),
            );
            let placed = bounds_of(&copies).map_or(origin, |bounds| bounds.min());
            let (dx, dy) = (
                Nm::new(origin.x.get() - placed.x.get()),
                Nm::new(origin.y.get() - placed.y.get()),
            );
            for mut copy in copies {
                translate_layer(&mut copy, dx, dy);
                panel.push(copy);
            }
        }
    }

    let mut outline = Layer::new("Panel_Outline", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(geometry.panel_w), Nm::ZERO),
            Point::new(Nm::new(geometry.panel_w), Nm::new(geometry.panel_h)),
            Point::new(Nm::ZERO, Nm::new(geometry.panel_h)),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    panel.push(outline);
    panel
}

fn add_fixtures(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> (usize, usize) {
    let mut fiducials = 0;
    if spec.fiducial_mm > 0.0 {
        let diameter = mm(spec.fiducial_mm);
        let mut layer = Layer::new("Fiducials", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle { diameter },
            },
        );
        let inset = Nm::new(geometry.rail + diameter.get() * 2);
        for point in [
            Point::new(inset, inset),
            Point::new(Nm::new(geometry.panel_w - inset.get()), inset),
            Point::new(inset, Nm::new(geometry.panel_h - inset.get())),
        ] {
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point], &[]);
            fiducials += 1;
        }
        panel.push(layer);
    }

    let mut seams = 0;
    if spec.v_score && geometry.gap > 0 {
        let mut layer = Layer::new("V-Score", LayerKind::Mechanical, LayerSide::None);
        for column in 1..i64::from(spec.columns) {
            let x = geometry.rail + column * (geometry.cell_w + geometry.gap) - geometry.gap / 2;
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(100_000),
                &[
                    Point::new(Nm::new(x), Nm::new(geometry.rail)),
                    Point::new(Nm::new(x), Nm::new(geometry.panel_h - geometry.rail)),
                ],
                &[],
            );
            seams += 1;
        }
        for row in 1..i64::from(spec.rows) {
            let y = geometry.rail + row * (geometry.cell_h + geometry.gap) - geometry.gap / 2;
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(100_000),
                &[
                    Point::new(Nm::new(geometry.rail), Nm::new(y)),
                    Point::new(Nm::new(geometry.panel_w - geometry.rail), Nm::new(y)),
                ],
                &[],
            );
            seams += 1;
        }
        if seams > 0 {
            panel.push(layer);
        }
    }

    (fiducials, seams)
}

/// Adds tabs on every edge that has material beyond it.
fn add_tabs(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> usize {
    let width = mm(spec.tab_mm).get();
    if width <= 0 || spec.tabs_per_edge == 0 {
        return 0;
    }
    let reach = geometry.gap.max(geometry.rail);
    if reach <= 0 {
        return 0;
    }

    let mut layer = Layer::new("Tabs", LayerKind::Mechanical, LayerSide::None);
    let mut tabs = 0;
    for column in 0..i64::from(spec.columns) {
        for row in 0..i64::from(spec.rows) {
            let x = geometry.rail + column * (geometry.cell_w + geometry.gap);
            let y = geometry.rail + row * (geometry.cell_h + geometry.gap);
            let columns = i64::from(spec.columns);
            let rows = i64::from(spec.rows);

            for index in 1..=i64::from(spec.tabs_per_edge) {
                let along_y = y + geometry.cell_h * index / (i64::from(spec.tabs_per_edge) + 1);
                let along_x = x + geometry.cell_w * index / (i64::from(spec.tabs_per_edge) + 1);
                if column > 0 || geometry.rail > 0 {
                    tabs += tab(
                        &mut layer,
                        x - reach,
                        along_y - width / 2,
                        x,
                        along_y + width / 2,
                    );
                }
                if column + 1 < columns || geometry.rail > 0 {
                    tabs += tab(
                        &mut layer,
                        x + geometry.cell_w,
                        along_y - width / 2,
                        x + geometry.cell_w + reach,
                        along_y + width / 2,
                    );
                }
                if row > 0 || geometry.rail > 0 {
                    tabs += tab(
                        &mut layer,
                        along_x - width / 2,
                        y - reach,
                        along_x + width / 2,
                        y,
                    );
                }
                if row + 1 < rows || geometry.rail > 0 {
                    tabs += tab(
                        &mut layer,
                        along_x - width / 2,
                        y + geometry.cell_h,
                        along_x + width / 2,
                        y + geometry.cell_h + reach,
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

fn tab(layer: &mut Layer, x0: i64, y0: i64, x1: i64, y1: i64) -> usize {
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

/// Drills the break line of every tab.
fn add_mouse_bites(panel: &mut Board, spec: &PanelSpec) -> usize {
    let diameter = mm(spec.mouse_bite_mm);
    if diameter.get() <= 0 || spec.tab_mm <= 0.0 || spec.tabs_per_edge == 0 {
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

fn add_vents(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> usize {
    let diameter = mm(spec.vent_mm);
    if diameter.get() <= 0 || spec.vents_per_rail == 0 || geometry.rail <= 0 {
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
    for index in 1..=count {
        let x = geometry.panel_w * index / (count + 1);
        for y in [geometry.rail / 2, geometry.panel_h - geometry.rail / 2] {
            layer.add_object(
                ObjectKind::Flash,
                2,
                Nm::ZERO,
                &[Point::new(Nm::new(x), Nm::new(y))],
                &[],
            );
            vents += 1;
        }
    }
    if vents > 0 {
        panel.push(layer);
    }
    vents
}

fn add_bad_markers(panel: &mut Board, spec: &PanelSpec, geometry: &Geometry) -> usize {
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
                geometry.rail + column * (geometry.cell_w + geometry.gap) + geometry.cell_w / 2,
            ),
            Nm::new(geometry.rail + row * (geometry.cell_h + geometry.gap) + geometry.cell_h / 2),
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

fn bounds_of(layers: &[Layer]) -> Option<BBox> {
    let mut board = Board::new();
    board.layers = layers.to_vec();
    board.bounds()
}

fn rotate_layer(layer: &mut Layer, pivot: Point, quarter: i32) {
    if quarter.rem_euclid(4) == 0 {
        return;
    }
    let objects = layer.objects.len();
    for index in 0..objects {
        let object = layer.objects[index];
        let points = layer
            .object_points(&object)
            .iter()
            .map(|point| rotate_point(*point, pivot, quarter))
            .collect::<Vec<_>>();
        let holes = layer
            .object_holes(&object)
            .map(|ring| {
                ring.iter()
                    .map(|point| rotate_point(*point, pivot, quarter))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let hole_slices = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        layer.replace_object(
            index,
            etcharion_model::ObjectSpec {
                kind: object.kind,
                aperture: object.aperture,
                width: object.width,
                clear: object.clear,
            },
            &points,
            &hole_slices,
        );
    }
}

fn rotate_point(point: Point, pivot: Point, quarter: i32) -> Point {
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

fn translate_layer(layer: &mut Layer, dx: Nm, dy: Nm) {
    let objects = layer.objects.len();
    for index in 0..objects {
        let object = layer.objects[index];
        let points = layer
            .object_points(&object)
            .iter()
            .map(|point| Point::new(point.x + dx, point.y + dy))
            .collect::<Vec<_>>();
        let holes = layer
            .object_holes(&object)
            .map(|ring| {
                ring.iter()
                    .map(|point| Point::new(point.x + dx, point.y + dy))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let hole_slices = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        layer.replace_object(
            index,
            etcharion_model::ObjectSpec {
                kind: object.kind,
                aperture: object.aperture,
                width: object.width,
                clear: object.clear,
            },
            &points,
            &hole_slices,
        );
    }
}

fn mm(value: f64) -> Nm {
    Nm::new((value * 1_000_000.0).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> Board {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(mm(20.0), mm(10.0)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    fn layer<'a>(panel: &'a Board, name: &str) -> Option<&'a Layer> {
        panel.layers.iter().find(|layer| layer.name == name)
    }

    /// A board whose border is a ring, not a rectangle.
    fn round_board() -> Board {
        let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
        let points = (0..12)
            .map(|step| {
                let angle = std::f64::consts::TAU * f64::from(step) / 12.0;
                Point::new(
                    Nm::new((10.0 * angle.cos() * 1e6) as i64),
                    Nm::new((10.0 * angle.sin() * 1e6) as i64),
                )
            })
            .collect::<Vec<_>>();
        border.add_object(ObjectKind::Trace, 0, Nm::new(100_000), &points, &[]);
        let mut board = Board::new();
        board.push(border);
        board
    }

    /// A board whose border is exactly its box.
    fn rectangular_board() -> Board {
        let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
        let points = [
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(mm(20.0), Nm::ZERO),
            Point::new(mm(20.0), mm(10.0)),
            Point::new(Nm::ZERO, mm(10.0)),
            Point::new(Nm::ZERO, Nm::ZERO),
        ];
        border.add_object(ObjectKind::Trace, 0, Nm::new(100_000), &points, &[]);
        let mut board = Board::new();
        board.push(border);
        board
    }

    #[test]
    fn the_measurement_agrees_with_the_build() {
        let spec = PanelSpec::default();
        let (_, summary) = panelize(&round_board(), &spec).unwrap();
        let metrics = measure_panel(&round_board(), &spec).unwrap();
        assert_eq!(metrics.instances, summary.instances);
        assert_eq!(metrics.panel_w_nm, summary.width_nm);
        assert_eq!(metrics.panel_h_nm, summary.height_nm);
        assert_eq!(metrics.seams, summary.seams);
        assert_eq!(metrics.fiducials, summary.fiducials);
        assert!(metrics.boxed == (summary.boxed > 0) && metrics.boxed);
    }

    #[test]
    fn measuring_a_built_panel_would_array_the_array() {
        // Why the interface freezes the build's numbers: the panel replaced the
        // source board, so the same spec measures twice the panel.
        let spec = PanelSpec::default();
        let (panel, summary) = panelize(&round_board(), &spec).unwrap();
        let remeasured = measure_panel(&panel, &spec).unwrap();
        assert!(remeasured.panel_w_nm > summary.width_nm);
    }

    #[test]
    fn a_round_board_is_boxed_before_v_score() {
        let spec = PanelSpec::default();
        let (panel, summary) = panelize(&round_board(), &spec).unwrap();
        assert_eq!(summary.boxed, summary.instances, "every cell is boxed");
        let inner = layer(&panel, "Panel_Inner_Border").expect("the inner border");
        assert_eq!(inner.objects.len(), summary.instances);
        assert_eq!(inner.kind(), LayerKind::Outline);
    }

    #[test]
    fn a_rectangular_board_needs_no_box() {
        let spec = PanelSpec::default();
        let (panel, summary) = panelize(&rectangular_board(), &spec).unwrap();
        assert_eq!(summary.boxed, 0);
        assert!(layer(&panel, "Panel_Inner_Border").is_none());
    }

    #[test]
    fn a_round_board_without_v_score_is_not_boxed() {
        let spec = PanelSpec {
            v_score: false,
            ..PanelSpec::default()
        };
        let (_, summary) = panelize(&round_board(), &spec).unwrap();
        assert_eq!(summary.boxed, 0);
    }

    #[test]
    fn a_two_by_two_array_quadruples_the_geometry() {
        let spec = PanelSpec::default();
        let (panel, summary) = panelize(&board(), &spec).unwrap();

        assert_eq!(summary.instances, 4);
        let copper: usize = panel
            .layers
            .iter()
            .filter(|layer| layer.kind() == LayerKind::Copper && layer.name != "Fiducials")
            .map(|layer| layer.len())
            .sum();
        assert_eq!(copper, 4);
        assert!(summary.width_nm > 2 * 20_000_000);
    }

    #[test]
    fn fiducials_and_seams_are_added() {
        let (panel, summary) = panelize(&board(), &PanelSpec::default()).unwrap();
        assert_eq!(summary.fiducials, 3);
        assert_eq!(summary.seams, 2);
        assert!(layer(&panel, "V-Score").is_some());
    }

    #[test]
    fn features_can_be_switched_off() {
        let spec = PanelSpec {
            fiducial_mm: 0.0,
            v_score: false,
            ..PanelSpec::default()
        };
        let (panel, summary) = panelize(&board(), &spec).unwrap();
        assert_eq!(summary.fiducials, 0);
        assert_eq!(summary.seams, 0);
        assert!(layer(&panel, "V-Score").is_none());
    }

    #[test]
    fn tabs_and_mouse_bites_are_counted() {
        let spec = PanelSpec {
            tab_mm: 1.0,
            tabs_per_edge: 1,
            mouse_bite_mm: 0.5,
            ..PanelSpec::default()
        };
        let (panel, summary) = panelize(&board(), &spec).unwrap();
        // Four instances, four edges each.
        assert_eq!(summary.tabs, 16);
        assert!(
            summary.mouse_bites >= summary.tabs,
            "every tab breaks on a line"
        );
        let bites = layer(&panel, "MouseBites").expect("mouse bites");
        assert!(
            bites
                .objects
                .iter()
                .all(|object| object.kind == ObjectKind::Flash)
        );
    }

    #[test]
    fn rotation_by_ninety_swaps_the_cell() {
        let spec = PanelSpec {
            columns: 1,
            rows: 1,
            gap_mm: 0.0,
            rail_mm: 0.0,
            fiducial_mm: 0.0,
            v_score: false,
            rotation_deg: 90.0,
            ..PanelSpec::default()
        };
        eprintln!(
            "rotation {} quarter {}",
            spec.rotation_deg,
            quarter_turns(spec.rotation_deg).unwrap()
        );
        let (panel, summary) = panelize(&board(), &spec).unwrap();
        eprintln!(
            "panel {} x {}, source bounds {:?}",
            summary.width_nm,
            summary.height_nm,
            board().bounds()
        );
        // The source is 20 x 10 mm; a quarter turn makes it 10 x 20.
        assert_eq!(summary.width_nm, 10_000_000);
        assert_eq!(summary.height_nm, 20_000_000);
        let bounds = panel.bounds().unwrap();
        assert_eq!(bounds.width(), Nm::new(10_000_000));
        assert_eq!(bounds.height(), Nm::new(20_000_000));
    }

    #[test]
    fn a_rotation_off_the_quarter_turn_is_rejected() {
        let spec = PanelSpec {
            rotation_deg: 45.0,
            ..PanelSpec::default()
        };
        assert!(matches!(
            panelize(&board(), &spec),
            Err(PanelError::InvalidRotation)
        ));
    }

    #[test]
    fn vents_land_in_both_rails() {
        let spec = PanelSpec {
            vent_mm: 1.0,
            vents_per_rail: 4,
            ..PanelSpec::default()
        };
        let (panel, summary) = panelize(&board(), &spec).unwrap();
        assert_eq!(summary.vents, 8, "four per rail, two rails");
        assert!(layer(&panel, "Vents").is_some());
    }

    #[test]
    fn a_bad_instance_gets_a_mark() {
        let spec = PanelSpec {
            bad_instances: vec![1],
            ..PanelSpec::default()
        };
        let (panel, summary) = panelize(&board(), &spec).unwrap();
        assert_eq!(summary.marked, 1);
        let marks = layer(&panel, "BadBoards").expect("mark layer");
        assert_eq!(marks.len(), 2, "a cross has two strokes");
    }

    #[test]
    fn an_empty_board_is_rejected() {
        assert!(matches!(
            panelize(&Board::new(), &PanelSpec::default()),
            Err(PanelError::EmptySource)
        ));
    }
}
