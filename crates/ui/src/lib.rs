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
mod layout;
mod recipe;
mod workspace;

pub use layout::{Density, Layout, Mode, ToolbarWidth};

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
    camera: Camera,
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
            camera,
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

    /// Fits the board into the area the chrome leaves free.
    /// Draws a small cross where the snapped cursor will land.
    fn paint_snap_marker(&self, painter: &egui::Painter, rect: egui::Rect) {
        let Some(world) = self.cursor_mm else {
            return;
        };
        let scale = self.camera.scale / self.ppp.max(0.01);
        if scale <= 0.0 {
            return;
        }
        let position = egui::pos2(
            rect.center().x + (world[0] - self.camera.centre[0]) * scale,
            rect.center().y - (world[1] - self.camera.centre[1]) * scale,
        );
        if !rect.contains(position) {
            return;
        }
        let stroke = egui::Stroke::new(1.0, self.theme.accent_line());
        let guide = egui::Stroke::new(0.5, self.theme.accent_line().gamma_multiply(0.45));
        painter.line_segment(
            [
                egui::pos2(rect.left(), position.y),
                egui::pos2(rect.right(), position.y),
            ],
            guide,
        );
        painter.line_segment(
            [
                egui::pos2(position.x, rect.top()),
                egui::pos2(position.x, rect.bottom()),
            ],
            guide,
        );
        painter.circle_stroke(position, 4.0, stroke);
        painter.line_segment(
            [
                position + egui::vec2(-8.0, 0.0),
                position + egui::vec2(-4.0, 0.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                position + egui::vec2(4.0, 0.0),
                position + egui::vec2(8.0, 0.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                position + egui::vec2(0.0, -8.0),
                position + egui::vec2(0.0, -4.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                position + egui::vec2(0.0, 4.0),
                position + egui::vec2(0.0, 8.0),
            ],
            stroke,
        );
    }

    /// Applies object and grid snapping to a world position.
    ///
    /// Object snapping wins: a vertex within ten points is a stronger signal
    /// than a grid line. Grid snapping then rounds to the configured step.
    fn snap_world(&self, world: [f32; 2]) -> [f32; 2] {
        if self.snap_object {
            let tolerance_mm = 10.0 / self.camera.scale.max(0.000_1);
            let point = Point::new(
                Nm::new((world[0] * 1e6) as i64),
                Nm::new((world[1] * 1e6) as i64),
            );
            let tolerance_nm = (tolerance_mm * 1e6) as i64;
            if let Some(hit) =
                self.index
                    .pick(&self.board, point, tolerance_nm, &self.visible_flags())
                && let Some(layer) = self.board.layers.get(hit.layer)
                && let Some(object) = layer.objects.get(hit.object)
            {
                let mut nearest: Option<(i128, Point)> = None;
                for vertex in layer.object_points(object) {
                    let dx = i128::from(vertex.x.get()) - i128::from(point.x.get());
                    let dy = i128::from(vertex.y.get()) - i128::from(point.y.get());
                    let distance = dx * dx + dy * dy;
                    if distance <= i128::from(tolerance_nm) * i128::from(tolerance_nm)
                        && nearest.as_ref().is_none_or(|(old, _)| distance < *old)
                    {
                        nearest = Some((distance, *vertex));
                    }
                }
                if let Some((_, vertex)) = nearest {
                    return [vertex.x.get() as f32 / 1e6, vertex.y.get() as f32 / 1e6];
                }
            }
        }
        if self.snap_grid && self.snap_step_mm > 0.0 {
            let step = self.snap_step_mm;
            return [
                self.origin_mm[0] + ((world[0] - self.origin_mm[0]) / step).round() * step,
                self.origin_mm[1] + ((world[1] - self.origin_mm[1]) / step).round() * step,
            ];
        }
        world
    }

    /// Paints the extruded board solid with a simple orbit camera.
    fn paint_3d(&mut self, ui: &mut egui::Ui, rect: egui::Rect, response: &egui::Response) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, self.theme.background());

        if response.dragged() {
            let delta = ui.ctx().input(|input| input.pointer.delta());
            self.orbit_yaw += delta.x * 0.01;
            self.orbit_pitch = (self.orbit_pitch - delta.y * 0.01).clamp(-1.45, 1.45);
        }
        if response.hovered() {
            let scroll = ui.ctx().input(|input| input.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.orbit_zoom = (self.orbit_zoom * 1.001_5_f32.powf(scroll)).clamp(0.2, 8.0);
            }
        }

        let mut mesh = etcharion_project::export3d::envelope_mesh(&self.board);
        // A 1.6 mm board on a 100 mm panel is a line at preview scale; exaggerate
        // the thickness so the solid reads as a solid. The export keeps real z.
        for vertex in &mut mesh.vertices {
            vertex[2] *= 6.0;
        }
        if mesh.vertices.is_empty() {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                self.localizer.tr("panel-nothing"),
                egui::FontId::proportional(13.0),
                self.theme.text_tertiary(),
            );
            return;
        }

        let centre = mesh.vertices.iter().fold([0.0_f32; 3], |mut acc, vertex| {
            acc[0] += vertex[0] as f32;
            acc[1] += vertex[1] as f32;
            acc[2] += vertex[2] as f32;
            acc
        });
        let count = mesh.vertices.len() as f32;
        let centre = [centre[0] / count, centre[1] / count, centre[2] / count];

        let (sin_yaw, cos_yaw) = self.orbit_yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.orbit_pitch.sin_cos();
        let project = |vertex: [f64; 3]| -> ([f32; 2], f32) {
            let x = vertex[0] as f32 - centre[0];
            let y = vertex[1] as f32 - centre[1];
            let z = vertex[2] as f32 - centre[2];
            let x1 = x * cos_yaw - y * sin_yaw;
            let y1 = x * sin_yaw + y * cos_yaw;
            let y2 = y1 * cos_pitch - z * sin_pitch;
            let depth = y1 * sin_pitch + z * cos_pitch;
            ([x1, y2], depth)
        };

        let projected = mesh
            .vertices
            .iter()
            .map(|vertex| project(*vertex))
            .collect::<Vec<_>>();
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for (point, _) in &projected {
            min[0] = min[0].min(point[0]);
            min[1] = min[1].min(point[1]);
            max[0] = max[0].max(point[0]);
            max[1] = max[1].max(point[1]);
        }
        let width = (max[0] - min[0]).max(0.001);
        let height = (max[1] - min[1]).max(0.001);
        let scale =
            (rect.width() * 0.82 / width).min(rect.height() * 0.82 / height) * self.orbit_zoom;
        let centre_screen = rect.center();

        let to_screen = |point: [f32; 2]| -> egui::Pos2 {
            egui::pos2(
                centre_screen.x + (point[0] - (min[0] + max[0]) * 0.5) * scale,
                centre_screen.y - (point[1] - (min[1] + max[1]) * 0.5) * scale,
            )
        };

        let mut faces = mesh
            .triangles
            .iter()
            .map(|triangle| {
                let depth = (projected[triangle[0]].1
                    + projected[triangle[1]].1
                    + projected[triangle[2]].1)
                    / 3.0;
                (depth, triangle)
            })
            .collect::<Vec<_>>();
        faces.sort_by(|left, right| left.0.total_cmp(&right.0));

        let top = egui::Color32::from_rgb(58, 132, 104);
        let side = egui::Color32::from_rgb(38, 86, 70);
        let bottom = egui::Color32::from_rgb(27, 58, 50);
        for (index, (_, triangle)) in faces.iter().enumerate() {
            let points = [
                to_screen(projected[triangle[0]].0),
                to_screen(projected[triangle[1]].0),
                to_screen(projected[triangle[2]].0),
            ];
            let colour = if index < 2 {
                top
            } else if index >= faces.len().saturating_sub(2) {
                bottom
            } else {
                side
            };
            painter.add(egui::Shape::convex_polygon(
                points.to_vec(),
                colour,
                egui::Stroke::new(0.5, egui::Color32::from_black_alpha(90)),
            ));
        }

        painter.text(
            rect.left_top() + egui::vec2(12.0, 10.0),
            egui::Align2::LEFT_TOP,
            self.localizer.tr("panel-3d-hint"),
            egui::FontId::proportional(10.5),
            self.theme.text_tertiary(),
        );
    }

    /// Paints the scene grid under the board, in world millimetres.
    ///
    /// The spacing follows the zoom in a 1–2–5 ladder so lines stay 40–100
    /// points apart. Every fifth line is brighter, which is what makes the grid
    /// readable without a ruler.
    fn paint_grid(&self, painter: &egui::Painter, rect: egui::Rect) {
        let scale = self.camera.scale / self.ppp.max(0.01);
        if scale <= 0.0 {
            return;
        }
        // The grid is world geometry, not a screen-space aid: one fixed 1 mm
        // step. Zooming reveals more or fewer lines instead of changing the
        // pitch, which is what makes a grid trustworthy.
        let spacing = 1.0_f32;

        let half_w = rect.width() * 0.5 / scale;
        let half_h = rect.height() * 0.5 / scale;
        let [cx, cy] = self.camera.centre;
        let min_x = cx - half_w;
        let max_x = cx + half_w;
        let min_y = cy - half_h;
        let max_y = cy + half_h;

        let to_screen = |x: f32, y: f32| -> egui::Pos2 {
            egui::pos2(
                rect.center().x + (x - cx) * scale,
                rect.center().y - (y - cy) * scale,
            )
        };

        let [origin_x, origin_y] = self.origin_mm;
        let first_x = ((min_x - origin_x) / spacing).floor() as i64;
        let last_x = ((max_x - origin_x) / spacing).ceil() as i64;
        let first_y = ((min_y - origin_y) / spacing).floor() as i64;
        let last_y = ((max_y - origin_y) / spacing).ceil() as i64;
        if (last_x - first_x) > 4000 || (last_y - first_y) > 4000 {
            return;
        }

        let weak = egui::Color32::from_rgba_unmultiplied(126, 186, 188, 26);
        let strong = egui::Color32::from_rgba_unmultiplied(126, 186, 188, 64);
        for index in first_x..=last_x {
            let x = origin_x + index as f32 * spacing;
            let colour = if index % 10 == 0 { strong } else { weak };
            painter.line_segment(
                [to_screen(x, min_y), to_screen(x, max_y)],
                egui::Stroke::new(0.5, colour),
            );
        }
        for index in first_y..=last_y {
            let y = origin_y + index as f32 * spacing;
            let colour = if index % 10 == 0 { strong } else { weak };
            painter.line_segment(
                [to_screen(min_x, y), to_screen(max_x, y)],
                egui::Stroke::new(0.5, colour),
            );
        }

        let axis = egui::Color32::from_rgba_unmultiplied(251, 191, 36, 42);
        if min_x <= origin_x && max_x >= origin_x {
            painter.line_segment(
                [to_screen(origin_x, min_y), to_screen(origin_x, max_y)],
                egui::Stroke::new(0.8, axis),
            );
        }
        if min_y <= origin_y && max_y >= origin_y {
            painter.line_segment(
                [to_screen(min_x, origin_y), to_screen(max_x, origin_y)],
                egui::Stroke::new(0.8, axis),
            );
        }
    }

    fn fit(&mut self) {
        let target = self.fit_target;
        if target.width() <= 1.0 || target.height() <= 1.0 {
            self.camera = Camera::fit(self.bounds, self.viewport);
            self.fit_scale = self.camera.scale;
            return;
        }
        let ppp = self.ppp;
        let viewport = [target.width() * ppp, target.height() * ppp];
        let mut camera = Camera::fit(self.bounds, viewport);
        // The camera centres on the window, but the free area is off centre by
        // the difference between the two stacks.
        let screen = self.fit_screen;
        let dx = (target.center().x - screen.center().x) * ppp;
        let dy = (target.center().y - screen.center().y) * ppp;
        camera.centre[0] += dx / camera.scale;
        camera.centre[1] -= dy / camera.scale;
        self.camera = camera;
        self.fit_scale = self.camera.scale;
    }

    /// Fits the board into the whole window, under the chrome.
    fn fit_window(&mut self) {
        self.camera = Camera::fit(self.bounds, self.viewport);
    }

    /// Draws D-code labels for flashes in the viewport.
    ///
    /// Labels appear only when a millimetre is at least 25 points wide, which
    /// is the zoom where a pad actually has room for its D-code on screen. The
    /// index does the culling, so the cost scales with what is visible, not
    /// with the board.
    fn draw_labels(&mut self, ui: &egui::Ui, rect: egui::Rect, pixels_per_point: f32) {
        let points_per_mm = self.camera.scale / pixels_per_point;
        if points_per_mm < 25.0 {
            return;
        }

        let half = [
            rect.width() * pixels_per_point * 0.5 / self.camera.scale,
            rect.height() * pixels_per_point * 0.5 / self.camera.scale,
        ];
        let min = Point::new(
            Nm::new(((self.camera.centre[0] - half[0]) * 1_000_000.0) as i64),
            Nm::new(((self.camera.centre[1] - half[1]) * 1_000_000.0) as i64),
        );
        let max = Point::new(
            Nm::new(((self.camera.centre[0] + half[0]) * 1_000_000.0) as i64),
            Nm::new(((self.camera.centre[1] + half[1]) * 1_000_000.0) as i64),
        );

        let visible = self.visible_flags();
        let hits = self.index.query(
            &self.board,
            min,
            max,
            &visible,
            Some(ObjectKind::Flash),
            2000,
        );

        self.labels_drawn += hits.len() as u64;
        let painter = ui.painter();
        let painter = painter.clone();
        for hit in hits {
            let Some(layer) = self.board.layers.get(hit.layer) else {
                continue;
            };
            let Some(object) = layer.objects.get(hit.object) else {
                continue;
            };
            let Some(centre) = layer.object_points(object).first() else {
                continue;
            };
            let world = [
                centre.x.get() as f32 / 1_000_000.0,
                centre.y.get() as f32 / 1_000_000.0,
            ];
            let screen = egui::pos2(
                rect.min.x + (world[0] - self.camera.centre[0]) * points_per_mm,
                rect.min.y + (self.camera.centre[1] - world[1]) * points_per_mm,
            );
            if !rect.contains(screen) {
                continue;
            }
            let [r, g, b, _] = layer_colour(layer.kind, layer.side);
            painter.text(
                screen + egui::vec2(4.0, -2.0),
                egui::Align2::LEFT_BOTTOM,
                format!("D{}", object.aperture),
                egui::FontId::monospace(9.0),
                egui::Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8),
            );
        }
    }

    fn refresh_overlay(&mut self) {
        let mut lines: Vec<([f32; 2], [f32; 2])> = Vec::new();

        if let Some(hit) = self.selection
            && let Some(layer) = self.board.layers.get(hit.layer)
            && let Some(object) = layer.objects.get(hit.object)
            && let Some(bounds) = layer.object_bounds_geometry(object)
        {
            let min = [
                bounds.min().x.get() as f32 / 1_000_000.0,
                bounds.min().y.get() as f32 / 1_000_000.0,
            ];
            let max = [
                bounds.max().x.get() as f32 / 1_000_000.0,
                bounds.max().y.get() as f32 / 1_000_000.0,
            ];
            lines.push(([min[0], min[1]], [max[0], min[1]]));
            lines.push(([max[0], min[1]], [max[0], max[1]]));
            lines.push(([max[0], max[1]], [min[0], max[1]]));
            lines.push(([min[0], max[1]], [min[0], min[1]]));
        }

        if self.measure.len() == 2 {
            lines.push((self.measure[0], self.measure[1]));
        }

        let mut renderer = self.render_state.renderer.write();
        if let Some(gpu) = renderer.callback_resources.get_mut::<BoardGpu>() {
            gpu.set_overlay(&self.render_state.device, &self.render_state.queue, &lines);
        }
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

    /// Draws and edits the physical stackup, with an isometric preview.
    ///
    /// The preview is a diagram, not a render: the board outline is projected
    /// once and each row is a parallelogram at its own height. Editing sits
    /// above it, so a thickness change is visible in the same window.
    fn stackup_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_stackup;
        egui::Window::new(self.localizer.tr("action-stackup"))
            .open(&mut open)
            .default_size([600.0, 640.0])
            .show(ctx, |ui| {
                let total = self.board.stackup.total_thickness().get() as f64 / 1e6;
                ui.horizontal(|ui| {
                    ui.strong(format!("{total:.3} mm"));
                    ui.weak(format!(
                        "{} {}",
                        self.board.stackup.copper_count(),
                        self.localizer.tr("stackup-copper")
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(self.localizer.tr("action-rebuild")).clicked() {
                            self.board.stackup = etcharion_model::Stackup::auto_build(&self.board);
                        }
                    });
                });
                ui.separator();

                // Linked copper layers, captured before the rows borrow the
                // stackup mutably.
                let copper = self
                    .board
                    .layers
                    .iter()
                    .enumerate()
                    .filter(|(_, layer)| layer.kind == LayerKind::Copper)
                    .map(|(index, layer)| (index, layer.name.clone()))
                    .collect::<Vec<_>>();

                let mut remove = None;
                egui::ScrollArea::vertical()
                    .id_salt("stackup-scroll")
                    .max_height(220.0)
                    .show(ui, |ui| {
                        egui::Grid::new("stackup-edit")
                            .num_columns(5)
                            .striped(true)
                            .spacing([8.0, 4.0])
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(self.localizer.tr("stackup-kind"))
                                        .size(9.5),
                                );
                                ui.label(
                                    egui::RichText::new(self.localizer.tr("stackup-name"))
                                        .size(9.5),
                                );
                                ui.label(
                                    egui::RichText::new(self.localizer.tr("stackup-thickness"))
                                        .size(9.5),
                                );
                                ui.label(
                                    egui::RichText::new(self.localizer.tr("stackup-material"))
                                        .size(9.5),
                                );
                                ui.label("");
                                ui.end_row();

                                for (index, row) in self.board.stackup.layers.iter_mut().enumerate()
                                {
                                    let copper_row =
                                        row.kind == etcharion_model::StackupKind::Copper;
                                    ui.label(if copper_row { "Cu" } else { "FR-4" });

                                    if copper_row {
                                        let selected = row
                                            .layer_index
                                            .and_then(|layer| self.board.layers.get(layer))
                                            .map_or("—".to_owned(), |layer| layer.name.clone());
                                        egui::ComboBox::from_id_salt(("stackup-layer", index))
                                            .selected_text(egui::RichText::new(selected).size(10.5))
                                            .width(118.0)
                                            .show_ui(ui, |ui| {
                                                for (layer_index, name) in &copper {
                                                    ui.selectable_value(
                                                        &mut row.layer_index,
                                                        Some(*layer_index),
                                                        name,
                                                    );
                                                }
                                            });
                                    } else {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut row.name)
                                                .desired_width(118.0),
                                        );
                                    }

                                    let mut mm = row.thickness_nm as f64 / 1e6;
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut mm)
                                                .speed(0.005)
                                                .range(0.01..=10.0)
                                                .suffix(" mm"),
                                        )
                                        .changed()
                                    {
                                        row.thickness_nm = (mm * 1e6).round() as i64;
                                    }

                                    ui.add(
                                        egui::TextEdit::singleline(&mut row.material)
                                            .desired_width(84.0),
                                    );
                                    if ui.small_button("−").clicked() {
                                        remove = Some(index);
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                if let Some(index) = remove {
                    self.board.stackup.layers.remove(index);
                }

                ui.horizontal(|ui| {
                    if ui.button(self.localizer.tr("action-add-copper")).clicked() {
                        let used = self
                            .board
                            .stackup
                            .layers
                            .iter()
                            .filter_map(|row| row.layer_index)
                            .collect::<Vec<_>>();
                        if let Some((index, name)) =
                            copper.iter().find(|(index, _)| !used.contains(index))
                        {
                            self.board.stackup.layers.push(StackupLayer::copper(
                                name.clone(),
                                *index,
                                35_000,
                            ));
                        }
                    }
                    if ui
                        .button(self.localizer.tr("action-add-dielectric"))
                        .clicked()
                    {
                        let count = self.board.stackup.layers.len() + 1;
                        self.board.stackup.layers.push(StackupLayer::dielectric(
                            format!("Prepreg {count}"),
                            200_000,
                            "FR-4",
                        ));
                    }
                });

                let issues = self.board.stackup.validate(&self.board);
                if issues.is_empty() {
                    ui.colored_label(
                        egui::Color32::from_rgb(0x48, 0xd5, 0x97),
                        self.localizer.tr("stackup-clean"),
                    );
                } else {
                    for issue in &issues {
                        let text = match issue {
                            etcharion_model::StackupIssue::Thickness { name } => {
                                format!("{}: {name}", self.localizer.tr("stackup-issue-thickness"))
                            }
                            etcharion_model::StackupIssue::Link { name } => {
                                format!("{}: {name}", self.localizer.tr("stackup-issue-link"))
                            }
                            etcharion_model::StackupIssue::Duplicate { layer_index } => format!(
                                "{}: {}",
                                self.localizer.tr("stackup-issue-duplicate"),
                                layer_index
                            ),
                            etcharion_model::StackupIssue::DielectricLink { name } => {
                                format!("{}: {name}", self.localizer.tr("stackup-issue-dielectric"))
                            }
                        };
                        ui.colored_label(egui::Color32::from_rgb(0xf6, 0xc4, 0x53), text);
                    }
                }

                ui.separator();
                ui.label(
                    egui::RichText::new(self.localizer.tr("stackup-preview"))
                        .size(9.5)
                        .color(egui::Color32::from_gray(140)),
                );
                ui.separator();

                let bounds = self.bounds;
                let width = (bounds[2] - bounds[0]).max(0.1) as f64;
                let height = (bounds[3] - bounds[1]).max(0.1) as f64;
                let total = self.board.stackup.total_thickness().get().max(1) as f64 / 1e6;
                // The side wall is exaggerated, otherwise a 1.6 mm board on a
                // 200 mm panel is a line.
                let vertical = (height * 0.6).max(total * 12.0);

                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 240.0),
                    egui::Sense::hover(),
                );
                let painter = ui.painter_at(rect);
                let scale = (rect.width() as f64 * 0.55 / (width + height * 0.5))
                    .min(rect.height() as f64 * 0.7 / (height * 0.9 + vertical));

                let project = |x: f64, y: f64, z: f64| -> egui::Pos2 {
                    let sx = (x + y * 0.5) * scale;
                    let sy = (y * 0.45 - z) * scale;
                    egui::pos2(
                        rect.center().x + sx as f32 - (width * 0.75 * scale) as f32,
                        rect.center().y + sy as f32 + (vertical * 0.45 * scale) as f32,
                    )
                };

                let mut elevation = 0.0;
                for row in &self.board.stackup.layers {
                    let thickness = row.thickness_nm.max(0) as f64 / 1e6;
                    let bottom = elevation;
                    let top = elevation + thickness.max(total * 0.02) * 12.0;
                    let colour = match row.kind {
                        etcharion_model::StackupKind::Copper => {
                            let layer = row
                                .layer_index
                                .and_then(|index| self.board.layers.get(index));
                            match layer {
                                Some(layer) => {
                                    let [r, g, b, _] = layer_colour(layer.kind, layer.side);
                                    egui::Color32::from_rgb(
                                        (r * 255.0) as u8,
                                        (g * 255.0) as u8,
                                        (b * 255.0) as u8,
                                    )
                                }
                                None => egui::Color32::from_rgb(200, 140, 40),
                            }
                        }
                        etcharion_model::StackupKind::Dielectric => {
                            egui::Color32::from_rgb(70, 74, 82)
                        }
                    };

                    let corners = [
                        project(0.0, 0.0, top),
                        project(width, 0.0, top),
                        project(width, height, top),
                        project(0.0, height, top),
                    ];
                    let lower = [
                        project(0.0, 0.0, bottom),
                        project(width, 0.0, bottom),
                        project(width, height, bottom),
                        project(0.0, height, bottom),
                    ];
                    painter.add(egui::Shape::convex_polygon(
                        corners.to_vec(),
                        colour,
                        egui::Stroke::new(0.6, egui::Color32::from_black_alpha(120)),
                    ));
                    // Front edge, so rows read as slabs.
                    painter.add(egui::Shape::convex_polygon(
                        vec![lower[1], corners[1], corners[2], lower[2]],
                        colour.gamma_multiply(0.75),
                        egui::Stroke::NONE,
                    ));
                    elevation = top;
                }

                painter.text(
                    rect.left_bottom() + egui::vec2(8.0, -8.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("{total:.3} mm"),
                    egui::FontId::monospace(12.0),
                    egui::Color32::LIGHT_GRAY,
                );
            });
        self.show_stackup = open;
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

    /// The command palette: type, filter, run.
    fn command_palette(&mut self, ctx: &egui::Context) {
        if !self.palette_open {
            return;
        }

        let query = self.palette_query.trim().to_lowercase();
        let entries = self
            .palette_entries()
            .into_iter()
            .filter(|(label, hint, _)| {
                query.is_empty()
                    || label.to_lowercase().contains(&query)
                    || hint.to_lowercase().contains(&query)
            })
            .collect::<Vec<_>>();

        if ctx.input(|input| input.key_pressed(egui::Key::ArrowDown)) {
            self.palette_selection =
                (self.palette_selection + 1).min(entries.len().saturating_sub(1));
        }
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowUp)) {
            self.palette_selection = self.palette_selection.saturating_sub(1);
        }
        self.palette_selection = self.palette_selection.min(entries.len().saturating_sub(1));

        let mut chosen = None;
        let mut close = false;

        egui::Area::new(egui::Id::new("palette"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 96.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(egui::Color32::from_rgb(17, 23, 31))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(45, 53, 65)))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(520.0);

                        let response = ui.add_sized(
                            [520.0, 26.0],
                            egui::TextEdit::singleline(&mut self.palette_query)
                                .hint_text(self.localizer.tr("palette-hint")),
                        );
                        if self.palette_focus {
                            response.request_focus();
                            self.palette_focus = false;
                        }
                        if response.changed() {
                            self.palette_selection = 0;
                        }

                        ui.add_space(6.0);
                        egui::ScrollArea::vertical()
                            .max_height(300.0)
                            .show(ui, |ui| {
                                if entries.is_empty() {
                                    ui.weak(self.localizer.tr("palette-empty"));
                                    return;
                                }
                                for (index, (label, hint, action)) in entries.iter().enumerate() {
                                    let selected = index == self.palette_selection;
                                    let text = if hint.is_empty() {
                                        egui::RichText::new(label).size(13.0)
                                    } else {
                                        egui::RichText::new(format!("{label}    {hint}")).size(13.0)
                                    };
                                    if ui
                                        .add_sized(
                                            [520.0, 22.0],
                                            egui::Button::new(text)
                                                .selected(selected)
                                                .stroke(egui::Stroke::NONE)
                                                .corner_radius(egui::CornerRadius::same(4)),
                                        )
                                        .clicked()
                                    {
                                        chosen = Some(*action);
                                    }
                                }
                            });

                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(self.localizer.tr("palette-footer"))
                                .size(9.5)
                                .color(egui::Color32::from_rgb(117, 130, 148)),
                        );

                        if ui.input(|input| input.key_pressed(egui::Key::Enter))
                            && let Some((_, _, action)) = entries.get(self.palette_selection)
                        {
                            chosen = Some(*action);
                        }
                        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                            close = true;
                        }
                    });
            });

        if let Some(action) = chosen {
            close = true;
            self.run_palette_action(action);
        }
        if close {
            self.palette_open = false;
            self.palette_query.clear();
            self.palette_selection = 0;
            ctx.memory_mut(|memory| memory.surrender_focus(egui::Id::NULL));
        }
    }

    /// The help window: shortcuts and what each mode is for.
    fn help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_help;
        egui::Window::new(self.localizer.tr("action-help"))
            .open(&mut open)
            .default_size([560.0, 560.0])
            .show(ctx, |ui| {
                ui.strong(self.localizer.tr("help-shortcuts"));
                ui.separator();
                egui::Grid::new("help-keys")
                    .num_columns(2)
                    .striped(true)
                    .spacing([12.0, 3.0])
                    .show(ui, |ui| {
                        for (key, description) in [
                            ("V", "help-select"),
                            ("H", "help-pan"),
                            ("F", "help-fit"),
                            ("Shift+F", "help-fit-window"),
                            ("Ctrl+P", "help-palette"),
                            ("F1", "help-help"),
                            ("Ctrl+Z", "help-undo"),
                            ("Ctrl+Shift+Z", "help-redo"),
                            ("Delete", "help-delete"),
                            ("R / Shift+R", "help-rotate"),
                            ("X / Y", "help-mirror"),
                            ("Arrows", "help-nudge"),
                            ("+ / −", "help-widen"),
                            ("M", "help-measure"),
                            ("L", "help-labels"),
                            ("[ / ]", "help-collapse"),
                            ("Esc", "help-escape"),
                        ] {
                            ui.label(egui::RichText::new(key).monospace().size(10.5));
                            ui.label(self.localizer.tr(description));
                            ui.end_row();
                        }
                    });

                ui.add_space(10.0);
                ui.strong(self.localizer.tr("help-modes"));
                ui.separator();
                for mode in Mode::ALL {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(self.localizer.tr(mode.key())).strong());
                        ui.weak(self.localizer.tr(match mode {
                            Mode::Cam => "mode-cam-desc",
                            Mode::Panelize => "mode-panelize-desc",
                            Mode::Analysis => "mode-analysis-desc",
                            Mode::Aperture => "mode-aperture-desc",
                            Mode::Component => "mode-component-desc",
                            Mode::Stencil => "mode-stencil-desc",
                        }));
                    });
                }
            });
        self.show_help = open;
    }

    /// Saves, applies and deletes named workspaces.
    fn workspaces_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_workspaces;
        egui::Window::new(self.localizer.tr("action-workspaces"))
            .open(&mut open)
            .default_size([440.0, 360.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("panel-workspace-name"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.workspace_name).desired_width(180.0),
                    );
                    if ui
                        .button(self.localizer.tr("action-save-workspace"))
                        .clicked()
                    {
                        let name = if self.workspace_name.trim().is_empty() {
                            format!(
                                "{} {}",
                                self.localizer.tr("action-workspaces"),
                                self.workspaces.workspaces.len() + 1
                            )
                        } else {
                            self.workspace_name.trim().to_owned()
                        };
                        self.workspaces
                            .put(&name, self.layout.clone(), self.mode, self.theme);
                        self.workspace_name = name.clone();
                        self.saved = Some(format!(
                            "{}: {name}",
                            self.localizer.tr("status-workspace-saved")
                        ));
                    }
                });
                ui.separator();

                if self.workspaces.workspaces.is_empty() {
                    ui.weak(self.localizer.tr("workspace-empty"));
                    return;
                }

                let mut apply = None;
                let mut remove = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for workspace in &self.workspaces.workspaces {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&workspace.name).strong());
                            ui.weak(format!("{:?} · {:?}", workspace.mode, workspace.theme));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button(self.localizer.tr("action-delete-workspace"))
                                        .clicked()
                                    {
                                        remove = Some(workspace.name.clone());
                                    }
                                    if ui
                                        .small_button(self.localizer.tr("action-apply-workspace"))
                                        .clicked()
                                    {
                                        apply = Some(workspace.clone());
                                    }
                                },
                            );
                        });
                    }
                });

                if let Some(name) = remove {
                    self.workspaces.remove(&name);
                }
                if let Some(workspace) = apply {
                    self.layout = workspace.layout;
                    self.mode = workspace.mode;
                    self.theme = workspace.theme;
                    self.saved = Some(format!(
                        "{}: {}",
                        self.localizer.tr("action-apply-workspace"),
                        workspace.name
                    ));
                }
            });
        self.show_workspaces = open;
    }

    /// Builds a custom aperture and stores it in the project library.
    fn aperture_editor(&mut self, ctx: &egui::Context) {
        let mut open = self.show_aperture_editor;
        let mut close = false;
        egui::Window::new(self.localizer.tr("action-new-aperture"))
            .open(&mut open)
            .default_size([360.0, 260.0])
            .show(ctx, |ui| {
                egui::Grid::new("aperture-editor")
                    .num_columns(2)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(self.localizer.tr("stackup-name"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.aperture_name)
                                .desired_width(180.0),
                        );
                        ui.end_row();

                        ui.label(self.localizer.tr("aperture-shape"));
                        egui::ComboBox::from_id_salt("aperture-shape")
                            .selected_text(match self.aperture_shape {
                                ShapeChoice::Circle => self.localizer.tr("shape-circle"),
                                ShapeChoice::Rectangle => self.localizer.tr("shape-rectangle"),
                                ShapeChoice::Obround => self.localizer.tr("shape-obround"),
                                ShapeChoice::Rounded => self.localizer.tr("shape-rounded"),
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.aperture_shape,
                                    ShapeChoice::Circle,
                                    self.localizer.tr("shape-circle"),
                                );
                                ui.selectable_value(
                                    &mut self.aperture_shape,
                                    ShapeChoice::Rectangle,
                                    self.localizer.tr("shape-rectangle"),
                                );
                                ui.selectable_value(
                                    &mut self.aperture_shape,
                                    ShapeChoice::Obround,
                                    self.localizer.tr("shape-obround"),
                                );
                                ui.selectable_value(
                                    &mut self.aperture_shape,
                                    ShapeChoice::Rounded,
                                    self.localizer.tr("shape-rounded"),
                                );
                            });
                        ui.end_row();

                        if self.aperture_shape != ShapeChoice::Circle {
                            ui.label(self.localizer.tr("panel-width"));
                            ui.add(
                                egui::DragValue::new(&mut self.aperture_width_mm)
                                    .speed(0.01)
                                    .range(0.05..=20.0)
                                    .suffix(" mm"),
                            );
                            ui.end_row();

                            ui.label(self.localizer.tr("panel-height"));
                            ui.add(
                                egui::DragValue::new(&mut self.aperture_height_mm)
                                    .speed(0.01)
                                    .range(0.05..=20.0)
                                    .suffix(" mm"),
                            );
                            ui.end_row();
                        }

                        if matches!(
                            self.aperture_shape,
                            ShapeChoice::Circle | ShapeChoice::Rounded
                        ) {
                            ui.label(if self.aperture_shape == ShapeChoice::Circle {
                                self.localizer.tr("panel-diameter")
                            } else {
                                self.localizer.tr("panel-radius")
                            });
                            let value = if self.aperture_shape == ShapeChoice::Circle {
                                &mut self.aperture_width_mm
                            } else {
                                &mut self.aperture_radius_mm
                            };
                            ui.add(
                                egui::DragValue::new(value)
                                    .speed(0.01)
                                    .range(0.01..=10.0)
                                    .suffix(" mm"),
                            );
                            ui.end_row();
                        }
                    });

                ui.separator();
                if ui.button(self.localizer.tr("action-add-library")).clicked() {
                    let nm = |value: f32| Nm::new((f64::from(value) * 1e6).round() as i64);
                    let shape = match self.aperture_shape {
                        ShapeChoice::Circle => etcharion_model::ApertureShape::Circle {
                            diameter: nm(self.aperture_width_mm),
                        },
                        ShapeChoice::Rectangle => etcharion_model::ApertureShape::Rectangle {
                            width: nm(self.aperture_width_mm),
                            height: nm(self.aperture_height_mm),
                        },
                        ShapeChoice::Obround => etcharion_model::ApertureShape::Obround {
                            width: nm(self.aperture_width_mm),
                            height: nm(self.aperture_height_mm),
                        },
                        ShapeChoice::Rounded => etcharion_model::ApertureShape::RoundedRectangle {
                            width: nm(self.aperture_width_mm),
                            height: nm(self.aperture_height_mm),
                            radius: nm(self.aperture_radius_mm),
                            rotation: etcharion_model::Deg::ZERO,
                        },
                    };
                    let name = if self.aperture_name.trim().is_empty() {
                        "Custom pad".to_owned()
                    } else {
                        self.aperture_name.trim().to_owned()
                    };
                    let id = etcharion_ops::add_aperture(&mut self.board.library, &name, &shape);
                    self.library_selection = Some(id);
                    self.mode = Mode::Aperture;
                    close = true;
                }
            });
        self.show_aperture_editor = open && !close;
    }

    /// Builds a footprint from pad rows and stores it in the project library.
    fn footprint_editor(&mut self, ctx: &egui::Context) {
        let mut open = self.show_footprint_editor;
        let mut close = false;
        egui::Window::new(self.localizer.tr("action-new-footprint"))
            .open(&mut open)
            .default_size([420.0, 380.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("stackup-name"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.footprint_name).desired_width(180.0),
                    );
                });
                ui.separator();

                egui::Grid::new("footprint-pads")
                    .num_columns(4)
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label("X");
                        ui.label("Y");
                        ui.label(self.localizer.tr("panel-diameter"));
                        ui.label("");
                        ui.end_row();
                        let mut remove = None;
                        for (index, pad) in self.footprint_pads.iter_mut().enumerate() {
                            ui.add(
                                egui::DragValue::new(&mut pad[0])
                                    .speed(0.01)
                                    .range(-50.0..=50.0)
                                    .suffix(" mm"),
                            );
                            ui.add(
                                egui::DragValue::new(&mut pad[1])
                                    .speed(0.01)
                                    .range(-50.0..=50.0)
                                    .suffix(" mm"),
                            );
                            ui.add(
                                egui::DragValue::new(&mut pad[2])
                                    .speed(0.01)
                                    .range(0.05..=10.0)
                                    .suffix(" mm"),
                            );
                            if ui.small_button("−").clicked() {
                                remove = Some(index);
                            }
                            ui.end_row();
                        }
                        if let Some(index) = remove {
                            self.footprint_pads.remove(index);
                        }
                    });

                if ui.button(self.localizer.tr("action-add-pad")).clicked() {
                    self.footprint_pads.push([0.0, 0.0, 0.6]);
                }

                ui.separator();
                if ui.button(self.localizer.tr("action-add-library")).clicked() {
                    let pads = self
                        .footprint_pads
                        .iter()
                        .map(|pad| etcharion_ops::FootprintPad {
                            x_nm: (f64::from(pad[0]) * 1e6).round() as i64,
                            y_nm: (f64::from(pad[1]) * 1e6).round() as i64,
                            diameter_nm: (f64::from(pad[2]) * 1e6).round() as i64,
                        })
                        .collect::<Vec<_>>();
                    let name = if self.footprint_name.trim().is_empty() {
                        "Footprint".to_owned()
                    } else {
                        self.footprint_name.trim().to_owned()
                    };
                    let id = etcharion_ops::add_footprint(&mut self.board.library, &name, &pads);
                    self.library_selection = Some(id);
                    self.mode = Mode::Component;
                    close = true;
                }
            });
        self.show_footprint_editor = open && !close;
    }

    fn dfm_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_dfm;
        egui::Window::new(self.localizer.tr("action-dfm"))
            .open(&mut open)
            .default_size([620.0, 420.0])
            .show(ctx, |ui| {
                if self.job == Some(JobKind::Dfm) {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(self.localizer.tr("job-running-dfm"));
                    });
                    ui.separator();
                }
                let Some(report) = self.dfm.as_ref() else {
                    return;
                };
                ui.label(format!(
                    "{}: {} findings",
                    report.profile,
                    report.findings.len()
                ));
                ui.separator();
                let mut jump: Option<[i64; 2]> = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Grid::new("dfm").striped(true).show(ui, |ui| {
                        for finding in &report.findings {
                            if ui.button(format!("{:?}", finding.severity)).clicked() {
                                jump = Some(finding.position_nm);
                            }
                            ui.label(&finding.rule);
                            ui.label(&finding.layer);
                            ui.label(format!(
                                "{:.4} / {:.4} mm",
                                finding.measured_nm as f64 / 1e6,
                                finding.limit_nm as f64 / 1e6
                            ));
                            ui.label(&finding.message);
                            ui.end_row();
                        }
                    });
                });
                if let Some(position) = jump {
                    self.camera.centre = [position[0] as f32 / 1e6, position[1] as f32 / 1e6];
                    self.camera.scale = self.camera.scale.max(40.0);
                }
            });
        self.show_dfm = open;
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

    fn tables_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_tables;
        egui::Window::new(self.localizer.tr("action-tables"))
            .open(&mut open)
            .default_size([520.0, 420.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.tables_tab, 0, self.localizer.tr("tab-layers"));
                    ui.selectable_value(
                        &mut self.tables_tab,
                        1,
                        self.localizer.tr("tab-apertures"),
                    );
                });
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.tables_tab == 0 {
                        egui::Grid::new("layers").striped(true).show(ui, |ui| {
                            for layer in &self.layers {
                                ui.label(&layer.name);
                                ui.label(format!("{:?}", layer.kind));
                                ui.label(format!("{:?}", layer.side));
                                ui.label(format!("{}", layer.objects));
                                ui.end_row();
                            }
                        });
                    } else {
                        egui::Grid::new("apertures").striped(true).show(ui, |ui| {
                            for layer in &self.layers {
                                for (code, count) in &layer.apertures {
                                    ui.label(&layer.name);
                                    ui.label(format!("D{code}"));
                                    ui.label(format!("{count}"));
                                    ui.end_row();
                                }
                            }
                        });
                    }
                });
            });
        self.show_tables = open;
    }

    fn visible_flags(&self) -> Vec<bool> {
        self.layers.iter().map(|layer| layer.visible).collect()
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

    /// Menus, project identity, process state and the mode chips.
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        ui.horizontal_centered(|ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(self.localizer.tr("menu-file"), |ui| {
                    if ui.button(self.localizer.tr("action-save")).clicked() {
                        self.save_project();
                    }
                    ui.separator();
                    if ui.button(self.localizer.tr("action-quit")).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button(self.localizer.tr("menu-edit"), |ui| {
                    if ui.button(self.localizer.tr("action-undo")).clicked()
                        && self.history.undo(&mut self.board).is_some()
                    {
                        self.rebuild();
                    }
                    if ui.button(self.localizer.tr("action-redo")).clicked()
                        && self.history.redo(&mut self.board).is_some()
                    {
                        self.rebuild();
                    }
                });
                ui.menu_button(self.localizer.tr("menu-tools"), |ui| {
                    if ui.button(self.localizer.tr("action-dfm")).clicked() {
                        self.run_dfm();
                    }
                    if ui.button(self.localizer.tr("action-stackup")).clicked() {
                        self.show_stackup = true;
                    }
                    if ui.button(self.localizer.tr("action-workspaces")).clicked() {
                        self.show_workspaces = true;
                    }
                });
                ui.menu_button(self.localizer.tr("menu-view"), |ui| {
                    for (width, key) in [
                        (ToolbarWidth::Full, "toolbar-full"),
                        (ToolbarWidth::Left, "toolbar-left"),
                        (ToolbarWidth::Centered, "toolbar-centred"),
                    ] {
                        if ui
                            .selectable_label(
                                self.layout.toolbar_width == width,
                                self.localizer.tr(key),
                            )
                            .clicked()
                        {
                            self.layout.toolbar_width = width;
                        }
                    }
                    ui.separator();
                    if ui
                        .selectable_label(
                            self.layout.density == Density::Labels,
                            self.localizer.tr("density-labels"),
                        )
                        .clicked()
                    {
                        self.layout.density = Density::Labels;
                    }
                    if ui
                        .selectable_label(
                            self.layout.density == Density::Icons,
                            self.localizer.tr("density-icons"),
                        )
                        .clicked()
                    {
                        self.layout.density = Density::Icons;
                    }
                    ui.separator();
                    ui.checkbox(&mut self.show_labels, self.localizer.tr("action-labels"));
                    if ui
                        .button(self.localizer.tr("action-reset-layout"))
                        .clicked()
                    {
                        let theme = self.theme;
                        self.layout = Layout::default();
                        self.theme = theme;
                    }
                    ui.separator();
                    if ui.button(self.localizer.tr("action-workspaces")).clicked() {
                        self.show_workspaces = true;
                    }
                });
                ui.menu_button(self.localizer.tr("menu-help"), |ui| {
                    if ui.button(self.localizer.tr("action-help")).clicked() {
                        self.show_help = true;
                    }
                    if ui.button(self.localizer.tr("action-about")).clicked() {
                        self.show_about = true;
                    }
                });
            });

            if rect.width() > 1180.0 {
                let title = self.title.clone();
                let galley = ui.painter().layout_no_wrap(
                    title,
                    egui::FontId::proportional(13.0),
                    self.theme.text(),
                );
                let origin = egui::pos2(
                    rect.center().x - galley.size().x * 0.5,
                    rect.center().y - galley.size().y * 0.5,
                );
                ui.painter().galley(origin, galley, self.theme.text());
                ui.painter().circle_filled(
                    egui::pos2(origin.x - 10.0, rect.center().y),
                    2.5,
                    self.theme.ok(),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let theme = self.theme;
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(if theme == Theme::Light {
                                "Night"
                            } else {
                                "Day"
                            })
                            .size(9.5),
                        )
                        .frame(false),
                    )
                    .on_hover_text(self.localizer.tr("action-theme"))
                    .clicked()
                {
                    self.theme = theme.next();
                }

                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(if self.view3d { "3D" } else { "2D" }).size(9.5),
                        )
                        .fill(if self.view3d {
                            self.theme.accent_soft()
                        } else {
                            egui::Color32::TRANSPARENT
                        })
                        .stroke(if self.view3d {
                            egui::Stroke::new(1.0, self.theme.accent_line())
                        } else {
                            egui::Stroke::NONE
                        })
                        .corner_radius(4)
                        .min_size(egui::vec2(26.0, 22.0)),
                    )
                    .clicked()
                {
                    self.view3d = !self.view3d;
                }

                for mode in Mode::ALL.iter().rev() {
                    self.mode_chip(ui, *mode);
                }

                self.dfm_badge(ui);
            });
        });
    }

    /// One compact mode chip.
    fn mode_chip(&mut self, ui: &mut egui::Ui, mode: Mode) {
        let selected = self.mode == mode;
        let text = egui::RichText::new(self.localizer.tr(mode.short_key()))
            .size(11.5)
            .strong()
            .color(if selected {
                self.theme.accent_strong()
            } else {
                self.theme.text_secondary()
            });
        let response = ui.add(
            egui::Button::new(text)
                .fill(if selected {
                    self.theme.accent_soft()
                } else {
                    egui::Color32::TRANSPARENT
                })
                .stroke(if selected {
                    egui::Stroke::new(1.0, self.theme.accent_line())
                } else {
                    egui::Stroke::NONE
                })
                .corner_radius(4)
                .min_size(egui::vec2(44.0, 26.0)),
        );
        if response
            .on_hover_text(self.localizer.tr(mode.key()))
            .clicked()
        {
            self.mode = mode;
        }
    }

    /// The DFM chip: warning count when a report exists, a quiet label before.
    fn dfm_badge(&mut self, ui: &mut egui::Ui) {
        let (label, colour, fill, line) = match &self.dfm {
            Some(report) => {
                let warnings = report.count(etcharion_dfm::Severity::Warning);
                let errors = report.count(etcharion_dfm::Severity::Error);
                if errors > 0 {
                    (
                        format!("DFM · {errors} ERR"),
                        self.theme.danger(),
                        egui::Color32::from_rgba_unmultiplied(0xfb, 0x7d, 0x8e, 26),
                        egui::Color32::from_rgba_unmultiplied(0xfb, 0x7d, 0x8e, 90),
                    )
                } else if warnings > 0 {
                    (
                        format!("DFM · {warnings} WARN"),
                        self.theme.warn(),
                        egui::Color32::from_rgba_unmultiplied(0xf6, 0xc4, 0x53, 24),
                        egui::Color32::from_rgba_unmultiplied(0xf6, 0xc4, 0x53, 86),
                    )
                } else {
                    (
                        "DFM · OK".to_owned(),
                        self.theme.ok(),
                        egui::Color32::TRANSPARENT,
                        self.theme.panel_stroke(),
                    )
                }
            }
            None => (
                "DFM".to_owned(),
                self.theme.text_tertiary(),
                egui::Color32::TRANSPARENT,
                self.theme.panel_stroke(),
            ),
        };

        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new(label)
                        .size(9.5)
                        .monospace()
                        .color(colour),
                )
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, line))
                .corner_radius(4)
                .min_size(egui::vec2(0.0, 22.0)),
            )
            .clicked()
        {
            self.mode = Mode::Analysis;
            if self.dfm.is_none() {
                self.run_dfm();
                self.show_dfm = false;
            }
        }
    }

    /// The contextual toolbar for the current mode.
    ///
    /// CAM keeps the five-stage preparation ribbon because that is its whole
    /// workflow. Every other mode gets only the actions it owns, which is the
    /// point of a contextual toolbar: no dead buttons from another workspace.
    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let wide = ui.available_width() > 1180.0;
        ui.horizontal_centered(|ui| {
            for tool in [ToolMode::Select, ToolMode::Pan, ToolMode::Measure] {
                let active = self.tool_mode == tool;
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr(tool.key()))
                                .size(11.0)
                                .color(if active {
                                    self.theme.accent_strong()
                                } else {
                                    self.theme.text_secondary()
                                }),
                        )
                        .fill(if active {
                            self.theme.accent_soft()
                        } else {
                            egui::Color32::TRANSPARENT
                        })
                        .stroke(if active {
                            egui::Stroke::new(1.0, self.theme.accent_line())
                        } else {
                            egui::Stroke::NONE
                        })
                        .corner_radius(4)
                        .min_size(egui::vec2(0.0, 28.0)),
                    )
                    .clicked()
                {
                    self.tool_mode = tool;
                }
            }
            ui.separator();
            if self.mode == Mode::Cam {
                let stages = [
                    ("stage-import", Mode::Cam),
                    ("stage-dfm", Mode::Analysis),
                    ("stage-etch", Mode::Cam),
                    ("stage-panel", Mode::Panelize),
                    ("stage-output", Mode::Cam),
                ];
                for (index, (key, mode)) in stages.iter().enumerate() {
                    let active = self.cam_stage == index;
                    let state = self.stage_state(index);
                    let text = egui::RichText::new(format!(
                        "{:02}  {}  {state}",
                        index + 1,
                        self.localizer.tr(key)
                    ))
                    .size(11.0)
                    .color(if active {
                        self.theme.accent_strong()
                    } else {
                        self.theme.text_secondary()
                    });
                    if ui
                        .add(
                            egui::Button::new(text)
                                .fill(if active {
                                    self.theme.accent_soft()
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .stroke(if active {
                                    egui::Stroke::new(1.0, self.theme.accent_line())
                                } else {
                                    egui::Stroke::NONE
                                })
                                .corner_radius(4)
                                .min_size(egui::vec2(0.0, 30.0)),
                        )
                        .clicked()
                    {
                        self.cam_stage = index;
                        self.mode = *mode;
                    }
                }
                ui.separator();
            } else {
                ui.label(
                    egui::RichText::new(self.localizer.tr(self.mode.key()).to_uppercase())
                        .size(11.0)
                        .strong()
                        .color(self.theme.accent_strong()),
                );
                ui.separator();
            }

            let tools = Self::tools_for(self.mode);
            let mut actions = tools.to_vec();
            if !wide {
                actions.retain(|tool| {
                    matches!(
                        tool,
                        Tool::Fit | Tool::Dfm | Tool::Undo | Tool::Redo | Tool::BuildPanel
                    )
                });
            }
            for tool in actions {
                let enabled = self.tool_enabled(tool);
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr(tool.key())).size(11.0),
                        )
                        .fill(if self.tool_active(tool) {
                            self.theme.accent_soft()
                        } else {
                            egui::Color32::TRANSPARENT
                        })
                        .stroke(if self.tool_active(tool) {
                            egui::Stroke::new(1.0, self.theme.accent_line())
                        } else {
                            egui::Stroke::NONE
                        })
                        .corner_radius(4)
                        .min_size(egui::vec2(0.0, 28.0)),
                    )
                    .clicked()
                {
                    self.run_tool(tool);
                }
            }

            if !wide {
                ui.menu_button(
                    egui::RichText::new(self.localizer.tr("action-more")).size(11.0),
                    |ui| {
                        for tool in Self::tools_for(self.mode) {
                            if ui.button(self.localizer.tr(tool.key())).clicked() {
                                self.run_tool(*tool);
                                ui.close();
                            }
                        }
                        ui.checkbox(&mut self.show_labels, self.localizer.tr("action-labels"));
                    },
                );
            }

            if wide {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::NONE
                        .fill(self.theme.field())
                        .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
                        .corner_radius(egui::CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(5.0, 5.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter()
                                    .circle_filled(rect.center(), 2.5, self.theme.accent());
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} · {} · {}",
                                        self.layers.len(),
                                        self.localizer.tr("panel-layers").to_lowercase(),
                                        if self.units_mil { "mil" } else { "mm" }
                                    ))
                                    .size(9.5)
                                    .monospace()
                                    .color(self.theme.text_secondary()),
                                );
                            });
                        });
                });
            }
        });
    }

    fn tools_for(mode: Mode) -> &'static [Tool] {
        match mode {
            Mode::Cam => &[
                Tool::Fit,
                Tool::FitWindow,
                Tool::Pour,
                Tool::Dfm,
                Tool::Undo,
                Tool::Redo,
                Tool::Stackup,
                Tool::Tables,
                Tool::Labels,
            ],
            Mode::Panelize => &[
                Tool::Fit,
                Tool::BuildPanel,
                Tool::Dfm,
                Tool::Undo,
                Tool::Redo,
            ],
            Mode::Analysis => &[
                Tool::Dfm,
                Tool::ExtractNets,
                Tool::Fit,
                Tool::FitWindow,
                Tool::Tables,
            ],
            Mode::Aperture => &[Tool::Collect, Tool::NewAperture, Tool::Apply, Tool::Fit],
            Mode::Component => &[Tool::NewFootprint, Tool::AddSample, Tool::Apply, Tool::Fit],
            Mode::Stencil => &[Tool::GeneratePaste, Tool::SaveRecipe, Tool::Fit],
        }
    }

    fn tool_enabled(&self, tool: Tool) -> bool {
        match tool {
            Tool::Undo => self.history.depth() > 0,
            Tool::Redo => self.history.redo_depth() > 0,
            Tool::Apply => self.library_selection.is_some(),
            _ => true,
        }
    }

    fn tool_active(&self, tool: Tool) -> bool {
        match tool {
            Tool::Labels => self.show_labels,
            Tool::Dfm => self.job == Some(JobKind::Dfm),
            Tool::ExtractNets => self.job == Some(JobKind::Nets),
            _ => false,
        }
    }

    fn run_tool(&mut self, tool: Tool) {
        match tool {
            Tool::Fit => self.fit(),
            Tool::FitWindow => self.fit_window(),
            Tool::Pour => self.pour(),
            Tool::Dfm => self.run_dfm(),
            Tool::Stackup => self.show_stackup = true,
            Tool::Tables => self.show_tables = true,
            Tool::Labels => self.show_labels = !self.show_labels,
            Tool::Undo => {
                if self.history.undo(&mut self.board).is_some() {
                    self.rebuild();
                }
            }
            Tool::Redo => {
                if self.history.redo(&mut self.board).is_some() {
                    self.rebuild();
                }
            }
            Tool::BuildPanel => self.build_panel(),
            Tool::Collect => {
                let added = etcharion_ops::collect_apertures(&mut self.board);
                self.saved = Some(format!("+{added}"));
            }
            Tool::NewAperture => self.show_aperture_editor = true,
            Tool::NewFootprint => self.show_footprint_editor = true,
            Tool::AddSample => {
                let pads = [
                    etcharion_ops::FootprintPad {
                        x_nm: -500_000,
                        y_nm: 0,
                        diameter_nm: 600_000,
                    },
                    etcharion_ops::FootprintPad {
                        x_nm: 500_000,
                        y_nm: 0,
                        diameter_nm: 600_000,
                    },
                ];
                let id = etcharion_ops::add_footprint(&mut self.board.library, "0603", &pads);
                self.library_selection = Some(id);
                self.component_selection = None;
            }
            Tool::Apply => self.apply_library_item(),
            Tool::GeneratePaste => self.build_paste(),
            Tool::SaveRecipe => self.save_stencil_recipe(),
            Tool::ExtractNets => self.extract_nets(),
        }
    }

    fn apply_library_item(&mut self) {
        let Some(id) = self.library_selection.clone() else {
            return;
        };
        match self.target_layer() {
            Some(layer) if self.mode == Mode::Aperture => {
                if etcharion_ops::apply_aperture(&mut self.board, layer, &id).is_ok() {
                    self.rebuild();
                }
            }
            Some(layer) => {
                let centre = self
                    .board
                    .bounds()
                    .map_or(Point::ORIGIN, |bounds| bounds.centre());
                if etcharion_ops::place_footprint(&mut self.board, layer, &id, centre).is_ok() {
                    self.rebuild();
                }
            }
            None => {}
        }
    }

    fn build_panel(&mut self) {
        match etcharion_ops::panelize(&self.board, &self.panel_spec) {
            Ok((board, summary)) => {
                self.board = board;
                self.panel_summary = Some(summary);
                self.selection = None;
                self.component_selection = None;
                self.rebuild();
                self.run_dfm();
            }
            Err(error) => self.saved = Some(format!("panel: {error}")),
        }
    }

    fn build_paste(&mut self) {
        let expansion = (f64::from(self.stencil_expansion_mm) * 1e6) as i64;
        let thickness = (f64::from(self.stencil_thickness_mm) * 1e6) as i64;
        match etcharion_ops::generate_paste(&mut self.board, expansion, thickness) {
            Ok(summary) => {
                self.stencil = Some(summary);
                self.rebuild();
            }
            Err(error) => self.saved = Some(format!("stencil: {error}")),
        }
    }

    fn save_stencil_recipe(&mut self) {
        let name = if self.recipe_name.trim().is_empty() {
            format!("Recipe {}", self.recipes.recipes.len() + 1)
        } else {
            self.recipe_name.trim().to_owned()
        };
        self.recipes.put(StencilRecipe {
            name: name.clone(),
            expansion_mm: self.stencil_expansion_mm,
            thickness_mm: self.stencil_thickness_mm,
        });
        self.recipe_name = name;
    }

    /// The live state of one preparation stage.
    fn stage_state(&self, index: usize) -> String {
        match index {
            0 => format!("{}", self.layers.len()),
            1 => match &self.dfm {
                _ if self.job == Some(JobKind::Dfm) => "…".to_owned(),
                Some(report) => {
                    let warnings = report.count(etcharion_dfm::Severity::Warning);
                    if warnings > 0 {
                        format!("{warnings}")
                    } else {
                        "OK".to_owned()
                    }
                }
                None => "—".to_owned(),
            },
            2 => {
                if self.film_offset_mm.abs() < 1e-6 {
                    "0µm".to_owned()
                } else {
                    format!("{:+.0}µm", self.film_offset_mm * 1000.0)
                }
            }
            3 => self.panel_summary.map_or_else(
                || "—".to_owned(),
                |summary| format!("{}-up", summary.instances),
            ),
            _ => format!("{}", self.sources.len().max(1)),
        }
    }

    /// Bottom-left: pointer, DFM state, zoom and engine figures.
    fn status_panel(&mut self, ui: &mut egui::Ui) {
        let scale = if self.units_mil { 1.0 / 25.4 } else { 1.0 };
        let unit = if self.units_mil { "mil" } else { "mm" };
        let cursor_relative = self
            .cursor_mm
            .map(|[x, y]| [x - self.origin_mm[0], y - self.origin_mm[1]]);

        match cursor_relative {
            Some([x, y]) => {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("X")
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(format!("{:.3}", x * scale))
                            .size(13.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Y")
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(format!("{:.3}", y * scale))
                            .size(13.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                    ui.label(
                        egui::RichText::new(unit)
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                });
            }
            None => {
                ui.label(
                    egui::RichText::new("X —   Y —")
                        .size(12.0)
                        .monospace()
                        .color(self.theme.text_tertiary()),
                );
            }
        }

        ui.separator();

        match &self.dfm {
            _ if self.job == Some(JobKind::Dfm) => {
                ui.label(
                    egui::RichText::new(self.localizer.tr("job-running-dfm"))
                        .size(10.0)
                        .color(self.theme.warn()),
                );
            }
            Some(report) => {
                let warnings = report.count(etcharion_dfm::Severity::Warning);
                let errors = report.count(etcharion_dfm::Severity::Error);
                ui.label(
                    egui::RichText::new(format!(
                        "DFM · {warnings} warn · {errors} err · {} rules",
                        report.findings.len()
                    ))
                    .size(10.0)
                    .color(if errors > 0 {
                        self.theme.danger()
                    } else if warnings > 0 {
                        self.theme.warn()
                    } else {
                        self.theme.ok()
                    }),
                );
            }
            None => {
                ui.label(
                    egui::RichText::new(self.localizer.tr("panel-run-dfm"))
                        .size(10.0)
                        .color(self.theme.text_tertiary()),
                );
            }
        }

        ui.separator();

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-snap"))
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
            if ui
                .selectable_label(self.snap_grid, self.localizer.tr("panel-grid"))
                .on_hover_text(self.localizer.tr("panel-snap-grid"))
                .clicked()
            {
                self.snap_grid = !self.snap_grid;
            }
            if ui
                .selectable_label(
                    self.snap_object,
                    self.localizer.tr("panel-snap-object-short"),
                )
                .on_hover_text(self.localizer.tr("panel-snap-object"))
                .clicked()
            {
                self.snap_object = !self.snap_object;
            }
            ui.add(
                egui::DragValue::new(&mut self.snap_step_mm)
                    .speed(0.01)
                    .range(0.01..=10.0)
                    .suffix(" mm"),
            );
        });

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-zoom"))
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
            let mut log = self.camera.scale.max(1e-5).log10();
            if ui
                .add(
                    egui::Slider::new(&mut log, -3.0..=4.0)
                        .show_value(false)
                        .trailing_fill(true),
                )
                .changed()
            {
                let old_scale = self.camera.scale;
                let new_scale = 10.0_f32.powf(log);
                // Slider zoom uses the last cursor position as its anchor, so
                // both wheel and slider keep the point under the pointer fixed.
                if let Some(world) = self.cursor_mm {
                    let viewport = self.viewport;
                    let screen = [
                        viewport[0] * 0.5 + (world[0] - self.camera.centre[0]) * old_scale,
                        viewport[1] * 0.5 - (world[1] - self.camera.centre[1]) * old_scale,
                    ];
                    self.camera.scale = new_scale;
                    self.camera.centre[0] = world[0] - (screen[0] - viewport[0] * 0.5) / new_scale;
                    self.camera.centre[1] = world[1] + (screen[1] - viewport[1] * 0.5) / new_scale;
                } else {
                    self.camera.scale = new_scale;
                }
            }
            let percent = if self.fit_scale > 0.0 {
                self.camera.scale / self.fit_scale * 100.0
            } else {
                100.0
            };
            ui.label(
                egui::RichText::new(format!("{percent:.0}%"))
                    .size(9.5)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
        });

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-units"))
                    .size(9.5)
                    .color(self.theme.text_tertiary()),
            );
            ui.selectable_value(&mut self.units_mil, false, "mm");
            ui.selectable_value(&mut self.units_mil, true, "mil");
        });

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-origin"))
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{:.3}, {:.3}",
                    self.origin_mm[0], self.origin_mm[1]
                ))
                .size(9.5)
                .monospace()
                .color(self.theme.text_secondary()),
            );
            if ui
                .small_button(self.localizer.tr("action-set-origin"))
                .clicked()
                && let Some(cursor) = self.cursor_mm
            {
                self.origin_mm = cursor;
            }
            if ui
                .small_button(self.localizer.tr("action-reset-origin"))
                .clicked()
            {
                self.origin_mm = [0.0, 0.0];
            }
        });

        ui.separator();

        ui.label(
            egui::RichText::new(format!(
                "{:.0} fps · {} {} · {} {} · {:.0} ms",
                self.fps,
                self.localizer.tr("panel-objects").to_lowercase(),
                self.objects,
                self.localizer.tr("panel-history").to_lowercase(),
                self.history.depth(),
                self.rebuild_ms
            ))
            .size(9.0)
            .color(self.theme.text_tertiary()),
        );
        let adapter = if self.adapter.chars().count() > 34 {
            self.adapter.chars().take(34).collect::<String>()
        } else {
            self.adapter.clone()
        };
        ui.label(
            egui::RichText::new(adapter)
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
        if let Some(saved) = &self.saved {
            ui.label(
                egui::RichText::new(saved)
                    .size(9.0)
                    .color(self.theme.accent()),
            );
        }
    }

    /// The top card of the inspector: identity, context and state badges.
    fn inspector_hero(
        &self,
        ui: &mut egui::Ui,
        title: &str,
        subtitle: &str,
        badges: &[(String, egui::Color32)],
    ) {
        egui::Frame::NONE
            .fill(self.theme.field())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        rect,
                        egui::CornerRadius::same(6),
                        self.theme.accent_soft(),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        egui::CornerRadius::same(6),
                        egui::Stroke::new(1.0, self.theme.accent_line()),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().circle_stroke(
                        rect.center(),
                        9.0,
                        egui::Stroke::new(1.2, self.theme.accent()),
                    );
                    ui.painter()
                        .circle_filled(rect.center(), 2.5, self.theme.accent());
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(title)
                                    .size(16.0)
                                    .strong()
                                    .color(self.theme.text()),
                            )
                            .truncate(),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(subtitle)
                                    .size(11.0)
                                    .color(self.theme.text_tertiary()),
                            )
                            .truncate(),
                        );
                        if !badges.is_empty() {
                            ui.horizontal(|ui| {
                                for (text, colour) in badges {
                                    egui::Frame::NONE
                                        .fill(colour.gamma_multiply(0.16))
                                        .corner_radius(egui::CornerRadius::same(3))
                                        .inner_margin(egui::Margin::symmetric(5, 1))
                                        .show(ui, |ui| {
                                            ui.label(
                                                egui::RichText::new(text).size(8.5).color(*colour),
                                            );
                                        });
                                }
                            });
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }

    /// Right-hand top: what is selected, or what the mode is about.
    fn inspector_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(
            ui,
            match self.mode {
                Mode::Cam => "panel-object",
                Mode::Analysis => "action-dfm",
                _ => "panel-inspector",
            },
            &format!("{:?}", self.mode).to_uppercase(),
        );

        if self.mode == Mode::Component
            && let Some(index) = self.component_selection
            && let Some(component) = self.board.components.get(index)
        {
            self.inspector_hero(
                ui,
                &component.reference,
                &format!("{} · {}", component.value, component.footprint),
                &[(format!("{:?}", component.side), self.theme.text_secondary())],
            );
            egui::Grid::new("component-props")
                .num_columns(2)
                .spacing([8.0, 3.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-value"));
                    ui.add(egui::Label::new(&component.value).truncate());
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-footprint"));
                    ui.add(egui::Label::new(&component.footprint).truncate());
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-side"));
                    ui.label(format!("{:?}", component.side));
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-position"));
                    ui.label(
                        egui::RichText::new(format!(
                            "{:.3} · {:.3} mm",
                            component.position.x.get() as f64 / 1e6,
                            component.position.y.get() as f64 / 1e6
                        ))
                        .monospace(),
                    );
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-rotation"));
                    ui.label(format!("{:.1}°", component.rotation.get()));
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-pins"));
                    ui.label(format!(
                        "{} / {}",
                        component.connected_pins(),
                        component.pins.len()
                    ));
                    ui.end_row();
                });

            ui.separator();
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-pins").to_uppercase())
                    .size(9.0)
                    .color(self.theme.text_tertiary()),
            );
            let mut clicked_pin = None;
            egui::ScrollArea::vertical()
                .id_salt("component-pins")
                .max_height(240.0)
                .show(ui, |ui| {
                    for (pin_index, pin) in component.pins.iter().enumerate() {
                        let selected = self.selected_pin == Some(pin_index);
                        let text =
                            format!("{}    {}", pin.number, pin.net.as_deref().unwrap_or("—"));
                        if ui.selectable_label(selected, text).clicked() {
                            clicked_pin = Some(pin_index);
                        }
                    }
                });
            if let Some(pin_index) = clicked_pin {
                self.selected_pin = Some(pin_index);
            }

            if let Some(pin_index) = self.selected_pin
                && let Some(component) = self.board.components.get_mut(index)
                && let Some(pin) = component.pins.get_mut(pin_index)
            {
                ui.separator();
                ui.label(
                    egui::RichText::new(self.localizer.tr("panel-pin-net").to_uppercase())
                        .size(9.0)
                        .color(self.theme.text_tertiary()),
                );
                let mut net = pin.net.clone().unwrap_or_default();
                if ui
                    .add(egui::TextEdit::singleline(&mut net).desired_width(ui.available_width()))
                    .changed()
                {
                    let trimmed = net.trim();
                    pin.net = if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_owned())
                    };
                }
                if ui.button(self.localizer.tr("action-clear")).clicked() {
                    pin.net = None;
                }
            }
            return;
        }

        if matches!(self.mode, Mode::Aperture | Mode::Component)
            && let Some(id) = self.library_selection.clone()
            && let Some(item) = self.board.library.get(&id)
        {
            self.inspector_hero(
                ui,
                &item.name,
                &format!("{:?} · {}", item.kind, item.id),
                &[],
            );
            let pads = item
                .payload
                .get("pads")
                .and_then(serde_json::Value::as_array)
                .map_or(0, Vec::len);
            let shape = item
                .payload
                .get("shape")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("—")
                .to_owned();
            egui::Grid::new("library-props")
                .num_columns(2)
                .spacing([8.0, 3.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-kind"));
                    ui.label(format!("{:?}", item.kind));
                    ui.end_row();
                    if pads > 0 {
                        ui.label(self.localizer.tr("panel-pads"));
                        ui.label(format!("{pads}"));
                        ui.end_row();
                    } else {
                        ui.label(self.localizer.tr("aperture-shape"));
                        ui.label(shape);
                        ui.end_row();
                    }
                });
            ui.add_space(4.0);
            if ui.button(self.localizer.tr("action-apply")).clicked() {
                match self.target_layer() {
                    Some(layer) if self.mode == Mode::Aperture => {
                        if etcharion_ops::apply_aperture(&mut self.board, layer, &id).is_ok() {
                            self.rebuild();
                        }
                    }
                    Some(layer) => {
                        let centre = self
                            .board
                            .bounds()
                            .map_or(Point::ORIGIN, |bounds| bounds.centre());
                        if etcharion_ops::place_footprint(&mut self.board, layer, &id, centre)
                            .is_ok()
                        {
                            self.rebuild();
                        }
                    }
                    None => {}
                }
            }
            return;
        }

        if self.mode == Mode::Stencil {
            if let Some(summary) = &self.stencil {
                let ratio = summary.min_area_ratio;
                let colour = if ratio < etcharion_ops::MIN_AREA_RATIO {
                    self.theme.warn()
                } else {
                    self.theme.ok()
                };
                self.inspector_hero(
                    ui,
                    &format!("{} {}", summary.pads, self.localizer.tr("panel-pads")),
                    &format!(
                        "{} {} · {:.2}",
                        summary.layers,
                        self.localizer.tr("panel-layers").to_lowercase(),
                        ratio
                    ),
                    &[(
                        if summary.below_area > 0 || summary.below_aspect > 0 {
                            format!("{} below", summary.below_area + summary.below_aspect)
                        } else {
                            "OK".to_owned()
                        },
                        colour,
                    )],
                );
                egui::Grid::new("stencil-summary")
                    .num_columns(2)
                    .spacing([8.0, 3.0])
                    .show(ui, |ui| {
                        ui.label(self.localizer.tr("panel-min-area"));
                        ui.label(format!("{:.2}", summary.min_area_ratio));
                        ui.end_row();
                        ui.label(self.localizer.tr("panel-below-area"));
                        ui.label(format!("{}", summary.below_area));
                        ui.end_row();
                        ui.label(self.localizer.tr("panel-below-aspect"));
                        ui.label(format!("{}", summary.below_aspect));
                        ui.end_row();
                    });
            } else {
                self.inspector_hero(
                    ui,
                    &self.localizer.tr("panel-nothing"),
                    &self.localizer.tr("panel-empty-stencil"),
                    &[],
                );
            }
            return;
        }

        if matches!(self.mode, Mode::Panelize)
            && let Some(summary) = self.panel_summary
        {
            self.inspector_hero(
                ui,
                &self.localizer.tr("stage-panel"),
                &format!(
                    "{} × {} · {:.1} × {:.1} mm",
                    self.panel_spec.columns,
                    self.panel_spec.rows,
                    summary.width_nm as f64 / 1e6,
                    summary.height_nm as f64 / 1e6
                ),
                &[(
                    format!(
                        "{} {}",
                        summary.instances,
                        self.localizer.tr("panel-instances")
                    ),
                    self.theme.ok(),
                )],
            );
            egui::Grid::new("panel-summary")
                .num_columns(2)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-instances"));
                    ui.label(format!("{}", summary.instances));
                    ui.label(self.localizer.tr("panel-fiducial"));
                    ui.label(format!("{}", summary.fiducials));
                    ui.label("V-score");
                    ui.label(format!("{}", summary.seams));
                    ui.label(self.localizer.tr("panel-size"));
                    ui.label(format!(
                        "{:.2} × {:.2} mm",
                        summary.width_nm as f64 / 1e6,
                        summary.height_nm as f64 / 1e6
                    ));
                });
            if let Some(report) = &self.dfm {
                ui.separator();
                ui.label(format!(
                    "DFM: {} ({} errors)",
                    report.findings.len(),
                    report.count(etcharion_dfm::Severity::Error)
                ));
            }
            return;
        }

        if matches!(self.mode, Mode::Analysis)
            && let Some(finding) = self
                .dfm
                .as_ref()
                .and_then(|report| report.findings.get(self.selected_finding.unwrap_or(0)))
        {
            let colour = match finding.severity {
                etcharion_dfm::Severity::Error => self.theme.danger(),
                etcharion_dfm::Severity::Warning => self.theme.warn(),
                etcharion_dfm::Severity::Info => self.theme.text_secondary(),
            };
            self.inspector_hero(
                ui,
                &finding.rule,
                &format!(
                    "{} · {:.4} / {:.4} mm",
                    if finding.layer.is_empty() {
                        "—"
                    } else {
                        &finding.layer
                    },
                    finding.measured_nm as f64 / 1e6,
                    finding.limit_nm as f64 / 1e6
                ),
                &[(format!("{:?}", finding.severity), colour)],
            );
            egui::Grid::new("finding-grid")
                .num_columns(2)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-rule"));
                    ui.label(&finding.rule);
                    ui.label(self.localizer.tr("panel-layer"));
                    ui.label(if finding.layer.is_empty() {
                        "—"
                    } else {
                        &finding.layer
                    });
                    ui.label(self.localizer.tr("panel-measured"));
                    ui.label(format!("{:.4} mm", finding.measured_nm as f64 / 1e6));
                    ui.label(self.localizer.tr("panel-limit"));
                    ui.label(format!("{:.4} mm", finding.limit_nm as f64 / 1e6));
                });
            ui.separator();
            ui.label(&finding.message);
            ui.add_space(4.0);
            let limit = finding.limit_nm.max(1) as f32;
            let measured = finding.measured_nm as f32;
            ui.add(
                egui::ProgressBar::new((measured / limit).clamp(0.0, 2.0))
                    .text(format!(
                        "{:.3} / {:.3} mm",
                        finding.measured_nm as f64 / 1e6,
                        finding.limit_nm as f64 / 1e6
                    ))
                    .fill(colour)
                    .desired_width(ui.available_width()),
            );
            return;
        }

        if let Some(hit) = self.selection
            && let Some(layer) = self.board.layers.get(hit.layer)
            && let Some(object) = layer.objects.get(hit.object)
        {
            self.inspector_hero(
                ui,
                &layer.name,
                &format!("{:?} · D{}", object.kind, object.aperture),
                &[(format!("{:?}", layer.kind), self.theme.text_secondary())],
            );
            egui::Grid::new("inspector-grid")
                .num_columns(2)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-layer"));
                    ui.label(&layer.name);
                    ui.label("D-code");
                    ui.label(format!("{}", object.aperture));
                    ui.label(self.localizer.tr("panel-kind"));
                    ui.label(format!("{:?}", object.kind));
                    if let Some(bounds) = layer.object_bounds_geometry(object) {
                        ui.label(self.localizer.tr("panel-size"));
                        ui.label(format!(
                            "{:.3} × {:.3} mm",
                            bounds.width().get() as f64 / 1e6,
                            bounds.height().get() as f64 / 1e6
                        ));
                        ui.end_row();
                        let centre = bounds.centre();
                        ui.label(self.localizer.tr("panel-position"));
                        ui.label(
                            egui::RichText::new(format!(
                                "{:.3} · {:.3} mm",
                                centre.x.get() as f64 / 1e6,
                                centre.y.get() as f64 / 1e6
                            ))
                            .monospace(),
                        );
                    }
                });
        } else {
            let (title, hint) = match self.mode {
                Mode::Analysis => (
                    self.localizer.tr("panel-nothing"),
                    self.localizer.tr("panel-empty-analysis"),
                ),
                Mode::Stencil => (
                    self.localizer.tr("panel-nothing"),
                    self.localizer.tr("panel-empty-stencil"),
                ),
                Mode::Component => (
                    self.localizer.tr("panel-nothing"),
                    self.localizer.tr("panel-empty-component"),
                ),
                _ => (
                    self.localizer.tr("panel-nothing"),
                    self.localizer.tr("panel-empty-cam"),
                ),
            };
            self.inspector_hero(ui, &title, &hint, &[]);

            egui::Grid::new("empty-summary")
                .num_columns(2)
                .spacing([8.0, 3.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-layers"));
                    ui.label(format!("{}", self.layers.len()));
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-objects"));
                    ui.label(format!("{}", self.objects));
                    ui.end_row();
                    ui.label(self.localizer.tr("tab-findings"));
                    ui.label(match &self.dfm {
                        Some(report) => format!("{}", report.findings.len()),
                        None => "—".to_owned(),
                    });
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-netlist"));
                    ui.label(match self.nets {
                        Some(nets) => format!("{nets}"),
                        None => "—".to_owned(),
                    });
                    ui.end_row();
                    ui.label(self.localizer.tr("mode-component"));
                    ui.label(format!("{}", self.board.components.len()));
                    ui.end_row();
                });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(self.localizer.tr("action-run-dfm")).clicked() {
                    self.run_dfm();
                }
                if ui.button(self.localizer.tr("action-fit")).clicked() {
                    self.fit();
                }
            });
        }

        if self.mode == Mode::Cam {
            ui.separator();
            egui::CollapsingHeader::new(self.localizer.tr("panel-film"))
                .default_open(false)
                .show(ui, |ui| {
                    egui::Grid::new("film-grid")
                        .num_columns(2)
                        .spacing([8.0, 2.0])
                        .show(ui, |ui| {
                            ui.label(self.localizer.tr("panel-offset"));
                            ui.add(
                                egui::DragValue::new(&mut self.film_offset_mm)
                                    .speed(0.005)
                                    .range(-0.5..=0.5),
                            );
                            ui.end_row();

                            ui.label(self.localizer.tr("panel-scale"));
                            ui.add(
                                egui::DragValue::new(&mut self.film_scale)
                                    .speed(0.0001)
                                    .range(0.9..=1.1),
                            );
                            ui.end_row();
                        });

                    if ui.button(self.localizer.tr("action-apply-film")).clicked() {
                        let offset = (f64::from(self.film_offset_mm) * 1e6) as i64;
                        let scale = f64::from(self.film_scale);
                        match etcharion_ops::compensate(&mut self.board, offset, scale) {
                            Ok(summary) => {
                                self.film = Some(summary);
                                self.rebuild();
                            }
                            Err(error) => self.saved = Some(format!("film: {error}")),
                        }
                    }

                    if let Some(summary) = &self.film {
                        ui.label(format!(
                            "{} objects · {} apertures",
                            summary.objects, summary.apertures
                        ));
                        if summary.regions_not_grown > 0 {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} regions scaled only",
                                    summary.regions_not_grown
                                ))
                                .size(10.0)
                                .color(egui::Color32::from_rgb(220, 180, 80)),
                            );
                        }
                    }
                });
        }
    }

    /// Right-hand bottom: layer and finding counts for the current mode.
    fn table_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(
            ui,
            if matches!(self.mode, Mode::Analysis) {
                "panel-dfm-checks"
            } else {
                "panel-objects"
            },
            &match (&self.dfm, self.mode) {
                (Some(report), Mode::Analysis) => {
                    format!(
                        "{} {}",
                        report.findings.len(),
                        self.localizer.tr("tab-findings").to_lowercase()
                    )
                }
                _ => format!("{}", self.layers.len()),
            },
        );
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.table_tab, 0, self.localizer.tr("tab-layers"));
            ui.selectable_value(&mut self.table_tab, 1, self.localizer.tr("tab-apertures"));
            ui.selectable_value(&mut self.table_tab, 2, self.localizer.tr("tab-findings"));
        });
        ui.separator();

        let mut jump = None;
        egui::ScrollArea::vertical().show(ui, |ui| match self.table_tab {
            1 => {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("D-CODE")
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(self.localizer.tr("panel-uses"))
                                .size(9.0)
                                .color(self.theme.text_tertiary()),
                        );
                    });
                });
                ui.separator();
                for layer in &self.layers {
                    if layer.apertures.is_empty() {
                        continue;
                    }
                    ui.label(egui::RichText::new(&layer.name).size(10.0).weak());
                    for (code, uses) in &layer.apertures {
                        ui.horizontal(|ui| {
                            ui.monospace(format!("D{code}"));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| ui.weak(format!("{uses}")),
                            );
                        });
                    }
                }
            }
            2 => match self.dfm.as_ref() {
                Some(report) if !report.findings.is_empty() => {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("STATE")
                                .size(9.0)
                                .color(self.theme.text_tertiary()),
                        );
                        ui.label(
                            egui::RichText::new(self.localizer.tr("panel-rule").to_uppercase())
                                .size(9.0)
                                .color(self.theme.text_tertiary()),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(
                                    self.localizer.tr("panel-limit").to_uppercase(),
                                )
                                .size(9.0)
                                .color(self.theme.text_tertiary()),
                            );
                            ui.label(
                                egui::RichText::new(
                                    self.localizer.tr("panel-measured").to_uppercase(),
                                )
                                .size(9.0)
                                .color(self.theme.text_tertiary()),
                            );
                        });
                    });
                    ui.separator();
                    for (index, finding) in report.findings.iter().enumerate() {
                        let colour = match finding.severity {
                            etcharion_dfm::Severity::Error => self.theme.danger(),
                            etcharion_dfm::Severity::Warning => self.theme.warn(),
                            etcharion_dfm::Severity::Info => self.theme.text_secondary(),
                        };
                        ui.horizontal(|ui| {
                            let selected = self.selected_finding == Some(index);
                            let label = if selected {
                                egui::RichText::new(format!("{:?}", finding.severity))
                                    .size(8.5)
                                    .color(self.theme.accent_strong())
                            } else {
                                egui::RichText::new(format!("{:?}", finding.severity))
                                    .size(8.5)
                                    .color(colour)
                            };
                            if ui
                                .add(
                                    egui::Button::new(label)
                                        .fill(colour.gamma_multiply(0.14))
                                        .stroke(egui::Stroke::NONE)
                                        .corner_radius(egui::CornerRadius::same(3))
                                        .min_size(egui::vec2(0.0, 16.0)),
                                )
                                .clicked()
                            {
                                jump = Some((index, finding.position_nm));
                            }
                            ui.label(egui::RichText::new(&finding.rule).size(10.0));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{:.3}",
                                            finding.limit_nm as f64 / 1e6
                                        ))
                                        .size(9.5)
                                        .monospace()
                                        .color(self.theme.text_secondary()),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{:.3}",
                                            finding.measured_nm as f64 / 1e6
                                        ))
                                        .size(9.5)
                                        .monospace()
                                        .color(colour),
                                    );
                                },
                            );
                        });
                    }
                }
                Some(_) => {
                    ui.weak(self.localizer.tr("status-clean"));
                }
                None => {
                    ui.weak(self.localizer.tr("panel-run-dfm"));
                }
            },
            _ => {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("panel-layer").to_uppercase())
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(self.localizer.tr("panel-objects").to_uppercase())
                                .size(9.0)
                                .color(self.theme.text_tertiary()),
                        );
                    });
                });
                ui.separator();
                for layer in &self.layers {
                    ui.horizontal(|ui| {
                        let [r, g, b, _] =
                            layer_colour(layer.kind, etcharion_model::LayerSide::None);
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            rect.center(),
                            2.5,
                            egui::Color32::from_rgb(
                                (r * 255.0) as u8,
                                (g * 255.0) as u8,
                                (b * 255.0) as u8,
                            )
                            .gamma_multiply(if layer.visible {
                                1.0
                            } else {
                                0.4
                            }),
                        );
                        ui.label(egui::RichText::new(&layer.name).size(10.0).color(
                            if layer.visible {
                                self.theme.text_secondary()
                            } else {
                                self.theme.text_tertiary()
                            },
                        ));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!("{}", layer.objects))
                                    .size(9.5)
                                    .monospace()
                                    .color(self.theme.text_tertiary()),
                            )
                        });
                    });
                }
            }
        });

        if let Some((index, position)) = jump {
            self.selected_finding = Some(index);
            self.camera.centre = [position[0] as f32 / 1e6, position[1] as f32 / 1e6];
        }

        ui.separator();
        let note = match self.table_tab {
            1 => {
                let total: usize = self.layers.iter().map(|layer| layer.apertures.len()).sum();
                format!(
                    "{total} {}",
                    self.localizer.tr("tab-apertures").to_lowercase()
                )
            }
            2 => match &self.dfm {
                Some(report) => format!(
                    "{} {} · {} {}",
                    report.findings.len(),
                    self.localizer.tr("tab-findings").to_lowercase(),
                    report.count(etcharion_dfm::Severity::Warning),
                    "warn"
                ),
                None => "—".to_owned(),
            },
            _ => format!(
                "{} {}",
                self.layers.len(),
                self.localizer.tr("panel-layers").to_lowercase()
            ),
        };
        ui.label(
            egui::RichText::new(note)
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
    }

    /// Left panel in Aperture mode: the project library, filtered to apertures.
    fn aperture_panel(&mut self, ui: &mut egui::Ui) {
        ui.strong(self.localizer.tr("mode-aperture"));
        ui.separator();
        if ui.button(self.localizer.tr("action-collect")).clicked() {
            let added = etcharion_ops::collect_apertures(&mut self.board);
            self.saved = Some(format!("+{added}"));
        }
        if ui
            .button(self.localizer.tr("action-new-aperture"))
            .clicked()
        {
            self.show_aperture_editor = true;
        }
        ui.separator();

        let items = self
            .board
            .library
            .by_kind(etcharion_model::LibraryKind::Aperture)
            .iter()
            .map(|item| (item.id.clone(), item.name.clone()))
            .collect::<Vec<_>>();

        if items.is_empty() {
            ui.weak(self.localizer.tr("panel-empty-library"));
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (id, name) in items {
                let selected = self.library_selection.as_deref() == Some(id.as_str());
                if ui.selectable_label(selected, name).clicked() {
                    self.library_selection = Some(id);
                }
            }
        });
    }

    /// Left panel in Stencil mode: expansion, thickness and the build button.
    fn stencil_panel(&mut self, ui: &mut egui::Ui) {
        ui.strong(self.localizer.tr("mode-stencil"));
        ui.separator();

        egui::Grid::new("stencil-spec")
            .num_columns(2)
            .spacing([8.0, 3.0])
            .show(ui, |ui| {
                ui.label(self.localizer.tr("panel-expansion"));
                ui.add(
                    egui::DragValue::new(&mut self.stencil_expansion_mm)
                        .speed(0.01)
                        .range(-0.1..=0.3),
                );
                ui.end_row();

                ui.label(self.localizer.tr("panel-thickness"));
                ui.add(
                    egui::DragValue::new(&mut self.stencil_thickness_mm)
                        .speed(0.01)
                        .range(0.02..=0.5),
                );
                ui.end_row();
            });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.recipe_name)
                    .hint_text(self.localizer.tr("panel-recipe-name"))
                    .desired_width(120.0),
            );
            if ui.button(self.localizer.tr("action-save-recipe")).clicked() {
                let name = if self.recipe_name.trim().is_empty() {
                    format!("Recipe {}", self.recipes.recipes.len() + 1)
                } else {
                    self.recipe_name.trim().to_owned()
                };
                self.recipes.put(StencilRecipe {
                    name: name.clone(),
                    expansion_mm: self.stencil_expansion_mm,
                    thickness_mm: self.stencil_thickness_mm,
                });
                self.recipe_name = name;
            }
        });

        let mut remove = None;
        for recipe in &self.recipes.recipes {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(
                        (recipe.expansion_mm - self.stencil_expansion_mm).abs() < 1e-4
                            && (recipe.thickness_mm - self.stencil_thickness_mm).abs() < 1e-4,
                        format!(
                            "{}  {:+.3} / {:.2}",
                            recipe.name, recipe.expansion_mm, recipe.thickness_mm
                        ),
                    )
                    .clicked()
                {
                    self.stencil_expansion_mm = recipe.expansion_mm;
                    self.stencil_thickness_mm = recipe.thickness_mm;
                }
                if ui.small_button("×").clicked() {
                    remove = Some(recipe.name.clone());
                }
            });
        }
        if let Some(name) = remove {
            self.recipes.remove(&name);
        }

        ui.separator();
        if ui
            .button(self.localizer.tr("action-generate-paste"))
            .clicked()
        {
            let expansion = (f64::from(self.stencil_expansion_mm) * 1e6) as i64;
            let thickness = (f64::from(self.stencil_thickness_mm) * 1e6) as i64;
            match etcharion_ops::generate_paste(&mut self.board, expansion, thickness) {
                Ok(summary) => {
                    self.stencil = Some(summary);
                    self.rebuild();
                }
                Err(error) => self.saved = Some(format!("stencil: {error}")),
            }
        }

        if let Some(summary) = &self.stencil {
            ui.separator();
            ui.label(format!(
                "{} pads · min area {:.2}",
                summary.pads, summary.min_area_ratio
            ));
            if summary.below_area > 0 || summary.below_aspect > 0 {
                ui.label(format!(
                    "{} below area · {} below aspect",
                    summary.below_area, summary.below_aspect
                ));
            }
        }
    }

    /// Left panel in Component mode: placed components and library footprints.
    fn component_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(
            ui,
            "mode-component",
            &format!("{}", self.board.components.len()),
        );

        ui.label(
            egui::RichText::new(self.localizer.tr("panel-placed").to_uppercase())
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
        if self.board.components.is_empty() {
            ui.weak(self.localizer.tr("panel-no-components"));
        } else {
            egui::ScrollArea::vertical()
                .id_salt("placed-components")
                .max_height(210.0)
                .show(ui, |ui| {
                    for (index, component) in self.board.components.iter().enumerate() {
                        let selected = self.component_selection == Some(index);
                        let label = format!("{}  {}", component.reference, component.value);
                        if ui.selectable_label(selected, label).clicked() {
                            self.component_selection = Some(index);
                            self.selected_pin = None;
                            self.library_selection = None;
                        }
                    }
                });
        }

        ui.separator();
        ui.label(
            egui::RichText::new(self.localizer.tr("panel-library").to_uppercase())
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
        if ui
            .button(self.localizer.tr("action-new-footprint"))
            .clicked()
        {
            self.show_footprint_editor = true;
        }
        if ui.button(self.localizer.tr("action-add-sample")).clicked() {
            let pads = [
                etcharion_ops::FootprintPad {
                    x_nm: -500_000,
                    y_nm: 0,
                    diameter_nm: 600_000,
                },
                etcharion_ops::FootprintPad {
                    x_nm: 500_000,
                    y_nm: 0,
                    diameter_nm: 600_000,
                },
            ];
            let id = etcharion_ops::add_footprint(&mut self.board.library, "0603", &pads);
            self.library_selection = Some(id);
            self.component_selection = None;
        }
        ui.separator();

        let items = self
            .board
            .library
            .by_kind(etcharion_model::LibraryKind::Part)
            .iter()
            .map(|item| (item.id.clone(), item.name.clone()))
            .collect::<Vec<_>>();

        if items.is_empty() {
            ui.weak(self.localizer.tr("panel-empty-library"));
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (id, name) in items {
                let selected = self.library_selection.as_deref() == Some(id.as_str());
                if ui.selectable_label(selected, name).clicked() {
                    self.library_selection = Some(id);
                    self.component_selection = None;
                }
            }
        });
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

    /// Left panel in Panelize mode: the specification and the build button.
    fn panelize_panel(&mut self, ui: &mut egui::Ui) {
        ui.strong(self.localizer.tr("mode-panelize"));
        ui.separator();

        egui::Grid::new("panel-spec")
            .num_columns(2)
            .spacing([8.0, 3.0])
            .show(ui, |ui| {
                ui.label(self.localizer.tr("panel-columns"));
                ui.add(egui::DragValue::new(&mut self.panel_spec.columns).range(1..=64));
                ui.end_row();

                ui.label(self.localizer.tr("panel-rows"));
                ui.add(egui::DragValue::new(&mut self.panel_spec.rows).range(1..=64));
                ui.end_row();

                ui.label(self.localizer.tr("panel-gap"));
                ui.add(
                    egui::DragValue::new(&mut self.panel_spec.gap_mm)
                        .speed(0.1)
                        .range(0.0..=20.0),
                );
                ui.end_row();

                ui.label(self.localizer.tr("panel-rail"));
                ui.add(
                    egui::DragValue::new(&mut self.panel_spec.rail_mm)
                        .speed(0.1)
                        .range(0.0..=30.0),
                );
                ui.end_row();

                ui.label(self.localizer.tr("panel-fiducial"));
                ui.add(
                    egui::DragValue::new(&mut self.panel_spec.fiducial_mm)
                        .speed(0.05)
                        .range(0.0..=5.0),
                );
                ui.end_row();
            });

        ui.checkbox(
            &mut self.panel_spec.v_score,
            self.localizer.tr("panel-vscore"),
        );
        ui.separator();

        if ui.button(self.localizer.tr("action-build-panel")).clicked() {
            match etcharion_ops::panelize(&self.board, &self.panel_spec) {
                Ok((board, summary)) => {
                    self.board = board;
                    self.panel_summary = Some(summary);
                    self.selection = None;
                    self.rebuild();
                    self.run_dfm();
                }
                Err(error) => self.saved = Some(format!("panel: {error}")),
            }
        }

        if let Some(summary) = self.panel_summary {
            ui.separator();
            ui.label(format!(
                "{} × {} = {} · {:.2} × {:.2} mm",
                self.panel_spec.columns,
                self.panel_spec.rows,
                summary.instances,
                summary.width_nm as f64 / 1e6,
                summary.height_nm as f64 / 1e6
            ));
            ui.label(format!(
                "{} fiducials · {} seams",
                summary.fiducials, summary.seams
            ));
        }
    }

    /// Left panel in Analysis mode: profile, checks and connectivity.
    fn analysis_panel(&mut self, ui: &mut egui::Ui) {
        ui.strong(self.localizer.tr("mode-analysis"));
        ui.separator();

        ui.label(self.localizer.tr("panel-profile"));
        ui.horizontal(|ui| {
            for id in etcharion_dfm::Profile::available() {
                if ui.selectable_label(self.profile == *id, *id).clicked() {
                    self.profile = (*id).to_owned();
                }
            }
        });

        if ui.button(self.localizer.tr("action-run-dfm")).clicked() {
            self.run_dfm();
        }
        if self.job == Some(JobKind::Dfm) {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(self.localizer.tr("job-running-dfm"));
            });
        }

        if let Some(report) = &self.dfm {
            ui.separator();
            ui.label(format!(
                "{} errors · {} warnings · {} info",
                report.count(etcharion_dfm::Severity::Error),
                report.count(etcharion_dfm::Severity::Warning),
                report.count(etcharion_dfm::Severity::Info)
            ));
        } else {
            ui.weak(self.localizer.tr("panel-run-dfm"));
        }

        ui.separator();
        ui.label(self.localizer.tr("panel-netlist"));
        match self.nets {
            Some(count) => ui.label(format!("{count} nets")),
            None => ui.weak("—".to_owned()),
        };
        if ui
            .button(self.localizer.tr("action-extract-netlist"))
            .clicked()
        {
            self.extract_nets();
        }
        if self.job == Some(JobKind::Nets) {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(self.localizer.tr("job-running-nets"));
            });
        }
    }

    fn layer_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(ui, "panel-data-layers", &format!("{}", self.layers.len()));
        ui.add(
            egui::TextEdit::singleline(&mut self.layer_filter)
                .hint_text(self.localizer.tr("panel-filter"))
                .desired_width(f32::INFINITY),
        );
        ui.add_space(2.0);
        let filter = self.layer_filter.trim().to_lowercase();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for kind in [
                LayerKind::Copper,
                LayerKind::SolderMask,
                LayerKind::Silkscreen,
                LayerKind::Paste,
                LayerKind::Drill,
                LayerKind::Outline,
                LayerKind::Mechanical,
                LayerKind::Other,
            ] {
                let indices = self
                    .layers
                    .iter()
                    .enumerate()
                    .filter(|(_, layer)| layer.kind == kind)
                    .filter(|(_, layer)| {
                        filter.is_empty() || layer.name.to_lowercase().contains(&filter)
                    })
                    .map(|(index, _)| index)
                    .collect::<Vec<_>>();
                if indices.is_empty() {
                    continue;
                }

                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(format!("{:?}", kind).to_uppercase())
                        .size(10.5)
                        .color(egui::Color32::from_gray(140)),
                );
                for index in indices {
                    let layer = &mut self.layers[index];
                    ui.horizontal(|ui| {
                        let [r, g, b, _] =
                            layer_colour(layer.kind, etcharion_model::LayerSide::None);
                        let colour = egui::Color32::from_rgb(
                            (r * 255.0) as u8,
                            (g * 255.0) as u8,
                            (b * 255.0) as u8,
                        );
                        let (rect, response) =
                            ui.allocate_exact_size(egui::vec2(9.0, 9.0), egui::Sense::click());
                        if layer.visible {
                            ui.painter().circle_filled(rect.center(), 3.5, colour);
                        } else {
                            ui.painter().circle_stroke(
                                rect.center(),
                                3.0,
                                egui::Stroke::new(1.0, colour.gamma_multiply(0.5)),
                            );
                        }
                        if response.clicked() {
                            layer.visible = !layer.visible;
                        }
                        let text = if layer.visible {
                            egui::RichText::new(&layer.name).size(12.0)
                        } else {
                            egui::RichText::new(&layer.name)
                                .size(12.0)
                                .color(egui::Color32::from_gray(120))
                        };
                        ui.label(text);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.weak(egui::RichText::new(format!("{}", layer.objects)).size(10.5))
                        });
                    });
                }
            }
        });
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

        self.theme.apply(ui.ctx());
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

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::TRANSPARENT))
            .show(ui, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
                let viewport = [
                    rect.width() * pixels_per_point,
                    rect.height() * pixels_per_point,
                ];
                self.viewport = viewport;

                if self.view3d {
                    self.paint_3d(ui, rect, &response);
                    return;
                }

                // A pinch on a touchpad reports both a drag and a scroll. Panning
                // with the cumulative drag delta while zooming makes the board
                // fly away from the cursor, so use the per-frame delta and only
                // when there is no zoom this frame.
                let (scroll, zoom_delta) = ui
                    .ctx()
                    .input(|input| (input.smooth_scroll_delta.y, input.zoom_delta()));
                let zooming = scroll != 0.0 || (zoom_delta - 1.0).abs() > 0.0001;
                if response.dragged() && !zooming {
                    let delta = ui.ctx().input(|input| input.pointer.delta());
                    self.camera
                        .pan([delta.x * pixels_per_point, delta.y * pixels_per_point]);
                }

                if let Some(pointer) = response.hover_pos() {
                    self.cursor_mm = Some(self.snap_world(self.camera.screen_to_world(
                        [
                            (pointer.x - rect.min.x) * pixels_per_point,
                            (pointer.y - rect.min.y) * pixels_per_point,
                        ],
                        viewport,
                    )));
                    if zooming {
                        let anchor = [
                            (pointer.x - rect.min.x) * pixels_per_point,
                            (pointer.y - rect.min.y) * pixels_per_point,
                        ];
                        // A touchpad pinch arrives as zoom_delta; a wheel as
                        // smooth scroll. Both anchor at the same pointer.
                        let factor = if (zoom_delta - 1.0).abs() > 0.0001 {
                            zoom_delta
                        } else {
                            1.001_5_f32.powf(scroll)
                        };
                        self.camera.zoom_at(anchor, viewport, factor);
                    }
                }

                ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                    rect,
                    BoardPaint {
                        camera: self.camera,
                        size_points: [rect.width(), rect.height()],
                        visible: self.visible_flags(),
                    },
                ));

                if self.snap_grid || self.snap_object {
                    self.paint_snap_marker(&ui.painter_at(rect), rect);
                }

                if self.show_labels {
                    self.draw_labels(ui, rect, pixels_per_point);
                }

                if response.clicked()
                    && let Some(pointer) = response.interact_pointer_pos()
                {
                    let anchor = [
                        (pointer.x - rect.min.x) * pixels_per_point,
                        (pointer.y - rect.min.y) * pixels_per_point,
                    ];
                    let world = self.snap_world(self.camera.screen_to_world(anchor, viewport));
                    match self.tool_mode {
                        ToolMode::Measure => {
                            if self.measure.len() >= 2 {
                                self.measure.clear();
                            }
                            self.measure.push(world);
                        }
                        ToolMode::Select => {
                            let point = Point::new(
                                Nm::new((world[0] * 1_000_000.0) as i64),
                                Nm::new((world[1] * 1_000_000.0) as i64),
                            );
                            let tolerance = ((4.0 / self.camera.scale) * 1_000_000.0) as i64;
                            self.selection = self.index.pick(
                                &self.board,
                                point,
                                tolerance,
                                &self.visible_flags(),
                            );
                        }
                        ToolMode::Pan => {}
                    }
                    self.refresh_overlay();
                }
            });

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
