//! The geometry of a perforated tab, automatic or hand-placed.
//!
//! One template serves both cases: a rectangle turned about its centre, with
//! `width_mm` along the cut and `depth_mm` across it. The depth is always the
//! routed channel between two outlines, so the bridge reaches the board edge
//! and the rail (or neighbour) edge exactly. A tab is panel material, not
//! copper: a bare rail gets the same bridge as a copper-clad one. The hole rows
//! lie on both outline edges, never in the middle of the channel, and are cut
//! down to the waist the router leaves.

use super::*;

use etcharion_model::{ArcEdge, ArcSpec};

/// How close a manual tab must be to a channel to snap, in millimetres.
pub const CHANNEL_SNAP_MM: f64 = 2.0;

/// How close a click must be to the board's outline to place a tab there.
///
/// The ring mode has no straight channel to snap to: a tab belongs on the real
/// contour, so the click is projected onto the nearest outline edge. Half a
/// millimetre is about a tab's own shaft at the usual zoom and still refuses a
/// click in the middle of a board.
pub const OUTLINE_SNAP_MM: f64 = 0.6;

/// Corner fillet of a bridge body, in millimetres.
///
/// The fillet is clamped to a quarter of the shorter side, so the four corners
/// never meet and the outline stays simple.
pub const TAB_FILLET_MM: f64 = 0.5;

/// The width and pitch a perforated bridge row derives from its hole count.
///
/// The row is laid out edge to edge: `holes × drill` plus the ligaments
/// between neighbours plus an [`TAB_EDGE_MARGIN_MM`] allowance at each end.
/// When the seam cannot supply that width, the layout says which allowance was
/// given up, so a caller can report the clamped width instead of guessing.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BridgeLayout {
    /// Width along the seam, millimetres.
    pub width_mm: f64,
    /// Distance between neighbouring hole centres, millimetres.
    pub pitch_mm: f64,
    /// Distance from the bridge end to the outermost hole's edge, millimetres.
    pub edge_margin_mm: f64,
}

/// A tab's sampled contour and the arcs its edges followed.
///
/// `points` is the ring display and picking use; `arcs` indexes into it and
/// carries the centre and direction the Gerber writer needs to put a true
/// `G02`/`G03` back instead of its chords.
#[derive(Clone, Debug, PartialEq)]
pub struct TabContour {
    /// Ring points in panel millimetres, counter-clockwise, first point not
    /// repeated at the end.
    pub points: Vec<[f64; 2]>,
    /// The arcs an edge was sampled from, indexing [`Self::points`].
    pub arcs: Vec<ArcEdge>,
}

/// Computes a bridge row for `holes` of `hole_mm` on a seam of `seam_mm`.
///
/// The requested width is `n·d + (n−1)·L + 2·E` with `L` =
/// [`TAB_LIGAMENT_MM`] = 0.25 mm and `E` = [`TAB_EDGE_MARGIN_MM`] = 0.5 mm, so
/// three 0.5 mm holes need 3.0 mm and five need 4.5 mm. A shorter seam gives up
/// the edge margin first, then shrinks the ligament, but never below
/// [`TAB_MIN_LIGAMENT_MM`] = 0.2 mm; the returned width exceeds the seam only
/// when even that floor does not fit.
#[must_use]
pub fn bridge_layout(holes: u32, hole_mm: f64, seam_mm: f64) -> BridgeLayout {
    let hole = hole_mm.max(0.0);
    if holes == 0 || hole <= 0.0 {
        return BridgeLayout {
            width_mm: 0.0,
            pitch_mm: 0.0,
            edge_margin_mm: 0.0,
        };
    }
    let steps = f64::from(holes - 1);
    let span =
        |ligament: f64, margin: f64| f64::from(holes) * hole + steps * ligament + 2.0 * margin;
    let seam = seam_mm.max(0.0);
    let requested = span(TAB_LIGAMENT_MM, TAB_EDGE_MARGIN_MM);
    if requested <= seam {
        return BridgeLayout {
            width_mm: requested,
            pitch_mm: hole + TAB_LIGAMENT_MM,
            edge_margin_mm: TAB_EDGE_MARGIN_MM,
        };
    }
    // Drop the edge margin first: the outer holes move out to the bridge ends.
    let bare = span(TAB_LIGAMENT_MM, 0.0);
    if bare <= seam || steps == 0.0 {
        return BridgeLayout {
            width_mm: bare,
            pitch_mm: hole + TAB_LIGAMENT_MM,
            edge_margin_mm: 0.0,
        };
    }
    // Then shrink the ligament, but never past the floor.
    let available = (seam - f64::from(holes) * hole) / steps;
    let ligament = available.max(TAB_MIN_LIGAMENT_MM);
    BridgeLayout {
        width_mm: span(ligament, 0.0),
        pitch_mm: hole + ligament,
        edge_margin_mm: 0.0,
    }
}

