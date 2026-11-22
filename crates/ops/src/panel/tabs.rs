//! The geometry of a perforated tab, automatic or hand-placed.
//!
//! One template serves both cases: a rectangle turned about its centre, with
//! `width_mm` along the cut and `depth_mm` across it. The depth is always the
//! routed channel, so the bridge rests on the copper edge of both sides. The
//! hole rows lie on both edges of the channel, never in its middle, whether the
//! far side is another board or a rail.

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
    let offsets = hole_offsets(
        tab.holes,
        mm(tab.pitch_mm).get(),
        mm(tab.width_mm).get(),
        mm(tab.hole_mm).get(),
    );
    let mut centres = Vec::new();
    for row in tab.rows.offsets(tab.depth_mm) {
        for offset in &offsets {
            centres.push(placement.mm_point(offset / 1e6, row));
        }
    }
    centres
}

/// The routed channels a manual tab can snap to.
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
/// The rectangle is 3.0 mm wide along the seam, clamped to the edge it belongs
/// to, and as deep as the routed channel. Both channel edges carry a row of
/// `spec.tab_holes` holes at the fixed pitch and drill, and the bridge is
/// drawn the same whether the far side is a board or a bare rail.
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
    let (across, depth) = match (edge, far) {
        (TabEdge::Left, FarSide::Rail) => (geometry.rail_x + geometry.moat_x / 2, geometry.moat_x),
        (TabEdge::Right, FarSide::Rail) => (
            geometry.panel_w - geometry.rail_x - geometry.moat_x / 2,
            geometry.moat_x,
        ),
        (TabEdge::Bottom, FarSide::Rail) => {
            (geometry.rail_y + geometry.moat_y / 2, geometry.moat_y)
        }
        (TabEdge::Top, FarSide::Rail) => (
            geometry.panel_h - geometry.rail_y - geometry.moat_y / 2,
            geometry.moat_y,
        ),
        (TabEdge::Right, FarSide::Board) => (x + geometry.cell_w + geometry.gap / 2, geometry.gap),
        (TabEdge::Top, FarSide::Board) => (y + geometry.cell_h + geometry.gap / 2, geometry.gap),
        // A left or bottom neighbour is the previous instance's right or top
        // edge, so that bridge is built once from that side.
        _ => return,
    };
    if depth <= 0 || along_span <= 0 {
        return;
    }
    let width = (TAB_WIDTH_MM * 1e6).min(along_span as f64);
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
        [across as f64 / 1e6, along / 1e6]
    } else {
        [along / 1e6, across as f64 / 1e6]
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
            pitch_mm: TAB_PITCH_MM,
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

/// The closed outline of a bridge body, counter-clockwise from its lower-right
/// corner.
///
/// The body is a rectangle with a concave quarter-circle fillet cut out of each
/// corner, so the outline is the boundary of the material the router leaves
/// rather than a filled patch. The fillet radius is [`TAB_FILLET_MM`], clamped
/// to a quarter of the shorter side and sampled with [`CORNER_STEPS`]; the four
/// straight sides keep the tab's full width and depth. The ring is simple and
/// carries no repeated first point.
pub(super) fn bridge_ring(tab: &Tab) -> Vec<Point> {
    let width = mm(tab.width_mm).get();
    let depth = mm(tab.depth_mm).get();
    if width <= 0 || depth <= 0 {
        return Vec::new();
    }
    let placement = Placement::of(tab);
    let half_w = width as f64 / 2.0;
    let half_d = depth as f64 / 2.0;
    let radius = mm(TAB_FILLET_MM).get().min(width.min(depth) / 4);
    if radius <= 0 {
        return vec![
            placement.point(half_w, half_d),
            placement.point(-half_w, half_d),
            placement.point(-half_w, -half_d),
            placement.point(half_w, -half_d),
        ];
    }
    let radius = radius as f64;
    // Each corner runs clockwise about its own centre, from one straight side
    // to the next: right/top, top/left, left/bottom, bottom/right.
    let corners = [
        (half_w, half_d, -90.0_f64, -180.0_f64),
        (-half_w, half_d, 0.0, -90.0),
        (-half_w, -half_d, 90.0, 0.0),
        (half_w, -half_d, 180.0, 90.0),
    ];
    let mut ring = Vec::with_capacity(4 * CORNER_STEPS);
    for (corner_x, corner_y, start, end) in corners {
        for step in 0..CORNER_STEPS {
            let angle = start + (end - start) * step as f64 / (CORNER_STEPS - 1) as f64;
            let (sin, cos) = angle.to_radians().sin_cos();
            ring.push(placement.point(corner_x + radius * cos, corner_y + radius * sin));
        }
    }
    ring
}

/// Offsets of the hole centres from the bridge centre, in nanometres.
///
/// The pitch never changes. The count shrinks until the whole row, the drill
/// diameter included, stays inside the bridge width, so a narrow bridge gets
/// fewer holes rather than holes outside it.
pub(super) fn hole_offsets(holes: u32, pitch: i64, width: i64, diameter: i64) -> Vec<f64> {
    if holes == 0 || pitch <= 0 || width <= 0 || diameter <= 0 || width < diameter {
        return Vec::new();
    }
    let limit = width - diameter;
    let mut count = holes;
    while count > 1 && (f64::from(count - 1) * pitch as f64) > limit as f64 {
        count -= 1;
    }
    (0..count)
        .map(|index| (f64::from(index) - f64::from(count - 1) / 2.0) * pitch as f64)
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
    fn four_holes_fit_the_three_millimetre_bridge_and_five_do_not() {
        let offsets = hole_offsets(5, mm(0.75).get(), mm(3.0).get(), mm(0.5).get());
        assert_eq!(offsets.len(), 4, "the ligament limit clamps the row");
        let spread = offsets.last().unwrap() - offsets.first().unwrap();
        assert!((spread - mm(2.25).get() as f64).abs() < 1.0);
    }
}
