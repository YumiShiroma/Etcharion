//! Interface layout: modes, panel geometry and where it is stored.
//!
//! The shell is a full-window canvas with panels floating above it, so every
//! panel is an overlay area rather than a dock that consumes space. That is a
//! deliberate design choice: the board stays visible under the chrome, and the
//! fit command decides what "visible" means.
//!
//! The layout is data. It is written to the user's configuration directory and
//! read back on start, because a user who collapsed a panel expects it to stay
//! collapsed.

use std::path::PathBuf;

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::layout_io::{LayoutLoadNote, LayoutLoadReason};
use crate::privacy::Privacy;

/// Distance from the window edge to the chrome.
pub(crate) const CHROME_MARGIN: f32 = 12.0;
/// Space between the top bar, the toolbar and the stage panels.
pub(crate) const CHROME_GAP: f32 = 12.0;
/// Narrowest a side stack may be dragged to, in points.
pub(crate) const SIDE_MIN: f32 = 240.0;
/// The left panel's opening width, as the owner set it while working.
pub(crate) const LEFT_WIDTH: f32 = 430.0;
/// The right panel's opening width.
pub(crate) const RIGHT_WIDTH: f32 = 400.0;
/// Widest a side stack may be dragged to, in points.
pub(crate) const SIDE_MAX: f32 = 560.0;
/// Layout file revision; older files are replaced, not migrated.
const LAYOUT_VERSION: u32 = 1;

/// Which workspace the application is in.
#[derive(
    Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Layer review, editing, pours and film placement.
    ///
    /// A layout saved before the aperture and component modes were folded into
    /// the library windows names one of them; both open here, because the board
    /// is what those windows edit.
    #[serde(alias = "aperture", alias = "component")]
    #[default]
    Cam,
    /// Design-for-manufacturing checks, findings and repairs.
    ///
    /// A layout saved before the mode was renamed says `analysis`; the alias
    /// keeps it loading, and the next save writes `dfm`.
    #[serde(alias = "analysis")]
    Dfm,
    /// Arraying a board into a panel.
    Panelize,
    /// Paste openings derived from copper pads.
    Stencil,
}

impl Mode {
    /// Every mode, in the order the work happens: inspect in CAM, check in DFM,
    /// array into a panel, cut a stencil for it.
    pub const ALL: [Self; 4] = [Self::Cam, Self::Dfm, Self::Panelize, Self::Stencil];

    /// Short translation key for the top-bar chip.
    #[must_use]
    pub fn short_key(self) -> &'static str {
        match self {
            Self::Cam => "mode-cam-short",
            Self::Dfm => "mode-dfm-short",
            Self::Panelize => "mode-panelize-short",
            Self::Stencil => "mode-stencil-short",
        }
    }

    /// Translation key for the mode name.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Cam => "mode-cam",
            Self::Dfm => "mode-dfm",
            Self::Panelize => "mode-panelize",
            Self::Stencil => "mode-stencil",
        }
    }
}

/// Which way the layers composite.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Compositing {
    /// The top of the board paints last and covers what is under it.
    #[default]
    Over,
    /// The bottom paints last, so the stack reads from the other side.
    Under,
}

/// How wide the toolbar draws.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ToolbarWidth {
    /// Span the window, groups spread across it.
    #[default]
    Full,
    /// Huddled at the left edge.
    Left,
    /// Centred, with empty margins.
    Centered,
    /// Minimal height, icons only.
    Strip,
}

/// How much space the toolbar gives each tool.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    /// Icon and label.
    #[default]
    Labels,
    /// Icon only, with a tooltip.
    Icons,
    /// Smaller hit boxes.
    Compact,
}

/// What a zoom keeps under the cursor.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoomAnchor {
    /// The pointer.
    #[default]
    Cursor,
    /// The centre of the canvas.
    Centre,
    /// The space origin, so it stays put on screen.
    Origin,
}

/// Which pointer the user is holding.
///
/// The difference is real: a wheel notch is a discrete step, a two-finger
/// touchpad scroll is a continuous pan, and nothing in the event stream
/// separates them reliably, so the user says which device they use and it is
/// remembered.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputProfile {
    /// Wheel pans, Control+wheel zooms, drag pans.
    #[default]
    Mouse,
    /// Two-finger scroll pans, pinch zooms.
    Touchpad,
}