impl Tab {
    /// The default perforated tab at `at`: 3.0 × 2.0 mm, three 0.5 mm holes at
    /// a 0.75 mm pitch on each channel edge, so the ligament is 0.25 mm.
    #[must_use]
    pub fn default_at(at: [f64; 2]) -> Self {
        Self {
            at,
            angle_deg: 0.0,
            depth_mm: 2.0,
            width_mm: TAB_WIDTH_MM,
            holes: 3,
            pitch_mm: TAB_PITCH_MM,
            hole_mm: TAB_HOLE_MM,
            copper_free: true,
            rows: TabRows::Both,
        }
    }
}

/// The tab a hand placement starts from, following the panel specification.
///
/// The template is not a fixed 3 × 2 tab: the spec's `tab_holes` and
/// `mouse_bite_mm` choose the row, and [`bridge_layout`] gives the width that
/// row needs with its ligaments and end margins, so five 0.5 mm holes make a
/// 4.5 mm bridge and three make 3.0 mm. With no holes the `tab_mm` fallback
/// (or [`TAB_WIDTH_MM`]) stands in. `snap_tab` then takes the depth from the
/// channel and keeps these row values for both a board and a rail seam.
#[must_use]
pub fn tab_template(spec: &PanelSpec, at: [f64; 2]) -> Tab {
    let drill = tab_drill(spec);
    let holes = spec.tab_holes;
    if holes == 0 {
        let width = if spec.tab_mm > 0.0 {
            spec.tab_mm
        } else {
            TAB_WIDTH_MM
        };
        return Tab {
            at,
            angle_deg: 0.0,
            depth_mm: 2.0,
            width_mm: width,
            holes: 0,
            pitch_mm: TAB_PITCH_MM,
            hole_mm: drill,
            copper_free: true,
            rows: TabRows::Both,
        };
    }
    let layout = bridge_layout(holes, drill, f64::INFINITY);
    Tab {
        at,
        angle_deg: 0.0,
        depth_mm: 2.0,
        width_mm: layout.width_mm,
        holes,
        pitch_mm: layout.pitch_mm,
        hole_mm: drill,
        copper_free: true,
        rows: TabRows::Both,
    }
}

/// The tab's corners, counter-clockwise from the lower-left one, in panel
/// millimetres.
#[must_use]
pub fn tab_corners(tab: &Tab) -> [[f64; 2]; 4] {
    let placement = Placement::of(tab);
    let half_w = tab.width_mm.max(0.0) / 2.0;
    let half_d = tab.depth_mm.max(0.0) / 2.0;
    [
        placement.mm_point(-half_w, -half_d),
        placement.mm_point(half_w, -half_d),
        placement.mm_point(half_w, half_d),
        placement.mm_point(-half_w, half_d),
    ]
}

/// Whether a panel-space point lies inside the tab's bridge.
#[must_use]
pub fn tab_contains(tab: &Tab, point: [f64; 2]) -> bool {
    let (sin, cos) = tab.angle_deg.to_radians().sin_cos();
    let dx = point[0] - tab.at[0];
    let dy = point[1] - tab.at[1];
    let along = dx * cos + dy * sin;
    let across = -dx * sin + dy * cos;
    // A point on the edge belongs to the bridge; 1e-9 keeps the test exact
    // instead of losing the edge to a rounding step.
    along.abs() <= tab.width_mm.max(0.0) / 2.0 + 1e-9
        && across.abs() <= tab.depth_mm.max(0.0) / 2.0 + 1e-9
}

/// The hole centres of every row, in panel millimetres.
#[must_use]
pub fn tab_hole_centres(tab: &Tab) -> Vec<[f64; 2]> {
    if tab.pitch_mm <= 0.0 || tab.hole_mm <= 0.0 {
        return Vec::new();
    }
    let placement = Placement::of(tab);
    let width = mm(tab.width_mm).get();
    let hole = mm(tab.hole_mm).get();
    let offsets = hole_offsets(
        tab.holes,
        mm(tab.pitch_mm).get(),
        hole,
        width,
        waist_width(width, mm(tab.depth_mm).get()),
    );
    let mut centres = Vec::new();
    for row in tab.rows.offsets(tab.depth_mm) {
        for offset in &offsets {
            centres.push(placement.mm_point(offset / 1e6, row));
        }
    }
    centres
}

