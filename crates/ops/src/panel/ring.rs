//! The routed ring around every board of an inner-rail panel.
//!
//! The cell is not the board here. A channel `g = gap / 2` follows the real
//! outline of each instance, the grown contour is written on `Panel_Ring`, and
//! everything left outside the union of those contours is rail. A tab crosses
//! the channel from the board's own edge to the ring, so its near row sits on
//! the outline the router cuts and its far row on the rail's inner edge; the
//! ring contour is therefore broken over the tab body, or a continuous cut
//! would take the tab off the rail and leave the board held by nothing.

use super::tabs::{bridge_layout, tab_drill};
use super::*;
use etcharion_geom::boolean::{self, Compound};
use etcharion_model::{LayerColors, Ring};

/// How far apart two ends of an outline chain may lie and still be joined, in
/// nanometres.
///
/// The Gerber geometry is exact in nanometres; the allowance is for an arc's
/// sampled end, which is rounded once.
const STITCH_NM: i64 = 1_000;

/// Stroke of a ring contour, in nanometres.
const RING_STROKE_NM: i64 = 100_000;

/// How far outside a cell side a tab probe starts, in nanometres.
const PROBE_START_NM: i64 = 1_000;

/// How far a click may miss the outline and still place a tab, in nanometres.
const OUTLINE_SNAP_NM: i64 = 600_000;

/// Clearance the ring cut keeps from a tab body, in nanometres.
///
/// The router that opens the ring has to stop short of the bridge: a cut on the
/// tab's edge grazes the material the tab is made of, and the tab's far row is
/// the break line, not a cut.
const TAB_RING_CLEARANCE_NM: i64 = 100_000;

/// The real outline of every instance, in panel nanometres, cell by cell.
///
/// The order is row-major, `row * columns + column`, the order [`TabKey`] and
/// [`GeneratedTab`] name an instance by; an empty list means the mode is off or
/// the source has no outline to follow.
pub(super) fn cell_outlines(source: &Board, geometry: &Geometry) -> Vec<Vec<Ring>> {
    if !geometry.has_rings() {
        return Vec::new();
    }
    let Some(bounds) = cell_bounds(source) else {
        return Vec::new();
    };
    let local = outline_rings(source);
    let mut cells = Vec::with_capacity((geometry.columns * geometry.rows) as usize);
    for row in 0..geometry.rows {
        for column in 0..geometry.columns {
            cells.push(
                local
                    .iter()
                    .map(|ring| {
                        ring.iter()
                            .map(|point| instance_point(&bounds, geometry, column, row, *point))
                            .collect()
                    })
                    .collect(),
            );
        }
    }
    cells
}

/// The source outline as closed rings, in source nanometres.
///
/// The profile is read as a segment soup by the scribe because a Gerber edge is
/// often a run of two-point strokes; a ring has to be closed before it is
/// grown, so the pieces are chained end to end here. A region is already a
/// ring, and a trace that returns to its start is one too.
pub(super) fn outline_rings(source: &Board) -> Vec<Ring> {
    let mut open: Vec<Ring> = Vec::new();
    let mut closed: Vec<Ring> = Vec::new();
    for layer in &source.layers {
        if layer.kind() != LayerKind::Outline || manual::is_frame_layer(&layer.name) {
            continue;
        }
        for object in &layer.objects {
            let points = layer.object_points(object);
            if points.len() < 2 {
                continue;
            }
            let ring = points.to_vec();
            if object.kind == ObjectKind::Region || joins(ring.first(), ring.last()) {
                closed.push(ring);
            } else {
                open.push(ring);
            }
        }
    }
    let mut rings = stitch(open);
    rings.extend(closed);
    rings.retain(|ring| ring.len() >= 3);
    rings
}

