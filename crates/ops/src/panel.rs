//! Panelization.
//!
//! A panel is an ordinary board: instances are transformed copies of the source
//! layers, and fabrication features — rails, fiducials, seams, tabs, mouse
//! bites, vents, marks — are added as normal geometry, so nothing downstream
//! needs a panel-aware code path.

use etcharion_model::{
    Aperture, ApertureShape, BBox, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::shapes::{ObjectScratch, append_object};
use cell::{cell_bounds, inside_cell};

mod cell;
mod features;
mod grid;
mod manual;
mod patterns;
mod ring;
mod scribe;
mod tabs;

pub(crate) use grid::{Geometry, instance_point, placed_min, rotate_point};

use patterns::cell_boxes;
pub use patterns::{
    CellTab, CellTabCopy, cell_local, cell_tab_copies, expand_cell_tab, nearest_cell,
};

pub use features::*;
pub use manual::{Cell, ExtraCut};
pub use tabs::{
    BridgeLayout, CHANNEL_SNAP_MM, OUTLINE_SNAP_MM, TAB_FILLET_MM, TabContour, bridge_layout,
    channels, generated_tabs, generated_tabs_for, snap_tab, snap_tab_to_outline, tab_contains,
    tab_contour, tab_contour_arcs, tab_corners, tab_hole_centres, tab_template,
};

/// Fallback scribe stroke when the source has no profile width, in nanometres.
pub const SCRIBE_STROKE_NM: i64 = 100_000;

/// Reference bridge width along the seam, in millimetres: narrower does not
/// survive the hand depanelizer, wider does not fit in it.
pub const TAB_WIDTH_MM: f64 = 3.0;

/// Distance between hole centres in a bridge row, in millimetres.
pub const TAB_PITCH_MM: f64 = 0.75;

/// Mouse-bite drill diameter, in millimetres.
pub const TAB_HOLE_MM: f64 = 0.5;

/// Distance from a bridge end to the edge of the outermost hole, in
/// millimetres.
///
/// It is what keeps a hole from breaking out of the bridge, and the first
/// allowance a short seam gives up.
pub const TAB_EDGE_MARGIN_MM: f64 = 0.5;

/// Floor for the edge-to-edge ligament when a seam cannot fit the requested
/// row, in millimetres.
pub const TAB_MIN_LIGAMENT_MM: f64 = 0.2;

/// Copper left between two holes: pitch minus diameter, 0.25 mm.
///
/// This is exactly the 0.3 mm minimum the sources ask for; the owner chose 4 ×
/// 0.5 on 0.75 deliberately, so the ligament stays at the limit rather than
/// above it.
pub const TAB_LIGAMENT_MM: f64 = TAB_PITCH_MM - TAB_HOLE_MM;

/// Widest inner rail the build accepts, in millimetres.
///
/// A rail is a handling strip between two boards; 20 mm already exceeds any
/// panel the process accepts, and the clamp keeps a manifest field from making
/// the array arbitrarily large.
pub const MAX_INNER_RAIL_MM: f64 = 20.0;

/// Most cells one panel array may contain.
///
/// A real panel holds a few hundred boards; 100 000 cells (for example
/// 316 × 316) is already beyond any panel a fabricator accepts. The cap keeps
/// a manifest field from sizing the build: one `BBox` and one copied instance
/// per cell at 4.3e9 cells would exhaust memory before the first error.
pub const MAX_PANEL_CELLS: u64 = 100_000;

/// One cut line, from one end to the other, in panel nanometres.
pub type CutLine = ((i64, i64), (i64, i64));

/// How the array is held to the frame.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameAttachment {
    /// V-cut lines along every cell boundary, the array border included: the
    /// rail snaps off with the boards.
    #[default]
    VCut,
    /// The array border is routed out and bridged by tabs, optionally drilled
    /// at the break line.
    Tabs,
    /// The boards are scored apart, the array is routed out of the frame and
    /// held by tabs: the Rezonit note's split for a straight array in a frame.
    Mixed,
}