/// The closed contour of a bridge, in panel millimetres.
///
/// This is the same ring the build strokes on `Mouse-bite`: the router's waist
/// and the corner fillets included, so the interface can draw exactly what will
/// be cut. [`tab_contour_arcs`] also returns the arcs that ring was sampled
/// from.
#[must_use]
pub fn tab_contour(tab: &Tab) -> Vec<[f64; 2]> {
    tab_contour_arcs(tab).points
}

/// The closed contour of a bridge and the arcs its edges followed.
///
/// The points are what bounds and picking use; the arcs are the exact circles
/// behind the waist and the fillets, so an export can write `G02`/`G03` and the
/// viewer can subdivide them by the current zoom instead of stroking facets.
#[must_use]
pub fn tab_contour_arcs(tab: &Tab) -> TabContour {
    let (ring, arcs) = bridge_ring_arcs(tab);
    TabContour {
        points: ring
            .iter()
            .map(|point| [point.x.get() as f64 / 1e6, point.y.get() as f64 / 1e6])
            .collect(),
        arcs,
    }
}

/// The narrowest width of a bridge, in nanometres.
///
/// The router that cuts the channel comes from both sides of the tab with the
/// channel's own radius, so it bites `depth / 2` into each short side and
/// leaves a neck of `width - depth`. A channel almost as wide as the tab would
/// pinch the neck shut, so it is floored at 20 % of the width; the waist is
/// never wider than the tab itself.
#[must_use]
pub(super) fn waist_width(width: i64, depth: i64) -> i64 {
    if width <= 0 {
        return 0;
    }
    let neck = width - depth.max(0);
    neck.max(width / 5).min(width)
}

/// The drill a bridge row uses, in millimetres.
///
/// `mouse_bite_mm` is the hole diameter; a value at or below zero disables the
/// setting, so the template's 0.5 mm drill stands in for it.
pub(super) fn tab_drill(spec: &PanelSpec) -> f64 {
    if spec.mouse_bite_mm > 0.0 {
        spec.mouse_bite_mm
    } else {
        TAB_HOLE_MM
    }
}

///
/// Every internal gap is a channel with a board on both sides; a rail leaves a
/// channel between the board field and the rail body. A V-cut frame has no
/// channel to cross, so it offers none.
#[must_use]
pub fn channels(spec: &PanelSpec, metrics: &PanelMetrics) -> Vec<Channel> {
    let geometry = Geometry::from_cells(spec, metrics.cell_w_nm, metrics.cell_h_nm, 0);
    channels_of(spec, &geometry)
}

