//! The egui shell.
//!
//! The board is drawn by a wgpu paint callback into the same render pass as the
//! interface, so there is no widget compositing between the viewport and the
//! panels. Everything the shell needs from the renderer is a [`BoardGpu`] in the
//! callback resources and a [`Camera`] per frame.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};
use etcharion_i18n::Localizer;
use etcharion_model::{Board, LayerKind, Nm, ObjectKind, Point, StackupLayer};
mod camera;
mod canvas;
mod chrome;
mod layout;
mod panels;
mod recipe;
mod windows;
mod workspace;

pub use layout::{Density, Layout, Mode, ToolbarWidth};

use camera::{CameraController, fit_camera};
use recipe::{RecipeBook, StencilRecipe};
use workspace::WorkspaceBook;

use etcharion_ops::History;
use etcharion_render::{
    BoardGpu, Camera, GpuPreference, Hit, PickIndex, Scene, default_visibility, layer_colour,
};

/// Options for the shell.
#[derive(Clone, Debug)]
pub struct ViewOptions {
    /// Which GPU to ask for.
    pub preference: GpuPreference,
    /// Window title.
    pub title: String,
    /// Interface language.
    pub language: String,
    /// Request vertical sync.
    pub vsync: bool,
    /// Close the window after this many frames and print a summary, for
    /// measurement runs.
    pub exit_after: Option<u32>,
    /// Multiplier applied to the fit scale, so a run can start zoomed in.
    pub zoom: f32,
    /// Show D-code labels at startup.
    pub labels: bool,
    /// Sources that came with the board, for saving a project.
    pub sources: Vec<etcharion_project::SourceFile>,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            preference: GpuPreference::default(),
            title: "Etcharion".to_owned(),
            language: "en".to_owned(),
            vsync: true,
            exit_after: None,
            zoom: 1.0,
            labels: false,
            sources: Vec::new(),
        }
    }
}

/// Long work that runs off the render thread.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum JobKind {
    /// Design-rule checks.
    Dfm,
    /// Connectivity extraction.
    Nets,
}

/// What a worker sends back.
enum JobResult {
    /// A finished DFM report.
    Dfm(etcharion_dfm::Report),
    /// A net count and how many objects joined it.
    Nets {
        /// Number of nets.
        count: usize,
        /// Objects connected to at least one net.
        objects: usize,
    },
    /// The job could not start or finish.
    Failed(String),
}

/// One editing action from a menu item or a key.
#[derive(Copy, Clone, Debug, PartialEq)]
enum EditAction {
    /// Rotate by degrees around the object centre.
    Rotate(f64),
    /// Mirror across the vertical axis.
    MirrorX,
    /// Mirror across the horizontal axis.
    MirrorY,
    /// Delete the objects.
    Delete,
    /// Move by millimetres.
    Nudge(f32, f32),
    /// Widen (+) or narrow (-) by a step.
    Widen(i8),
}

/// Which aperture shape the editor builds.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ShapeChoice {
    /// A round pad.
    Circle,
    /// A rectangular pad.
    Rectangle,
    /// A stadium-shaped pad.
    Obround,
    /// A rectangle with rounded corners.
    Rounded,
}

/// The tool selected before acting on the canvas.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ToolMode {
    /// Click to select an object.
    Select,
    /// Drag to pan.
    Pan,
    /// Click two points to measure.
    Measure,
}

impl ToolMode {
    fn key(self) -> &'static str {
        match self {
            Self::Select => "tool-select",
            Self::Pan => "tool-pan",
            Self::Measure => "tool-measure",
        }
    }
}

/// A contextual toolbar action.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Tool {
    /// Fit the free area.
    Fit,
    /// Fit the whole window.
    FitWindow,
    /// Pour the target copper layer.
    Pour,
    /// Run design-rule checks.
    Dfm,
    /// Open the stackup editor.
    Stackup,
    /// Open the tables window.
    Tables,
    /// Toggle D-code labels.
    Labels,
    /// Undo.
    Undo,
    /// Redo.
    Redo,
    /// Build a panel from the specification.
    BuildPanel,
    /// Collect apertures from the board.
    Collect,
    /// Open the aperture editor.
    NewAperture,
    /// Open the footprint editor.
    NewFootprint,
    /// Add the sample 0603 footprint.
    AddSample,
    /// Apply the selected library item.
    Apply,
    /// Generate paste from copper.
    GeneratePaste,
    /// Save the current stencil recipe.
    SaveRecipe,
    /// Extract connectivity.
    ExtractNets,
}

impl Tool {
    fn key(self) -> &'static str {
        match self {
            Self::Fit => "action-fit",
            Self::FitWindow => "action-fit-window",
            Self::Pour => "action-pour",
            Self::Dfm => "action-dfm",
            Self::Stackup => "action-stackup",
            Self::Tables => "action-tables",
            Self::Labels => "action-labels",
            Self::Undo => "action-undo",
            Self::Redo => "action-redo",
            Self::BuildPanel => "action-build-panel",
            Self::Collect => "action-collect",
            Self::NewAperture => "action-new-aperture",
            Self::NewFootprint => "action-new-footprint",
            Self::AddSample => "action-add-sample",
            Self::Apply => "action-apply",
            Self::GeneratePaste => "action-generate-paste",
            Self::SaveRecipe => "action-save-recipe",
            Self::ExtractNets => "action-extract-netlist",
        }
    }
}

/// A command reachable from the palette.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum PaletteAction {
    /// Switch the workspace mode.
    Mode(Mode),
    /// Fit the free area.
    Fit,
    /// Fit the whole window.
    FitWindow,
    /// Pour the active copper layer.
    Pour,
    /// Run design-rule checks.
    Dfm,
    /// Open the stackup editor.
    Stackup,
    /// Open the tables window.
    Tables,
    /// Save the project archive.
    Save,
    /// Toggle D-code labels.
    Labels,
    /// Toggle measurement mode.
    Measure,
    /// Cycle the palette theme.
    Theme,
    /// Open this help window.
    Help,
    /// Collapse or reopen the left stack.
    Left,
    /// Collapse or reopen the right stack.
    Right,
    /// Open the workspace manager.
    Workspaces,
}

/// Interface palette.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Theme {
    /// Dark grey, the default.
    Dark,
    /// Near-black with a warmer accent.
    Midnight,
    /// Light background for print-like review.
    Light,
}