/// Rails between the boards, in the routed-ring topology.
///
/// A channel `g = gap / 2` wide is routed around every board, following its
/// real outline. Without an inner rail the channels of two neighbours meet
/// exactly, so the gap between them is routed away whole; an inner rail widens
/// the pitch by its own width and leaves a strip of panel material between the
/// two rings.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InnerRails {
    /// No inner rail: the array is held by its outer rail and the tabs alone.
    #[default]
    None,
    /// A strip between the columns.
    Columns,
    /// A strip between the rows.
    Rows,
    /// A strip in both directions.
    Cross,
}

impl InnerRails {
    /// Whether the routed-ring topology is on at all.
    #[must_use]
    pub fn enabled(self) -> bool {
        self != Self::None
    }

    /// Whether the pitch grows along x, between the columns.
    #[must_use]
    pub fn between_columns(self) -> bool {
        matches!(self, Self::Columns | Self::Cross)
    }

    /// Whether the pitch grows along y, between the rows.
    #[must_use]
    pub fn between_rows(self) -> bool {
        matches!(self, Self::Rows | Self::Cross)
    }
}

/// Which sides of the array get a rail.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RailSides {
    /// A frame all round.
    #[default]
    All,
    /// Rails on the left and right only.
    LeftRight,
    /// Rails on the top and bottom only.
    TopBottom,
    /// No rails at all.
    None,
}

impl RailSides {
    /// Whether the left and right rails exist.
    #[must_use]
    pub fn left_right(self) -> bool {
        matches!(self, Self::All | Self::LeftRight)
    }

    /// Whether the top and bottom rails exist.
    #[must_use]
    pub fn top_bottom(self) -> bool {
        matches!(self, Self::All | Self::TopBottom)
    }
}

/// A perforated tab the owner placed by hand on the panel's cut line.
///
/// A placed tab is independent of the automatic `attachment`: it is drawn
/// wherever `at` falls, across a gap, a rail or two instances.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tab {
    /// Centre of the bridge on the cut line, in panel millimetres.
    pub at: [f64; 2],
    /// Rotation of the bridge about `at`, in degrees.
    pub angle_deg: f64,
    /// Bridge length across the cut, millimetres.
    pub depth_mm: f64,
    /// Bridge width along the cut, millimetres.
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

/// The hole rows a bridge carries.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabRows {
    /// One row on each edge of the channel: the bridge joins two boards, or a
    /// board and a rail, and both sides are perforated alike.
    #[default]
    Both,
    /// One row on the edge at the low side of the depth axis, for an older
    /// saved tab.
    Low,
    /// One row on the edge at the high side of the depth axis, for an older
    /// saved tab.
    High,
    /// One row on the centre line, the template before the edge rows.
    Centre,
}

impl TabRows {
    /// Offsets of the rows from the bridge centre, along the depth axis.
    #[must_use]
    pub fn offsets(self, depth_mm: f64) -> Vec<f64> {
        let half = depth_mm.max(0.0) / 2.0;
        match self {
            Self::Both => vec![-half, half],
            Self::Low => vec![-half],
            Self::High => vec![half],
            Self::Centre => vec![0.0],
        }
    }
}

/// The edge of an instance a generated bridge hangs on.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TabEdge {
    /// The instance's left edge, towards a rail or a neighbour.
    Left,
    /// The instance's right edge.
    Right,
    /// The instance's bottom edge.
    Bottom,
    /// The instance's top edge.
    Top,
}

/// A stable name for one automatic bridge.
///
/// The key is `(instance, edge, index)`: the instance in column-major order,
/// the edge it belongs to and the ordinal of the bridge along that edge. The
/// build derives the bridge from the key, so deleting one records the key and
/// a rebuild leaves exactly that bridge out.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TabKey {
    /// Instance in column-major order.
    pub instance: usize,
    /// The instance edge the bridge crosses.
    pub edge: TabEdge,
    /// Ordinal along that edge, from zero.
    pub index: u32,
}