pub(super) fn channels_of(spec: &PanelSpec, geometry: &Geometry) -> Vec<Channel> {
    if matches!(spec.attachment, FrameAttachment::VCut) {
        return Vec::new();
    }
    let columns = geometry.columns;
    let rows = geometry.rows;
    let (pitch_x, pitch_y) = (
        geometry.cell_w + geometry.gap + geometry.inner_x,
        geometry.cell_h + geometry.gap + geometry.inner_y,
    );
    let field_w = columns * geometry.cell_w + (columns - 1) * (pitch_x - geometry.cell_w);
    let field_h = rows * geometry.cell_h + (rows - 1) * (pitch_y - geometry.cell_h);
    let field_lo_x = geometry.field_x as f64 / 1e6;
    let field_hi_x = (geometry.field_x + field_w) as f64 / 1e6;
    let field_lo_y = geometry.field_y as f64 / 1e6;
    let field_hi_y = (geometry.field_y + field_h) as f64 / 1e6;
    let mut out = Vec::new();
    if geometry.gap > 0 {
        for column in 1..columns {
            let x = geometry.field_x + column * pitch_x - geometry.gap / 2;
            out.push(Channel {
                axis: ChannelAxis::Vertical,
                at: x as f64 / 1e6,
                depth_mm: geometry.gap as f64 / 1e6,
                lo: field_lo_y,
                hi: field_hi_y,
                board_low: true,
                board_high: true,
            });
        }
        for row in 1..rows {
            let y = geometry.field_y + row * pitch_y - geometry.gap / 2;
            out.push(Channel {
                axis: ChannelAxis::Horizontal,
                at: y as f64 / 1e6,
                depth_mm: geometry.gap as f64 / 1e6,
                lo: field_lo_x,
                hi: field_hi_x,
                board_low: true,
                board_high: true,
            });
        }
    }
    if geometry.moat_x > 0 {
        out.push(Channel {
            axis: ChannelAxis::Vertical,
            at: (geometry.rail_x + geometry.moat_x / 2) as f64 / 1e6,
            depth_mm: geometry.moat_x as f64 / 1e6,
            lo: field_lo_y,
            hi: field_hi_y,
            board_low: false,
            board_high: true,
        });
        out.push(Channel {
            axis: ChannelAxis::Vertical,
            at: (geometry.panel_w - geometry.rail_x - geometry.moat_x / 2) as f64 / 1e6,
            depth_mm: geometry.moat_x as f64 / 1e6,
            lo: field_lo_y,
            hi: field_hi_y,
            board_low: true,
            board_high: false,
        });
    }
    if geometry.moat_y > 0 {
        out.push(Channel {
            axis: ChannelAxis::Horizontal,
            at: (geometry.rail_y + geometry.moat_y / 2) as f64 / 1e6,
            depth_mm: geometry.moat_y as f64 / 1e6,
            lo: field_lo_x,
            hi: field_hi_x,
            board_low: false,
            board_high: true,
        });
        out.push(Channel {
            axis: ChannelAxis::Horizontal,
            at: (geometry.panel_h - geometry.rail_y - geometry.moat_y / 2) as f64 / 1e6,
            depth_mm: geometry.moat_y as f64 / 1e6,
            lo: field_lo_x,
            hi: field_hi_x,
            board_low: true,
            board_high: false,
        });
    }
    out
}

/// A manual tab moved onto the nearest channel within [`CHANNEL_SNAP_MM`].
///
/// The width, hole count, pitch, drill and copper-free switch survive; the
/// depth becomes the channel, the long axis runs along the seam, and the two
/// edge rows are recomputed for the whole channel, rail or board alike. `None`
/// means no channel is near enough, and the caller must leave the tab where it
/// was.
#[must_use]
pub fn snap_tab(tab: &Tab, point: [f64; 2], channels: &[Channel]) -> Option<Tab> {
    let mut best: Option<(&Channel, f64)> = None;
    for channel in channels {
        let across = match channel.axis {
            ChannelAxis::Vertical => point[0] - channel.at,
            ChannelAxis::Horizontal => point[1] - channel.at,
        };
        let distance = across.abs();
        if distance <= CHANNEL_SNAP_MM && best.is_none_or(|(_, nearest)| distance < nearest) {
            best = Some((channel, distance));
        }
    }
    let (channel, _) = best?;
    let half = tab.width_mm.max(0.0) / 2.0;
    let raw = match channel.axis {
        ChannelAxis::Vertical => point[1],
        ChannelAxis::Horizontal => point[0],
    };
    let (lo, hi) = (channel.lo + half, channel.hi - half);
    let along = if hi < lo {
        (channel.lo + channel.hi) / 2.0
    } else {
        raw.clamp(lo, hi)
    };
    let (at, angle_deg) = match channel.axis {
        ChannelAxis::Vertical => ([channel.at, along], 90.0),
        ChannelAxis::Horizontal => ([along, channel.at], 0.0),
    };
    Some(Tab {
        at,
        angle_deg,
        depth_mm: channel.depth_mm,
        rows: TabRows::Both,
        ..*tab
    })
}

/// A manual tab placed on the source board's real outline.
///
/// The ring mode has no straight channel: the cut follows the board, so a tab
/// belongs on the contour itself. The click is projected onto the nearest
/// outline point within [`OUTLINE_SNAP_MM`], and the tab is put half a channel
/// outside it along the outward normal, with a depth of one channel and the
/// long axis along the edge — the same shape the automatic slots build. `None`
/// means the click was away from every outline, or the mode is off.
#[must_use]
pub fn snap_tab_to_outline(
    source: &Board,
    spec: &PanelSpec,
    tab: &Tab,
    point: [f64; 2],
) -> Option<Tab> {
    if !spec.inner_rails.enabled() {
        return None;
    }
    let geometry = super::measure(source, spec).ok()?;
    let cells = super::ring::cell_outlines(source, &geometry);
    super::ring::tab_on_outline(&cells, &geometry, tab, point)
}