/// Chains open pieces end to end into rings.
///
/// A piece may be traversed in either direction; the ring is closed when its
/// two ends meet, and the repeated closure point is dropped so the caller gets
/// a plain ring. A chain that never closes is kept as it is: the kernel closes
/// an open boundary itself, which is a better answer than losing the board.
fn stitch(pieces: Vec<Ring>) -> Vec<Ring> {
    let mut pieces: Vec<Option<Ring>> = pieces.into_iter().map(Some).collect();
    let mut rings = Vec::new();
    for index in 0..pieces.len() {
        let Some(start) = pieces[index].take() else {
            continue;
        };
        let mut ring = start;
        loop {
            if ring.len() >= 4 && joins(ring.first(), ring.last()) {
                ring.pop();
                break;
            }
            let Some(last) = ring.last().copied() else {
                break;
            };
            let Some(found) = pieces.iter().position(|piece| {
                piece.as_ref().is_some_and(|piece| {
                    joins(piece.first(), Some(&last)) || joins(piece.last(), Some(&last))
                })
            }) else {
                break;
            };
            let Some(mut piece) = pieces[found].take() else {
                break;
            };
            if !joins(piece.first(), Some(&last)) {
                piece.reverse();
            }
            ring.extend(piece.into_iter().skip(1));
        }
        if ring.len() >= 3 {
            rings.push(ring);
        }
    }
    rings
}

/// Whether two ends name the same point, within [`STITCH_NM`].
fn joins(a: Option<&Point>, b: Option<&Point>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    (a.x.get() - b.x.get()).abs() <= STITCH_NM && (a.y.get() - b.y.get()).abs() <= STITCH_NM
}

/// Writes the ring union on `Panel_Ring`, broken over every tab, and returns
/// the contours the union holds.
///
/// Each cell's outline is grown by the channel on its own, so a bay or a lug
/// gets its own offset, and the grown areas are then unioned: where two rings
/// meet with no inner rail between them the union is one contour, and where a
/// rail separates them the union keeps two. A tab bridges the channel, so its
/// body is panel material across the ring: the contour is split there, leaving
/// a gap that opens the tab's far end into the rail. Without the gap the ring
/// would cut every tab off the rail and the array would be held by nothing.
pub(super) fn add_rings(
    panel: &mut Board,
    geometry: &Geometry,
    cells: &[Vec<Ring>],
    tabs: &[Tab],
) -> usize {
    let channel = Nm::new(geometry.channel);
    if channel.get() <= 0 || cells.is_empty() {
        return 0;
    }
    let mut grown: Vec<Ring> = Vec::new();
    for rings in cells {
        for ring in rings {
            for compound in grown_compounds(ring, channel) {
                grown.push(compound.outer);
                grown.extend(compound.holes);
            }
        }
    }
    if grown.is_empty() {
        return 0;
    }
    let Ok(compounds) = boolean::union_all(&grown) else {
        return 0;
    };
    let keepouts = tab_keepouts(tabs);
    let mut layer = Layer::new("Panel_Ring", LayerKind::Outline, LayerSide::None);
    layer.colors = LayerColors::PANEL;
    let mut contours = 0;
    let mut traces = 0;
    for compound in compounds {
        for ring in std::iter::once(compound.outer).chain(compound.holes) {
            contours += 1;
            for chain in split_ring(&ring, &keepouts) {
                add_contour(&mut layer, &chain);
                traces += 1;
            }
        }
    }
    if traces == 0 {
        return 0;
    }
    panel.push(layer);
    contours
}

/// The grown area of one ring, falling back to the ring's own box.
///
/// The kernel refuses a path it cannot stroke; a board still needs a cut path,
/// so its bounding box is grown instead. The fallback is the rectangle the old
/// cells were, which is the right shape for a profile the kernel cannot read.
fn grown_compounds(ring: &Ring, channel: Nm) -> Vec<Compound> {
    if let Ok(compounds) = boolean::grow(ring, channel) {
        return compounds;
    }
    let Some(bounds) = BBox::of_points(ring) else {
        return Vec::new();
    };
    let point = |x: i64, y: i64| Point::new(Nm::new(x), Nm::new(y));
    let (x0, y0) = (bounds.min().x.get(), bounds.min().y.get());
    let (x1, y1) = (bounds.max().x.get(), bounds.max().y.get());
    let box_ring = vec![point(x0, y0), point(x1, y0), point(x1, y1), point(x0, y1)];
    boolean::grow(&box_ring, channel).unwrap_or_default()
}

