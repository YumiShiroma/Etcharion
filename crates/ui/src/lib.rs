//! The egui shell.
//!
//! The board is drawn by a wgpu paint callback into the same render pass as the
//! interface, so there is no widget compositing between the viewport and the
//! panels. Everything the shell needs from the renderer is a [`BoardGpu`] in the
//! callback resources and a [`Camera`] per frame.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};
use etcharion_i18n::Localizer;
use etcharion_model::{Board, LayerKind, Nm, ObjectKind, OriginKind, Point, StackupLayer};
mod browser;
mod camera;
mod canvas;
mod chrome;
mod dfm_marks;
mod documents;
mod draw_trace;
mod files;
mod fonts;
mod hatch;
mod import;
mod input;
mod jobs;
pub(crate) use jobs::{IoResult, IoStart, JobKind, JobResult};
mod language;
mod layer_row;
mod layout;
mod object_info;
mod origins_ui;
mod paint;
mod palette;
mod panels;
mod parts_view;
mod picking;
mod placement;
mod polygon;
mod preferences;
mod profile_book;
mod properties;
mod recipe;
mod scene3d;
mod shared;
mod shell;
mod shell_update;
mod shortcuts;
mod text_outline;
mod theme;
mod view;
mod view_labels;
mod waiver_book;
mod widgets;
mod windows;
mod workspace;
use camera::CameraController;
use etcharion_ops::History;
use etcharion_render::{
    BoardGpu, Camera, GpuPreference, Hit, PickIndex, Scene, default_visibility, layer_colour,
    linear,
};
use files::Files;
pub use layout::{Density, InputProfile, Layout, Mode, ToolbarWidth};
use recipe::{RecipeBook, StencilRecipe};
use shortcuts::shortcuts_with;
use workspace::WorkspaceBook;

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
    /// Where the board came from, if the command line named it.
    pub path: Option<std::path::PathBuf>,
    /// Paths to open once the window exists, instead of before it: a large
    /// board takes minutes to read, so the window opens empty and shows the
    /// load in progress.
    pub open: Vec<std::path::PathBuf>,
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
            path: None,
            open: Vec::new(),
        }
    }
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

/// The search fields of the two filter surfaces.
///
/// The layer panel narrows the stack; the data dock searches layers, apertures
/// and parts. One struct keeps them out of the shell's field list, which is the
/// file's last size pressure.
#[derive(Clone, Debug, Default)]
pub(crate) struct Filters {
    /// Filter typed in the layer panel.
    pub layer: String,
    /// Search field of the data dock.
    pub table: String,
    /// Ask the dock's search field to take focus on the next frame.
    pub focus_table: bool,
}

/// What a click or a rubber band is allowed to pick.
///
/// Picking already skips hidden layers; this is the second gate, so a board can
/// be worked on with only its copper in reach, or only its mask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SelectionFilter {
    /// One flag per [`LayerKind`], in the order of [`SelectionFilter::KINDS`].
    pub kinds: [bool; 8],
    /// One flag per board layer, in board order.
    pub layers: Vec<bool>,
    /// D-codes the user switched off.
    ///
    /// Gerber numbers apertures per file, so one code can differ between two
    /// layers; the dock lists codes once, as the reference does, and a switched
    /// code is switched wherever it appears.
    pub apertures_off: std::collections::BTreeSet<u32>,
}

impl Default for SelectionFilter {
    fn default() -> Self {
        Self {
            kinds: [true; 8],
            layers: Vec::new(),
            apertures_off: std::collections::BTreeSet::new(),
        }
    }
}

impl SelectionFilter {
    /// The buckets, in the order the panel lists them.
    pub(crate) const KINDS: [LayerKind; 8] = [
        LayerKind::Copper,
        LayerKind::SolderMask,
        LayerKind::Silkscreen,
        LayerKind::Paste,
        LayerKind::Drill,
        LayerKind::Outline,
        LayerKind::Mechanical,
        LayerKind::Other,
    ];

