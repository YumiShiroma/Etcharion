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
//!
//! The module keeps [`Layout`] itself; the enums, the side stack, the factory
//! defaults and the geometry helpers live in submodules and are re-exported
//! here, so `crate::layout::X` names every item that used to live in this file.

use std::path::PathBuf;

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::layout_io::{LayoutLoadNote, LayoutLoadReason};
use crate::privacy::Privacy;

mod defaults;
mod geometry;
mod modes;
mod side;

pub(crate) use geometry::{
    CARD_MARGIN, HUD_SIZE, ICON_SCALES, NORMAL_ICON_SCALE, RIBBON_LABEL_PAD, RibbonMetrics,
    card_rect, hud_rect, left_panel_height, left_stack, next_strip_width, panelize_split,
    ribbon_metrics, status_band_height, strip_span,
};
#[cfg(test)]
pub(crate) use geometry::{HUD_LINE, MIN_LAYER_LIST};
#[cfg(test)]
pub(crate) use geometry::{PANEL_FOLDED_HEIGHT, PANEL_STEP_EXTRA};
pub(crate) use modes::{Compositing, ZoomAnchor, hidden_panel_key};
pub use modes::{Density, InputProfile, Mode, ToolbarWidth};
pub(crate) use side::Side;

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
    #[serde(default)]
    pub toolbar_width: ToolbarWidth,
    /// Toolbar density.
    #[serde(default)]
    pub density: Density,
    /// Multiplier of the ribbon icon and its cell: 0.8, 1.0 or 1.25.
    ///
    /// The step is stored as its number so a hand-written value still opens;
    /// the geometry clamps it to the range the three menu entries offer. The
    /// label's font size does not scale with it.
    #[serde(default = "default_icon_scale")]
    pub icon_scale: f32,
    /// Height of the top bar.
    #[serde(default = "default_topbar_h")]
    pub topbar_h: f32,
    /// Height of the toolbar: the base band an icon-only row fills.
    ///
    /// The chosen density decides the band that is actually drawn; see
    /// [`Self::toolbar_band_h`]. Kept in the file because a smaller or larger
    /// base is a user's stored preference, not a build constant.
    #[serde(default = "default_toolbar_h")]
    pub toolbar_h: f32,
    /// Left stack.
    #[serde(default)]
    pub left: Side,
    /// Right stack.
    #[serde(default)]
    pub right: Side,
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
    /// Grid origin saved by a layout older than the board's own origins, in
    /// millimetres. Read once, never written: the origin lives in the board and
    /// is saved with the project, so rewriting this field kept resurrecting a
    /// datum the operator had already reset.
    #[serde(default, skip_serializing)]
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
    #[serde(default = "default_show_hud")]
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
    /// Custom rotation angle from the Rotate menu, in degrees.
    #[serde(default = "default_rotate_angle")]
    pub rotate_angle_deg: f32,
    /// Whether the Rotate menu's custom angle turns clockwise.
    #[serde(default = "yes")]
    pub rotate_clockwise: bool,
    /// Layers locked against editing, by layer name.
    ///
    /// Old layouts lack the key and open every layer unlocked.
    #[serde(default)]
    pub layer_locks: std::collections::BTreeMap<String, bool>,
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
    /// Where the stackup section line was left, in the board's own Y
    /// millimetres.
    ///
    /// One cut serves every board: it is clamped to the board that opens, so a
    /// stored line outside a smaller board lands on its nearest edge.
    #[serde(default)]
    pub(crate) section_y: Option<f32>,
    /// Folders the import browser showed recently, newest first.
    #[serde(default)]
    pub import_folders: Vec<String>,
    /// The GPU preference the next launch asks for.
    #[serde(default = "default_gpu")]
    pub gpu: String,
    /// Recently opened paths, newest first.
    #[serde(default)]
    pub recent: Vec<String>,
    /// How many recent paths the File menu keeps.
    #[serde(default = "default_recent_count")]
    pub recent_count: usize,
    /// Minutes between automatic recovery copies; zero disables them.
    #[serde(default = "default_autosave_minutes")]
    pub autosave_minutes: u32,
    /// How many automatic recovery copies to keep.
    #[serde(default = "default_autosave_keep")]
    pub autosave_keep: u32,
    /// Whether the optional helper may check GitHub for a newer release at
    /// startup. Off by default: no update request is made until it is on.
    #[serde(default)]
    pub check_updates: bool,
    /// The newer version whose badge the user already opened, so it stays quiet.
    #[serde(default)]
    pub seen_update: String,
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
    /// Whether the one-time fiducial merge has run on this file.
    ///
    /// A Stencil ribbon stored before the two fiducial tools were merged keeps
    /// both entries, because adoption had appended each of them. The merge
    /// moves the layer tool into the hidden list and records that it ran, so a
    /// user who puts it back keeps it on later loads.
    #[serde(default)]
    pub(crate) ribbon_fiducial_merged: bool,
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
    /// `order` and every ribbon skipped it. `ribbon::adopt` appends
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
    /// What each export format writes, as the dialog and the CLI left it.
    ///
    /// The defaults are the bytes the writers produced before the options
    /// existed, so a package written without touching the dialog stays where
    /// the golden tests pin it; a layout from before this key opens on them.
    #[serde(default)]
    pub export_options: crate::ExportOptions,
    /// Interface scale, applied as the egui zoom factor.
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    /// How many pixels the canvas target has per screen pixel.
    ///
    /// The offscreen target is the canvas multiplied by this, so 1.0 is
    /// native; 1.5 and 2.0 trade fill rate for a sharper board at the same
    /// camera. Picking stays on the screen rectangle.
    #[serde(default = "default_render_scale")]
    pub render_scale: f32,
    /// Samples per pixel of the canvas target: 1, 2 or 4.
    ///
    /// The adapter may offer less; the target falls back down the ladder
    /// instead of failing to start. Four is the default the owner approved.
    #[serde(default = "default_msaa_samples")]
    pub msaa_samples: u32,
    /// Per-shortcut key overrides, keyed by the binding's stable name.
    #[serde(default)]
    pub shortcut_overrides: std::collections::BTreeMap<String, String>,
    /// The selected layer colour theme, by [`etcharion_model::LayerTheme::id`].
    #[serde(default = "default_layer_theme")]
    pub layer_theme: String,
    /// Layer colours that replace the selected theme's set, keyed by
    /// `ColourSlot::name`.
    #[serde(default)]
    pub layer_defaults: std::collections::BTreeMap<String, etcharion_model::LayerColors>,
    /// Whether Stencil prefers the panel; honoured once a panel exists.
    #[serde(default)]
    pub(crate) stencil_target: crate::documents::StencilTarget,
    /// Paste expansion in millimetres.
    ///
    /// This is the shop setting, not the board's: it is shared by the paste
    /// build and the DFM area-ratio rule, so it lives beside the other settings
    /// rather than in the session-only editor draft.
    #[serde(default)]
    pub(crate) stencil_expansion_mm: f32,
    /// Stencil foil thickness in millimetres.
    #[serde(default = "default_stencil_thickness")]
    pub(crate) stencil_thickness_mm: f32,
    /// The DFM profile the checklist runs, by identifier.
    #[serde(default)]
    pub(crate) dfm_profile: String,
    /// The stencil frame chosen from the library, by its identifier.
    ///
    /// The frame's file is read in place, so the layout remembers the library
    /// entry and never the file's contents or its header.
    #[serde(default)]
    pub(crate) stencil_frame: Option<String>,
    /// Whether the stencil frame is drawn and written to the export.
    ///
    /// The frame is tooling, so its row behaves like a layer: the dot takes it
    /// off the canvas and out of the stencil export at once.
    #[serde(default = "yes")]
    pub(crate) show_stencil_frame: bool,
    /// The frame row's flash and draw colours.
    #[serde(default = "frame_colours")]
    pub(crate) stencil_frame_colours: etcharion_model::LayerColors,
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
    /// Layer table: show the flash and draw colours.
    #[serde(default = "yes")]
    pub layer_colours: bool,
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