/// Geometry of one side stack.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Side {
    /// Width in points.
    pub width: f32,
    /// Share of the height taken by the top panel.
    pub split: f32,
    /// Whether the side is collapsed.
    pub collapsed: bool,
}

impl Default for Side {
    fn default() -> Self {
        Self {
            width: 300.0,
            split: 0.62,
            collapsed: false,
        }
    }
}

impl Side {
    /// Width actually occupied, accounting for collapse.
    ///
    /// The width is clamped to the range the splitter allows: a layout written
    /// by an older build, or edited by hand, must not push the stack over the
    /// canvas and leave the checklist wider than the window.
    #[must_use]
    pub fn effective_width(self) -> f32 {
        if self.collapsed {
            0.0
        } else {
            self.width.clamp(SIDE_MIN, SIDE_MAX)
        }
    }
}

/// One mode's ribbon: its entries in order, and the ones it has switched off.
///
/// The order is the mode's whole list, not a correction on top of the factory
/// list: removing a command leaves the mode without it, and adding one appends
/// it. A name the build no longer knows is ignored when the list is read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RibbonArrangement {
    /// The mode's entries, top to bottom.
    #[serde(default)]
    pub order: Vec<String>,
    /// Entries the mode has removed but may put back.
    #[serde(default)]
    pub hidden: Vec<String>,
}