    /// Whether objects on a layer of this bucket may be picked.
    #[must_use]
    pub(crate) fn allows(&self, kind: LayerKind) -> bool {
        Self::KINDS
            .iter()
            .position(|candidate| *candidate == kind)
            .is_none_or(|index| self.kinds[index])
    }

    /// Whether a layer as a whole may be picked.
    #[must_use]
    pub(crate) fn allows_layer(&self, index: usize, kind: LayerKind) -> bool {
        self.allows(kind) && self.layers.get(index).copied().unwrap_or(true)
    }

    /// Whether an aperture may be picked.
    #[must_use]
    pub(crate) fn allows_aperture(&self, code: u32) -> bool {
        code == 0 || !self.apertures_off.contains(&code)
    }
}

/// A command that waits for the selection it will act on.
///
/// The order is the same everywhere in the editor: the command comes first, the
/// objects second, the right button last. A command chosen without enough
/// objects is remembered here; every click and every rubber band adds to the
/// set, the picks may sit anywhere on the board, and the command runs once the
/// right button confirms. `Esc` drops the command and keeps the picks.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum Pending {
    /// Duplicate the selection in place.
    Copy,
    /// Rotate by degrees around the selection centre.
    Rotate(f64),
    /// Mirror across the vertical axis.
    MirrorX,
    /// Mirror across the horizontal axis.
    MirrorY,
    /// Delete the selection.
    Delete,
    /// Turn the picked polygons and pads into flashes.
    DrawFlash,
    /// Apply the oversize dialog's numbers to the picked objects.
    Oversize,
    /// Move one layer so the two picks' centres coincide.
    Align,
    /// Build a component from the picked pads.
    QuickPart,
    /// Collect exactly two objects and connect them with a trace.
    Connect,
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
    /// A regular polygon.
    Polygon,
    /// A custom outline drawn point by point.
    Outline,
    /// A ring with a hole.
    Donut,
    /// A thermal relief.
    Thermal,
    /// A grid of pads.
    DPack,
    /// A rectangle with a cut corner.
    HomePlate,
}

impl ShapeChoice {
    /// Every family the editor offers, in the order the tiles are laid out.
    const ALL: [Self; 9] = [
        Self::Circle,
        Self::Rectangle,
        Self::Obround,
        Self::Polygon,
        Self::Outline,
        Self::Donut,
        Self::Thermal,
        Self::DPack,
        Self::HomePlate,
    ];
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
    /// Open the aperture library.
    ApertureLibrary,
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
    /// Drag the selection.
    Move,
    /// Delete the selection.
    Delete,
    /// Assign a net to the selection.
    Net,
    /// Place a via at the selected pad.
    Via,
    /// Connect two selected objects with a trace.
    Connect,
    /// Cut the selected trace.
    Cut,
    /// Focus the Checklist search.
    Checklist,
    /// Focus the top copper layer.
    FocusCopper,
    /// Focus the top silkscreen layer.
    FocusSilk,
    /// Focus the top solder-mask layer.
    FocusMask,
    /// Draw a trace on the active copper layer.
    DrawTrace,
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
            Self::ApertureLibrary => "action-aperture-library",
            Self::NewFootprint => "action-new-footprint",
            Self::AddSample => "action-add-sample",
            Self::Apply => "action-apply",
            Self::GeneratePaste => "action-generate-paste",
            Self::SaveRecipe => "action-save-recipe",
            Self::ExtractNets => "action-extract-netlist",
            Self::Move => "action-move",
            Self::Delete => "action-delete",
            Self::Net => "action-net",
            Self::Via => "action-via",
            Self::Connect => "action-connect",
            Self::Cut => "action-cut",
            Self::Checklist => "action-checklist",
            Self::FocusCopper => "action-focus-copper",
            Self::FocusSilk => "action-focus-silk",
            Self::FocusMask => "action-focus-mask",
            Self::DrawTrace => "action-draw-trace",
        }
    }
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