/// One automatic bridge and the key that names it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeneratedTab {
    /// Stable name for deletion and selection.
    pub key: TabKey,
    /// The bridge geometry, built by the same template as a manual tab.
    pub tab: Tab,
}

/// A routed channel a manual tab can snap to.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Channel {
    /// Whether the channel runs vertically (a seam at a fixed x).
    pub axis: ChannelAxis,
    /// Position of the channel centre across its axis, in millimetres.
    pub at: f64,
    /// Channel width, which becomes the bridge depth, in millimetres.
    pub depth_mm: f64,
    /// Start of the usable run along the channel, in millimetres.
    pub lo: f64,
    /// End of the usable run along the channel, in millimetres.
    pub hi: f64,
    /// Whether a board lies on the low side of the channel.
    pub board_low: bool,
    /// Whether a board lies on the high side of the channel.
    pub board_high: bool,
}

/// The direction a channel runs.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ChannelAxis {
    /// A seam at a fixed x.
    Vertical,
    /// A seam at a fixed y.
    Horizontal,
}

/// How to array a board.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PanelSpec {
    /// Columns of instances.
    pub columns: u32,
    /// Rows of instances.
    pub rows: u32,
    /// Gap between instances, millimetres.
    pub gap_mm: f64,
    /// Routed channel between a rail and the board field, millimetres; the
    /// rail itself stays whole beyond it.
    #[serde(default = "two_mm")]
    pub rail_gap_mm: f64,
    /// Rail width, millimetres; zero disables the rails that exist.
    pub rail_mm: f64,
    /// Which sides carry a rail.
    #[serde(default)]
    pub rails: RailSides,
    /// Rails between the boards, in the routed-ring topology.
    #[serde(default)]
    pub inner_rails: InnerRails,
    /// Width of an inner rail, millimetres; clamped to 0..20.
    #[serde(default)]
    pub inner_rail_mm: f64,
    /// Fiducial diameter, millimetres; zero disables fiducials.
    pub fiducial_mm: f64,
    /// Solder-mask opening over a fiducial, millimetres; zero skips it.
    #[serde(default = "three_mm")]
    pub fiducial_mask_mm: f64,
    /// Distance from the field's side edges to a fiducial centre, millimetres.
    #[serde(default = "half_five_mm")]
    pub fiducial_margin_mm: f64,
    /// Which copper sides carry the fiducial pad and its mask opening.
    #[serde(default)]
    pub fiducials: FiducialSides,
    /// How the array is held to the frame.
    #[serde(default)]
    pub attachment: FrameAttachment,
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
    /// Holes in each perforation row of a tab: zero for a solid bridge.
    #[serde(default = "five_holes")]
    pub tab_holes: u32,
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
    /// Tabs placed by hand on the cut line, independent of the attachment.
    #[serde(default)]
    pub placed_tabs: Vec<Tab>,
    /// Hand-placed tabs that repeat in the cells they name.
    #[serde(default)]
    pub cell_tabs: Vec<CellTab>,
    /// Automatic bridges the owner removed, by their stable key.
    #[serde(default)]
    pub suppressed_tabs: Vec<TabKey>,
    /// Cuts drawn in the band between the board edge and the cell frame.
    #[serde(default)]
    pub extra_cuts: Vec<ExtraCut>,
}

impl Default for PanelSpec {
    fn default() -> Self {
        Self {
            columns: 2,
            rows: 2,
            gap_mm: 3.0,
            rail_gap_mm: 2.0,
            rail_mm: 5.0,
            rails: RailSides::All,
            inner_rails: InnerRails::None,
            inner_rail_mm: 0.0,
            fiducial_mm: 1.0,
            fiducial_mask_mm: 3.0,
            fiducial_margin_mm: 2.5,
            fiducials: FiducialSides::Both,
            attachment: FrameAttachment::VCut,
            tab_mm: 0.0,
            tabs_per_edge: 0,
            mouse_bite_mm: 0.0,
            tab_holes: five_holes(),
            rotation_deg: 0.0,
            bad_instances: Vec::new(),
            vent_mm: 0.0,
            vents_per_rail: 0,
            placed_tabs: Vec::new(),
            cell_tabs: Vec::new(),
            suppressed_tabs: Vec::new(),
            extra_cuts: Vec::new(),
        }
    }
}