/// The whole layout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// Toolbar placement.
    pub toolbar_width: ToolbarWidth,
    /// Toolbar density.
    pub density: Density,
    /// Height of the top bar.
    pub topbar_h: f32,
    /// Height of the toolbar.
    pub toolbar_h: f32,
    /// Left stack.
    pub left: Side,
    /// Right stack.
    pub right: Side,
    /// Height of the bottom margin.
    pub status_h: f32,
    /// Saved palette: `dark`, `midnight` or `light`.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Saved workspace mode.
    #[serde(default)]
    pub mode: Mode,
    /// Panelization settings, so they survive a restart.
    #[serde(default)]
    pub panel_spec: etcharion_ops::PanelSpec,
    /// File revision.
    #[serde(default)]
    pub version: u32,
    /// Grid and coordinate origin in millimetres.
    #[serde(default)]
    pub origin_mm: [f32; 2],
    /// Pointer profile: mouse or touchpad.
    #[serde(default)]
    pub input: InputProfile,
    /// Whether a typed coordinate may move the pointer through a helper.
    ///
    /// Off by default: a compositor forbids a client moving the pointer, and
    /// the wlrctl/ydotool workaround is a convenience, not a requirement. With
    /// it off the camera and the crosshair still go to the coordinate.
    #[serde(default)]
    pub pointer_helper: bool,
    /// What a zoom keeps fixed.
    #[serde(default)]
    pub zoom_anchor: ZoomAnchor,
    /// Whether the camera debug HUD is on.
    #[serde(default = "yes")]
    pub show_hud: bool,
    /// Which layer wins an overlap.
    #[serde(default)]
    pub compositing: Compositing,
    /// Whether pads and vias are drawn as their hole and pad stack.
    #[serde(default)]
    pub show_padstack: bool,
    /// Whether net names are labelled on the board.
    #[serde(default)]
    pub show_net_names: bool,
    /// Whether pin numbers are labelled on the board.
    #[serde(default)]
    pub show_pin_numbers: bool,
    /// Whether every part gets a centroid box.
    #[serde(default = "yes")]
    pub show_part_centroids: bool,
    /// Whether every part's designator is labelled on the board.
    #[serde(default)]
    pub show_part_references: bool,
    /// Whether D-code labels are drawn over the flashes in view.
    #[serde(default)]
    pub show_labels: bool,
    /// Whether the pointer snaps to grid lines.
    #[serde(default = "yes")]
    pub snap_grid: bool,
    /// Whether the pointer snaps to object vertices and edges.
    #[serde(default = "yes")]
    pub snap_object: bool,
    /// Grid snapping step, in millimetres. Zero or less snaps nowhere.
    #[serde(default = "default_snap_step")]
    pub snap_step_mm: f32,
    /// Which layers are on, by name, as the user last left them.
    #[serde(default)]
    pub layer_visibility: std::collections::BTreeMap<String, bool>,
    /// Whether the swap chain waits for vertical blank.
    #[serde(default = "yes")]
    pub vsync: bool,
    /// Objects a parked panel may keep cached before its scene is rebuilt.
    #[serde(default = "default_panel_scene_limit")]
    pub panel_scene_limit: usize,
    /// Format the export dialog last chose, by its card index.
    #[serde(default)]
    pub export_format: usize,
    /// Last panel camera: centre x, centre y and pixels per millimetre.
    #[serde(default)]
    pub panel_camera: Option<[f32; 3]>,
    /// Selection and measurement stroke, in screen pixels.
    #[serde(default = "default_selection_px")]
    pub selection_px: f32,
    /// Floating window rectangles, keyed by a stable name: x, y, width and
    /// height in points. A window that is absent has never been moved.
    #[serde(default)]
    pub windows: std::collections::BTreeMap<String, [f32; 4]>,
    /// Folders the import browser showed recently, newest first.
    #[serde(default)]
    pub import_folders: Vec<String>,
    /// Recently opened paths, newest first.
    #[serde(default)]
    pub recent: Vec<String>,
    /// How many recent paths the File menu keeps.
    #[serde(default = "default_recent_count")]
    pub recent_count: usize,
    /// Default project folder; empty uses the built-in path.
    #[serde(default)]
    pub project_folder: String,
    /// Read the figures in mils rather than millimetres.
    #[serde(default)]
    pub units_mil: bool,
    /// Each mode's ribbon, keyed by mode.
    ///
    /// A mode with no entry falls back to its factory list, so an older file
    /// that never had one still draws. The map is written by the ribbon editor.
    #[serde(default)]
    pub ribbons: std::collections::BTreeMap<Mode, RibbonArrangement>,
    /// The order every mode shared before they got their own.
    ///
    /// Read once from an older file and migrated into every mode's `ribbons`
    /// entry; never written again.
    #[serde(default, skip_serializing)]
    pub ribbon_order: Vec<String>,
    /// The shared hidden set that went with [`Self::ribbon_order`].
    #[serde(default, skip_serializing)]
    pub ribbon_hidden: Vec<String>,
    /// Catalogue commands this layout has already accounted for.
    ///
    /// A command added to the build after a file was written sat in no mode's
    /// `order` and every ribbon skipped it. [`crate::ribbon::adopt`] appends
    /// such a command to the modes it applies to and records it here, so the
    /// next load changes nothing and a command the owner removes from every
    /// mode stays removed.
    #[serde(default)]
    pub ribbon_seen: Vec<String>,
    /// Height of the tool-options strip that appears under the ribbon while a
    /// draw or measure tool is armed.
    #[serde(default = "default_strip_height")]
    pub strip_h: f32,
    /// Narrowest the tool-options strip is drawn, in points, so a short row
    /// still reads as a band under the ribbon rather than a small box.
    #[serde(default = "default_strip_min_width")]
    pub strip_min_w: f32,
    /// The width each draw tool last used, in millimetres, keyed by the tool's
    /// stable name so the next session opens with the same strip.
    #[serde(default)]
    pub tool_widths: std::collections::BTreeMap<String, f32>,
    /// The aperture each draw tool took its width from, by tool name. Absent
    /// means the tool draws at its own width.
    #[serde(default)]
    pub tool_apertures: std::collections::BTreeMap<String, u32>,
    /// The D-code the flash tool last placed, remembered across sessions.
    #[serde(default)]
    pub(crate) flash_code: Option<u32>,
    /// The shape and size the flash strip builds a new aperture with.
    #[serde(default)]
    pub(crate) flash_draft: crate::tool_strip::FlashDraft,
    /// The two widths the strip offers as presets, newest first, in millimetres.
    #[serde(default = "default_width_presets")]
    pub width_presets: [f32; 2],
    /// The polygon tool's flow: basic or contour.
    #[serde(default)]
    pub(crate) polygon_mode: crate::polygon::PolygonMode,
    /// The folder the last export went to; empty starts beside the project.
    #[serde(default)]
    pub export_folder: String,
    /// Interface scale, applied as the egui zoom factor.
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    /// Per-shortcut key overrides, keyed by the binding's stable name.
    #[serde(default)]
    pub shortcut_overrides: std::collections::BTreeMap<String, String>,
    /// Layer colours that replace the built-in set, keyed by `ColourSlot::name`.
    #[serde(default)]
    pub layer_defaults: std::collections::BTreeMap<String, etcharion_model::LayerColors>,
    /// Whether Stencil prefers the panel; honoured once a panel exists.
    #[serde(default)]
    pub(crate) stencil_target: crate::documents::StencilTarget,
    /// Interface language; empty follows the command line.
    #[serde(default)]
    pub(crate) language: String,
    /// The Preferences topic in front, as an index into `PrefTopic::ALL`.
    ///
    /// A topic may be appended but never reordered: the index is the saved
    /// identity of the page a person last read.
    #[serde(default)]
    pub(crate) preferences_topic: usize,
    /// The mode whose ribbon the Preferences editor is showing.
    ///
    /// Stored beside the other preferences so the editor reopens on the mode
    /// the user last chose rather than on the workspace's current mode.
    #[serde(default)]
    pub(crate) preferences_ribbon_mode: Mode,
    /// How far a panel may stray from 3:2 before the result warns, in percent.
    #[serde(default = "default_panel_ratio_tolerance")]
    pub(crate) panel_ratio_tolerance: f64,
    /// Layer table: show the type column.
    #[serde(default = "yes")]
    pub layer_types: bool,
    /// Layer table: show the flash and draw colours.
    #[serde(default = "yes")]
    pub layer_colours: bool,
    /// Layer table: show the board side.
    #[serde(default)]
    pub layer_side: bool,
    /// Layer table: show the object count.
    #[serde(default)]
    pub layer_objects: bool,
    /// Draw the rectangles of parts on the top side.
    #[serde(default = "yes")]
    pub show_top_parts: bool,
    /// Draw the rectangles of parts on the bottom side.
    #[serde(default = "yes")]
    pub show_bottom_parts: bool,
    /// Where the two part overlays sit in the layer stack.
    ///
    /// The overlays are views, not board layers, so their place beside the
    /// copper rows is remembered here rather than in the project file.
    #[serde(default)]
    pub(crate) parts_order: crate::stack_order::PartsOrder,
    /// The top part overlay's flash and draw colours.
    #[serde(default = "parts_colours")]
    pub top_parts_colours: etcharion_model::LayerColors,
    /// The bottom part overlay's flash and draw colours.
    #[serde(default = "parts_colours")]
    pub bottom_parts_colours: etcharion_model::LayerColors,
    /// What happened to a settings file this session could not use.
    ///
    /// Session-only: never written, and cleared when the window's notice is dismissed.
    #[serde(skip)]
    pub(crate) load_note: Option<LayoutLoadNote>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            toolbar_width: ToolbarWidth::Full,
            density: Density::Labels,
            topbar_h: 44.0,
            toolbar_h: 50.0,
            left: Side {
                width: LEFT_WIDTH,
                split: 0.72,
                collapsed: false,
            },
            right: Side {
                width: RIGHT_WIDTH,
                split: 0.60,
                collapsed: false,
            },
            status_h: CHROME_MARGIN,
            theme: default_theme(),
            mode: Mode::Cam,
            panel_spec: etcharion_ops::PanelSpec::default(),
            version: LAYOUT_VERSION,
            origin_mm: [0.0, 0.0],
            input: InputProfile::Touchpad,
            pointer_helper: false,
            zoom_anchor: ZoomAnchor::Cursor,
            show_hud: false,
            compositing: Compositing::Over,
            show_padstack: false,
            show_net_names: false,
            show_pin_numbers: false,
            show_part_centroids: true,
            show_part_references: false,
            show_labels: false,
            snap_grid: true,
            snap_object: true,
            snap_step_mm: default_snap_step(),
            layer_visibility: std::collections::BTreeMap::new(),
            vsync: true,
            panel_scene_limit: default_panel_scene_limit(),
            export_format: 0,
            panel_camera: None,
            selection_px: default_selection_px(),
            windows: std::collections::BTreeMap::new(),
            import_folders: Vec::new(),
            recent: Vec::new(),
            recent_count: default_recent_count(),
            units_mil: false,
            ribbons: std::collections::BTreeMap::new(),
            ribbon_order: Vec::new(),
            ribbon_hidden: Vec::new(),
            ribbon_seen: Vec::new(),
            strip_h: default_strip_height(),
            strip_min_w: default_strip_min_width(),
            tool_widths: std::collections::BTreeMap::new(),
            tool_apertures: std::collections::BTreeMap::new(),
            flash_code: None,
            flash_draft: crate::tool_strip::FlashDraft::default(),
            width_presets: default_width_presets(),
            polygon_mode: crate::polygon::PolygonMode::default(),
            export_folder: String::new(),
            project_folder: String::new(),
            ui_scale: default_ui_scale(),
            shortcut_overrides: std::collections::BTreeMap::new(),
            layer_defaults: std::collections::BTreeMap::new(),
            stencil_target: crate::documents::StencilTarget::default(),
            language: String::new(),
            preferences_topic: 0,
            preferences_ribbon_mode: Mode::Cam,
            panel_ratio_tolerance: default_panel_ratio_tolerance(),
            layer_types: true,
            layer_colours: true,
            layer_side: false,
            layer_objects: false,
            show_top_parts: true,
            show_bottom_parts: true,
            parts_order: crate::stack_order::PartsOrder::default(),
            top_parts_colours: parts_colours(),
            bottom_parts_colours: parts_colours(),
            load_note: None,
        }
    }
}