pub(crate) use layer_row::LayerRow;
/// Opens the shell on a board and blocks until the window closes.
///
/// # Errors
///
/// Returns a message when the wgpu render state is unavailable, the localisation
/// bundle cannot be loaded, or the window cannot be created.
pub fn run(
    board: Board,
    options: ViewOptions,
    open: OpenHook,
    export: ExportHook,
    print: PrintHook,
) -> Result<(), String> {
    let localizer = Localizer::new(&options.language).map_err(|error| error.to_string())?;

    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    wgpu_options.surface.present_mode = if options.vsync && Layout::load().vsync {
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
        // The window asks for a sensible size and lets the compositor decide
        // the rest: a client that maximizes itself fights a tiling layout, and
        // under niri `set_maximized` means "to the edges", not the maximized
        // column a tiling user gets from `maximize-column`.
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
            fonts::install(&cc.egui_ctx);
            let mut app = Shell::new(cc, board, localizer, &options, open, export, print)
                .map_err(|error| error.to_string())?;
            // The window is up before the board is read: a large job takes
            // minutes, and the card says what is happening.
            if !options.open.is_empty() {
                app.spawn_load(options.open.clone());
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|error| error.to_string())
}

/// A format the export dialog can write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    /// One Gerber or Excellon file per selected layer.
    Gerber,
    /// The whole board as an ODB++ job.
    Odb,
    /// The whole board as IPC-2581.
    Ipc,
    /// Every drill layer as Excellon.
    NcDrill,
    /// The selected layers as one 2D DXF drawing.
    Dxf,
}

/// Writes a board to a path.
///
/// The writers live in the application, which owns the parser crates; the
/// interface only chooses the format and the layers.
pub type ExportHook = Arc<
    dyn Fn(&Board, &[usize], ExportFormat, &std::path::Path) -> Result<usize, String> + Send + Sync,
>;

/// Where the plot sits on the sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrintPlacement {
    /// In the middle of the page.
    #[default]
    Centre,
    /// Top left of the margin box.
    TopLeft,
    /// Bottom left of the margin box.
    BottomLeft,
    /// Top right of the margin box.
    TopRight,
    /// Bottom right of the margin box.
    BottomRight,
}

impl PrintPlacement {
    /// Every choice, in the dialog's order.
    pub const ALL: [Self; 5] = [
        Self::Centre,
        Self::TopLeft,
        Self::BottomLeft,
        Self::TopRight,
        Self::BottomRight,
    ];

    /// Translation key for the label.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Centre => "placement-centre",
            Self::TopLeft => "placement-top-left",
            Self::BottomLeft => "placement-bottom-left",
            Self::TopRight => "placement-top-right",
            Self::BottomRight => "placement-bottom-right",
        }
    }
}

/// What the print dialog asks for.
#[derive(Clone, Debug)]
pub struct PrintOptions {
    /// Layers to plot, in draw order.
    pub layers: Vec<usize>,
    /// Colour from the layer palette, or black.
    pub colour: bool,
    /// Where the plot sits on the sheet.
    pub placement: PrintPlacement,
    /// Landscape instead of portrait.
    pub landscape: bool,
    /// Percentage of the fit-to-page scale.
    pub scale: f32,
    /// One page per selected layer instead of one page for all.
    pub separate: bool,
    /// Rotation in degrees: 0, 90, 180 or 270, counter-clockwise.
    pub rotate: u16,
    /// Mirror the plot horizontally.
    pub mirror: bool,
    /// Split the plot across as many sheets as it takes.
    pub tile: bool,
    /// Where the PDF goes.
    pub path: std::path::PathBuf,
    /// Send the plot to the default printer instead of writing the file.
    pub printer: bool,
}

/// A board read and its GPU buffers built, ready to install.
pub type LoadResult = Result<(OpenedBoard, Scene, BoardGpu), String>;

/// Writes the selected layers as a PDF.
pub type PrintHook = Arc<dyn Fn(&Board, &PrintOptions) -> Result<usize, String> + Send + Sync>;

/// A board opened through the application loader.
pub struct OpenedBoard {
    /// Parsed board.
    pub board: Board,
    /// Display name, usually the file or directory name.
    pub name: String,
    /// Sources that came with it, for saving a project.
    pub sources: Vec<etcharion_project::SourceFile>,
    /// Panel specification stored in the archive, if it had one.
    pub panel_spec: Option<etcharion_ops::PanelSpec>,
}