/// The automatic bridges of a specification, keyed for deletion.
///
/// The ring mode places its tabs on the board's real outline, which this
/// interface-side call does not carry; it reports none of them rather than the
/// cell-rectangle approximation of a mode it cannot measure. The build and
/// `measure_panel` walk the outline and return the real list, and
/// [`generated_tabs_for`] is the entry point for a caller that has the board.
#[must_use]
pub fn generated_tabs(spec: &PanelSpec, metrics: &PanelMetrics) -> Vec<GeneratedTab> {
    let geometry = Geometry::from_cells(spec, metrics.cell_w_nm, metrics.cell_h_nm, 0);
    generated_from(spec, &geometry, &[]).0
}

/// The automatic bridges of a specification over the source board's outline.
///
/// The ring mode anchors its tabs on the board's own outline, so the list is
/// only knowable with the board in hand. This walks the same grid and calls the
/// same function `panelize` does, which is what keeps an overlay, a hit test
/// and the built panel from disagreeing about where a tab is. A source or a
/// specification the build would refuse reports no tabs.
#[must_use]
pub fn generated_tabs_for(source: &Board, spec: &PanelSpec) -> Vec<GeneratedTab> {
    let Ok(geometry) = super::measure(source, spec) else {
        return Vec::new();
    };
    let cells = super::ring::cell_outlines(source, &geometry);
    generated_from(spec, &geometry, &cells).0
}

/// The automatic bridges of a specification and the slots no outline answered.
pub(super) fn generated_from(
    spec: &PanelSpec,
    geometry: &Geometry,
    cells: &[Vec<etcharion_model::Ring>],
) -> (Vec<GeneratedTab>, usize) {
    // The ring mode places its tabs on the board's own outline; without the
    // outline there is nothing to probe, so it reports none rather than the
    // cell-rectangle approximation of a mode it cannot measure.
    if geometry.has_rings() {
        return super::ring::tab_slots(spec, geometry, cells);
    }
    // With holes set the computed width wins, so `tab_mm` is only the fallback
    // for a solid bridge; zero holes and zero width still disables tabs.
    if !matches!(
        spec.attachment,
        FrameAttachment::Tabs | FrameAttachment::Mixed
    ) || spec.tabs_per_edge == 0
        || (spec.tab_holes == 0 && spec.tab_mm <= 0.0)
    {
        return (Vec::new(), 0);
    }
    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);
    let per_edge = spec.tabs_per_edge;
    let mut out = Vec::new();
    for column in 0..columns {
        for row in 0..rows {
            let instance = (row * columns + column) as usize;
            let origin = geometry.origin(column, row);
            let (x, y) = (origin.x.get(), origin.y.get());
            for index in 0..per_edge {
                if column == 0 && geometry.rail_x > 0 {
                    push_bridge(
                        &mut out,
                        spec,
                        geometry,
                        instance,
                        TabEdge::Left,
                        index,
                        x,
                        y,
                        FarSide::Rail,
                    );
                }
                if column + 1 == columns && geometry.rail_x > 0 {
                    push_bridge(
                        &mut out,
                        spec,
                        geometry,
                        instance,
                        TabEdge::Right,
                        index,
                        x,
                        y,
                        FarSide::Rail,
                    );
                } else if column + 1 < columns && geometry.gap > 0 {
                    push_bridge(
                        &mut out,
                        spec,
                        geometry,
                        instance,
                        TabEdge::Right,
                        index,
                        x,
                        y,
                        FarSide::Board,
                    );
                }
                if row == 0 && geometry.rail_y > 0 {
                    push_bridge(
                        &mut out,
                        spec,
                        geometry,
                        instance,
                        TabEdge::Bottom,
                        index,
                        x,
                        y,
                        FarSide::Rail,
                    );
                }
                if row + 1 == rows && geometry.rail_y > 0 {
                    push_bridge(
                        &mut out,
                        spec,
                        geometry,
                        instance,
                        TabEdge::Top,
                        index,
                        x,
                        y,
                        FarSide::Rail,
                    );
                } else if row + 1 < rows && geometry.gap > 0 {
                    push_bridge(
                        &mut out,
                        spec,
                        geometry,
                        instance,
                        TabEdge::Top,
                        index,
                        x,
                        y,
                        FarSide::Board,
                    );
                }
            }
        }
    }
    out.retain(|generated| !spec.suppressed_tabs.contains(&generated.key));
    (out, 0)
}