impl Theme {
    /// Applies the palette to an egui context.
    ///
    /// This mirrors the V5 console tokens: opaque panels, a near-black canvas,
    /// squared corners, amber accent and mono figures. It runs every frame, so
    /// it is the one place that decides what the interface looks like.
    pub fn apply(self, ctx: &egui::Context) {
        let mut visuals = match self {
            Self::Dark | Self::Midnight => egui::Visuals::dark(),
            Self::Light => egui::Visuals::light(),
        };

        let accent = self.accent();
        let strong = self.accent_strong();
        let line = self.accent_line();
        let soft = self.accent_soft();
        let text = self.text();
        let text2 = self.text_secondary();
        let text3 = self.text_tertiary();
        let border = self.panel_stroke();

        visuals.dark_mode = self != Self::Light;
        visuals.panel_fill = self.panel();
        visuals.window_fill = self.panel();
        visuals.extreme_bg_color = self.field();
        visuals.faint_bg_color = self.row_alt();
        visuals.code_bg_color = self.field();
        visuals.override_text_color = Some(text);
        visuals.weak_text_color = Some(text3);
        visuals.hyperlink_color = accent;
        visuals.warn_fg_color = self.warn();
        visuals.error_fg_color = self.danger();
        visuals.window_corner_radius = egui::CornerRadius::same(7);
        visuals.menu_corner_radius = egui::CornerRadius::same(6);
        visuals.window_stroke = egui::Stroke::new(1.0, border);
        visuals.window_shadow = egui::epaint::Shadow {
            offset: [0, 18],
            blur: 44,
            spread: 6,
            color: egui::Color32::from_black_alpha(110),
        };
        visuals.popup_shadow = egui::epaint::Shadow {
            offset: [0, 10],
            blur: 30,
            spread: 4,
            color: egui::Color32::from_black_alpha(120),
        };

        visuals.widgets.noninteractive.bg_fill = self.panel();
        visuals.widgets.noninteractive.weak_bg_fill = self.panel();
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, border);
        visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, text2);
        visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(4);

        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            widget.corner_radius = egui::CornerRadius::same(4);
            widget.bg_fill = self.field();
            widget.bg_stroke = egui::Stroke::new(1.0, border);
            widget.fg_stroke = egui::Stroke::new(1.0, text2);
            widget.expansion = 0.0;
        }
        // Resting controls are flat; only hover and press paint a surface.
        visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.hovered.weak_bg_fill = self.hover();
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, border);
        visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, text);
        visuals.widgets.active.weak_bg_fill = self.press();
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, line);
        visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, strong);
        visuals.widgets.open.weak_bg_fill = self.press();
        visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, line);
        visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0, strong);

        visuals.selection.bg_fill = soft;
        visuals.selection.stroke = egui::Stroke::new(1.0, line);

        ctx.set_visuals(visuals);
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = egui::vec2(6.0, 4.0);
            style.spacing.button_padding = egui::vec2(8.0, 3.0);
            style.spacing.interact_size.y = 22.0;
            style.spacing.menu_margin = egui::Margin::same(6);
            style.spacing.scroll.bar_width = 6.0;
            style
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(12.0));
            style
                .text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(11.5));
            style
                .text_styles
                .insert(egui::TextStyle::Small, egui::FontId::proportional(10.0));
            style
                .text_styles
                .insert(egui::TextStyle::Monospace, egui::FontId::monospace(11.0));
            style
                .text_styles
                .insert(egui::TextStyle::Heading, egui::FontId::proportional(14.0));
        });
    }

    /// Viewport background behind the board.
    #[must_use]
    pub fn background(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x07, 0x0b, 0x10),
            Self::Midnight => egui::Color32::from_rgb(0x07, 0x0d, 0x13),
            Self::Light => egui::Color32::from_rgb(0xe7, 0xeb, 0xea),
        }
    }

    /// Panel fill.
    #[must_use]
    pub fn panel(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x11, 0x17, 0x1f),
            Self::Midnight => egui::Color32::from_rgb(0x0f, 0x14, 0x1b),
            Self::Light => egui::Color32::from_rgb(0xf7, 0xf9, 0xfa),
        }
    }

    /// Panel border.
    #[must_use]
    pub fn panel_stroke(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x2a, 0x30, 0x39),
            Self::Midnight => egui::Color32::from_rgb(0x25, 0x2c, 0x36),
            Self::Light => egui::Color32::from_rgb(0xd5, 0xdb, 0xd8),
        }
    }

    /// Primary text colour.
    #[must_use]
    pub fn text(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xe9, 0xee, 0xf6),
            Self::Light => egui::Color32::from_rgb(0x14, 0x1b, 0x24),
        }
    }

    /// Secondary text.
    #[must_use]
    pub fn text_secondary(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xaa, 0xb6, 0xc6),
            Self::Light => egui::Color32::from_rgb(0x4d, 0x58, 0x66),
        }
    }

    /// Metadata text.
    #[must_use]
    pub fn text_tertiary(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0x75, 0x82, 0x94),
            Self::Light => egui::Color32::from_rgb(0x78, 0x82, 0x91),
        }
    }

    /// Accent.
    #[must_use]
    pub fn accent(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xfb, 0xbf, 0x24),
            Self::Light => egui::Color32::from_rgb(0xb4, 0x53, 0x09),
        }
    }

    /// Accent for text on a soft accent fill.
    #[must_use]
    pub fn accent_strong(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xfc, 0xd3, 0x4d),
            Self::Light => egui::Color32::from_rgb(0x92, 0x40, 0x0e),
        }
    }

    /// Translucent accent fill.
    #[must_use]
    pub fn accent_soft(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => {
                egui::Color32::from_rgba_unmultiplied(0xfb, 0xbf, 0x24, 34)
            }
            Self::Light => egui::Color32::from_rgba_unmultiplied(0xb4, 0x53, 0x09, 24),
        }
    }

    /// Accent border.
    #[must_use]
    pub fn accent_line(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => {
                egui::Color32::from_rgba_unmultiplied(0xfb, 0xbf, 0x24, 100)
            }
            Self::Light => egui::Color32::from_rgba_unmultiplied(0xb4, 0x53, 0x09, 84),
        }
    }

    /// Field and control surface.
    #[must_use]
    pub fn field(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x0c, 0x12, 0x19),
            Self::Midnight => egui::Color32::from_rgb(0x0a, 0x10, 0x16),
            Self::Light => egui::Color32::from_rgb(0xee, 0xf2, 0xf2),
        }
    }

    /// Hovered control surface.
    #[must_use]
    pub fn hover(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x1a, 0x22, 0x2c),
            Self::Midnight => egui::Color32::from_rgb(0x17, 0x1e, 0x27),
            Self::Light => egui::Color32::from_rgb(0xe6, 0xec, 0xeb),
        }
    }

    /// Pressed control surface.
    #[must_use]
    pub fn press(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x20, 0x2a, 0x35),
            Self::Midnight => egui::Color32::from_rgb(0x1c, 0x24, 0x2e),
            Self::Light => egui::Color32::from_rgb(0xdd, 0xe5, 0xe3),
        }
    }

    /// Alternating row surface.
    #[must_use]
    pub fn row_alt(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0x15, 0x1c, 0x25),
            Self::Light => egui::Color32::from_rgb(0xf0, 0xf4, 0xf3),
        }
    }

    /// Success.
    #[must_use]
    pub fn ok(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0x48, 0xd5, 0x97),
            Self::Light => egui::Color32::from_rgb(0x0f, 0x8a, 0x5f),
        }
    }

    /// Warning.
    #[must_use]
    pub fn warn(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xf6, 0xc4, 0x53),
            Self::Light => egui::Color32::from_rgb(0xa9, 0x70, 0x0a),
        }
    }

    /// Error.
    #[must_use]
    pub fn danger(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xfb, 0x7d, 0x8e),
            Self::Light => egui::Color32::from_rgb(0xc0, 0x39, 0x4f),
        }
    }

    /// Stable name used in the layout file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Midnight => "midnight",
            Self::Light => "light",
        }
    }

    /// Reads a palette name, falling back to the default.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name {
            "midnight" => Self::Midnight,
            "light" => Self::Light,
            _ => Self::Dark,
        }
    }

    /// Next palette in the cycle.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::Dark => Self::Midnight,
            Self::Midnight => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