/// Opens a path from the interface, supplied by the application.
///
/// The parsers live in `etcharion-app`; the interface must not know Gerber from
/// ODB++, so the loader arrives as a function.
pub type OpenHook = Arc<dyn Fn(&[std::path::PathBuf]) -> Result<OpenedBoard, String> + Send + Sync>;

/// Which file dialog the shell is showing.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum FileDialog {
    /// Nothing is open.
    #[default]
    None,
    /// Choose a board or project to open.
    Open,
    /// Choose sources to import into a new project.
    Import,
    /// Choose where to write the project.
    Save,
    /// Choose where to write a report.
    SaveReport,
}

/// The writers the interface calls, kept together so the constructor stays one
/// line per group.
struct Hooks {
    /// Writes the board in the chosen export format.
    export: ExportHook,
    /// Writes the selected layers as a PDF.
    print: PrintHook,
}

/// The window and tool states, grouped so `Shell::new` stays one field per
/// surface instead of one line per dialog.
#[derive(Default)]
struct ShellUi {
    /// The oversize window, its numbers and whether it is open.
    oversize: windows::OversizeUi,
    /// The aperture recognition window and its last scan.
    recognition: windows::RecognitionUi,
    /// Help's search field and the open topic.
    help: windows::HelpUi,
    /// The align dialog, the two layers and the picks.
    align: windows::AlignUi,
    /// The measure popup of Panel mode.
    measure_ui: windows::MeasureUi,
    /// The armed Add flash tool.
    flash: placement::FlashPlace,
    /// The Add text tool, its box and its dialog.
    text: windows::TextUi,
    /// The Add polygon tool and the rings being drawn.
    polygon: polygon::PolygonUi,
    /// The Quick part dialog and its pads.
    quick: windows::QuickUi,
    /// The Reports window and its table.
    reports: windows::ReportsUi,
    /// The export dialog.
    export: windows::ExportUi,
    /// The print dialog.
    print: windows::PrintUi,
    /// The DFM profile book and editor.
    profiles: windows::ProfileUi,
    /// The DFM checklist search and waivers.
    dfm: windows::DfmUi,
    /// The drill dock and the tools it hides.
    drill: panels::DrillUi,
    /// Whether the parts window is open.
    parts_open: bool,
    /// Panel mode's steps, folded when true: array, features, result.
    panel_steps: panels::PanelSteps,
    /// The net assignment dialog.
    net: windows::NetUi,
    /// The via dialog.
    via: windows::ViaUi,
    /// The connect-two-objects dialog.
    connect: windows::ConnectUi,
    /// The cut-trace dialog.
    cut: windows::CutUi,
    /// Measured width of the DFM icon row, so it can be centred; zero until
    /// the first frame measures it.
    dfm_toolbar_w: f32,
    /// The same row with its primary icons and a More menu, for a narrow window.
    dfm_toolbar_narrow_w: f32,
    /// Waivers saved beside the layout, grouped by board.
    waiver_book: waiver_book::WaiverBook,
    /// The trace being drawn click by click.
    trace: draw_trace::TraceUi,
    /// The source and panel boards, and which one is in front.
    pub(crate) documents: documents::Documents,
    /// The document Stencil generates paste into.
    pub(crate) stencil_target: documents::StencilTarget,
    /// Per-aperture expansion overrides: copper layer index and D-code.
    pub(crate) stencil_overrides: std::collections::BTreeMap<(usize, u32), f32>,
    /// The paste aperture editor.
    pub(crate) stencil_paste: windows::StencilPasteUi,
}

