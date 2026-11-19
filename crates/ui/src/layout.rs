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

/// Distance from the window edge to the chrome.
pub(crate) const CHROME_MARGIN: f32 = 12.0;
/// Space between the top bar, the toolbar and the stage panels.
pub(crate) const CHROME_GAP: f32 = 12.0;
/// Narrowest a side stack may be dragged to, in points.
pub(crate) const SIDE_MIN: f32 = 240.0;
/// Widest a side stack may be dragged to, in points.
pub(crate) const SIDE_MAX: f32 = 560.0;
/// Layout file revision; older files are replaced, not migrated.
const LAYOUT_VERSION: u32 = 1;

/// Which workspace the application is in.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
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
/// The difference is real: a mouse wheel is a zoom, a two-finger touchpad
/// scroll is a pan. Nothing in the event stream separates them reliably, so the
/// user says which device they use and it is remembered.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputProfile {
    /// Wheel zooms, drag pans.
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
    /// The CAM ribbon's order; empty keeps the default one.
    #[serde(default)]
    pub ribbon_order: Vec<String>,
    /// Ribbon entries the user switched off.
    #[serde(default)]
    pub ribbon_hidden: Vec<String>,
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
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            toolbar_width: ToolbarWidth::Full,
            density: Density::Labels,
            topbar_h: 44.0,
            toolbar_h: 50.0,
            left: Side {
                width: 300.0,
                split: 0.72,
                collapsed: false,
            },
            right: Side {
                width: 336.0,
                split: 0.60,
                collapsed: false,
            },
            status_h: CHROME_MARGIN,
            theme: default_theme(),
            mode: Mode::Cam,
            panel_spec: etcharion_ops::PanelSpec::default(),
            version: LAYOUT_VERSION,
            origin_mm: [0.0, 0.0],
            input: InputProfile::Mouse,
            zoom_anchor: ZoomAnchor::Cursor,
            show_hud: true,
            compositing: Compositing::Over,
            show_padstack: false,
            show_net_names: false,
            show_pin_numbers: false,
            show_part_centroids: true,
            show_part_references: false,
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
            ribbon_order: Vec::new(),
            ribbon_hidden: Vec::new(),
            export_folder: String::new(),
            project_folder: String::new(),
            ui_scale: default_ui_scale(),
            shortcut_overrides: std::collections::BTreeMap::new(),
            layer_defaults: std::collections::BTreeMap::new(),
            stencil_target: crate::documents::StencilTarget::default(),
            language: String::new(),
            panel_ratio_tolerance: default_panel_ratio_tolerance(),
            layer_types: true,
            layer_colours: true,
            layer_side: false,
            layer_objects: false,
            show_top_parts: true,
            show_bottom_parts: true,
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

pub(crate) fn remember(recent: &mut Vec<String>, path: &str, limit: usize) {
    recent.retain(|entry| entry != path);
    recent.insert(0, path.to_owned());
    recent.truncate(limit.clamp(3, 20));
}

impl Layout {
    /// Loads the saved layout with `origin` recorded as the newest path.
    ///
    /// The board the command line opened belongs in the same list as the ones
    /// opened from the interface: it is a file the user was just looking at.
    pub(crate) fn load_for(origin: Option<&std::path::Path>) -> Self {
        let mut layout = Self::load();
        if let Some(path) = origin {
            remember(
                &mut layout.recent,
                &path.display().to_string(),
                layout.recent_count,
            );
        }
        layout
    }