/// Everything the shell needs to describe one layer.
struct LayerRow {
    name: String,
    kind: LayerKind,
    side: etcharion_model::LayerSide,
    visible: bool,
    objects: usize,
    apertures: Vec<(u32, usize)>,
}

/// Opens the shell on a board and blocks until the window closes.
///
/// # Errors
///
/// Returns a message when the wgpu render state is unavailable, the localisation
/// bundle cannot be loaded, or the window cannot be created.
pub fn run(board: Board, options: ViewOptions) -> Result<(), String> {
    let localizer = Localizer::new(&options.language).map_err(|error| error.to_string())?;

    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    wgpu_options.surface.present_mode = if options.vsync {
        wgpu::PresentMode::AutoVsync
    } else {
        wgpu::PresentMode::AutoNoVsync
    };
    if let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = wgpu::Backends::VULKAN;
        setup.power_preference = wgpu::PowerPreference::HighPerformance;
        let preference = options.preference;
        setup.native_adapter_selector =
            Some(Arc::new(move |adapters: &[wgpu::Adapter], _surface| {
                adapters
                    .iter()
                    .enumerate()
                    .min_by_key(|(index, adapter)| {
                        (preference.rank(adapter.get_info().device_type), *index)
                    })
                    .map(|(_, adapter)| adapter.clone())
                    .ok_or_else(|| "no Vulkan adapter is available".to_owned())
            }));
    }

    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(options.title.clone())
            .with_inner_size([1600.0, 900.0])
            .with_app_id("etcharion"),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options,
        ..Default::default()
    };

    eframe::run_native(
        "etcharion",
        native,
        Box::new(move |cc| {
            let app =
                Shell::new(cc, board, localizer, &options).map_err(|error| error.to_string())?;
            Ok(Box::new(app))
        }),
    )
    .map_err(|error| error.to_string())
}

struct Shell {
    localizer: Localizer,
    layers: Vec<LayerRow>,
    camera: CameraController,
    fps: f32,
    last_frame: Option<Instant>,
    adapter: String,
    objects: usize,
    drawn_instances: usize,
    lit_pixels: (u32, u32),
    bounds: [f32; 4],
    viewport: [f32; 2],
    board: Board,
    index: PickIndex,
    render_state: egui_wgpu::RenderState,
    selection: Option<Hit>,
    measure: Vec<[f32; 2]>,
    tool_mode: ToolMode,
    show_labels: bool,
    labels_drawn: u64,
    theme: Theme,
    layout: Layout,
    mode: Mode,
    view3d: bool,
    fit_target: egui::Rect,
    fit_screen: egui::Rect,
    table_tab: usize,
    selected_finding: Option<usize>,
    profile: String,
    nets: Option<usize>,
    panel_spec: etcharion_ops::PanelSpec,
    panel_summary: Option<etcharion_ops::PanelSummary>,
    library_selection: Option<String>,
    component_selection: Option<usize>,
    selected_pin: Option<usize>,
    stencil_expansion_mm: f32,
    stencil_thickness_mm: f32,
    stencil: Option<etcharion_ops::StencilSummary>,
    film_offset_mm: f32,
    film_scale: f32,
    film: Option<etcharion_ops::FilmSummary>,
    ppp: f32,
    show_tables: bool,
    dfm: Option<etcharion_dfm::Report>,
    show_dfm: bool,
    show_stackup: bool,
    tables_tab: usize,
    saved: Option<String>,
    title: String,
    sources: Vec<etcharion_project::SourceFile>,
    show_about: bool,
    show_help: bool,
    palette_open: bool,
    palette_focus: bool,
    palette_query: String,
    palette_selection: usize,
    show_workspaces: bool,
    cam_stage: usize,
    cursor_mm: Option<[f32; 2]>,
    fit_scale: f32,
    units_mil: bool,
    snap_grid: bool,
    snap_object: bool,
    snap_step_mm: f32,
    layer_filter: String,
    orbit_yaw: f32,
    orbit_pitch: f32,
    orbit_zoom: f32,
    needs_fit: bool,
    last_screen: Option<egui::Rect>,
    origin_mm: [f32; 2],
    applied_theme: Option<Theme>,
    persisted: Layout,
    job: Option<JobKind>,
    job_started: Option<Instant>,
    job_rx: Option<crossbeam_channel::Receiver<JobResult>>,
    workspace_name: String,
    workspaces: WorkspaceBook,
    recipes: RecipeBook,
    recipe_name: String,
    show_aperture_editor: bool,
    aperture_name: String,
    aperture_shape: ShapeChoice,
    aperture_width_mm: f32,
    aperture_height_mm: f32,
    aperture_radius_mm: f32,
    show_footprint_editor: bool,
    footprint_name: String,
    footprint_pads: Vec<[f32; 3]>,
    frames: u64,
    frame_times: Vec<Duration>,
    exit_after: Option<u32>,
    object_count: usize,
    history: History,
    rebuild_ms: f64,
}