struct Shell {
    localizer: Localizer,
    open: OpenHook,
    active_layer: Option<usize>,
    files: Files,
    layers: Vec<LayerRow>,
    camera: CameraController,
    fps: f32,
    last_frame: Option<Instant>,
    adapter: String,
    objects: usize,
    drawn_instances: usize,
    lit_pixels: (u32, u32),
    bounds: [f32; 4],
    /// The scene the GPU was built from, kept so a colour change can repaint it
    /// without rebuilding the geometry.
    scene: Scene,
    viewport: [f32; 2],
    board: shared::SharedBoard,
    index: PickIndex,
    render_state: egui_wgpu::RenderState,
    /// A command waiting for the selection it will act on.
    pending: Option<Pending>,
    /// A rebuilt board waiting for the paint callback to install it.
    pending_gpu: Arc<Mutex<Option<BoardGpu>>>,
    selection: Option<Hit>,
    /// The click stack: where the last click landed and how deep it went.
    pick_cycle: canvas::PickCycle,
    /// Rubber-band start in screen points.
    drag_select: Option<egui::Pos2>,
    /// Every hit a rubber band found; `selection` is the primary one.
    multi_selection: Vec<Hit>,
    measure: Vec<[f32; 2]>,
    tool_mode: ToolMode,
    show_labels: bool,
    labels_drawn: u64,
    theme: Theme,
    layout: Layout,
    mode: Mode,
    view3d: bool,
    fit_target: egui::Rect,
    table_tab: usize,
    selected_finding: Option<usize>,
    /// Severity filter of the DFM issue list; `None` shows everything.
    dfm_filter: Option<etcharion_dfm::Severity>,
    profile: String,
    nets: Option<usize>,
    panel_spec: etcharion_ops::PanelSpec,
    /// The last panel build, frozen while its board is in use.
    panel_build: panels::PanelBuild,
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
    show_film: bool,
    /// The windows and tools that carry their own state.
    ui: ShellUi,
    /// The writers the interface calls: export and print.
    hooks: Hooks,

    tables_tab: usize,
    saved: Option<String>,
    title: String,
    sources: Vec<etcharion_project::SourceFile>,
    show_about: bool,
    show_help: bool,
    show_shortcuts: bool,
    /// Layer whose name is being edited in the layer table.
    renaming: Option<usize>,
    /// What a click or a rubber band may pick.
    filter: SelectionFilter,

    preferences: preferences::PreferencesUi,
    palette_open: bool,
    palette_focus: bool,
    palette_query: String,
    palette_selection: usize,
    show_workspaces: bool,
    cam_stage: usize,
    cursor: canvas::Cursor,
    overlay: paint::Overlay,
    fit_scale: f32,
    units_mil: bool,
    snap_grid: bool,
    snap_object: bool,
    snap_step_mm: f32,
    filters: Filters,
    orbit_yaw: f32,
    orbit_pitch: f32,
    orbit_zoom: f32,
    needs_fit: bool,
    last_screen: Option<egui::Rect>,
    /// Armed origin and datum dialog.
    origins_ui: origins_ui::OriginsUi,
    applied_theme: Option<Theme>,
    persisted: Layout,
    job: Option<JobKind>,
    job_started: Option<Instant>,
    job_rx: Option<crossbeam_channel::Receiver<JobResult>>,
    workspace_name: String,
    workspaces: WorkspaceBook,
    recipes: RecipeBook,
    recipe_name: String,
    aperture_state: windows::ApertureState,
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
    /// Builds the board pass for the opened file and reports what it produced.
    fn build_gpu(
        render_state: &egui_wgpu::RenderState,
        board: &Board,
    ) -> (BoardGpu, Scene, (u32, u32), usize, String) {
        let scene = Scene::build(board);
        let gpu = BoardGpu::new(
            &render_state.device,
            &render_state.queue,
            render_state.target_format,
            &scene,
        );
        let lit_pixels = gpu.verify(&render_state.device, &render_state.queue);
        let drawn_instances = gpu.drawn_instances();
        let info = render_state.adapter.get_info();
        let driver = if info.driver_info.is_empty() {
            info.driver.clone()
        } else {
            info.driver_info.clone()
        };
        let adapter = format!("{} [{:?}, {driver}]", info.name, info.backend);
        (gpu, scene, lit_pixels, drawn_instances, adapter)
    }

    /// The layout for this board, with its origins adopted from the saved data.
    pub(crate) fn initial_layout(board: &mut Board, options: &ViewOptions) -> Layout {
        let layout = Layout::load_for(options.path.as_deref());
        origins_ui::OriginsUi::adopt_layout(board, &layout);
        layout
    }