/// What a panel produced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelSummary {
    /// Instances placed.
    pub instances: usize,
    /// Fiducial positions added.
    pub fiducials: usize,
    /// Copper pads flashed for those positions, one per chosen side.
    pub fiducial_pads: usize,
    /// V-cut seams.
    pub seams: usize,
    /// Tabs bridging instances and rails.
    pub tabs: usize,
    /// Slots the probe refused because no board edge lay under them.
    #[serde(default)]
    pub tabs_skipped: usize,
    /// Ring contours the union holds on `Panel_Ring`.
    ///
    /// A tab breaks its contour into open traces on the layer, so this counts
    /// the rings around the boards and the rail, not the traces.
    #[serde(default)]
    pub rings: usize,
    /// Mouse-bite holes.
    pub mouse_bites: usize,
    /// Vent holes in the rails.
    pub vents: usize,
    /// Instances marked as bad.
    pub marked: usize,
    /// Instances that got a rectangular inner border because the source board
    /// is not rectangular and the frame is scored.
    pub boxed: usize,
    /// Extra cuts drawn in the cell band.
    pub extra_cuts: usize,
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
    /// The requested array is larger than a panel can be.
    #[error("panel grid of {cells} cells is above the limit of {max}")]
    TooManyCells {
        /// Cells the specification asks for.
        cells: u64,
        /// Cells this build accepts.
        max: u64,
    },
    /// Rotation must be a multiple of 90 degrees, so apertures stay axis-aligned.
    #[error("rotation must be a multiple of 90 degrees")]
    InvalidRotation,
    /// Inner rails are a routed contour; a scored frame cannot hold one.
    #[error("inner rails cannot be held by a V-cut or mixed frame: the ring is a routed contour")]
    InnerRailsScored,
}

/// The panel's shape before it exists, for the settings panel's live numbers.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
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
    /// V-cut seams the spec draws.
    pub seams: usize,
    /// Tabs that hold the array when the attachment is tabs.
    pub tabs: usize,
    /// Fiducial positions the spec adds.
    pub fiducials: usize,
    /// Fiducial pads the spec adds, one per position and chosen side.
    pub fiducial_pads: usize,
    /// Whether the outline forces an inner border around every cell.
    pub boxed: bool,
}

/// One box per image, in panel coordinates.
///
/// The handling checks need to know how far each image sits from the panel edge
/// and from its neighbours; that is geometry of the array, so it is asked of the
/// array builder rather than recomputed from the specification elsewhere.
///
/// # Errors
///
/// Returns [`PanelError`] under the same conditions as [`panelize`].
pub fn panel_cells(source: &Board, spec: &PanelSpec) -> Result<Vec<BBox>, PanelError> {
    let geometry = measure(source, spec)?;
    let mut cells = Vec::new();
    for column in 0..geometry.columns {
        for row in 0..geometry.rows {
            let origin = geometry.origin(column, row);
            // The corners are built from positive widths, so the box cannot be
            // inverted; a degenerate one is rejected by `measure` already.
            cells.push(
                BBox::new(
                    origin,
                    Point::new(
                        Nm::new(origin.x.get() + geometry.cell_w),
                        Nm::new(origin.y.get() + geometry.cell_h),
                    ),
                )
                .map_err(|_| PanelError::InvalidSpec)?,
            );
        }
    }
    Ok(cells)
}