impl Shell {
    fn new(
        cc: &eframe::CreationContext<'_>,
        board: Board,
        localizer: Localizer,
        options: &ViewOptions,
    ) -> Result<Self, String> {
        let render_state = cc
            .wgpu_render_state
            .as_ref()
            .ok_or_else(|| "the wgpu render state is unavailable".to_owned())?;

        let scene = Scene::build(&board);
        let gpu = BoardGpu::new(
            &render_state.device,
            &render_state.queue,
            render_state.target_format,
            &scene,
        );

        let lit_pixels = gpu.verify(&render_state.device, &render_state.queue);
        let visible = default_visibility(gpu.layers());
        let drawn_instances = gpu.drawn_instances();
        let adapter_info = render_state.adapter.get_info();
        let adapter = format!(
            "{} [{:?}, {}]",
            adapter_info.name,
            adapter_info.backend,
            if adapter_info.driver_info.is_empty() {
                adapter_info.driver.clone()
            } else {
                adapter_info.driver_info.clone()
            }
        );

        let bounds = gpu.bounds();
        let mut camera = Camera::fit(bounds, [1600.0, 900.0]);
        if options.zoom > 0.0 {
            camera.scale *= options.zoom;
        }

        let index_started = Instant::now();
        let index = PickIndex::build(&board);
        let index_ms = index_started.elapsed().as_secs_f64() * 1_000.0;
        println!("pick index: {} objects in {index_ms:.0} ms", index.len());

        let layers = board
            .layers
            .iter()
            .zip(visible.iter())
            .map(|(layer, visible)| {
                let mut counts: std::collections::BTreeMap<u32, usize> =
                    std::collections::BTreeMap::new();
                for object in &layer.objects {
                    *counts.entry(object.aperture).or_default() += 1;
                }
                LayerRow {
                    name: layer.name.clone(),
                    kind: layer.kind,
                    side: layer.side,
                    visible: *visible,
                    objects: layer.len(),
                    apertures: counts.into_iter().collect(),
                }
            })
            .collect::<Vec<_>>();

        let objects = board.object_count();
        let layout = Layout::load();

        render_state.renderer.write().callback_resources.insert(gpu);
        let render_state: egui_wgpu::RenderState = (*render_state).clone();

        Ok(Self {
            localizer,
            layers,
            camera: CameraController::new(camera),
            fps: 0.0,
            last_frame: None,
            adapter,
            objects,
            drawn_instances,
            lit_pixels,
            bounds,
            viewport: [1600.0, 900.0],
            board,
            index,
            render_state,
            selection: None,
            measure: Vec::new(),
            tool_mode: ToolMode::Select,
            show_labels: options.labels,
            labels_drawn: 0,
            theme: Theme::from_name(&layout.theme),
            mode: layout.mode,
            layout: layout.clone(),
            view3d: false,
            fit_target: egui::Rect::NOTHING,
            fit_screen: egui::Rect::NOTHING,
            table_tab: 0,
            selected_finding: None,
            profile: "jlcpcb".to_owned(),
            nets: None,
            panel_spec: etcharion_ops::PanelSpec::default(),
            panel_summary: None,
            library_selection: None,
            component_selection: None,
            selected_pin: None,
            stencil_expansion_mm: 0.05,
            stencil_thickness_mm: 0.12,
            stencil: None,
            film_offset_mm: 0.0,
            film_scale: 1.0,
            film: None,
            ppp: 1.0,
            show_tables: false,
            dfm: None,
            show_dfm: false,
            show_stackup: false,
            tables_tab: 0,
            saved: None,
            title: options.title.clone(),
            sources: options.sources.clone(),
            history: History::new(100),
            rebuild_ms: 0.0,
            show_about: false,
            show_help: false,
            palette_open: false,
            palette_focus: false,
            palette_query: String::new(),
            palette_selection: 0,
            show_workspaces: false,
            cam_stage: 0,
            cursor_mm: None,
            fit_scale: camera.scale,
            units_mil: false,
            snap_grid: true,
            snap_object: false,
            snap_step_mm: 1.0,
            layer_filter: String::new(),
            orbit_yaw: -0.7,
            orbit_pitch: 0.9,
            orbit_zoom: 1.0,
            needs_fit: true,
            last_screen: None,
            origin_mm: layout.origin_mm,
            applied_theme: None,
            persisted: layout.clone(),
            job: None,
            job_started: None,
            job_rx: None,
            workspace_name: String::new(),
            workspaces: WorkspaceBook::load(),
            recipes: RecipeBook::load(),
            recipe_name: String::new(),
            show_aperture_editor: false,
            aperture_name: "Custom pad".to_owned(),
            aperture_shape: ShapeChoice::Rectangle,
            aperture_width_mm: 1.6,
            aperture_height_mm: 0.9,
            aperture_radius_mm: 0.15,
            show_footprint_editor: false,
            footprint_name: "0603".to_owned(),
            footprint_pads: vec![[-0.5, 0.0, 0.6], [0.5, 0.0, 0.6]],
            frames: 0,
            frame_times: Vec::new(),
            exit_after: options.exit_after,
            object_count: objects,
        })
    }

    fn selection_targets(&self) -> Option<(usize, usize)> {
        self.selection.map(|hit| (hit.layer, hit.object))
    }

    fn pivot_of(&self, layer: usize, object: usize) -> Point {
        self.board
            .layers
            .get(layer)
            .and_then(|layer| layer.objects.get(object).map(|o| layer.object_bounds(o)))
            .flatten()
            .map_or(Point::ORIGIN, |bounds| bounds.centre())
    }

    /// Rebuilds the layer rows from the board, keeping visibility by name.
    fn rebuild_layers(&mut self) {
        let previous = self
            .layers
            .iter()
            .map(|layer| (layer.name.clone(), layer.visible))
            .collect::<std::collections::BTreeMap<_, _>>();

        self.layers = self
            .board
            .layers
            .iter()
            .map(|layer| {
                let mut counts: std::collections::BTreeMap<u32, usize> =
                    std::collections::BTreeMap::new();
                for object in &layer.objects {
                    *counts.entry(object.aperture).or_default() += 1;
                }
                LayerRow {
                    name: layer.name.clone(),
                    kind: layer.kind,
                    side: layer.side,
                    visible: previous.get(&layer.name).copied().unwrap_or(!matches!(
                        layer.kind,
                        LayerKind::Mechanical | LayerKind::Other
                    )),
                    objects: layer.len(),
                    apertures: counts.into_iter().collect(),
                }
            })
            .collect();
    }

    /// Rebuilds the scene, the pick index and the GPU buffers after an edit.
    fn rebuild(&mut self) {
        let started = Instant::now();
        let scene = Scene::build(&self.board);
        let gpu = BoardGpu::new(
            &self.render_state.device,
            &self.render_state.queue,
            self.render_state.target_format,
            &scene,
        );
        self.bounds = gpu.bounds();
        self.index = PickIndex::build(&self.board);
        self.rebuild_layers();
        self.render_state
            .renderer
            .write()
            .callback_resources
            .insert(gpu);
        self.rebuild_ms = started.elapsed().as_secs_f64() * 1_000.0;
        self.refresh_overlay();
    }

    fn edit_selected(&mut self, action: EditAction, amount: f32) {
        let Some((layer, object)) = self.selection_targets() else {
            return;
        };
        let pivot = self.pivot_of(layer, object);
        let step = (f64::from(amount) * 1_000_000.0) as i64;

        let result = match action {
            EditAction::Rotate(degrees) => etcharion_ops::rotate(
                &mut self.board,
                &mut self.history,
                layer,
                &[object],
                pivot,
                degrees,
            ),
            EditAction::MirrorX => etcharion_ops::mirror(
                &mut self.board,
                &mut self.history,
                layer,
                &[object],
                pivot,
                false,
            ),
            EditAction::MirrorY => etcharion_ops::mirror(
                &mut self.board,
                &mut self.history,
                layer,
                &[object],
                pivot,
                true,
            ),
            EditAction::Delete => {
                etcharion_ops::delete(&mut self.board, &mut self.history, layer, &[object])
            }
            EditAction::Nudge(dx, dy) => etcharion_ops::translate(
                &mut self.board,
                &mut self.history,
                layer,
                &[object],
                etcharion_model::Nm::new((f64::from(dx) * 1_000_000.0) as i64),
                etcharion_model::Nm::new((f64::from(dy) * 1_000_000.0) as i64),
            ),
            EditAction::Widen(sign) => {
                let width = self.board.layers[layer].objects[object].width;
                let next =
                    etcharion_model::Nm::new((width.get() + i64::from(sign) * step).max(1_000));
                etcharion_ops::set_width(&mut self.board, &mut self.history, layer, &[object], next)
            }
        };

        if result.is_ok() {
            if action == EditAction::Delete {
                self.selection = None;
            }
            self.rebuild();
        }
    }

    /// Pours the selected layer, or the first visible copper layer.
    fn pour(&mut self) {
        let target = self.selection.map(|hit| hit.layer).or_else(|| {
            self.layers
                .iter()
                .position(|layer| layer.kind == LayerKind::Copper && layer.visible)
        });
        let Some(layer) = target else {
            return;
        };
        if etcharion_ops::pour_layer(&mut self.board, &mut self.history, layer).is_ok() {
            self.selection = None;
            self.rebuild();
        }
    }

    /// Runs the default DFM profile and opens the findings list.
    fn run_dfm(&mut self) {
        self.show_dfm = true;
        self.start_job(JobKind::Dfm);
    }