/// Adds a path to the recent list, newest first, without duplicates.
///
/// The list is capped at ten entries: a longer menu is a file browser, which is
/// what the open dialog is for.
/// Smallest height the layer list keeps in a short window.
const MIN_LAYER_LIST: f32 = 140.0;

/// Where the left column puts its three panels.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct LeftStack {
    /// Height available to the layer list, from the top of the stage.
    pub(crate) layers: f32,
    /// Top of the Coords panel.
    pub(crate) coords_y: f32,
    /// Top of the hint line.
    pub(crate) status_y: f32,
}

/// Places the layer list, Coords and the hint in the left column.
///
/// The hint owns the bottom of the stage and Coords sits directly on it: a
/// short layer list must not lift Coords into the middle of the column and
/// leave a strip of bare board between the two. The list keeps its content
/// height above them, capped by what is left.
pub(crate) fn left_stack(
    stage: egui::Rect,
    gap: f32,
    status_height: f32,
    coords_height: f32,
) -> LeftStack {
    let status_y = stage.max.y - status_height;
    // In a stage too short for both, the list keeps its minimum and the two
    // bottom panels overlap rather than vanish.
    let coords_y = (status_y - gap - coords_height).max(stage.min.y + MIN_LAYER_LIST + gap);
    LeftStack {
        layers: (coords_y - gap - stage.min.y).max(0.0),
        coords_y,
        status_y,
    }
}