/// Where the fiducials go: on whichever rails exist.
///
/// With a full frame they sit at three corners. With rails on two sides they
/// move onto those rails, at a fifth and nine tenths of the run, so they still
/// land in material rather than on a board. No rail, no mark.
#[must_use]
pub fn fiducial_points(spec: &PanelSpec, panel_w: i64, panel_h: i64) -> Vec<Point> {
    let rail = mm(spec.rail_mm).get();
    let diameter = mm(spec.fiducial_mm).get();
    if spec.fiducial_mm <= 0.0 || rail <= 0 || diameter <= 0 {
        return Vec::new();
    }
    // Across the rail the mark sits 2.5 mm from the field's inner edge; along
    // the rail the distance from the field's sides is the setting.
    let across = (rail - FIDUCIAL_INNER).max(rail / 2);
    let margin = mm(spec.fiducial_margin_mm).get();
    let x = margin.clamp(diameter / 2, (panel_w - diameter / 2).max(diameter / 2));
    let y = margin.clamp(diameter / 2, (panel_h - diameter / 2).max(diameter / 2));
    let point = |px: i64, py: i64| Point::new(Nm::new(px), Nm::new(py));
    match spec.rails {
        RailSides::All => vec![
            point(x, across),
            point(panel_w - x, across),
            point(x, panel_h - across),
        ],
        RailSides::LeftRight => vec![
            point(across, y),
            point(across, panel_h - y),
            point(panel_w - across, y),
        ],
        RailSides::TopBottom => vec![
            point(x, across),
            point(panel_w - x, across),
            point(x, panel_h - across),
        ],
        RailSides::None => Vec::new(),
    }
}

/// The fixed distance from a fiducial centre to the field's inner edge.
const FIDUCIAL_INNER: i64 = 2_500_000;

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
    let instances = (i64::from(spec.columns) * i64::from(spec.rows)) as usize;
    let seams = match spec.attachment {
        FrameAttachment::VCut => scribe_lines(
            spec,
            geometry.panel_w,
            geometry.panel_h,
            geometry.cell_w,
            geometry.cell_h,
        )
        .len(),
        FrameAttachment::Mixed => vcut_lines(
            spec,
            geometry.panel_w,
            geometry.panel_h,
            geometry.cell_w,
            geometry.cell_h,
        )
        .len(),
        FrameAttachment::Tabs => 0,
    };
    let mut tabs = tabs::generated_from(spec, &geometry, &ring::cell_outlines(board, &geometry))
        .0
        .len();
    tabs += spec
        .placed_tabs
        .iter()
        .filter(|tab| tab.width_mm > 0.0 && tab.depth_mm > 0.0)
        .count();
    tabs += cell_tab_copies(spec, &cell_boxes(&geometry))
        .iter()
        .filter(|copy| copy.tab.width_mm > 0.0 && copy.tab.depth_mm > 0.0)
        .count();
    let fiducials = if spec.fiducial_mm > 0.0 {
        fiducial_points(spec, geometry.panel_w, geometry.panel_h).len()
    } else {
        0
    };
    // A V-cut frame scores the array border, so every cell needs material on
    // its edges; a routed frame sits on its own outline and gets no border.
    let boxed = spec.attachment == FrameAttachment::VCut
        && spec.columns * spec.rows > 1
        && !source_is_rectangular(board);
    Ok(PanelMetrics {
        instances,
        cell_w_nm: geometry.cell_w,
        cell_h_nm: geometry.cell_h,
        panel_w_nm: geometry.panel_w,
        panel_h_nm: geometry.panel_h,
        seams,
        tabs,
        fiducials,
        fiducial_pads: fiducials * spec.fiducials.count(),
        boxed,
    })
}

/// Radius of the free area a fiducial needs around it, in millimetres.
///
/// The process note asks for 5 mm clear around the mark; the check measures from
/// the centre, so half of that is the number to beat.
pub const FIDUCIAL_CLEAR_MM: f64 = 2.5;

/// The panel shape the handling equipment expects: three wide for two high.
pub const PANEL_RATIO: f64 = 1.5;

/// Something about the specification the process note would object to.
///
/// These are warnings, not errors: a panel with a tight fiducial is still
/// manufacturable, and the user may know the fab's own rules.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum PanelWarning {
    /// A fiducial sits closer to the field or the panel edge than its clear area.
    FiducialClearance {
        /// Distance from the mark's centre to the nearest edge, millimetres.
        clearance_mm: f64,
        /// The distance it needs, millimetres.
        needed_mm: f64,
    },
    /// The panel is further from 3:2 than the tolerance allows.
    AspectRatio {
        /// Width over height.
        ratio: f64,
        /// How far it is from [`PANEL_RATIO`], in percent.
        off_pct: f64,
        /// The tolerance the check used, in percent.
        tolerance_pct: f64,
    },
}