/// Adds one contour trace: closed when the ring came back to its start.
///
/// A ring with no tab is one closed trace; a ring broken over a tab is a set of
/// open chains, and closing one of those would cut across the gap the tab needs.
fn add_contour(layer: &mut Layer, ring: &[Point]) {
    if ring.len() < 2 {
        return;
    }
    layer.add_object(ObjectKind::Trace, 0, Nm::new(RING_STROKE_NM), ring, &[]);
}

/// A tab body grown by the clearance the ring keeps from it.
struct Keepout {
    body: Compound,
    bounds: BBox,
}

/// The tab bodies grown by [`TAB_RING_CLEARANCE_NM`], unioned.
///
/// The real contour is used, not a rectangle: the waist and the corner fillets
/// are part of the material the router has to clear. A tab that is too small to
/// have a contour is not a body and clears nothing.
fn tab_keepouts(tabs: &[Tab]) -> Vec<Keepout> {
    let mut grown: Vec<Ring> = Vec::new();
    for tab in tabs {
        let contour = super::tabs::tab_contour(tab);
        if contour.len() < 3 {
            continue;
        }
        let ring: Ring = contour
            .iter()
            .map(|[x, y]| {
                Point::new(
                    Nm::new((x * 1e6).round() as i64),
                    Nm::new((y * 1e6).round() as i64),
                )
            })
            .collect();
        for compound in grown_compounds(&ring, Nm::new(TAB_RING_CLEARANCE_NM)) {
            grown.push(compound.outer);
            grown.extend(compound.holes);
        }
    }
    let Ok(bodies) = boolean::union_all(&grown) else {
        return Vec::new();
    };
    bodies
        .into_iter()
        .filter_map(|body| BBox::of_points(&body.outer).map(|bounds| Keepout { body, bounds }))
        .collect()
}

/// Whether a point lies in a tab body grown by the clearance.
fn covered(keepouts: &[Keepout], point: (f64, f64)) -> bool {
    keepouts.iter().any(|keepout| {
        let (x, y) = point;
        let bounds = keepout.bounds;
        x >= bounds.min().x.get() as f64
            && x <= bounds.max().x.get() as f64
            && y >= bounds.min().y.get() as f64
            && y <= bounds.max().y.get() as f64
            && in_ring(&keepout.body.outer, point)
            && !keepout.body.holes.iter().any(|hole| in_ring(hole, point))
    })
}

/// Splits one ring contour where it runs over a tab body.
///
/// Every edge is cut at the keepout boundary and only the parts outside it are
/// kept; the pieces are then chained, so a contour with k tabs comes back as k
/// open chains with a gap of the tab's width plus the clearance at each. A
/// contour no tab touches comes back as one closed chain, first point repeated.
fn split_ring(ring: &Ring, keepouts: &[Keepout]) -> Vec<Ring> {
    let mut closed = ring.clone();
    if closed.first() != closed.last() {
        closed.push(closed[0]);
    }
    let mut chains: Vec<Ring> = Vec::new();
    let mut current: Ring = Vec::new();
    for (a, b) in closed.windows(2).map(|pair| (pair[0], pair[1])) {
        for (from, to) in keep_edge(a, b, keepouts) {
            if current.last() == Some(&from) {
                current.push(to);
            } else {
                if current.len() >= 2 {
                    chains.push(std::mem::take(&mut current));
                }
                current = vec![from, to];
            }
        }
    }
    if current.len() >= 2 {
        chains.push(current);
    }
    // A break away from the first point leaves the loop in two chains that meet
    // at that point: join the last to the first, or the contour would read as
    // open where it is not.
    if chains.len() > 1
        && let (Some(last), Some(first)) = (chains.last(), chains.first())
        && last.last() == first.first()
    {
        let tail = chains.pop().unwrap_or_default();
        let head = chains.remove(0);
        let mut merged = tail;
        merged.extend(head.into_iter().skip(1));
        chains.insert(0, merged);
    }
    chains.retain(|chain| chain.len() >= 2);
    chains
}