/// Adds a path to the recent list, newest first, without duplicates.
///
/// The list is capped at ten entries: a longer menu is a file browser, which is
/// what the open dialog is for.
pub(crate) fn remember(recent: &mut Vec<String>, path: &str, limit: usize) {
    recent.retain(|entry| entry != path);
    recent.insert(0, path.to_owned());
    recent.truncate(limit.clamp(3, 20));
}

impl Layout {
    /// The selected layer colour theme; an unknown stored id falls back to the
    /// original built-in set.
    pub(crate) fn layer_theme(&self) -> etcharion_model::LayerTheme {
        etcharion_model::LayerTheme::from_id(&self.layer_theme).unwrap_or_default()
    }

    /// The effective colours of a slot: a custom override or the selected theme.
    pub(crate) fn slot_colours(
        &self,
        slot: etcharion_model::ColourSlot,
    ) -> etcharion_model::LayerColors {
        self.layer_defaults
            .get(slot.name())
            .copied()
            .unwrap_or_else(|| self.layer_theme().colours(slot))
    }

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
        let scrubbed = privacy.scrub_layout(&layout);
        // The cleaned copy is what the file must hold: a layout whose only
        // change was the scrub would otherwise keep the private path on disk
        // until some later edit happened to write the file.
        let scrubbed_changed = scrubbed != layout;
        layout = scrubbed;
        // A ribbon saved before the modes got their own arrangement held one
        // list for all four. Copy it into each mode once; the old fields are
        // not written back.
        let migrated = crate::ribbon::migrate(&mut layout);
        // A command the build gained after this file was written is in the
        // catalogue but in no mode's stored order, so no ribbon would draw it.
        // Append it to the modes it applies to and record that in the file.
        let adopted = crate::ribbon::adopt(&mut layout);
        // A stored Stencil ribbon written before the two fiducial tools were
        // merged still carries both entries; the layer tool goes to the hidden
        // list once, and the flag keeps a later re-add from being undone.
        let merged_fiducial = merge_fiducial(&mut layout);
        // A stack written by an older build can be wider than the splitter
        // allows; left alone it would push the inspector off the canvas and
        // leave the checklist wider than its column. Fix the file once.
        let left = layout.left.width.clamp(SIDE_MIN, SIDE_MAX);
        let right = layout.right.width.clamp(SIDE_MIN, SIDE_MAX);
        let recent = layout.recent_count.clamp(3, 20);
        if !matches!(layout.gpu.as_str(), "discrete" | "integrated" | "software") {
            layout.gpu = default_gpu();
        }
        layout.autosave_minutes = layout.autosave_minutes.min(120);
        layout.autosave_keep = layout.autosave_keep.clamp(1, 20);
        if layout.seen_update.len() > 64 || !layout.seen_update.is_ascii() {
            layout.seen_update.clear();
        }
        let scale = layout.ui_scale.clamp(0.8, 1.4);
        let icon_scale = if layout.icon_scale.is_finite() {
            layout.icon_scale.clamp(ICON_SCALES[0], ICON_SCALES[2])
        } else {
            NORMAL_ICON_SCALE
        };
        let ratio = layout.panel_ratio_tolerance.clamp(0.0, 100.0);
        let rotate_angle = if layout.rotate_angle_deg.is_finite() {
            layout.rotate_angle_deg.clamp(0.0, 360.0)
        } else {
            default_rotate_angle()
        };
        let topic = layout
            .preferences_topic
            .min(crate::preferences::PrefTopic::ALL.len() - 1);
        if left != layout.left.width
            || right != layout.right.width
            || recent != layout.recent_count
            || scale != layout.ui_scale
            || icon_scale != layout.icon_scale
            || ratio != layout.panel_ratio_tolerance
            || rotate_angle != layout.rotate_angle_deg
            || topic != layout.preferences_topic
            || migrated
            || adopted
            || merged_fiducial
            || scrubbed_changed
        {
            layout.left.width = left;
            layout.right.width = right;
            layout.recent_count = recent;
            layout.ui_scale = scale;
            layout.icon_scale = icon_scale;
            layout.panel_ratio_tolerance = ratio;
            layout.rotate_angle_deg = rotate_angle;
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

    /// Keeps a layout compatible with this build, otherwise writes defaults.
    ///
    /// The Windows installer calls this after unpacking a new version. A valid
    /// file at this build's schema revision is left byte-for-byte alone; an
    /// older, newer, unreadable or invalid file is removed together with its
    /// `.prev` copy and replaced by this build's defaults. Returns `kept`,
    /// `reset` or `defaults`.
    ///
    /// # Errors
    ///
    /// Returns the path and the reason when the defaults could not be written.
    pub(crate) fn adopt_installed_at(path: &std::path::Path) -> Result<&'static str, String> {
        let compatible = etcharion_model::json::read_text(path)
            .ok()
            .and_then(|text| Self::from_json(&text).ok())
            .is_some_and(|layout| layout.version == LAYOUT_VERSION);
        if compatible {
            return Ok("kept");
        }
        let replaced = path.exists();
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(crate::layout_io::previous_path(path));
        Self::default().save_to(path)?;
        Ok(if replaced { "reset" } else { "defaults" })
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

    /// Height of the toolbar band the chosen density draws.
    ///
    /// The ribbon, the band that frames it, the stage top and
    /// [`Self::visible_rect_with`] read this one answer, so the canvas always
    /// starts under the row rather than under the height of another density.
    #[must_use]
    pub fn toolbar_band_h(&self) -> f32 {
        ribbon_metrics(self.density, self.toolbar_h, self.icon_scale).band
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
                self.toolbar_band_h() + CHROME_GAP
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

/// Drops the second fiducial tool from a Stencil ribbon stored before 0.0.1139.
///
/// The row used to carry `Fiducial layer` and `Collect fiducials`, and adoption
/// appended both to arrangements written before either existed. One tool is
/// enough: the collection creates the layer on confirm. The layer tool moves to
/// the mode's hidden list, where the ribbon editor can put it back, and the
/// layout records that the merge ran so a deliberate re-add survives a restart.
pub(crate) fn merge_fiducial(layout: &mut Layout) -> bool {
    if layout.ribbon_fiducial_merged {
        return false;
    }
    layout.ribbon_fiducial_merged = true;
    if let Some(ribbon) = layout.ribbons.get_mut(&Mode::Stencil) {
        let listed = ribbon.order.iter().any(|key| key == "fiducial_layer");
        let collection = ribbon.order.iter().any(|key| key == "collect_fiducials");
        if listed && collection {
            ribbon.order.retain(|key| key != "fiducial_layer");
            if !ribbon.hidden.iter().any(|key| key == "fiducial_layer") {
                ribbon.hidden.push("fiducial_layer".to_owned());
            }
        }
    }
    // The flag itself is a change the file has to keep.
    true
}

pub(crate) fn default_gpu() -> String {
    "discrete".to_owned()
}

fn default_theme() -> String {
    "dark".to_owned()
}

/// Height of the top bar a fresh install opens with, in points.
pub(crate) fn default_topbar_h() -> f32 {
    44.0
}

/// Height of the toolbar a fresh install opens with, in points.
pub(crate) fn default_toolbar_h() -> f32 {
    50.0
}

/// The camera HUD is a developer's instrument and starts off.
pub(crate) fn default_show_hud() -> bool {
    false
}

/// The stencil foil thickness a fresh install starts from, in millimetres.
pub(crate) fn default_stencil_thickness() -> f32 {
    0.12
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

/// Serde default for the autosave interval, in minutes.
fn default_autosave_minutes() -> u32 {
    5
}

/// Serde default for the number of autosave copies.
fn default_autosave_keep() -> u32 {
    5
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

/// Serde default for the ribbon icon step: Normal.
fn default_icon_scale() -> f32 {
    NORMAL_ICON_SCALE
}

/// Serde default for the canvas render scale: native pixels.
fn default_render_scale() -> f32 {
    1.0
}

/// Serde default for canvas multisampling: four samples where the GPU allows.
fn default_msaa_samples() -> u32 {
    4
}

/// Serde default for the layer colour theme: the original built-in set.
fn default_layer_theme() -> String {
    etcharion_model::LayerTheme::Default.id().to_owned()
}

/// The colours a part overlay starts with: the neutral mechanical set.
fn parts_colours() -> etcharion_model::LayerColors {
    etcharion_model::LayerColors::PARTS
}

/// Default custom rotation angle: a quarter turn.
pub(crate) fn default_rotate_angle() -> f32 {
    90.0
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

/// The two colours a stencil frame draws with: the accent gold and its pale
/// partner, so the frame reads as tooling rather than board copper.
fn frame_colours() -> etcharion_model::LayerColors {
    etcharion_model::LayerColors {
        flash: [216, 165, 66, 255],
        draw: [240, 211, 154, 255],
    }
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
#[path = "../layout_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../layout_column_tests.rs"]
mod column_tests;

#[cfg(test)]
#[path = "../layout_load_tests.rs"]
mod load_tests;