/// The warnings a specification earns, with its ratio tolerance in percent.
///
/// The fiducial check is distance to the nearest instance edge and to the panel
/// edge, whichever is closer: a mark in a rail is bounded by both.
#[must_use]
pub fn panel_warnings(
    spec: &PanelSpec,
    metrics: &PanelMetrics,
    ratio_tolerance_pct: f64,
) -> Vec<PanelWarning> {
    let mut warnings = Vec::new();
    let mut rail_x = if spec.rails.left_right() {
        mm(spec.rail_mm).get()
    } else {
        0
    };
    let mut rail_y = if spec.rails.top_bottom() {
        mm(spec.rail_mm).get()
    } else {
        0
    };
    if matches!(
        spec.attachment,
        FrameAttachment::Tabs | FrameAttachment::Mixed
    ) {
        // The ring mode routes `gap / 2` around each board and ignores the
        // separate rail gap, so the field's inner edge moves with that channel.
        let moat = if spec.inner_rails.enabled() {
            mm(spec.gap_mm / 2.0).get()
        } else {
            mm(spec.rail_gap_mm).get()
        };
        if rail_x > 0 {
            rail_x += moat;
        }
        if rail_y > 0 {
            rail_y += moat;
        }
    }
    let (w, h) = (metrics.panel_w_nm, metrics.panel_h_nm);
    for point in fiducial_points(spec, w, h) {
        let (x, y) = (point.x.get(), point.y.get());
        // The field is where the instances are; past its edge is bare rail.
        let field_x = (rail_x - x).max(x - (w - rail_x)).max(0);
        let field_y = (rail_y - y).max(y - (h - rail_y)).max(0);
        let to_field = ((field_x * field_x + field_y * field_y) as f64).sqrt() / 1e6;
        let to_edge = Nm::new(x.min(y).min(w - x).min(h - y)).to_mm();
        let clearance = to_field.min(to_edge);
        if clearance + 1e-9 < FIDUCIAL_CLEAR_MM {
            warnings.push(PanelWarning::FiducialClearance {
                clearance_mm: clearance,
                needed_mm: FIDUCIAL_CLEAR_MM,
            });
        }
    }
    if h > 0 && w > 0 {
        // Handling cares how far the panel is from 3:2, not which side is
        // longer, so the long side goes over the short one.
        let ratio = w.max(h) as f64 / w.min(h) as f64;
        let off_pct = (ratio - PANEL_RATIO).abs() / PANEL_RATIO * 100.0;
        if off_pct > ratio_tolerance_pct {
            warnings.push(PanelWarning::AspectRatio {
                ratio,
                off_pct,
                tolerance_pct: ratio_tolerance_pct,
            });
        }
    }
    warnings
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
    let cells = ring::cell_outlines(source, &geometry);
    let (generated, tabs_skipped) = tabs::generated_from(spec, &geometry, &cells);
    let patterns = cell_tab_copies(spec, &cell_boxes(&geometry));
    let extra_cuts = manual::apply_extra_cuts(&mut panel, spec, &geometry);
    let boxed = add_inner_borders(&mut panel, source, spec, &geometry);
    let fixtures = add_fixtures(&mut panel, spec, &geometry, scribe_stroke(source));
    let (tabs, auto_holes) = add_tabs(&mut panel, &generated);
    add_route(&mut panel, spec, &geometry, &generated);
    add_rail_outlines(&mut panel, spec, &geometry);
    let mut ring_tabs = generated
        .iter()
        .map(|bridge| bridge.tab)
        .collect::<Vec<_>>();
    ring_tabs.extend(spec.placed_tabs.iter().copied());
    ring_tabs.extend(patterns.iter().map(|copy| copy.tab));
    let rings = ring::add_rings(&mut panel, &geometry, &cells, &ring_tabs);
    let mut absolute = spec.placed_tabs.clone();
    absolute.extend(patterns.iter().map(|copy| copy.tab));
    let (placed, placed_holes) = add_placed_tabs(&mut panel, &absolute);
    let vents = add_vents(&mut panel, spec, &geometry);
    let marked = add_bad_markers(&mut panel, spec, &geometry);

    Ok((
        panel,
        PanelSummary {
            instances: (i64::from(spec.columns) * i64::from(spec.rows)) as usize,
            fiducials: fixtures.positions,
            fiducial_pads: fixtures.pads,
            seams: fixtures.seams,
            tabs: tabs + placed,
            tabs_skipped,
            rings,
            mouse_bites: auto_holes + placed_holes,
            vents,
            marked,
            boxed,
            extra_cuts,
            width_nm: geometry.panel_w,
            height_nm: geometry.panel_h,
        },
    ))
}