/// The parts of one edge that lie outside every tab body.
fn keep_edge(a: Point, b: Point, keepouts: &[Keepout]) -> Vec<(Point, Point)> {
    let (ax, ay) = (a.x.get() as f64, a.y.get() as f64);
    let (bx, by) = (b.x.get() as f64, b.y.get() as f64);
    let (dx, dy) = (bx - ax, by - ay);
    let (lo_x, hi_x) = (ax.min(bx), ax.max(bx));
    let (lo_y, hi_y) = (ay.min(by), ay.max(by));
    let near = keepouts.iter().any(|keepout| {
        let bounds = keepout.bounds;
        bounds.min().x.get() as f64 <= hi_x
            && bounds.max().x.get() as f64 >= lo_x
            && bounds.min().y.get() as f64 <= hi_y
            && bounds.max().y.get() as f64 >= lo_y
    });
    if !near {
        return vec![(a, b)];
    }
    let mut cuts = vec![0.0, 1.0];
    for keepout in keepouts {
        for ring in std::iter::once(&keepout.body.outer).chain(&keepout.body.holes) {
            for (start, end) in ring_edges(ring) {
                if let Some(t) = crossing(ax, ay, dx, dy, start, end)
                    && t > 1e-9
                    && t < 1.0 - 1e-9
                {
                    cuts.push(t);
                }
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|left, right| (*left - *right).abs() < 1e-9);
    let mut out = Vec::new();
    for pair in cuts.windows(2) {
        let middle = (pair[0] + pair[1]) / 2.0;
        if covered(keepouts, (ax + dx * middle, ay + dy * middle)) {
            continue;
        }
        let from = along(ax, ay, dx, dy, pair[0]);
        let to = along(ax, ay, dx, dy, pair[1]);
        if from != to {
            out.push((from, to));
        }
    }
    out
}

/// A point at parameter `t` along one edge, rounded to the nanometre.
fn along(ax: f64, ay: f64, dx: f64, dy: f64, t: f64) -> Point {
    Point::new(
        Nm::new((ax + dx * t).round() as i64),
        Nm::new((ay + dy * t).round() as i64),
    )
}

/// The parameter along `a + t·d` where a segment crosses it, if it does.
fn crossing(ax: f64, ay: f64, dx: f64, dy: f64, start: Point, end: Point) -> Option<f64> {
    let (cx, cy) = (start.x.get() as f64, start.y.get() as f64);
    let (sx, sy) = (end.x.get() as f64 - cx, end.y.get() as f64 - cy);
    let denominator = dx * sy - dy * sx;
    if denominator.abs() < 1e-9 {
        return None;
    }
    let t = ((cx - ax) * sy - (cy - ay) * sx) / denominator;
    let u = ((cx - ax) * dy - (cy - ay) * dx) / denominator;
    (0.0..=1.0)
        .contains(&t)
        .then_some(t)
        .filter(|_| (0.0..=1.0).contains(&u))
}

/// The automatic bridges of the ring mode and the slots no outline answered.
///
/// A slot probes inward from its cell side and takes the outermost crossing of
/// the board's own outline; the tab is placed there, `g / 2` outside it along
/// the side's normal, with a depth of `g`. A slot whose crossing is deeper than
/// one gap is in a bay rather than on the cell's side, and a slot whose tab
/// would not land on material along its whole width is on a lug or a curve:
/// both are counted, not silently dropped.
pub(super) fn tab_slots(
    spec: &PanelSpec,
    geometry: &Geometry,
    cells: &[Vec<Ring>],
) -> (Vec<GeneratedTab>, usize) {
    if spec.attachment != FrameAttachment::Tabs
        || spec.tabs_per_edge == 0
        || (spec.tab_holes == 0 && spec.tab_mm <= 0.0)
        || geometry.channel <= 0
    {
        return (Vec::new(), 0);
    }
    let columns = geometry.columns.max(1);
    let mut tabs = Vec::new();
    let mut skipped = 0;
    for (instance, rings) in cells.iter().enumerate() {
        let cell = (instance as i64 % columns, instance as i64 / columns);
        for edge in [TabEdge::Left, TabEdge::Right, TabEdge::Bottom, TabEdge::Top] {
            for slot in 0..spec.tabs_per_edge {
                match side_tab(spec, geometry, rings, instance, cell, edge, slot) {
                    Some(tab) => tabs.push(tab),
                    None => skipped += 1,
                }
            }
        }
    }
    tabs.retain(|generated| !spec.suppressed_tabs.contains(&generated.key));
    (tabs, skipped)
}

/// One tab on the outline under a cell side's slot, or `None` when it misses.
#[allow(clippy::too_many_arguments)]
fn side_tab(
    spec: &PanelSpec,
    geometry: &Geometry,
    rings: &[Ring],
    instance: usize,
    (column, row): (i64, i64),
    edge: TabEdge,
    index: u32,
) -> Option<GeneratedTab> {
    let origin = geometry.origin(column, row);
    let (x0, y0) = (origin.x.get(), origin.y.get());
    let (x1, y1) = (x0 + geometry.cell_w, y0 + geometry.cell_h);
    let vertical = matches!(edge, TabEdge::Left | TabEdge::Right);
    let (start, span) = if vertical {
        (y0, geometry.cell_h)
    } else {
        (x0, geometry.cell_w)
    };
    if span <= 0 {
        return None;
    }
    let slot = span as f64 / f64::from(spec.tabs_per_edge);
    let along = (start as f64 + (f64::from(index) + 0.5) * slot).round() as i64;
    let point = |x: i64, y: i64| Point::new(Nm::new(x), Nm::new(y));
    // The probe starts just outside the cell side and runs to the far side. The
    // cell is the board's own box, so the side itself is never board material.
    let (from, to, outward, side) = match edge {
        TabEdge::Left => (
            point(x0 - PROBE_START_NM, along),
            point(x1, along),
            (-1.0, 0.0),
            x0 as f64,
        ),
        TabEdge::Right => (
            point(x1 + PROBE_START_NM, along),
            point(x0, along),
            (1.0, 0.0),
            x1 as f64,
        ),
        TabEdge::Bottom => (
            point(along, y0 - PROBE_START_NM),
            point(along, y1),
            (0.0, -1.0),
            y0 as f64,
        ),
        TabEdge::Top => (
            point(along, y1 + PROBE_START_NM),
            point(along, y0),
            (0.0, 1.0),
            y1 as f64,
        ),
    };
    let crossing = probe(rings, from, to)?;
    let (across, normal) = if vertical {
        (crossing.0, outward.0)
    } else {
        (crossing.1, outward.1)
    };
    let depth = -(across - side) * normal;
    if depth < 0.0 || depth > geometry.gap as f64 {
        return None;
    }
    let channel = geometry.channel as f64;
    let drill = tab_drill(spec);
    let seam = slot / 1e6;
    let (width, pitch) = if spec.tab_holes > 0 {
        let layout = bridge_layout(spec.tab_holes, drill, seam);
        (layout.width_mm, layout.pitch_mm)
    } else {
        ((mm(spec.tab_mm).get() as f64 / 1e6).min(seam), TAB_PITCH_MM)
    };
    if width <= 0.0 || !seats(rings, crossing, outward, width, vertical, geometry) {
        return None;
    }
    let at = [
        (crossing.0 + outward.0 * channel / 2.0) / 1e6,
        (crossing.1 + outward.1 * channel / 2.0) / 1e6,
    ];
    Some(GeneratedTab {
        key: TabKey {
            instance,
            edge,
            index,
        },
        tab: Tab {
            at,
            angle_deg: if vertical { 90.0 } else { 0.0 },
            depth_mm: channel / 1e6,
            width_mm: width,
            holes: spec.tab_holes,
            pitch_mm: pitch,
            hole_mm: drill,
            copper_free: true,
            rows: TabRows::Both,
        },
    })
}

/// Whether the tab's near edge lies on material along its whole width.
///
/// A lug or a round edge meets the near row at one point only, and the bridge
/// would hang over the channel at its ends; the two ends are probed just inside
/// the board, so a straight run accepts and a curve refuses.
fn seats(
    rings: &[Ring],
    crossing: (f64, f64),
    outward: (f64, f64),
    width_mm: f64,
    vertical: bool,
    geometry: &Geometry,
) -> bool {
    let half = mm(width_mm).get() as f64 / 2.0;
    let inward = (-outward.0, -outward.1);
    // A width wider than the cell would leave the cell's own band: no edge can
    // carry it.
    if half * 2.0 > geometry.cell_w.max(geometry.cell_h) as f64 {
        return false;
    }
    for offset in [-half, half] {
        let (x, y) = if vertical {
            (crossing.0, crossing.1 + offset)
        } else {
            (crossing.0 + offset, crossing.1)
        };
        let probe = (
            x + inward.0 * PROBE_START_NM as f64,
            y + inward.1 * PROBE_START_NM as f64,
        );
        if !inside(rings, probe) {
            return false;
        }
    }
    true
}

/// The outermost crossing of a ray with the cell's outline, in nanometres.
fn probe(rings: &[Ring], from: Point, to: Point) -> Option<(f64, f64)> {
    let (ax, ay) = (from.x.get() as f64, from.y.get() as f64);
    let (bx, by) = (to.x.get() as f64, to.y.get() as f64);
    let (dx, dy) = (bx - ax, by - ay);
    if dx.hypot(dy) < 1.0 {
        return None;
    }
    let mut best: Option<f64> = None;
    for ring in rings {
        for (start, end) in ring_edges(ring) {
            let (ex, ey) = (start.x.get() as f64, start.y.get() as f64);
            let (fx, fy) = (end.x.get() as f64, end.y.get() as f64);
            let (sx, sy) = (fx - ex, fy - ey);
            let denominator = dx * sy - dy * sx;
            if denominator.abs() < 1e-9 {
                continue;
            }
            let t = ((ex - ax) * sy - (ey - ay) * sx) / denominator;
            let u = ((ex - ax) * dy - (ey - ay) * dx) / denominator;
            if !(0.0..=1.0).contains(&t) || !(0.0..=1.0).contains(&u) {
                continue;
            }
            if best.is_none_or(|nearest| t < nearest) {
                best = Some(t);
            }
        }
    }
    best.map(|t| (ax + dx * t, ay + dy * t))
}

/// A hand-placed tab projected onto a cell outline.
///
/// The click picks the nearest point of any ring within [`OUTLINE_SNAP_MM`];
/// the tab then sits half a channel outside that point along the normal that
/// leaves the board, with a depth of one channel, exactly as an automatic slot
/// does. The tab's width, holes, pitch and drill are the caller's template, so
/// a drag along the outline keeps them.
pub(super) fn tab_on_outline(
    cells: &[Vec<Ring>],
    geometry: &Geometry,
    tab: &Tab,
    point: [f64; 2],
) -> Option<Tab> {
    let channel = geometry.channel as f64;
    if channel <= 0.0 {
        return None;
    }
    let (nearest, normal) = outline_point(cells, (point[0] * 1e6, point[1] * 1e6))?;
    let vertical = normal.0.abs() > normal.1.abs();
    Some(Tab {
        at: [
            (nearest.0 + normal.0 * channel / 2.0) / 1e6,
            (nearest.1 + normal.1 * channel / 2.0) / 1e6,
        ],
        angle_deg: if vertical { 90.0 } else { 0.0 },
        depth_mm: channel / 1e6,
        rows: TabRows::Both,
        ..*tab
    })
}

/// The nearest point of any outline ring within [`OUTLINE_SNAP_NM`] and the
/// unit normal that points out of the board there.
///
/// The winding of a ring is not a promise, so which of the two normals leaves
/// the board is decided by probing just outside: a point that lands inside the
/// board means that normal pointed in, and the other one is the outward one.
/// The nearest point of an outline, the normal out of the board there and how
/// far the click missed it.
struct OutlineHit {
    point: (f64, f64),
    normal: (f64, f64),
    distance: f64,
}

fn outline_point(cells: &[Vec<Ring>], click: (f64, f64)) -> Option<((f64, f64), (f64, f64))> {
    let mut best: Option<OutlineHit> = None;
    for rings in cells {
        for ring in rings {
            for (start, end) in ring_edges(ring) {
                let (ax, ay) = (start.x.get() as f64, start.y.get() as f64);
                let (bx, by) = (end.x.get() as f64, end.y.get() as f64);
                let (dx, dy) = (bx - ax, by - ay);
                let length_squared = dx * dx + dy * dy;
                if length_squared < 1.0 {
                    continue;
                }
                let along = ((click.0 - ax) * dx + (click.1 - ay) * dy) / length_squared;
                let along = along.clamp(0.0, 1.0);
                let (px, py) = (ax + dx * along, ay + dy * along);
                let distance = (click.0 - px).hypot(click.1 - py);
                if distance > OUTLINE_SNAP_NM as f64 {
                    continue;
                }
                if best.as_ref().is_some_and(|hit| distance > hit.distance) {
                    continue;
                }
                let length = length_squared.sqrt();
                let normal = (dy / length, -dx / length);
                let probe = (
                    px + normal.0 * PROBE_START_NM as f64,
                    py + normal.1 * PROBE_START_NM as f64,
                );
                let normal = if inside(rings, probe) {
                    (-normal.0, -normal.1)
                } else {
                    normal
                };
                best = Some(OutlineHit {
                    point: (px, py),
                    normal,
                    distance,
                });
            }
        }
    }
    best.map(|hit| (hit.point, hit.normal))
}

/// Whether a point lies inside the cell's outline, by even-odd parity.
fn inside(rings: &[Ring], point: (f64, f64)) -> bool {
    rings
        .iter()
        .fold(false, |found, ring| found ^ in_ring(ring, point))
}

/// Whether a point lies inside one ring, by even-odd parity.
fn in_ring(ring: &Ring, point: (f64, f64)) -> bool {
    let (x, y) = point;
    let mut crossings = 0;
    for (start, end) in ring_edges(ring) {
        let (ax, ay) = (start.x.get() as f64, start.y.get() as f64);
        let (bx, by) = (end.x.get() as f64, end.y.get() as f64);
        if (ay > y) != (by > y) {
            let at = ax + (y - ay) * (bx - ax) / (by - ay);
            if x < at {
                crossings += 1;
            }
        }
    }
    crossings % 2 == 1
}

/// The edges of a ring, closing the last point back to the first.
fn ring_edges(ring: &Ring) -> impl Iterator<Item = (Point, Point)> + '_ {
    ring.iter()
        .copied()
        .zip(ring.iter().copied().cycle().skip(1))
        .take(ring.len())
}