    /// Reads the layout, falling back to defaults for a missing or broken file.
    #[must_use]
    pub fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };
        let mut layout = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Self>(&text).ok())
            .unwrap_or_default();
        if layout.version < LAYOUT_VERSION {
            layout = Self::default();
            layout.save();
        }
        // A stack written by an older build can be wider than the splitter
        // allows; left alone it would push the inspector off the canvas and
        // leave the checklist wider than its column. Fix the file once.
        let left = layout.left.width.clamp(SIDE_MIN, SIDE_MAX);
        let right = layout.right.width.clamp(SIDE_MIN, SIDE_MAX);
        let recent = layout.recent_count.clamp(3, 20);
        let scale = layout.ui_scale.clamp(0.8, 1.4);
        let ratio = layout.panel_ratio_tolerance.clamp(0.0, 100.0);
        if left != layout.left.width
            || right != layout.right.width
            || recent != layout.recent_count
            || scale != layout.ui_scale
            || ratio != layout.panel_ratio_tolerance
        {
            layout.left.width = left;
            layout.right.width = right;
            layout.recent_count = recent;
            layout.ui_scale = scale;
            layout.panel_ratio_tolerance = ratio;
            layout.save();
        }
        layout
    }

    /// Writes the layout, ignoring failures.
    ///
    /// A layout that cannot be saved is not worth interrupting the user for; the
    /// defaults are always usable.
    pub fn save(&self) {
        let Some(path) = config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    /// The rectangle left for the canvas by the chrome, in points.
    #[must_use]
    pub fn visible_rect(&self, screen: egui::Rect) -> egui::Rect {
        self.visible_rect_with(screen, true)
    }

    /// The stage, with or without the tool ribbon under the top bar.
    ///
    /// A mode whose work lives in its own panel - the panel assembly - owns no
    /// ribbon, and an empty band above the board would only push it down.
    pub fn visible_rect_with(&self, screen: egui::Rect, toolbar: bool) -> egui::Rect {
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
            };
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
/// `XDG_CONFIG_HOME` is used only when it is absolute: the specification says a
/// relative value must be ignored, and a value of `""` would otherwise put the
/// icons folder of a program launched from a menu in `/`.
fn config_base() -> Option<PathBuf> {
    base_of(
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
    )
}

/// The rule itself, apart from the environment: a relative or empty
/// `XDG_CONFIG_HOME` is ignored, as the specification says.
pub(crate) fn base_of(xdg: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    match xdg {
        Some(dir) if dir.is_absolute() => Some(dir),
        _ => home.map(|home| home.join(".config")),
    }
}

/// The folder a user's icons are read from, beside the layout.
pub(crate) fn icons_dir() -> Option<PathBuf> {
    Some(config_base()?.join("etcharion").join("icons"))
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

fn default_panel_scene_limit() -> usize {
    500_000
}

fn default_ui_scale() -> f32 {
    1.0
}

fn default_panel_ratio_tolerance() -> f64 {
    15.0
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
mod tests {
    use super::*;

    #[test]
    fn the_visible_rect_excludes_the_chrome() {
        let layout = Layout::default();
        let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
        let visible = layout.visible_rect(screen);
        assert_eq!(visible.min.x, 324.0);
        assert_eq!(
            visible.min.y,
            CHROME_MARGIN + layout.topbar_h + CHROME_GAP + layout.toolbar_h + CHROME_GAP
        );
        assert_eq!(visible.max.x, 1600.0 - 360.0);
        assert_eq!(visible.max.y, 900.0 - 12.0);
    }

    #[test]
    fn a_mode_without_a_ribbon_gets_its_band_back() {
        let layout = Layout::default();
        let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
        let without = layout.visible_rect_with(screen, false);
        assert_eq!(without.min.y, CHROME_MARGIN + layout.topbar_h + CHROME_GAP);
        assert_eq!(
            layout.visible_rect(screen).min.y - without.min.y,
            layout.toolbar_h + CHROME_GAP
        );
    }

    #[test]
    fn a_card_hangs_at_the_bottom_centre_of_the_stage() {
        let stage = egui::Rect::from_min_max(egui::pos2(324.0, 100.0), egui::pos2(1240.0, 888.0));
        let card = card_rect(stage, egui::vec2(260.0, 90.0), CARD_MARGIN);
        assert_eq!(card.center().x, stage.center().x);
        assert_eq!(card.max.y, stage.max.y - CARD_MARGIN);
        assert!(card.min.y >= stage.min.y + CARD_MARGIN);
        assert!(card.min.x >= stage.min.x && card.max.x <= stage.max.x);
    }

    #[test]
    fn a_narrow_stage_keeps_the_card_inside() {
        let stage = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(200.0, 400.0));
        let card = card_rect(stage, egui::vec2(160.0, 60.0), CARD_MARGIN);
        assert_eq!(card.min.x, stage.min.x + CARD_MARGIN);
        assert!(card.max.x <= stage.max.x);
    }

    #[test]
    fn a_card_taller_than_the_stage_stops_above_the_hint_line() {
        let stage = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(800.0, 300.0));
        let card = card_rect(stage, egui::vec2(260.0, 420.0), CARD_MARGIN);
        assert_eq!(card.max.y, stage.max.y - CARD_MARGIN);
        assert!(card.min.y < stage.min.y);
    }

    #[test]
    fn a_collapsed_side_gives_its_space_back() {
        let mut layout = Layout::default();
        layout.left.collapsed = true;
        let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
        assert_eq!(layout.visible_rect(screen).min.x, 12.0);
    }

    #[test]
    fn a_side_width_is_clamped_to_the_splitter_range() {
        let mut side = Side {
            width: 900.0,
            ..Side::default()
        };
        assert_eq!(side.effective_width(), SIDE_MAX);
        side.width = 10.0;
        assert_eq!(side.effective_width(), SIDE_MIN);
        side.collapsed = true;
        assert_eq!(side.effective_width(), 0.0);
    }

    #[test]
    fn an_oversized_side_leaves_the_stage_on_screen() {
        let mut layout = Layout::default();
        layout.right.width = 900.0;
        let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
        assert_eq!(
            layout.visible_rect(screen).max.x,
            1600.0 - (CHROME_MARGIN + SIDE_MAX + CHROME_GAP)
        );
    }

    #[test]
    fn a_layout_without_a_profile_is_a_mouse_layout() {
        // Layouts saved before the input profiles existed must keep working.
        let layout = Layout::default();
        let mut json = serde_json::to_value(&layout).unwrap();
        json.as_object_mut().unwrap().remove("input");
        let back: Layout = serde_json::from_value(json).unwrap();
        assert_eq!(back.input, InputProfile::Mouse);
    }

    #[test]
    fn a_layout_without_a_selection_width_uses_one_and_a_half_pixels() {
        let layout = Layout::default();
        let mut json = serde_json::to_value(&layout).unwrap();
        json.as_object_mut().unwrap().remove("selection_px");
        let back: Layout = serde_json::from_value(json).unwrap();
        assert!((back.selection_px - 1.5).abs() < f32::EPSILON);
    }

    #[test]
    fn the_units_a_user_chose_survive_a_restart() {
        let layout = Layout {
            units_mil: true,
            ..Layout::default()
        };
        let json = serde_json::to_string(&layout).unwrap();
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert!(back.units_mil);

        // A layout written before the field existed reads in millimetres.
        let mut json = serde_json::to_value(Layout::default()).unwrap();
        json.as_object_mut().unwrap().remove("units_mil");
        let old: Layout = serde_json::from_value(json).unwrap();
        assert!(!old.units_mil);
    }

    #[test]
    fn the_export_folder_a_user_used_survives_a_restart() {
        let layout = Layout {
            export_folder: "/tmp/gerbers".to_owned(),
            ..Layout::default()
        };
        let json = serde_json::to_string(&layout).unwrap();
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert_eq!(back.export_folder, "/tmp/gerbers");

        let mut json = serde_json::to_value(Layout::default()).unwrap();
        json.as_object_mut().unwrap().remove("export_folder");
        let old: Layout = serde_json::from_value(json).unwrap();
        assert!(old.export_folder.is_empty());
    }

    #[test]
    fn a_layout_without_vsync_keeps_vsync_on() {
        let layout = Layout::default();
        let mut json = serde_json::to_value(&layout).unwrap();
        json.as_object_mut().unwrap().remove("vsync");
        let back: Layout = serde_json::from_value(json).unwrap();
        assert!(back.vsync);
    }

    #[test]
    fn part_references_start_hidden_and_survive_a_restart() {
        assert!(!Layout::default().show_part_references);

        let layout = Layout {
            show_part_references: true,
            ..Layout::default()
        };
        let json = serde_json::to_string(&layout).unwrap();
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert!(back.show_part_references);

        // A layout written before the switch existed keeps labels off.
        let mut json = serde_json::to_value(Layout::default()).unwrap();
        json.as_object_mut().unwrap().remove("show_part_references");
        let old: Layout = serde_json::from_value(json).unwrap();
        assert!(!old.show_part_references);
    }

    #[test]
    fn recent_paths_are_unique_newest_first_and_capped() {
        let mut recent = Vec::new();
        remember(&mut recent, "/a", 5);
        remember(&mut recent, "/b", 5);
        remember(&mut recent, "/a", 5);
        assert_eq!(recent, vec!["/a".to_owned(), "/b".to_owned()]);
        for index in 0..20 {
            remember(&mut recent, &format!("/{index}"), 5);
        }
        assert_eq!(recent.len(), 5);
        assert_eq!(recent[0], "/19");
    }

    #[test]
    fn the_recent_limit_is_clamped_to_the_menu_range() {
        let mut recent = Vec::new();
        for index in 0..10 {
            remember(&mut recent, &format!("/{index}"), 1);
        }
        assert_eq!(recent.len(), 3);
        for index in 0..30 {
            remember(&mut recent, &format!("/{index}"), 99);
        }
        assert_eq!(recent.len(), 20);
    }

    #[test]
    fn a_layout_without_a_ratio_tolerance_uses_fifteen_percent() {
        let layout = Layout::default();
        let mut json = serde_json::to_value(&layout).unwrap();
        json.as_object_mut()
            .unwrap()
            .remove("panel_ratio_tolerance");
        let back: Layout = serde_json::from_value(json).unwrap();
        assert!((back.panel_ratio_tolerance - 15.0).abs() < f64::EPSILON);
    }

    #[test]
    fn the_stencil_target_survives_a_restart() {
        let mut layout = Layout::default();
        assert_eq!(
            layout.stencil_target,
            crate::documents::StencilTarget::Source
        );
        layout.stencil_target = crate::documents::StencilTarget::Panel;
        let json = serde_json::to_string(&layout).unwrap();
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert_eq!(back.stencil_target, crate::documents::StencilTarget::Panel);
    }

    #[test]
    fn the_language_survives_a_restart() {
        let mut layout = Layout::default();
        assert!(layout.language.is_empty(), "the command line seeds it");
        layout.language = "ru".to_owned();
        let json = serde_json::to_string(&layout).unwrap();
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert_eq!(back.language, "ru");
    }

    #[test]
    fn layer_defaults_survive_a_round_trip() {
        let mut layout = Layout::default();
        let colours = etcharion_model::LayerColors {
            flash: [1, 2, 3, 255],
            draw: [4, 5, 6, 128],
        };
        layout
            .layer_defaults
            .insert("top_copper".to_owned(), colours);
        let json = serde_json::to_string(&layout).unwrap();
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert_eq!(
            back.layer_defaults.get("top_copper").copied(),
            Some(colours)
        );
    }

    #[test]
    fn a_layout_without_a_ui_scale_uses_the_native_size() {
        let layout = Layout::default();
        let mut json = serde_json::to_value(&layout).unwrap();
        json.as_object_mut().unwrap().remove("ui_scale");
        let back: Layout = serde_json::from_value(json).unwrap();
        assert!((back.ui_scale - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn coords_sits_on_the_hint_however_short_the_layer_list_is() {
        let stage = egui::Rect::from_min_max(egui::pos2(12.0, 130.0), egui::pos2(312.0, 900.0));
        let stack = left_stack(stage, CHROME_GAP, 88.0, 168.0);
        assert_eq!(stack.status_y, 900.0 - 88.0);
        assert_eq!(
            stack.coords_y,
            900.0 - 88.0 - CHROME_GAP - 168.0,
            "Coords is anchored to the hint, not to the layer list"
        );
        assert_eq!(
            stack.layers,
            stack.coords_y - CHROME_GAP - stage.min.y,
            "the list may use everything above Coords"
        );
    }

    #[test]
    fn a_short_stage_keeps_a_minimum_layer_list() {
        let stage = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(300.0, 260.0));
        let stack = left_stack(stage, CHROME_GAP, 88.0, 168.0);
        assert!(stack.layers >= MIN_LAYER_LIST);
        assert_eq!(stack.coords_y, MIN_LAYER_LIST + CHROME_GAP);
    }

    #[test]
    fn the_layout_round_trips_through_json() {
        let layout = Layout {
            toolbar_width: ToolbarWidth::Centered,
            density: Density::Icons,
            input: InputProfile::Touchpad,
            ..Layout::default()
        };
        let text = serde_json::to_string(&layout).unwrap();
        let back: Layout = serde_json::from_str(&text).unwrap();
        assert_eq!(back, layout);
    }

    #[test]
    fn window_places_survive_a_restart() {
        let mut layout = Layout::default();
        assert!(layout.windows.is_empty(), "nothing has been moved yet");
        layout
            .windows
            .insert("reports".to_owned(), [12.0, 40.0, 720.0, 520.0]);
        let json = serde_json::to_string(&layout).unwrap();
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert_eq!(
            back.windows.get("reports").copied(),
            Some([12.0, 40.0, 720.0, 520.0])
        );
        // A layout written before windows had places still loads.
        let mut value = serde_json::to_value(Layout::default()).unwrap();
        value.as_object_mut().unwrap().remove("windows");
        let back: Layout = serde_json::from_value(value).unwrap();
        assert!(back.windows.is_empty());
    }

    #[test]
    fn a_layout_without_a_panel_cache_gets_the_default() {
        let mut value = serde_json::to_value(Layout::default()).unwrap();
        value.as_object_mut().unwrap().remove("panel_scene_limit");
        let back: Layout = serde_json::from_value(value).unwrap();
        assert_eq!(back.panel_scene_limit, 500_000);
    }
}