    /// Extracts connectivity in the background.
    fn extract_nets(&mut self) {
        self.start_job(JobKind::Nets);
    }

    /// Starts one background job unless another is already running.
    ///
    /// The board is cloned for the worker. That clone is the temporary price of
    /// not having the columnar snapshot the architecture intends; it is still
    /// far cheaper than blocking the render thread for the whole extraction.
    fn start_job(&mut self, kind: JobKind) {
        if self.job_rx.is_some() {
            return;
        }
        let board = self.board.clone();
        let profile = self.profile.clone();
        let (tx, rx) = crossbeam_channel::bounded(1);
        let spawned = std::thread::Builder::new()
            .name(match kind {
                JobKind::Dfm => "dfm".to_owned(),
                JobKind::Nets => "netlist".to_owned(),
            })
            .spawn(move || {
                let result = match kind {
                    JobKind::Dfm => match etcharion_dfm::Profile::built_in(&profile) {
                        Ok(profile) => {
                            let netlist = etcharion_netlist::extract(&board);
                            let nets = netlist.net_map();
                            JobResult::Dfm(etcharion_dfm::run_with_nets(
                                &board,
                                &profile,
                                Some(&nets),
                            ))
                        }
                        Err(error) => JobResult::Failed(format!("{error}")),
                    },
                    JobKind::Nets => {
                        let netlist = etcharion_netlist::extract(&board);
                        JobResult::Nets {
                            count: netlist.nets.len(),
                            objects: netlist.connected_objects(),
                        }
                    }
                };
                let _ = tx.send(result);
            });
        match spawned {
            Ok(_) => {
                self.job = Some(kind);
                self.job_started = Some(Instant::now());
                self.job_rx = Some(rx);
            }
            Err(error) => self.saved = Some(format!("job: {error}")),
        }
    }