/// What lies across a seam: the next board or a rail.
///
/// It names which side is scrap, and nothing else. The seam position and its
/// channel width come from the grid, and the template that spans them is the
/// same for both, so a rail bridge and a board bridge differ only here.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum FarSide {
    /// Another instance across the inter-instance gap.
    Board,
    /// The process field across the rail moat.
    Rail,
}

/// Builds one bridge across the seam at an instance edge.
///
/// A tab is panel material between two outlines: the near edge is the board's
/// cell outline and the far edge is the rail's outline, or the neighbouring
/// instance's outline across the gap. The depth is the moat between those two
/// edges, never a fixed template length, and the two hole rows sit on them.
/// Copper does not enter this decision; a bare rail gets the same bridge. Both
/// rows carry `spec.tab_holes` holes, at the requested pitch when it fits the
/// waist and at `waist / (holes - 1)` when it does not.
#[allow(clippy::too_many_arguments)]
fn push_bridge(
    out: &mut Vec<GeneratedTab>,
    spec: &PanelSpec,
    geometry: &Geometry,
    instance: usize,
    edge: TabEdge,
    index: u32,
    x: i64,
    y: i64,
    far: FarSide,
) {
    let vertical = matches!(edge, TabEdge::Left | TabEdge::Right);
    let (along_start, along_span) = if vertical {
        (y, geometry.cell_h)
    } else {
        (x, geometry.cell_w)
    };
    // `near` is the board outline; `far` is the outline on the other side of
    // the moat. Both are read from the grid rectangle, not from copper.
    let (near, far_edge) = match (edge, far) {
        (TabEdge::Left, FarSide::Rail) => (x, geometry.rail_x),
        (TabEdge::Right, FarSide::Rail) => {
            (x + geometry.cell_w, geometry.panel_w - geometry.rail_x)
        }
        (TabEdge::Bottom, FarSide::Rail) => (y, geometry.rail_y),
        (TabEdge::Top, FarSide::Rail) => (y + geometry.cell_h, geometry.panel_h - geometry.rail_y),
        (TabEdge::Right, FarSide::Board) => {
            (x + geometry.cell_w, x + geometry.cell_w + geometry.gap)
        }
        (TabEdge::Top, FarSide::Board) => (y + geometry.cell_h, y + geometry.cell_h + geometry.gap),
        // A left or bottom neighbour is the previous instance's right or top
        // edge, so that bridge is built once from that side.
        _ => return,
    };
    let depth = (far_edge - near).abs();
    if depth <= 0 || along_span <= 0 {
        return;
    }
    // Each bridge owns an equal slot of the seam, so neighbouring bridges can
    // never overlap: the slot, not the whole cell edge, is the usable length.
    let slot = along_span as f64 / f64::from(spec.tabs_per_edge);
    let seam = slot / 1e6;
    let drill = tab_drill(spec);
    let (width, pitch) = if spec.tab_holes > 0 {
        let layout = bridge_layout(spec.tab_holes, drill, seam);
        (layout.width_mm, layout.pitch_mm)
    } else {
        ((mm(spec.tab_mm).get() as f64 / 1e6).min(seam), TAB_PITCH_MM)
    };
    if width <= 0.0 {
        return;
    }
    let along = along_start as f64 + (f64::from(index) + 0.5) * slot;
    let at = if vertical {
        [(near + far_edge) as f64 / 2e6, along / 1e6]
    } else {
        [along / 1e6, (near + far_edge) as f64 / 2e6]
    };
    out.push(GeneratedTab {
        key: TabKey {
            instance,
            edge,
            index,
        },
        tab: Tab {
            at,
            angle_deg: if vertical { 90.0 } else { 0.0 },
            depth_mm: depth as f64 / 1e6,
            width_mm: width,
            holes: spec.tab_holes,
            pitch_mm: pitch,
            hole_mm: drill,
            copper_free: true,
            rows: TabRows::Both,
        },
    });
}

/// A placed tab's centre and unit axes.
///
/// The build and the interface both ask where a point of the bridge lands, so
/// the transform lives here once.
pub(super) struct Placement {
    centre: (f64, f64),
    /// Along the width, the direction the hole row runs.
    u: (f64, f64),
    /// Across the width, the direction the bridge spans.
    v: (f64, f64),
}