    /// The camera the shell opens with: the board fitted, then the requested
    /// zoom factor.
    fn initial_camera(bounds: [f32; 4], zoom: f32) -> Camera {
        let mut camera = Camera::fit(bounds, [1600.0, 900.0]);
        if zoom > 0.0 {
            camera.scale *= zoom;
        }
        camera
    }

    fn new(
        cc: &eframe::CreationContext<'_>,
        mut board: Board,
        localizer: Localizer,
        options: &ViewOptions,
        open: OpenHook,
        export: ExportHook,
        print: PrintHook,
    ) -> Result<Self, String> {
        let render_state = cc
            .wgpu_render_state
            .as_ref()
            .ok_or_else(|| "the wgpu render state is unavailable".to_owned())?;
        let (gpu, scene, lit_pixels, drawn_instances, adapter) =
            Self::build_gpu(render_state, &board);
        let visible = default_visibility(gpu.layers());
        let camera = Self::initial_camera(gpu.bounds(), options.zoom);
        let (layers, objects) = (widgets::layer_rows(&board, &visible), board.object_count());
        let (layout, localizer) = language::start(&mut board, options, localizer);
        render_state.renderer.write().callback_resources.insert(gpu);
        let render_state: egui_wgpu::RenderState = (*render_state).clone();
        Ok(Self {
            localizer,
            open,
            hooks: Hooks { export, print },
            active_layer: None,
            files: Files::new(options.path.as_deref()),
            layers,
            camera: CameraController::new(camera),
            fps: 0.0,
            last_frame: None,
            adapter,
            objects,
            drawn_instances,
            lit_pixels,
            bounds: scene.bounds,
            scene,
            viewport: [1600.0, 900.0],
            index: PickIndex::build(&board),
            board: shared::SharedBoard::new(board),
            render_state,
            pending: None,
            pending_gpu: Arc::new(Mutex::new(None)),
            selection: None,
            pick_cycle: canvas::PickCycle::default(),
            drag_select: None,
            multi_selection: Vec::new(),
            measure: Vec::new(),
            tool_mode: ToolMode::Select,
            show_labels: options.labels,
            labels_drawn: 0,
            theme: Theme::from_name(&layout.theme),
            mode: layout.mode,
            layout: layout.clone(),
            view3d: false,
            fit_target: egui::Rect::NOTHING,
            table_tab: 0,
            selected_finding: None,
            dfm_filter: None,
            profile: "jlcpcb".to_owned(),
            nets: None,
            panel_spec: layout.panel_spec.clone(),
            panel_build: panels::PanelBuild::default(),
            library_selection: None,
            component_selection: None,
            selected_pin: None,
            stencil_expansion_mm: 0.0,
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
            show_film: false,
            ui: ShellUi::default(),
            tables_tab: 0,
            saved: None,
            title: options.title.clone(),
            sources: options.sources.clone(),
            history: History::new(100),
            rebuild_ms: 0.0,
            show_about: false,
            show_help: false,
            preferences: preferences::PreferencesUi::default(),
            show_shortcuts: false,
            renaming: None,
            filter: SelectionFilter::default(),
            palette_open: false,
            palette_focus: false,
            palette_query: String::new(),
            palette_selection: 0,
            show_workspaces: false,
            cam_stage: 0,
            cursor: canvas::Cursor::default(),
            overlay: paint::Overlay::default(),
            fit_scale: camera.scale,
            units_mil: false,
            snap_grid: true,
            snap_object: true,
            snap_step_mm: 1.0,
            filters: Filters::default(),
            orbit_yaw: -0.7,
            orbit_pitch: 0.9,
            orbit_zoom: 1.0,
            needs_fit: true,
            last_screen: None,
            origins_ui: origins_ui::OriginsUi::default(),
            applied_theme: None,
            persisted: layout.clone(),
            job: None,
            job_started: None,
            job_rx: None,
            workspace_name: String::new(),
            workspaces: WorkspaceBook::load(),
            recipes: RecipeBook::load(),
            recipe_name: String::new(),
            aperture_state: windows::ApertureState::default(),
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
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