    /// Delivers a finished job and schedules the next poll while one is busy.
    fn poll_jobs(&mut self, ctx: &egui::Context) {
        let result = self.job_rx.as_ref().map(|rx| rx.try_recv());
        match result {
            Some(Ok(JobResult::Dfm(report))) => {
                self.dfm = Some(report);
                self.selected_finding = Some(0);
                self.finish_job();
            }
            Some(Ok(JobResult::Nets { count, objects })) => {
                self.nets = Some(count);
                self.saved = Some(format!("{count} nets · {objects} objects"));
                self.finish_job();
            }
            Some(Ok(JobResult::Failed(message))) => {
                self.saved = Some(format!("job: {message}"));
                self.finish_job();
            }
            Some(Err(crossbeam_channel::TryRecvError::Empty)) => {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            Some(Err(crossbeam_channel::TryRecvError::Disconnected)) => {
                self.saved = Some("job: worker stopped without a result".to_owned());
                self.finish_job();
            }
            None => {}
        }
    }

    fn finish_job(&mut self) {
        self.job_rx = None;
        self.job = None;
        self.job_started = None;
    }

    /// Every command the palette can run, with its shortcut.
    fn palette_entries(&self) -> Vec<(String, &'static str, PaletteAction)> {
        let mut entries = Mode::ALL
            .iter()
            .map(|mode| {
                (
                    self.localizer.tr(mode.key()),
                    "",
                    PaletteAction::Mode(*mode),
                )
            })
            .collect::<Vec<_>>();
        entries.extend([
            (self.localizer.tr("action-fit"), "F", PaletteAction::Fit),
            (
                self.localizer.tr("action-fit-window"),
                "Shift+F",
                PaletteAction::FitWindow,
            ),
            (self.localizer.tr("action-pour"), "", PaletteAction::Pour),
            (self.localizer.tr("action-dfm"), "", PaletteAction::Dfm),
            (
                self.localizer.tr("action-stackup"),
                "",
                PaletteAction::Stackup,
            ),
            (
                self.localizer.tr("action-tables"),
                "",
                PaletteAction::Tables,
            ),
            (
                self.localizer.tr("action-save"),
                "Ctrl+S",
                PaletteAction::Save,
            ),
            (
                self.localizer.tr("action-labels"),
                "L",
                PaletteAction::Labels,
            ),
            (
                self.localizer.tr("panel-measure"),
                "M",
                PaletteAction::Measure,
            ),
            (self.localizer.tr("action-theme"), "", PaletteAction::Theme),
            (self.localizer.tr("action-help"), "F1", PaletteAction::Help),
            (
                self.localizer.tr("action-collapse-left"),
                "[",
                PaletteAction::Left,
            ),
            (
                self.localizer.tr("action-collapse-right"),
                "]",
                PaletteAction::Right,
            ),
            (
                self.localizer.tr("action-workspaces"),
                "",
                PaletteAction::Workspaces,
            ),
        ]);
        entries
    }

    /// Runs one palette command.
    fn run_palette_action(&mut self, action: PaletteAction) {
        match action {
            PaletteAction::Mode(mode) => self.mode = mode,
            PaletteAction::Fit => self.fit(),
            PaletteAction::FitWindow => self.fit_window(),
            PaletteAction::Pour => self.pour(),
            PaletteAction::Dfm => self.run_dfm(),
            PaletteAction::Stackup => self.show_stackup = true,
            PaletteAction::Tables => self.show_tables = true,
            PaletteAction::Save => self.save_project(),
            PaletteAction::Labels => self.show_labels = !self.show_labels,
            PaletteAction::Measure => {
                self.tool_mode = if self.tool_mode == ToolMode::Measure {
                    ToolMode::Select
                } else {
                    ToolMode::Measure
                };
            }
            PaletteAction::Theme => self.theme = self.theme.next(),
            PaletteAction::Help => self.show_help = true,
            PaletteAction::Left => self.layout.left.collapsed = !self.layout.left.collapsed,
            PaletteAction::Right => self.layout.right.collapsed = !self.layout.right.collapsed,
            PaletteAction::Workspaces => self.show_workspaces = true,
        }
    }

    fn save_project(&mut self) {
        let stem = self
            .title
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>();
        let path = std::path::PathBuf::from(format!("{stem}.etcharion"));
        match etcharion_project::write_board(&path, &self.title, &self.sources, &self.board) {
            Ok(()) => {
                self.saved = Some(format!(
                    "{}: {}",
                    self.localizer.tr("status-saved"),
                    path.display()
                ));
            }
            Err(error) => {
                self.saved = Some(format!("save failed: {error}"));
            }
        }
    }

    /// Mode tools. Only buttons that do something appear here.
    /// A thin tab at the window edge that collapses or reopens a stack.
    fn edge_stub(&mut self, ctx: &egui::Context, screen: egui::Rect, top: f32, left: bool) {
        let collapsed = if left {
            self.layout.left.collapsed
        } else {
            self.layout.right.collapsed
        };
        if !collapsed {
            return;
        }
        let glyph = match (left, collapsed) {
            (true, false) | (false, true) => "<",
            _ => ">",
        };
        let hint = match (left, collapsed) {
            (true, false) => "stub-hide-left",
            (true, true) => "stub-show-left",
            (false, false) => "stub-hide-right",
            _ => "stub-show-right",
        };
        let x = if left {
            screen.min.x + 2.0
        } else {
            screen.max.x - 26.0
        };
        egui::Area::new(egui::Id::new(if left { "stub-left" } else { "stub-right" }))
            .fixed_pos(egui::pos2(x, top + 10.0))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let response = ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(glyph)
                                .size(10.0)
                                .color(self.theme.text_tertiary()),
                        )
                        .fill(self.theme.panel())
                        .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
                        .corner_radius(egui::CornerRadius::same(4))
                        .min_size(egui::vec2(14.0, 64.0)),
                    )
                    .on_hover_text(self.localizer.tr(hint));
                if response.clicked() {
                    if left {
                        self.layout.left.collapsed = !self.layout.left.collapsed;
                    } else {
                        self.layout.right.collapsed = !self.layout.right.collapsed;
                    }
                }
            });
    }

    /// Estimated height of the left stack for the current mode and content.
    fn left_height(&self, stage_height: f32, gap: f32, status_height: f32) -> f32 {
        let filtered = |layer: &LayerRow| {
            self.layer_filter.trim().is_empty()
                || layer
                    .name
                    .to_lowercase()
                    .contains(&self.layer_filter.trim().to_lowercase())
        };
        let wanted = match self.mode {
            Mode::Cam => {
                let rows = self.layers.iter().filter(|layer| filtered(layer)).count();
                let groups = [
                    LayerKind::Copper,
                    LayerKind::SolderMask,
                    LayerKind::Silkscreen,
                    LayerKind::Paste,
                    LayerKind::Drill,
                    LayerKind::Outline,
                    LayerKind::Mechanical,
                    LayerKind::Other,
                ]
                .iter()
                .filter(|kind| {
                    self.layers
                        .iter()
                        .any(|layer| layer.kind == **kind && filtered(layer))
                })
                .count();
                16.0 + 34.0 + 30.0 + groups as f32 * 20.0 + rows as f32 * 28.0 + 10.0
            }
            Mode::Component => {
                let placed = self.board.components.len().min(8) as f32 * 26.0;
                let library = self
                    .board
                    .library
                    .by_kind(etcharion_model::LibraryKind::Part)
                    .len()
                    .min(5) as f32
                    * 26.0;
                16.0 + 34.0 + 24.0 + placed + 40.0 + 2.0 * 30.0 + library + 20.0
            }
            Mode::Analysis => 16.0 + 34.0 + 2.0 * 28.0 + 60.0 + 40.0 + 60.0,
            Mode::Panelize => 16.0 + 34.0 + 5.0 * 28.0 + 30.0 + 30.0 + 60.0,
            Mode::Aperture => {
                let items = self
                    .board
                    .library
                    .by_kind(etcharion_model::LibraryKind::Aperture)
                    .len()
                    .min(8) as f32
                    * 26.0;
                16.0 + 34.0 + 2.0 * 30.0 + items + 20.0
            }
            Mode::Stencil => {
                16.0 + 34.0
                    + 2.0 * 28.0
                    + 30.0
                    + self.recipes.recipes.len().min(5) as f32 * 26.0
                    + 40.0
            }
        };
        wanted.clamp(170.0, (stage_height - gap - status_height).max(170.0))
    }

    /// Estimated height of the inspector for the current content.
    fn inspector_height(&self) -> f32 {
        let header = 16.0 + 30.0;
        let hero = 110.0;
        let row = 22.0;
        let base = header + hero;
        match self.mode {
            Mode::Component if self.component_selection.is_some() => {
                let pins = self
                    .component_selection
                    .and_then(|index| self.board.components.get(index))
                    .map_or(0.0, |component| {
                        (component.pins.len() as f32 * 18.0).min(180.0)
                    });
                base + 6.0 * row + 50.0 + pins
            }
            Mode::Component => base + 2.0 * row + 50.0,
            Mode::Analysis => base + 5.0 * row + 70.0,
            Mode::Panelize if self.panel_summary.is_some() => base + 4.0 * row,
            Mode::Stencil if self.stencil.is_some() => base + 3.0 * row,
            Mode::Aperture => base + 2.0 * row + 50.0,
            _ if self.selection.is_some() => base + 6.0 * row,
            _ => base + 4.0 * row + 50.0,
        }
    }

    /// Estimated height of the table for the active tab.
    fn table_height(&self) -> f32 {
        let rows = match self.table_tab {
            1 => self.layers.iter().map(|layer| layer.apertures.len()).sum(),
            2 => self.dfm.as_ref().map_or(0, |report| report.findings.len()),
            _ => self.layers.len(),
        };
        16.0 + 34.0 + 28.0 + 22.0 + rows as f32 * 26.0 + 24.0
    }

    /// The opaque console frame every panel uses.
    fn panel_frame(&self) -> egui::Frame {
        egui::Frame::NONE
            .fill(self.theme.panel())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(7))
            .inner_margin(egui::Margin::same(8))
            .shadow(egui::epaint::Shadow {
                offset: [0, 18],
                blur: 40,
                spread: 2,
                color: egui::Color32::from_black_alpha(110),
            })
    }

    /// The top bar frame: the same surface, with symmetric side padding.
    fn topbar_frame(&self) -> egui::Frame {
        self.panel_frame()
            .inner_margin(egui::Margin::symmetric(16, 0))
    }

    /// An uppercase panel title with a right-aligned count.
    fn panel_header(&self, ui: &mut egui::Ui, key: &str, meta: &str) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr(key).to_uppercase())
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !meta.is_empty() {
                    ui.label(
                        egui::RichText::new(meta)
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                    );
                }
            });
        });
        ui.separator();
    }

    /// First visible copper layer, or the first copper layer at all.
    fn target_layer(&self) -> Option<usize> {
        self.layers
            .iter()
            .position(|layer| layer.kind == LayerKind::Copper && layer.visible)
            .or_else(|| {
                self.board
                    .layers
                    .iter()
                    .position(|layer| layer.kind == LayerKind::Copper)
            })
    }
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        self.frames += 1;
        if let Some(previous) = self.last_frame {
            self.frame_times.push(now.duration_since(previous));
            let delta = now.duration_since(previous).as_secs_f32();
            if delta > 0.0 {
                let instant = 1.0 / delta;
                self.fps = if self.fps == 0.0 {
                    instant
                } else {
                    self.fps * 0.9 + instant * 0.1
                };
            }
        }
        self.last_frame = Some(now);

        if self.applied_theme != Some(self.theme) {
            self.theme.apply(ui.ctx());
            self.applied_theme = Some(self.theme);
        }
        self.poll_jobs(ui.ctx());

        let modifiers = ui.ctx().input(|input| input.modifiers);
        if ui.ctx().input(|input| {
            (input.key_pressed(egui::Key::P) || input.key_pressed(egui::Key::K))
                && input.modifiers.command
        }) {
            self.palette_open = true;
            self.palette_focus = true;
            self.palette_query.clear();
            self.palette_selection = 0;
        }
        if ui.ctx().input(|input| input.key_pressed(egui::Key::F1)) {
            self.show_help = true;
        }
        if ui.ctx().input(|input| input.key_pressed(egui::Key::Escape)) {
            self.palette_open = false;
            self.show_help = false;
            self.show_workspaces = false;
            self.show_aperture_editor = false;
            self.show_footprint_editor = false;
        }

        let typing = ui.ctx().egui_wants_keyboard_input();
        if !typing
            && ui.ctx().input(|input| {
                input.key_pressed(egui::Key::OpenBracket)
                    || input.key_pressed(egui::Key::CloseBracket)
            })
        {
            let left = ui
                .ctx()
                .input(|input| input.key_pressed(egui::Key::OpenBracket));
            if left {
                self.layout.left.collapsed = !self.layout.left.collapsed;
            } else {
                self.layout.right.collapsed = !self.layout.right.collapsed;
            }
        }
        if !typing && ui.ctx().input(|input| input.key_pressed(egui::Key::F)) {
            if modifiers.shift {
                self.fit_window();
            } else {
                self.fit();
            }
        }
        if !typing && ui.ctx().input(|input| input.key_pressed(egui::Key::L)) {
            self.show_labels = !self.show_labels;
        }
        if !typing && ui.ctx().input(|input| input.key_pressed(egui::Key::M)) {
            self.tool_mode = if self.tool_mode == ToolMode::Measure {
                ToolMode::Select
            } else {
                ToolMode::Measure
            };
        }
        if !typing && ui.ctx().input(|input| input.key_pressed(egui::Key::V)) {
            self.tool_mode = ToolMode::Select;
        }
        if !typing && ui.ctx().input(|input| input.key_pressed(egui::Key::H)) {
            self.tool_mode = ToolMode::Pan;
        }
        if !typing && ui.ctx().input(|input| input.key_pressed(egui::Key::Z)) && modifiers.command {
            {
                let undone = if modifiers.shift {
                    self.history.redo(&mut self.board)
                } else {
                    self.history.undo(&mut self.board)
                };
                if undone.is_some() {
                    self.rebuild();
                }
            }
        }
        if !typing
            && (ui.ctx().input(|input| input.key_pressed(egui::Key::Delete))
                || ui
                    .ctx()
                    .input(|input| input.key_pressed(egui::Key::Backspace)))
        {
            self.edit_selected(EditAction::Delete, 0.0);
        }
        if !typing && ui.ctx().input(|input| input.key_pressed(egui::Key::R)) && !modifiers.command
        {
            self.edit_selected(
                EditAction::Rotate(if modifiers.shift { -90.0 } else { 90.0 }),
                0.0,
            );
        }
        if !typing && ui.ctx().input(|input| input.key_pressed(egui::Key::X)) && !modifiers.command
        {
            self.edit_selected(EditAction::MirrorX, 0.0);
        }
        if !typing && ui.ctx().input(|input| input.key_pressed(egui::Key::Y)) && !modifiers.command
        {
            self.edit_selected(EditAction::MirrorY, 0.0);
        }
        let nudge = if modifiers.shift { 1.0 } else { 0.1 };
        if !typing
            && ui
                .ctx()
                .input(|input| input.key_pressed(egui::Key::ArrowLeft))
        {
            self.edit_selected(EditAction::Nudge(-nudge, 0.0), 0.0);
        }
        if !typing
            && ui
                .ctx()
                .input(|input| input.key_pressed(egui::Key::ArrowRight))
        {
            self.edit_selected(EditAction::Nudge(nudge, 0.0), 0.0);
        }
        if !typing
            && ui
                .ctx()
                .input(|input| input.key_pressed(egui::Key::ArrowUp))
        {
            self.edit_selected(EditAction::Nudge(0.0, nudge), 0.0);
        }
        if !typing
            && ui
                .ctx()
                .input(|input| input.key_pressed(egui::Key::ArrowDown))
        {
            self.edit_selected(EditAction::Nudge(0.0, -nudge), 0.0);
        }
        if !typing
            && ui.ctx().input(|input| {
                input.key_pressed(egui::Key::Plus) || input.key_pressed(egui::Key::Equals)
            })
        {
            self.edit_selected(EditAction::Widen(1), 0.05);
        }
        if !typing && ui.ctx().input(|input| input.key_pressed(egui::Key::Minus)) {
            self.edit_selected(EditAction::Widen(-1), 0.05);
        }

        let ctx = ui.ctx().clone();
        let screen = ctx.content_rect();
        let pixels_per_point = ctx.pixels_per_point();
        let layout = self.layout.clone();
        let visible = layout.visible_rect(screen);
        self.fit_target = visible;
        self.fit_screen = screen;
        self.ppp = pixels_per_point;
        if self.last_screen != Some(screen) {
            self.last_screen = Some(screen);
            self.needs_fit = true;
        }
        if self.needs_fit && visible.width() > 1.0 {
            self.fit();
            self.needs_fit = false;
        }

        // The canvas and its grid live on the background layer, under every
        // panel and under the board callback.
        {
            let painter = ctx.layer_painter(egui::LayerId::background());
            painter.rect_filled(screen, 0.0, self.theme.background());
            self.paint_grid(&painter, screen);
        }

        self.canvas(ui, pixels_per_point);

        // Everything below floats above the canvas, so the board stays visible
        // under the chrome.
        let panel_frame = self.panel_frame();
        let outer = layout::CHROME_MARGIN;
        let gap = layout::CHROME_GAP;
        let stage = egui::Rect::from_min_max(
            egui::pos2(
                screen.min.x + outer,
                screen.min.y + outer + layout.topbar_h + gap + layout.toolbar_h + gap,
            ),
            egui::pos2(screen.max.x - outer, screen.max.y - outer),
        );
        let stage_height = stage.height().max(1.0);
        let left_width = layout.left.effective_width();
        let right_width = layout.right.effective_width();

        if !layout.left.collapsed {
            egui::Area::new(egui::Id::new("split-left"))
                .fixed_pos(egui::pos2(stage.min.x + left_width - 3.0, stage.min.y))
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(6.0, stage_height), egui::Sense::drag());
                    ui.painter().rect_filled(
                        rect,
                        0.0,
                        if response.hovered() || response.dragged() {
                            self.theme.accent_line()
                        } else {
                            egui::Color32::TRANSPARENT
                        },
                    );
                    if response.hovered() || response.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                    if response.dragged() {
                        let delta = ui.ctx().input(|input| input.pointer.delta().x);
                        self.layout.left.width =
                            (self.layout.left.width + delta).clamp(220.0, 520.0);
                    }
                });
        }
        if !layout.right.collapsed {
            egui::Area::new(egui::Id::new("split-right"))
                .fixed_pos(egui::pos2(
                    screen.max.x - outer - right_width - 3.0,
                    stage.min.y,
                ))
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(6.0, stage_height), egui::Sense::drag());
                    ui.painter().rect_filled(
                        rect,
                        0.0,
                        if response.hovered() || response.dragged() {
                            self.theme.accent_line()
                        } else {
                            egui::Color32::TRANSPARENT
                        },
                    );
                    if response.hovered() || response.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                    if response.dragged() {
                        let delta = ui.ctx().input(|input| input.pointer.delta().x);
                        self.layout.right.width =
                            (self.layout.right.width - delta).clamp(240.0, 560.0);
                    }
                });
        }

        egui::Area::new(egui::Id::new("topbar"))
            .fixed_pos(egui::pos2(screen.min.x + outer, screen.min.y + outer))
            .order(egui::Order::Middle)
            .show(&ctx, |ui| {
                ui.set_width((screen.width() - outer * 2.0).max(1.0));
                ui.set_height(layout.topbar_h);
                self.topbar_frame().show(ui, |ui| {
                    ui.spacing_mut().button_padding = egui::vec2(10.0, 5.0);
                    self.top_bar(ui);
                });
            });

        let toolbar_width = match layout.toolbar_width {
            ToolbarWidth::Full | ToolbarWidth::Strip => (screen.width() - outer * 2.0).max(1.0),
            ToolbarWidth::Left | ToolbarWidth::Centered => {
                980.0_f32.min(screen.width() - outer * 2.0)
            }
        };
        let toolbar_x = match layout.toolbar_width {
            ToolbarWidth::Centered => screen.min.x + (screen.width() - toolbar_width) * 0.5,
            _ => screen.min.x + outer,
        };
        egui::Area::new(egui::Id::new("toolbar"))
            .fixed_pos(egui::pos2(
                toolbar_x,
                screen.min.y + outer + layout.topbar_h + gap,
            ))
            .order(egui::Order::Middle)
            .show(&ctx, |ui| {
                ui.set_width(toolbar_width);
                ui.set_height(layout.toolbar_h);
                panel_frame.show(ui, |ui| self.toolbar(ui));
            });

        if !layout.left.collapsed {
            let status_height = 220.0_f32.min((stage_height - gap - 150.0).max(120.0));
            let left_height = self.left_height(stage_height, gap, status_height);
            egui::Area::new(egui::Id::new("layers"))
                .fixed_pos(stage.left_top())
                .order(egui::Order::Middle)
                .show(&ctx, |ui| {
                    ui.set_width(left_width);
                    ui.set_height(left_height);
                    panel_frame.show(ui, |ui| {
                        ui.set_min_height(left_height - 16.0);
                        match self.mode {
                            Mode::Analysis => self.analysis_panel(ui),
                            Mode::Panelize => self.panelize_panel(ui),
                            Mode::Aperture => self.aperture_panel(ui),
                            Mode::Component => self.component_panel(ui),
                            Mode::Stencil => self.stencil_panel(ui),
                            _ => self.layer_panel(ui),
                        }
                    });
                });

            let status_y = stage.max.y - status_height;
            egui::Area::new(egui::Id::new("cursor"))
                .fixed_pos(egui::pos2(stage.min.x, status_y))
                .order(egui::Order::Middle)
                .show(&ctx, |ui| {
                    ui.set_width(left_width);
                    ui.set_height(status_height);
                    panel_frame.show(ui, |ui| {
                        ui.set_min_height(status_height - 16.0);
                        self.status_panel(ui);
                    });
                });
        }

        if !layout.right.collapsed {
            let right_x = screen.max.x - outer - right_width;
            let table_wanted = self
                .table_height()
                .clamp(150.0, (stage_height - gap - 220.0).max(150.0));
            let right_height = self
                .inspector_height()
                .clamp(180.0, (stage_height - gap - table_wanted).max(180.0));
            egui::Area::new(egui::Id::new("inspector"))
                .fixed_pos(egui::pos2(right_x, stage.min.y))
                .order(egui::Order::Middle)
                .show(&ctx, |ui| {
                    ui.set_width(right_width);
                    ui.set_max_width(right_width);
                    ui.set_height(right_height);
                    panel_frame.show(ui, |ui| {
                        ui.set_width(right_width - 18.0);
                        egui::ScrollArea::vertical()
                            .id_salt("inspector-scroll")
                            .max_height(right_height - 16.0)
                            .max_width(right_width - 18.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                self.inspector_panel(ui);
                            });
                    });
                });

            let table_y = stage.max.y - table_wanted;
            let table_height = table_wanted;
            egui::Area::new(egui::Id::new("table"))
                .fixed_pos(egui::pos2(right_x, table_y))
                .order(egui::Order::Middle)
                .show(&ctx, |ui| {
                    ui.set_width(right_width);
                    ui.set_max_width(right_width);
                    ui.set_height(table_height);
                    panel_frame.show(ui, |ui| {
                        ui.set_width(right_width - 18.0);
                        egui::ScrollArea::vertical()
                            .id_salt("table-scroll")
                            .max_height(table_height - 16.0)
                            .max_width(right_width - 18.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                self.table_panel(ui);
                            });
                    });
                });
        }

        self.edge_stub(&ctx, screen, stage.min.y, true);
        self.edge_stub(&ctx, screen, stage.min.y, false);

        self.command_palette(ui.ctx());

        if self.show_help {
            self.help_window(ui.ctx());
        }

        if self.show_workspaces {
            self.workspaces_window(ui.ctx());
        }

        if self.show_aperture_editor {
            self.aperture_editor(ui.ctx());
        }

        if self.show_footprint_editor {
            self.footprint_editor(ui.ctx());
        }

        if self.show_stackup {
            self.stackup_window(ui.ctx());
        }

        if self.show_dfm {
            self.dfm_window(ui.ctx());
        }

        if self.show_tables {
            self.tables_window(ui.ctx());
        }

        if self.show_about {
            let mut open = true;
            egui::Window::new(self.localizer.tr("about-title"))
                .open(&mut open)
                .show(ui.ctx(), |ui| {
                    ui.label(format!("Etcharion {}", env!("CARGO_PKG_VERSION")));
                    ui.label(&self.adapter);
                    ui.label(format!(
                        "{} {}x{}",
                        self.localizer.tr("about-verify"),
                        self.lit_pixels.0,
                        self.lit_pixels.1
                    ));
                });
            self.show_about = open;
        }

        self.layout.theme = self.theme.name().to_owned();
        self.layout.mode = self.mode;
        self.layout.origin_mm = self.origin_mm;
        if self.layout != self.persisted {
            self.layout.save();
            self.persisted = self.layout.clone();
        }

        if let Some(limit) = self.exit_after
            && self.frames >= u64::from(limit)
        {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        ui.ctx().request_repaint();
    }

    fn on_exit(&mut self) {
        self.layout.save();
        let mut times = self.frame_times.clone();
        times.sort_unstable();
        let median = times
            .get(times.len() / 2)
            .copied()
            .unwrap_or(Duration::ZERO);
        let fps = if median.is_zero() {
            0.0
        } else {
            1.0 / median.as_secs_f64()
        };
        println!(
            "adapter: {}\nobjects: {}\ndrawn instances: {}\nframes: {}\nmedian frame: {:.3} ms ({:.1} fps)\nlit pixels: {}/{}\nD-code labels: {}",
            self.adapter,
            self.object_count,
            self.drawn_instances,
            self.frames,
            median.as_secs_f64() * 1_000.0,
            fps,
            self.lit_pixels.0,
            self.lit_pixels.1,
            self.labels_drawn,
        );
    }
}

struct BoardPaint {
    camera: Camera,
    size_points: [f32; 2],
    visible: Vec<bool>,
}

impl CallbackTrait for BoardPaint {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(gpu) = resources.get::<BoardGpu>() {
            let ppp = screen_descriptor.pixels_per_point;
            gpu.write_camera(
                queue,
                self.camera,
                [self.size_points[0] * ppp, self.size_points[1] * ppp],
            );
        }
        Vec::new()
    }

    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(gpu) = resources.get::<BoardGpu>() else {
            return;
        };
        let viewport = info.viewport_in_pixels();
        pass.set_viewport(
            viewport.left_px as f32,
            viewport.top_px as f32,
            viewport.width_px as f32,
            viewport.height_px as f32,
            0.0,
            1.0,
        );
        gpu.draw(pass, &self.visible);
    }
}