impl Placement {
    pub(super) fn of(tab: &Tab) -> Self {
        let (sin, cos) = tab.angle_deg.to_radians().sin_cos();
        Self {
            centre: (tab.at[0], tab.at[1]),
            u: (cos, sin),
            v: (-sin, cos),
        }
    }

    /// A point `along` the width and `across` the depth, in panel millimetres.
    pub(super) fn mm_point(&self, along: f64, across: f64) -> [f64; 2] {
        [
            self.centre.0 + along * self.u.0 + across * self.v.0,
            self.centre.1 + along * self.u.1 + across * self.v.1,
        ]
    }

    /// A point `along` and `across` given in nanometres, rounded to the
    /// nanometre the model stores.
    pub(super) fn point(&self, along: f64, across: f64) -> Point {
        let [x, y] = self.mm_point(along / 1e6, across / 1e6);
        Point::new(
            Nm::new((x * 1e6).round() as i64),
            Nm::new((y * 1e6).round() as i64),
        )
    }
}

/// The closed outline of a bridge body, counter-clockwise.
///
/// The router's end mill has the channel's radius, so it bites into each short
/// side of the rectangle from the seam end and leaves a waist: the sides become
/// concave arcs of `depth / 2`, and the neck between them is
/// [`waist_width`]. Where the 20 % floor keeps the arcs shallower than half the
/// depth, the four rectangle corners survive and carry [`TAB_FILLET_MM`]
/// concave fillets; when the arcs reach the corners (the usual case, because a
/// tab is as deep as its channel) the fillet collapses into the tangent point.
/// Both the bite arcs and the fillets are sampled with the shared arc sampler;
/// the ring is closed, simple and counter-clockwise, with no repeated first
/// point.
/// The same ring, with the circle every sampled arc edge came from.
///
/// The samples stay canonical: bounds, picking and the old callers read points.
/// The [`ArcEdge`] hints are what a Gerber writer turns back into `G02`/`G03`
/// and what the viewer subdivides adaptively.
pub(super) fn bridge_ring_arcs(tab: &Tab) -> (Vec<Point>, Vec<ArcEdge>) {
    let width = mm(tab.width_mm).get();
    let depth = mm(tab.depth_mm).get();
    if width <= 0 || depth <= 0 {
        return (Vec::new(), Vec::new());
    }
    let placement = Placement::of(tab);
    let half_w = width as f64 / 2.0;
    let half_d = depth as f64 / 2.0;
    let radius = half_d;
    let reach = ((width as f64 - waist_width(width, depth) as f64) / 2.0).clamp(0.0, radius);
    let offset = radius - reach;
    let alpha = if radius > 0.0 {
        (offset / radius).clamp(0.0, 1.0).acos()
    } else {
        0.0
    };
    let shoulder = radius * alpha.sin();
    let fillet = (mm(TAB_FILLET_MM).get() as f64)
        .min(width.min(depth) as f64 / 4.0)
        .min(half_d - shoulder)
        .max(0.0);
    let mut ring = Vec::with_capacity(64);
    let mut arcs = Vec::with_capacity(6);
    // Right bite, bottom to top: a concave semicircle about the seam end.
    sample_arc(
        &mut ring,
        &mut arcs,
        (half_w + offset, 0.0),
        radius,
        std::f64::consts::PI + alpha,
        std::f64::consts::PI - alpha,
        &placement,
    );
    if fillet > 0.0 {
        push_unique(&mut ring, &placement, half_w, half_d - fillet);
        sample_arc(
            &mut ring,
            &mut arcs,
            (half_w, half_d),
            fillet,
            -std::f64::consts::FRAC_PI_2,
            -std::f64::consts::PI,
            &placement,
        );
        push_unique(&mut ring, &placement, -half_w + fillet, half_d);
        sample_arc(
            &mut ring,
            &mut arcs,
            (-half_w, half_d),
            fillet,
            0.0,
            -std::f64::consts::FRAC_PI_2,
            &placement,
        );
        push_unique(&mut ring, &placement, -half_w, shoulder);
    } else {
        push_unique(&mut ring, &placement, half_w, half_d);
        push_unique(&mut ring, &placement, -half_w, half_d);
    }
    // Left bite, top to bottom.
    sample_arc(
        &mut ring,
        &mut arcs,
        (-half_w - offset, 0.0),
        radius,
        alpha,
        -alpha,
        &placement,
    );
    if fillet > 0.0 {
        push_unique(&mut ring, &placement, -half_w, -half_d + fillet);
        sample_arc(
            &mut ring,
            &mut arcs,
            (-half_w, -half_d),
            fillet,
            std::f64::consts::FRAC_PI_2,
            0.0,
            &placement,
        );
        push_unique(&mut ring, &placement, half_w - fillet, -half_d);
        sample_arc(
            &mut ring,
            &mut arcs,
            (half_w, -half_d),
            fillet,
            std::f64::consts::PI,
            std::f64::consts::FRAC_PI_2,
            &placement,
        );
    } else {
        push_unique(&mut ring, &placement, -half_w, -half_d);
        push_unique(&mut ring, &placement, half_w, -half_d);
    }
    if ring.len() > 1 && ring.first() == ring.last() {
        let removed = ring.len() - 1;
        ring.pop();
        // The ring does not repeat its first point: an arc that ended on the
        // removed duplicate now ends on the first point, which is the edge
        // wrapping round the ring.
        for arc in &mut arcs {
            if arc.to as usize >= removed {
                arc.to = 0;
            }
        }
        arcs.retain(|arc| arc.to as usize != arc.edge as usize);
    }
    if ring.len() < 3 {
        (Vec::new(), Vec::new())
    } else {
        (ring, arcs)
    }
}