fn measure(source: &Board, spec: &PanelSpec) -> Result<Geometry, PanelError> {
    if spec.columns == 0 || spec.rows == 0 || spec.gap_mm < 0.0 || spec.rail_mm < 0.0 {
        return Err(PanelError::InvalidSpec);
    }
    // A ring is a routed contour: a scored frame has no channel to hold it.
    if spec.inner_rails.enabled()
        && matches!(
            spec.attachment,
            FrameAttachment::VCut | FrameAttachment::Mixed
        )
    {
        return Err(PanelError::InnerRailsScored);
    }
    let cells = u64::from(spec.columns) * u64::from(spec.rows);
    if cells > MAX_PANEL_CELLS {
        return Err(PanelError::TooManyCells {
            cells,
            max: MAX_PANEL_CELLS,
        });
    }
    let bounds = cell_bounds(source).ok_or(PanelError::EmptySource)?;
    let quarter = quarter_turns(spec.rotation_deg)?;
    let (cell_w, cell_h) = if quarter % 2 == 0 {
        (bounds.width().get(), bounds.height().get())
    } else {
        (bounds.height().get(), bounds.width().get())
    };

    Ok(Geometry::from_cells(spec, cell_w, cell_h, quarter))
}

fn quarter_turns(degrees: f64) -> Result<i32, PanelError> {
    if degrees.rem_euclid(90.0) > f64::EPSILON {
        return Err(PanelError::InvalidRotation);
    }
    Ok((degrees / 90.0).round() as i32)
}

fn place_instances(source: &Board, spec: &PanelSpec, geometry: &Geometry) -> Board {
    let cell = cell_bounds(source);
    let pivot = cell.map_or(Point::ORIGIN, |bounds| bounds.centre());
    let columns = geometry.columns;
    let rows = geometry.rows;

    // One output layer per source layer: an instance adds objects to the layer
    // it came from, it does not add a layer of its own.
    let mut merged: Vec<Layer> = source
        .layers
        .iter()
        .map(|layer| {
            let mut out = Layer::with_type(&layer.name, layer.ty, layer.side);
            out.colors = layer.colors;
            out.polarity = layer.polarity;
            // Apertures are shared by every instance, so they turn once here
            // rather than once per copy.
            out.apertures = layer
                .apertures
                .iter()
                .map(|(code, aperture)| {
                    (
                        *code,
                        Aperture {
                            code: aperture.code,
                            shape: aperture.shape.rotated(geometry.quarter),
                        },
                    )
                })
                .collect();
            out.drill_tools = layer.drill_tools.clone();
            out.attributes = layer.attributes.clone();
            out.attribute_sets = layer.attribute_sets.clone();
            out
        })
        .collect();

    // The rotated shape's own min, so every instance lands where the grid says.
    let placed = cell.map_or(Point::ORIGIN, |bounds| {
        placed_min(&bounds, pivot, geometry.quarter)
    });

    let mut scratch = ObjectScratch::default();
    for column in 0..columns {
        for row in 0..rows {
            let origin = geometry.origin(column, row);
            let (dx, dy) = (origin.x - placed.x, origin.y - placed.y);
            for (target, layer) in merged.iter_mut().zip(&source.layers) {
                copy_objects(
                    layer,
                    target,
                    pivot,
                    geometry.quarter,
                    dx,
                    dy,
                    cell.as_ref(),
                    &mut scratch,
                );
            }
        }
    }

    let mut panel = Board::new();
    // The panel is a document of its own, so it starts from its own lower-left
    // corner: the source's datum names a point on the single board, and in
    // panel space that points elsewhere, often outside the array. The stackup
    // stays — it is the same physical product as the board it repeats.
    panel.stackup = source.stackup.clone();
    for layer in merged {
        panel.push(layer);
    }
    features::panel_outline(&mut panel, spec, geometry);
    panel
}