/// Space a floating card keeps from the edge of the stage, in points.
pub(crate) const CARD_MARGIN: f32 = 24.0;

/// Places a card of `size` at the bottom centre of the stage.
///
/// A card that reports a running job is an overlay, not a dialog: it hangs over
/// the board where no column or window is drawn, so a corner of the window is
/// the one place it cannot go. The bottom is fixed first — the hint line under
/// the left column must keep its rows even when the window is short — and the
/// side is centred, sliding to the left margin when the stage is narrower than
/// the card plus its margins. A card taller than the stage therefore grows
/// upward past the toolbar instead of down over the hint.
pub(crate) fn card_rect(stage: egui::Rect, size: egui::Vec2, margin: f32) -> egui::Rect {
    let inner = egui::Rect::from_min_max(
        egui::pos2(stage.min.x + margin, stage.min.y + margin),
        egui::pos2(
            (stage.max.x - margin).max(stage.min.x + margin),
            (stage.max.y - margin).max(stage.min.y + margin),
        ),
    );
    let x = (inner.center().x - size.x * 0.5)
        .clamp(inner.min.x, (inner.max.x - size.x).max(inner.min.x));
    egui::Rect::from_min_size(egui::pos2(x, inner.max.y - size.y), size)
}

/// One line of monospace text at the HUD's ten-point size.
pub(crate) const HUD_LINE: f32 = 12.0;

/// The camera HUD's box, wide enough for its four monospace lines.
pub(crate) const HUD_SIZE: egui::Vec2 = egui::Vec2::new(330.0, 76.0 + HUD_LINE);

