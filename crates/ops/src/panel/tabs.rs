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

use etcharion_model::board::CORNER_STEPS;

/// How close a manual tab must be to a channel to snap, in millimetres.
pub const CHANNEL_SNAP_MM: f64 = 2.0;

/// Corner fillet of a bridge body, in millimetres.
///
/// The fillet is clamped to a quarter of the shorter side, so the four corners
/// never meet and the outline stays simple.
pub const TAB_FILLET_MM: f64 = 0.5;

impl Tab {
    /// The default perforated tab at `at`: 3.0 × 2.0 mm, four 0.5 mm holes at
    /// a 0.75 mm pitch on each channel edge.
    #[must_use]
    pub fn default_at(at: [f64; 2]) -> Self {
        Self {
            at,
            angle_deg: 0.0,
            depth_mm: 2.0,
            width_mm: TAB_WIDTH_MM,
            holes: 4,
            pitch_mm: TAB_PITCH_MM,
            hole_mm: TAB_HOLE_MM,
            copper_free: true,
            rows: TabRows::Both,
        }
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
    let span = waist_width(mm(tab.width_mm).get(), mm(tab.depth_mm).get());
    let offsets = hole_offsets(tab.holes, mm(tab.pitch_mm).get(), span);
    let mut centres = Vec::new();
    for row in tab.rows.offsets(tab.depth_mm) {
        for offset in &offsets {
            centres.push(placement.mm_point(offset / 1e6, row));
        }
    }
    centres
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

/// The pitch the owner asked for, in millimetres.
///
/// The panel's `mouse_bite_mm` is the requested spacing; a value at or below the
/// drill cannot be a pitch, so the template default stands in for it.
fn requested_pitch(spec: &PanelSpec) -> f64 {
    if spec.mouse_bite_mm > TAB_HOLE_MM {
        spec.mouse_bite_mm
    } else {
        TAB_PITCH_MM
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
    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);
    let field_w = columns * geometry.cell_w + (columns - 1) * geometry.gap;
    let field_h = rows * geometry.cell_h + (rows - 1) * geometry.gap;
    let field_lo_x = geometry.field_x as f64 / 1e6;
    let field_hi_x = (geometry.field_x + field_w) as f64 / 1e6;
    let field_lo_y = geometry.field_y as f64 / 1e6;
    let field_hi_y = (geometry.field_y + field_h) as f64 / 1e6;
    let mut out = Vec::new();
    if geometry.gap > 0 {
        for column in 1..columns {
            let x = geometry.field_x + column * (geometry.cell_w + geometry.gap) - geometry.gap / 2;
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
            let y = geometry.field_y + row * (geometry.cell_h + geometry.gap) - geometry.gap / 2;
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

/// The automatic bridges of a specification, keyed for deletion.
#[must_use]
pub fn generated_tabs(spec: &PanelSpec, metrics: &PanelMetrics) -> Vec<GeneratedTab> {
    let geometry = Geometry::from_cells(spec, metrics.cell_w_nm, metrics.cell_h_nm, 0);
    generated_from(spec, &geometry)
}

pub(super) fn generated_from(spec: &PanelSpec, geometry: &Geometry) -> Vec<GeneratedTab> {
    if !matches!(
        spec.attachment,
        FrameAttachment::Tabs | FrameAttachment::Mixed
    ) || spec.tab_mm <= 0.0
        || spec.tabs_per_edge == 0
    {
        return Vec::new();
    }
    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);
    let per_edge = spec.tabs_per_edge;
    let mut out = Vec::new();
    for column in 0..columns {
        for row in 0..rows {
            let instance = (row * columns + column) as usize;
            let x = geometry.field_x + column * (geometry.cell_w + geometry.gap);
            let y = geometry.field_y + row * (geometry.cell_h + geometry.gap);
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
    out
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
    let width = (mm(spec.tab_mm).get() as f64).min(along_span as f64);
    if width <= 0.0 {
        return;
    }
    let half = width / 2.0;
    let raw = along_start as f64
        + along_span as f64 * f64::from(index + 1) / f64::from(spec.tabs_per_edge + 1);
    let (lo, hi) = (
        along_start as f64 + half,
        (along_start + along_span) as f64 - half,
    );
    let along = if hi < lo {
        along_start as f64 + along_span as f64 / 2.0
    } else {
        raw.clamp(lo, hi)
    };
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
            width_mm: width / 1e6,
            holes: spec.tab_holes,
            pitch_mm: requested_pitch(spec),
            hole_mm: TAB_HOLE_MM,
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
/// Both the bite arcs and the fillets are sampled with [`CORNER_STEPS`]; the
/// ring is closed, simple and counter-clockwise, with no repeated first point.
pub(super) fn bridge_ring(tab: &Tab) -> Vec<Point> {
    let width = mm(tab.width_mm).get();
    let depth = mm(tab.depth_mm).get();
    if width <= 0 || depth <= 0 {
        return Vec::new();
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
    let mut ring = Vec::with_capacity(8 * CORNER_STEPS);
    // Right bite, bottom to top: a concave semicircle about the seam end.
    sample_arc(
        &mut ring,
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
            (half_w, half_d),
            fillet,
            -std::f64::consts::FRAC_PI_2,
            -std::f64::consts::PI,
            &placement,
        );
        push_unique(&mut ring, &placement, -half_w + fillet, half_d);
        sample_arc(
            &mut ring,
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
            (-half_w, -half_d),
            fillet,
            std::f64::consts::FRAC_PI_2,
            0.0,
            &placement,
        );
        push_unique(&mut ring, &placement, half_w - fillet, -half_d);
        sample_arc(
            &mut ring,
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
        ring.pop();
    }
    if ring.len() < 3 { Vec::new() } else { ring }
}

/// Samples an arc of `radius` about `centre`, both ends included.
fn sample_arc(
    ring: &mut Vec<Point>,
    centre: (f64, f64),
    radius: f64,
    from: f64,
    to: f64,
    placement: &Placement,
) {
    let steps = CORNER_STEPS.max(2);
    for step in 0..steps {
        let t = step as f64 / (steps - 1) as f64;
        let angle = from + (to - from) * t;
        let (sin, cos) = angle.sin_cos();
        push_unique(
            ring,
            placement,
            centre.0 + radius * cos,
            centre.1 + radius * sin,
        );
    }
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
/// The requested pitch stands when the whole row fits the waist. Otherwise the
/// row keeps every requested hole and the pitch becomes `waist / (holes - 1)`,
/// so the centres stay inside the neck and the count never silently drops.
pub(super) fn hole_offsets(holes: u32, pitch: i64, waist: i64) -> Vec<f64> {
    if holes == 0 || waist <= 0 {
        return Vec::new();
    }
    if holes == 1 {
        return vec![0.0];
    }
    let steps = f64::from(holes - 1);
    let requested = pitch.max(0) as f64;
    let step = if requested > 0.0 && requested * steps <= waist as f64 {
        requested
    } else {
        waist as f64 / steps
    };
    (0..holes)
        .map(|index| (f64::from(index) - steps / 2.0) * step)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_template_is_the_three_by_two_four_hole_tab() {
        let tab = Tab::default_at([10.0, 20.0]);
        assert_eq!(tab.depth_mm, 2.0);
        assert_eq!(tab.width_mm, 3.0);
        assert_eq!(tab.holes, 4);
        assert_eq!(tab.pitch_mm, 0.75);
        assert_eq!(tab.hole_mm, 0.5);
        assert!(tab.copper_free);
        assert_eq!(tab.rows, TabRows::Both);
        assert_eq!(tab_hole_centres(&tab).len(), 8, "two rows of four");
    }

    #[test]
    fn the_hit_test_takes_the_tab_under_the_cursor_and_not_one_five_millimetres_away() {
        let tab = Tab::default_at([10.0, 10.0]);
        assert!(tab_contains(&tab, [10.0, 10.0]));
        assert!(tab_contains(&tab, [11.4, 9.1]), "inside the 3 × 2 bridge");
        assert!(!tab_contains(&tab, [15.0, 10.0]), "five millimetres away");
        let mut turned = tab;
        turned.angle_deg = 90.0;
        assert!(tab_contains(&turned, [10.0, 11.4]), "width turns to y");
        assert!(
            !tab_contains(&turned, [11.2, 10.0]),
            "depth is 1 mm each way"
        );
    }

    #[test]
    fn turning_a_tab_swaps_the_hole_rows_orientation() {
        let tab = Tab::default_at([0.0, 0.0]);
        let row = tab_hole_centres(&tab);
        assert!(
            row.iter().all(|point| point[1].abs() > 0.99),
            "two rows at ±1"
        );
        let mut turned = tab;
        turned.angle_deg = 90.0;
        let row = tab_hole_centres(&turned);
        assert!(row.iter().all(|point| point[0].abs() > 0.99), "across y");
    }

    #[test]
    fn five_holes_keep_their_count_and_shrink_the_pitch_to_the_waist() {
        let waist = waist_width(mm(3.0).get(), mm(2.0).get());
        assert_eq!(waist, mm(1.0).get(), "3.0 - 2.0 channel");
        let offsets = hole_offsets(5, mm(0.75).get(), waist);
        assert_eq!(offsets.len(), 5, "the requested count survives");
        let spread = offsets.last().unwrap() - offsets.first().unwrap();
        assert!(
            (spread - waist as f64).abs() < 1.0,
            "the row spans the waist"
        );
        assert!(
            offsets
                .iter()
                .all(|offset| offset.abs() <= waist as f64 / 2.0 + 1.0)
        );
    }

    #[test]
    fn a_requested_pitch_that_fits_the_waist_is_kept() {
        let waist = waist_width(mm(5.0).get(), mm(2.0).get());
        let offsets = hole_offsets(5, mm(0.5).get(), waist);
        assert_eq!(offsets.len(), 5);
        let pitch = offsets[1] - offsets[0];
        assert!((pitch - mm(0.5).get() as f64).abs() < 1.0);
        assert!(
            offsets
                .iter()
                .all(|offset| offset.abs() <= waist as f64 / 2.0)
        );
    }
}