/// Maps a panel point back to the source instance that contains it.
///
/// The panel is the source rotated about its bounds centre and moved so each
/// instance's rotated minimum lands on its grid origin. Both halves are
/// recoverable from the source board and the specification, so a point picked
/// on a built panel can be written into the source without storing the panel's
/// internal geometry. `None` means the point lies outside every instance,
/// including bare rail.
#[must_use]
pub fn panel_to_source(source: &Board, spec: &PanelSpec, point: Point) -> Option<Point> {
    let geometry = measure(source, spec).ok()?;
    let bounds = cell_bounds(source)?;
    let pivot = bounds.centre();
    let placed = placed_min(&bounds, pivot, geometry.quarter);
    let cells = panel_cells(source, spec).ok()?;
    let cell = cells.iter().find(|cell| cell.contains(point))?;
    let origin = cell.min();
    let local = Point::new(
        Nm::new(point.x.get() - origin.x.get() + placed.x.get()),
        Nm::new(point.y.get() - origin.y.get() + placed.y.get()),
    );
    Some(rotate_point(local, pivot, -geometry.quarter))
}

/// Turns a panel aperture back to the source orientation.
///
/// A panel build rotates every aperture once for the whole array; the inverse
/// is the same quarter turn the other way. `None` means the specification's
/// rotation is not a quarter turn.
#[must_use]
pub fn panel_aperture_to_source(spec: &PanelSpec, shape: &ApertureShape) -> Option<ApertureShape> {
    let quarter = quarter_turns(spec.rotation_deg).ok()?;
    Some(shape.rotated(-quarter))
}

/// Copies one layer's geometry into another, rotated and shifted as one piece.
///
/// Attributes are indices into the layer's pool, which the target inherited, so
/// the same id still names the same set.
#[allow(clippy::too_many_arguments)]
fn copy_objects(
    source: &Layer,
    target: &mut Layer,
    pivot: Point,
    quarter: i32,
    dx: Nm,
    dy: Nm,
    cell: Option<&BBox>,
    scratch: &mut ObjectScratch,
) {
    let place = |point: Point| {
        let rotated = rotate_point(point, pivot, quarter);
        Point::new(rotated.x + dx, rotated.y + dy)
    };
    for object in &source.objects {
        // An object outside the cut outline is not part of the board: a silk
        // marker past the edge must not be copied into the array, and a line
        // that crosses the edge is dropped rather than left hanging over the
        // rail. A board with no outline has the drawing as its cell, so every
        // object passes here.
        if let Some(cell) = cell
            && !inside_cell(source, object, cell)
        {
            continue;
        }
        append_object(source, target, object, place, scratch);
    }
}

/// Five holes is the standard tab; serde needs a named default.
const fn five_holes() -> u32 {
    5
}

/// Serde default for the routed channel to a rail.
const fn two_mm() -> f64 {
    2.0
}

/// Serde default for the fiducial mask opening.
const fn three_mm() -> f64 {
    3.0
}

/// Serde default for the fiducial's distance from the field sides.
const fn half_five_mm() -> f64 {
    2.5
}

fn mm(value: f64) -> Nm {
    Nm::new((value * 1_000_000.0).round() as i64)
}

#[cfg(test)]
mod tests;