/// Places a HUD of `size` at the top-left corner of the stage.
///
/// The stage already excludes the top bar, the ribbon and the tool-options
/// strip, so its top edge is where the chrome stops and an overlay can start:
/// anchoring to the window instead put the camera HUD under the strip when a
/// tool was armed. The HUD keeps `margin` from the corner and is shrunk to the
/// stage when the stage is smaller than it, so the whole box stays visible
/// instead of hanging off an edge.
pub(crate) fn hud_rect(stage: egui::Rect, size: egui::Vec2, margin: f32) -> egui::Rect {
    let width = size.x.min((stage.width() - margin * 2.0).max(1.0));
    let height = size.y.min((stage.height() - margin * 2.0).max(1.0));
    let x =
        (stage.min.x + margin).clamp(stage.min.x, (stage.max.x - margin - width).max(stage.min.x));
    let y = (stage.min.y + margin).clamp(
        stage.min.y,
        (stage.max.y - margin - height).max(stage.min.y),
    );
    egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(width, height))
}

/// The left edge and width of a strip `cap` wide, centred on the screen.
///
/// The strip is a fixed-size band, not a box around its row: a row that would
/// be wider than the ribbon must not push the band right, so the width is the
/// cap itself. A screen too narrow for the cap plus a margin on both sides
/// keeps the margin and gives the strip what is left.
pub(crate) fn strip_span(screen: egui::Rect, cap: f32, margin: f32) -> (f32, f32) {
    let width = cap.clamp(1.0, (screen.width() - margin * 2.0).max(1.0));
    (screen.center().x - width * 0.5, width)
}

/// Smallest measurement change that moves the strip, in points.
///
/// A row can measure a fraction of a point differently between frames when its
/// text is laid out again; below this delta the previous width stands so the
/// band cannot flicker. It is not a transition: a larger change applies whole.
pub(crate) const STRIP_HYSTERESIS: f32 = 2.0;

/// The width the strip's area takes next frame.
///
/// `previous` is the tool and the width drawn last frame, `measured` is the
/// row's own width this frame with the frame's padding included, and `floor`
/// is the smallest area the shell allows. The first frame of a tool - no
/// previous pair, or a pair belonging to another tool - starts at `floor`,
/// which the shell builds from the character estimate. Afterwards the
/// measurement rules in both directions as soon as it moves by more than
/// `STRIP_HYSTERESIS`; a smaller difference keeps the previous width. The
/// result stays between one point and the screen less both margins.
pub(crate) fn next_strip_width(
    previous: Option<(crate::tool_strip::StripTool, f32)>,
    tool: crate::tool_strip::StripTool,
    measured: f32,
    floor: f32,
    screen_w: f32,
    margin: f32,
) -> f32 {
    let cap = (screen_w - margin * 2.0).max(1.0);
    let width = match previous {
        Some((prev_tool, prev_w)) if prev_tool == tool && prev_w > 0.0 => {
            let target = measured.max(floor);
            if (target - prev_w).abs() > STRIP_HYSTERESIS {
                target
            } else {
                prev_w
            }
        }
        _ => floor,
    };
    width.clamp(1.0, cap)
}

pub(crate) fn remember(recent: &mut Vec<String>, path: &str, limit: usize) {
    recent.retain(|entry| entry != path);
    recent.insert(0, path.to_owned());
    recent.truncate(limit.clamp(3, 20));
}