/// Samples an arc of `radius` about `centre`, both ends included.
///
/// The first sample may already be the previous ring point (a fillet starts
/// where the straight edge ended), so the edge index is taken from the ring
/// after that point is in place. An arc that rounds down to a single point has
/// no edge and leaves no hint.
fn sample_arc(
    ring: &mut Vec<Point>,
    arcs: &mut Vec<ArcEdge>,
    centre: (f64, f64),
    radius: f64,
    from: f64,
    to: f64,
    placement: &Placement,
) {
    let spec = ArcSpec {
        centre: placement.point(centre.0, centre.1),
        clockwise: to < from,
    };
    // The panel uses the same sampler as the formats. A nine-step ring looked
    // close enough until the contour was exported as an arc and reopened: the
    // reader then sampled the same circle with its own spacing and the original
    // intermediate points were no longer on the reopened contour.
    let samples = etcharion_model::arc_geometry::sample(
        spec.centre,
        arc_point(placement, centre, radius, from),
        arc_point(placement, centre, radius, to),
        spec.clockwise,
    );
    let start = match samples.first() {
        Some(first) if ring.last() == Some(first) => ring.len().saturating_sub(1),
        _ => ring.len(),
    };
    for point in samples {
        if ring.last() != Some(&point) {
            ring.push(point);
        }
    }
    let end = ring.len().saturating_sub(1);
    if ring.len() > start && end > start {
        arcs.push(ArcEdge {
            edge: start as u32,
            to: end as u32,
            spec,
        });
    }
}

/// One sample of an arc, rounded to the nanometre the model stores.
fn arc_point(placement: &Placement, centre: (f64, f64), radius: f64, angle: f64) -> Point {
    let (sin, cos) = angle.sin_cos();
    placement.point(centre.0 + radius * cos, centre.1 + radius * sin)
}

/// Adds a point in nanometres unless it repeats the previous one.
fn push_unique(ring: &mut Vec<Point>, placement: &Placement, along: f64, across: f64) {
    let point = placement.point(along, across);
    if ring.last() != Some(&point) {
        ring.push(point);
    }
}

/// Offsets of the hole centres from the bridge centre, in nanometres.
///
/// A row whose holes fit the bridge keeps the layout's ligament-bearing pitch,
/// so every gap is exactly the requested ligament and the row is symmetric
/// about the centre. A hand-set row too wide for its bridge would drill outside
/// the material, so it falls back to `waist / (holes - 1)` and keeps its count.
pub(super) fn hole_offsets(holes: u32, pitch: i64, hole: i64, width: i64, waist: i64) -> Vec<f64> {
    if holes == 0 || pitch <= 0 || hole <= 0 {
        return Vec::new();
    }
    let steps = f64::from(holes - 1);
    if steps == 0.0 {
        return vec![0.0];
    }
    let requested = pitch as f64;
    let fits = requested * steps + hole as f64 <= width.max(0) as f64;
    if !fits && waist <= 0 {
        return Vec::new();
    }
    let step = if fits {
        requested
    } else {
        waist as f64 / steps
    };
    (0..holes)
        .map(|index| (f64::from(index) - steps / 2.0) * step)
        .collect()
}