impl Layout {
    /// Reads the layout at `path`, or the defaults when it is absent or
    /// refused.
    pub(crate) fn load_from(path: Option<&std::path::Path>, privacy: &Privacy) -> Self {
        let Some(path) = path else {
            return Self::default();
        };
        if !path.exists() {
            return Self::default();
        }
        let parsed = etcharion_model::json::read_text(path)
            .ok()
            .and_then(|text| Self::from_json(&text).ok());
        let Some(mut layout) = parsed else {
            let mut layout = Self::default();
            let (note, moved) =
                crate::layout_io::set_aside(path, "broken", LayoutLoadReason::Broken);
            layout.load_note = Some(note);
            if moved {
                let _ = layout.save_to(path);
            }
            return layout;
        };
        if layout.version < LAYOUT_VERSION {
            let version = layout.version;
            let (note, moved) =
                crate::layout_io::set_aside(path, "old", LayoutLoadReason::OldVersion(version));
            let defaults = Self {
                load_note: Some(note),
                ..Self::default()
            };
            if moved {
                let _ = defaults.save_to(path);
            }
            return defaults;
        }
        // A private entry left by an earlier run is dropped before anything
        // reads the list and before a migration can write the file again.
        layout = privacy.scrub_layout(&layout);
        // A ribbon saved before the modes got their own arrangement held one
        // list for all four. Copy it into each mode once; the old fields are
        // not written back.
        let migrated = crate::ribbon::migrate(&mut layout);
        // A command the build gained after this file was written is in the
        // catalogue but in no mode's stored order, so no ribbon would draw it.
        // Append it to the modes it applies to and record that in the file.
        let adopted = crate::ribbon::adopt(&mut layout);
        // A stack written by an older build can be wider than the splitter
        // allows; left alone it would push the inspector off the canvas and
        // leave the checklist wider than its column. Fix the file once.
        let left = layout.left.width.clamp(SIDE_MIN, SIDE_MAX);
        let right = layout.right.width.clamp(SIDE_MIN, SIDE_MAX);
        let recent = layout.recent_count.clamp(3, 20);
        let scale = layout.ui_scale.clamp(0.8, 1.4);
        let ratio = layout.panel_ratio_tolerance.clamp(0.0, 100.0);
        let topic = layout
            .preferences_topic
            .min(crate::preferences::PrefTopic::ALL.len() - 1);
        if left != layout.left.width
            || right != layout.right.width
            || recent != layout.recent_count
            || scale != layout.ui_scale
            || ratio != layout.panel_ratio_tolerance
            || topic != layout.preferences_topic
            || migrated
            || adopted
        {
            layout.left.width = left;
            layout.right.width = right;
            layout.recent_count = recent;
            layout.ui_scale = scale;
            layout.panel_ratio_tolerance = ratio;
            layout.preferences_topic = topic;
            let _ = layout.save_to(path);
        }
        layout
    }

    /// Parses the layout from the saved document.
    ///
    /// The document is checked by the shared JSON reader and then by
    /// [`Self::validate`]; a bad value is refused instead of being clamped.
    fn from_json(text: &str) -> Result<Self, String> {
        let layout: Self =
            etcharion_model::json::from_str(text).map_err(|error| error.to_string())?;
        layout.validate()?;
        Ok(layout)
    }

    /// Checks the settings a constructor cannot: the stored origin is a
    /// coordinate, so it must fit the nanometre range.
    ///
    /// Widths, scales and counts keep their documented clamps; this guard is
    /// only for values that would otherwise become a saturated `Nm`.
    fn validate(&self) -> Result<(), String> {
        for (index, value) in self.origin_mm.iter().enumerate() {
            if etcharion_model::Nm::from_mm_checked(f64::from(*value)).is_some() {
                continue;
            }
            let key = if index == 0 {
                "origin_mm[0]"
            } else {
                "origin_mm[1]"
            };
            return Err(format!(
                "layout `{key}` is {value} mm, outside the nanometre range"
            ));
        }
        Ok(())
    }

    /// Writes the layout and reports a failure to the caller.
    ///
    /// No configuration folder is not an error. A refusal leaves the previous
    /// file in place; the automatic save and the explicit Apply both report it.
    ///
    /// # Errors
    ///
    /// Returns the path and the reason when the file could not be written.
    pub fn save(&self) -> Result<(), String> {
        config_path().map_or(Ok(()), |path| self.save_to(&path))
    }

    /// The layout as it is written, with the private folders removed.
    pub(crate) fn to_json(&self, privacy: &Privacy) -> Option<String> {
        serde_json::to_string_pretty(&privacy.scrub_layout(self)).ok()
    }

    /// The rectangle left for the canvas by the chrome, in points.
    ///
    /// No tool is armed on a fresh frame, so the tool-options strip owns no
    /// band here.
    #[must_use]
    pub fn visible_rect(&self, screen: egui::Rect) -> egui::Rect {
        self.visible_rect_with(screen, true, false)
    }

    /// Height the tool-options strip adds under the ribbon, or nothing.
    ///
    /// The stage and [`Self::visible_rect_with`] read this one rule, so the
    /// board is fitted to the same rectangle the chrome leaves. A strip that
    /// only appeared in the drawing would make the canvas resize the moment a
    /// tool was armed.
    #[must_use]
    pub fn strip_band(&self, strip: bool) -> f32 {
        if strip {
            self.strip_h + CHROME_GAP
        } else {
            0.0
        }
    }

    /// The stage, with or without the tool ribbon and its options strip.
    ///
    /// The argument exists for a caller that wants the board's own rectangle
    /// without a band; every mode now draws the shared ribbon, so the default
    /// path passes `true`.
    pub fn visible_rect_with(&self, screen: egui::Rect, toolbar: bool, strip: bool) -> egui::Rect {
        let left = CHROME_MARGIN
            + if self.left.collapsed {
                0.0
            } else {
                self.left.effective_width() + CHROME_GAP
            };
        let right = CHROME_MARGIN
            + if self.right.collapsed {
                0.0
            } else {
                self.right.effective_width() + CHROME_GAP
            };
        let top = CHROME_MARGIN
            + self.topbar_h
            + CHROME_GAP
            + if toolbar {
                self.toolbar_h + CHROME_GAP
            } else {
                0.0
            }
            + self.strip_band(toolbar && strip);
        let bottom = CHROME_MARGIN;

        egui::Rect::from_min_max(
            egui::pos2(screen.min.x + left, screen.min.y + top),
            egui::pos2(
                (screen.max.x - right).max(screen.min.x + left + 1.0),
                (screen.max.y - bottom).max(screen.min.y + top + 1.0),
            ),
        )
    }
}

pub(crate) fn default_theme() -> String {
    "dark".to_owned()
}

/// The folder this program keeps its settings in.
///
/// On Unix, `XDG_CONFIG_HOME` is used only when it is absolute: the specification
/// says a relative value must be ignored, and a value of `""` would otherwise put
/// the icons folder of a program launched from a menu in `/`. On Windows the
/// roaming application-data folder is the place for settings, so `%APPDATA%` is
/// used and XDG variables are ignored.
#[cfg(not(windows))]
fn config_base() -> Option<PathBuf> {
    base_of(
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
        home_folder(),
    )
}

/// The folder this program keeps its settings in: `%APPDATA%` on Windows.
#[cfg(windows)]
fn config_base() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
}

/// The user's home folder, as the platform names it.
pub(crate) fn home_folder() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// The rule itself, apart from the environment: a relative or empty
/// `XDG_CONFIG_HOME` is ignored, as the specification says.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn base_of(xdg: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    match xdg {
        Some(dir) if dir.is_absolute() => Some(dir),
        _ => home.map(|home| home.join(".config")),
    }
}

/// The archive a user's icon pack is read from, beside the layout.
pub(crate) fn icons_zip() -> Option<PathBuf> {
    Some(config_base()?.join("etcharion").join("icons.zip"))
}

pub(crate) fn config_path() -> Option<PathBuf> {
    Some(config_base()?.join("etcharion").join("layout.json"))
}

/// Serde default for a switch that is on for a fresh and an old layout.
fn default_selection_px() -> f32 {
    1.5
}

fn default_recent_count() -> usize {
    5
}

/// Serde default for the grid step: one millimetre, the fresh value.
fn default_snap_step() -> f32 {
    1.0
}

fn default_panel_scene_limit() -> usize {
    500_000
}

fn default_ui_scale() -> f32 {
    1.0
}

/// The colours a part overlay starts with: the neutral mechanical set.
fn parts_colours() -> etcharion_model::LayerColors {
    etcharion_model::LayerColors::PARTS
}

fn default_panel_ratio_tolerance() -> f64 {
    15.0
}

/// Height of the tool-options strip: one row of fields inside the panel frame.
fn default_strip_height() -> f32 {
    36.0
}

/// Narrowest the tool-options strip is drawn: the measure tool's short row.
fn default_strip_min_width() -> f32 {
    360.0
}

/// The widths a fresh strip offers: the two the draw tools start with.
fn default_width_presets() -> [f32; 2] {
    [0.2, 0.25]
}

fn yes() -> bool {
    true
}

#[cfg(test)]
mod base_tests {
    use super::base_of;
    use std::path::PathBuf;

    #[test]
    fn a_relative_or_empty_xdg_home_falls_back_to_home() {
        let home = Some(PathBuf::from("/home/user"));
        for xdg in [None, Some(PathBuf::from("")), Some(PathBuf::from("config"))] {
            assert_eq!(
                base_of(xdg, home.clone()),
                Some(PathBuf::from("/home/user/.config"))
            );
        }
        assert_eq!(
            base_of(Some(PathBuf::from("/xdg")), home),
            Some(PathBuf::from("/xdg"))
        );
    }
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "layout_load_tests.rs"]
mod load_tests;
