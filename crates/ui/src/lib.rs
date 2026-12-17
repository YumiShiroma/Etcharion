//! The egui shell.
//!
//! The board is drawn by a wgpu paint callback into the same render pass as the
//! interface, so there is no widget compositing. Everything the shell needs from
//! the renderer is a [`BoardGpu`] in the callback resources and a [`Camera`].

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::sync::{Arc, Mutex};

use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};
use etcharion_i18n::Localizer;
use etcharion_model::{Board, LayerKind, Nm, ObjectKind, OriginKind, Origins, Point, StackupLayer};
use serde::{Deserialize, Serialize};
mod brand;
mod browser;
mod camera;
mod canvas;
mod chrome;
mod commands;
mod delete;
mod dfm_marks;
mod documents;
mod draw;
mod draw_trace;
mod edit_status;
mod fiducials;
mod files;
mod finding_rows;
mod fonts;
mod frame_book;
mod gpu_watch;
mod hatch;
mod icons;
mod import;
mod info_rows;
mod input;
mod jobs;
mod kind_chips;
mod net_cache;
mod netlist_ui;
mod object_marks;
mod ribbon;
mod rotate;

mod api;
mod armed;

pub use api::*;
pub use jobs::Progress;
pub(crate) use jobs::{IoResult, IoStart, JobKind, JobResult};
mod label_cache;
mod language;
mod layer_lock;
mod layer_row;
mod layout;
mod layout_io;
mod library_place;
mod move_copy;
mod object_info;
mod options;
mod oriented;
mod origins_ui;
mod pad_shapes;
mod pad_stack;
mod paint;
mod palette;
mod panels;
mod panic_guard;
mod part_frame;
mod parts_view;
mod pending;
mod picking;
mod placement;
mod places;
mod pointer;
mod pointer_trace;
mod polygon;
mod preferences;
mod privacy;
mod profile_book;
mod properties;
mod recipe;
mod recovery;
mod recovery_ui;
mod refresh;
mod relaunch;
mod report;
mod round;
mod shared;
mod shell;
mod shell_build;
mod shell_state;
mod shell_update;
mod shortcuts;
mod stack_order;
pub mod startup;
mod template_library;
#[cfg(test)]
mod test_support;
mod text_outline;
mod theme;
mod tool_strip;
mod trim;
mod ui_kit;
mod unsaved;
mod view;
mod view_labels;
mod waiver_book;
mod warp;
mod widgets;
mod windows;
mod workspace;
use camera::CameraController;
pub(crate) use commands::{Command, Picks};
use etcharion_ops::History;
use etcharion_render::{
    BoardBuffers, BoardGpu, Camera, Hit, PickIndex, Scene, default_visibility, layer_colour, linear,
};
use files::Files;
pub use layout::{Density, InputProfile, Layout, Mode, RibbonArrangement, ToolbarWidth};
pub use options::ViewOptions;
use panels::{ApertureRows, FindingCounts, FindingGroups, PartSearch, StencilApertures};
pub use part_frame::{PartFrame, part_frame};
use recipe::{RecipeBook, StencilRecipe};
use shell_state::{EditorState, FitRequest, FrameState, MenuState};
use shortcuts::shortcuts_with;
pub(crate) use trim::TrimMode;
use windows::StackupView;
use workspace::WorkspaceBook;

/// One editing action from a menu item or a key.
#[derive(Copy, Clone, Debug, PartialEq)]
enum EditAction {
    /// Rotate by degrees around the object centre.
    Rotate(f64),
    /// Mirror across the vertical axis.
    MirrorX,
    /// Mirror across the horizontal axis.
    MirrorY,
    /// Move by millimetres.
    Nudge(f32, f32),
    /// Widen (+) or narrow (-) by a step.
    Widen(i8),
}

/// The search fields of the filter surfaces.
///
/// The layer panel narrows the stack; the data dock searches layers, apertures
/// and parts; the shortcut reference searches actions and keys. One struct keeps
/// them out of the shell's field list, which is the file's last size pressure.
#[derive(Clone, Debug, Default)]
pub(crate) struct Filters {
    /// Filter typed in the layer panel.
    pub layer: String,
    /// Search field of the data dock.
    pub table: String,
    /// Ask the dock's search field to take focus on the next frame.
    pub focus_table: bool,
    /// Search field of the shortcut reference.
    pub shortcuts: String,
}

/// What a click or a rubber band is allowed to pick.
///
/// Picking already skips hidden layers; this is the second gate, so a board can
/// be worked on with only its copper in reach, or only its mask.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SelectionFilter {
    /// One flag per [`LayerKind`], in the order of [`SelectionFilter::KINDS`].
    #[serde(default = "open_kinds")]
    pub kinds: [bool; 8],
    /// One flag per board layer, in board order.
    #[serde(default)]
    pub layers: Vec<bool>,
    /// D-codes the user switched off.
    ///
    /// Gerber numbers apertures per file, so one code can differ between two
    /// layers; the dock lists codes once, as the reference does, and a switched
    /// code is switched wherever it appears.
    #[serde(default)]
    pub apertures_off: std::collections::BTreeSet<u32>,
    /// Nets the user switched off, by the connectivity pass's identifier.
    ///
    /// A net is not a layer or an aperture: it crosses both, and a technician
    /// who wants to pick everything but the ground plane needs this gate.
    #[serde(default)]
    pub nets_off: std::collections::BTreeSet<u32>,
}

/// The bucket flags a filter with nothing switched off has.
fn open_kinds() -> [bool; 8] {
    [true; 8]
}

impl Default for SelectionFilter {
    fn default() -> Self {
        Self {
            kinds: open_kinds(),
            layers: Vec::new(),
            apertures_off: std::collections::BTreeSet::new(),
            nets_off: std::collections::BTreeSet::new(),
        }
    }
}

impl SelectionFilter {
    /// Fits the per-layer flags to the stack the window just opened.
    ///
    /// A layer the board no longer has loses its flag, and a new layer is
    /// pickable until the user says otherwise; the two code sets are kept
    /// because a D-code or a net is not tied to a layer index.
    pub(crate) fn fit_layers(&mut self, layers: usize) {
        self.layers.resize(layers, true);
    }

    /// Resets every gate to open for a newly opened board.
    pub(crate) fn reset_for_board(&mut self, layers: usize) {
        *self = Self::default();
        self.layers.resize(layers, true);
    }
    /// Whether any gate is closed, so the panel header can say so.
    #[must_use]
    pub(crate) fn is_active(&self) -> bool {
        self.kinds.contains(&false)
            || self.layers.contains(&false)
            || !self.apertures_off.is_empty()
            || !self.nets_off.is_empty()
    }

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

    /// Whether an aperture may be picked; zero-code objects leave with a narrowed filter.
    #[must_use]
    pub(crate) fn allows_aperture(&self, code: u32) -> bool {
        !self.apertures_off.contains(&code) && (code != 0 || self.apertures_off.is_empty())
    }

    /// Whether an object on this net may be picked.
    ///
    /// An object the connectivity pass could not place in a net is always
    /// reachable: a switched-off net must not take the whole board with it.
    #[must_use]
    pub(crate) fn allows_net(&self, net: Option<u32>) -> bool {
        net.is_none_or(|id| !self.nets_off.contains(&id))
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
    /// Rotate by degrees around the mode datum.
    Rotate(f64),
    /// Mirror across the vertical axis.
    MirrorX,
    /// Mirror across the horizontal axis.
    MirrorY,
    /// Delete the selection.
    Delete,
    /// Delete the collected parts.
    DeletePart,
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
    /// Name the net of the picked objects.
    Net,
    /// Place a through via at the picked pad.
    Via,
    /// Cut one collected object, or every object a drawn line crosses.
    Trim(TrimMode),
    /// Collect copper pads and open the stencil aperture on them.
    StencilAperture,
    CollectFiducials,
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
    /// The Fluent key naming the family.
    const fn key(self) -> &'static str {
        match self {
            Self::Circle => "shape-circle",
            Self::Rectangle => "shape-rectangle",
            Self::Obround => "shape-obround",
            Self::Polygon => "shape-polygon",
            Self::Outline => "shape-outline",
            Self::Donut => "aperture-donut",
            Self::Thermal => "aperture-thermal",
            Self::DPack => "aperture-dpack",
            Self::HomePlate => "aperture-homeplate",
        }
    }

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

/// The one state that owns the next canvas click.
///
/// Every surface that can be armed answers [`Shell::armed`], so the status
/// line, the ribbon, the palette and the cursor cannot name different owners.
/// The variants are mutually exclusive by construction: [`Shell::disarm_all`]
/// leaves every one before an armer sets its own.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum Armed {
    /// A command that collects its objects before the right button runs it.
    Pending(Pending),
    /// The move tool, waiting for a pick or a drag.
    Move,
    /// The measure tool, waiting for its two points.
    Measure,
    /// A trace being drawn click by click.
    Trace,
    /// A polygon or contour being drawn click by click.
    Polygon,
    /// A circle, ellipse or arc being drawn click by click.
    Round(round::RoundKind),
    /// Add flash, waiting for a board click.
    Flash,
    /// Add text, waiting for a box or with its dialog open.
    Text,
    /// A library row waiting for a board click.
    LibraryPlace,
    /// The Trim tool's object cut, collecting its object or clicks.
    TrimObject,
    /// One of the origins, waiting for a board click.
    Origin(OriginKind),
    /// A panel tab tool, waiting for a tab click or a box.
    Panel(panels::PanelTool),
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
    /// Toggle D-code labels.
    Labels,
    /// Undo.
    Undo,
    /// Redo.
    Redo,
    /// Build a panel from the specification.
    BuildPanel,
    /// Place a perforated tab on the panel's cut line.
    PlaceTab,
    /// Pick tabs to inspect or drag.
    SelectTabs,
    /// Turn the picked tabs a quarter turn.
    RotateTabs,
    /// Remove the picked tabs, generated bridges included.
    DeleteTabs,
    /// Collect apertures from the board.
    Collect,
    /// Open the aperture editor.
    NewAperture,
    /// Collect copper pads into a stencil opening.
    StencilAperture,
    FiducialLayer,
    CollectFiducials,
    /// Open the aperture library.
    ApertureLibrary,
    /// Open the footprint editor.
    NewFootprint,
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
    /// Cut one object or everything a drawn line crosses.
    Trim,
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
    const fn key(self) -> &'static str {
        match self {
            Self::Fit => "action-fit",
            Self::FitWindow => "action-fit-window",
            Self::Pour => "action-pour",
            Self::Dfm => "action-dfm",
            Self::Stackup => "action-stackup",
            Self::Labels => "action-labels",
            Self::Undo => "action-undo",
            Self::Redo => "action-redo",
            Self::BuildPanel => "action-build-panel",
            Self::PlaceTab => "action-place-tab",
            Self::SelectTabs => "action-select-tabs",
            Self::RotateTabs => "action-rotate-tabs",
            Self::DeleteTabs => "action-delete-tabs",
            Self::Collect => "action-collect",
            Self::NewAperture => "action-new-aperture",
            Self::StencilAperture => "action-new-stencil-aperture",
            Self::FiducialLayer => "action-fiducial-layer",
            Self::CollectFiducials => "action-collect-fiducials",
            Self::ApertureLibrary => "action-aperture-library",
            Self::NewFootprint => "action-new-footprint",
            Self::Apply => "action-place",
            Self::GeneratePaste => "action-generate-paste",
            Self::SaveRecipe => "action-save-recipe",
            Self::ExtractNets => "action-extract-netlist",
            Self::Move => "action-move",
            Self::Delete => "action-delete",
            Self::Net => "action-net",
            Self::Via => "action-via",
            Self::Connect => "action-connect",
            Self::Trim => "action-trim",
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

pub(crate) use kind_chips::kind_chips;
pub(crate) use layer_row::LayerRow;
pub(crate) use net_cache::{NetCache, NetReportCache};
pub(crate) use stack_order::StackRow;
pub(crate) use widgets::{floating_window, window_above_chrome, window_rect};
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
    let localizer = Localizer::new(&options.language).map_err(|error| {
        startup::message("locale", &error.to_string());
        error.to_string()
    })?;
    startup::note(&format!("locale: {}", options.language));
    startup::note(&format!(
        "gpu: requesting {:?}",
        etcharion_render::backends()
    ));
    startup::note_adapters(&etcharion_render::list_adapters());

    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    // eframe 0.36.2 installs no policy of its own through `NativeOptions`, so
    // the surface hook is ours: the log must name an acquisition that failed
    // after suspend, and the recovery state machine can ask for a recreation.
    let gpu_watch = Arc::new(gpu_watch::GpuWatch::new());
    wgpu_options.on_surface_status = gpu_watch.surface_policy();
    wgpu_options.surface.present_mode = if options.vsync && Layout::load().vsync {
        wgpu::PresentMode::AutoVsync
    } else {
        wgpu::PresentMode::AutoNoVsync
    };
    if let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = etcharion_render::backends();
        setup.power_preference = wgpu::PowerPreference::HighPerformance;
        let preference = Layout::load().gpu.parse().unwrap_or(options.preference);
        setup.native_adapter_selector =
            Some(Arc::new(move |adapters: &[wgpu::Adapter], _surface| {
                adapters
                    .iter()
                    .enumerate()
                    .min_by_key(|(index, adapter)| {
                        let info = adapter.get_info();
                        (
                            etcharion_render::backend_rank(info.backend),
                            preference.rank(info.device_type),
                            *index,
                        )
                    })
                    .map(|(_, adapter)| adapter.clone())
                    .ok_or_else(|| {
                        // A clean Windows machine has neither a Vulkan runtime
                        // nor the DX12 shader compiler; saying "no adapter"
                        // sends the reader looking in the wrong place.
                        format!(
                            "no usable GPU adapter: wgpu asked for Vulkan first and DX12 second, \
                             and found none. Install the graphics driver from the GPU vendor \
                             (NVIDIA, AMD or Intel); that driver supplies the Vulkan runtime. \
                             A Microsoft Basic Display Adapter or a remote desktop session \
                             supplies neither. Preference: {preference}."
                        )
                    })
            }));
        gpu_watch::enable_adapter_formats(setup);
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(options.title.clone())
        .with_inner_size([1600.0, 900.0])
        .with_app_id("etcharion");
    match brand::mark_icon(256) {
        Some(icon) => viewport = viewport.with_icon(icon),
        // A missing icon is a cosmetic loss, not a reason to refuse to start:
        // the SVG is compiled in and can only fail if it was damaged.
        None => eprintln!("etcharion: the window icon could not be built; starting without it"),
    }
    let native = eframe::NativeOptions {
        // The window asks for a sensible size and lets the compositor decide
        // the rest: a client that maximizes itself fights a tiling layout, and
        // under niri `set_maximized` means "to the edges", not the maximized
        // column a tiling user gets from `maximize-column`.
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options,
        ..Default::default()
    };

    startup::note("window: creating");
    let shell_watch = Arc::clone(&gpu_watch);
    eframe::run_native(
        "etcharion",
        native,
        Box::new(move |cc| {
            startup::note("fonts: installing");
            fonts::install(&cc.egui_ctx);
            startup::note("fonts: installed");
            let mut app = Shell::new(
                cc,
                board,
                localizer,
                &options,
                open,
                Hooks {
                    export,
                    print,
                    watch: shell_watch,
                },
            )
            .inspect_err(|error| startup::message("shell", error))?;
            // The window is up before the board is read: a large job takes
            // minutes, and the card says what is happening.
            if !options.open.is_empty() {
                app.spawn_load(options.open.clone());
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|error| {
        startup::message("window", &error.to_string());
        error.to_string()
    })
}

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
    /// Choose where to write a problem report as plain text.
    SaveProblem,
    /// Choose an IPC-D-356 netlist for the DFM report.
    Netlist,
    /// Choose a DFM template JSON file to import.
    Template,
}

/// The writers the interface calls, kept together so the constructor stays one
/// line per group.
struct Hooks {
    /// Writes the board in the chosen export format.
    export: ExportHook,
    /// Writes the selected layers as a PDF.
    print: PrintHook,
    /// What happened to the surface and the device before the shell existed.
    watch: Arc<gpu_watch::GpuWatch>,
}

/// The window and tool states, grouped so `Shell::new` stays one field per
/// surface instead of one line per dialog.
#[derive(Default)]
struct ShellUi {
    /// The About window's forced rect and copy feedback.
    about: windows::AboutUi,
    /// The problem report: description, opt-in name and preview.
    report: windows::ReportUi,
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
    /// The armed library placement: the next board click drops the row.
    library_place: library_place::LibraryPlace,
    /// The Add text tool, its box and its dialog.
    text: windows::TextUi,
    /// The Add polygon tool and the rings being drawn.
    polygon: polygon::PolygonUi,
    /// The Add circle, Add ellipse and Add arc tools.
    round: round::RoundUi,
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
    /// The netlist attached to the DFM report.
    netlist: netlist_ui::NetlistUi,
    /// The drill dock and the tools it hides.
    drill: panels::DrillUi,
    /// Whether the parts window is open.
    parts_open: bool,
    /// Panel mode's steps, folded when true: array, features, result.
    panel_steps: panels::PanelSteps,
    /// The Place tab tool, its selection and the drag in progress.
    tab: panels::TabTool,
    /// The net assignment dialog.
    net: windows::NetUi,
    /// The voltage draft of the net selected in the Info card.
    net_voltage: panels::NetVoltageUi,
    /// The via dialog.
    via: windows::ViaUi,
    /// The connect-two-objects dialog.
    connect: windows::ConnectUi,
    /// The Trim tool's Object-mode form and the object it targets.
    trim_object: windows::TrimObjectUi,
    /// The Trim tool's mode and the two ends of its line.
    trim: trim::TrimUi,
    /// Width the mode's row needs, and the width every cell in it takes.
    ribbon_content_w: f32,
    ribbon_cell_w: f32,
    /// Whether the row has to fold into a More menu at this window width.
    ribbon_narrow: bool,
    /// Width the ribbon drew this frame, so the options strip under it shares
    /// the same block instead of measuring the tools a second time.
    toolbar_w: f32,
    /// The strip row's measured width, frame padding included, last frame.
    strip_measured_w: f32,
    /// Height the status band needed last frame, its padding included.
    status_need_h: f32,
    /// The area width the strip drew last frame, after clamping and hysteresis.
    strip_applied_w: f32,
    /// The tool the two widths belong to; a change resets them.
    strip_measured_tool: Option<crate::tool_strip::StripTool>,
    /// Waivers saved beside the layout, grouped by board.
    waiver_book: waiver_book::WaiverBook,
    /// The stencil frames installed on this machine.
    pub(crate) frame_book: frame_book::FrameBook,
    /// The stencil frame card, its library and the import.
    pub(crate) frames: windows::FrameUi,
    /// The trace being drawn click by click.
    trace: draw_trace::TraceUi,
    /// The panel Reset question, waiting for its answer.
    pub(crate) panel_reset: documents::PanelReset,
    /// The source and panel boards, and which one is in front.
    pub(crate) documents: documents::Documents,
    /// The document Stencil generates paste into.
    pub(crate) stencil_target: documents::StencilTarget,
    /// Per-aperture expansion overrides: copper layer index and D-code.
    pub(crate) stencil_overrides: std::collections::BTreeMap<(usize, u32), f32>,
    /// The paste aperture editor.
    pub(crate) stencil_paste: windows::StencilPasteUi,
    /// Whether the colour picker's current press has opened an undo step.
    /// The rule lives in `colour_coalesce`.
    pub(crate) colour_step_open: bool,
    /// The layer the Layers minus button asked to delete, waiting for its answer.
    pub(crate) layer_delete: Option<usize>,
    /// The Move/Copy selection-to-placement flow and its copy target layer.
    pub(crate) move_copy: move_copy::MoveCopy,
    /// A close or open that is waiting for the unsaved-edits question.
    pub(crate) unsaved: unsaved::UnsavedPrompt,
}

impl ShellUi {
    /// The window state with the books that live beside the layout.
    ///
    /// Kept out of `Shell::new` so that constructor stays a field per surface.
    fn with_books() -> Self {
        Self {
            frame_book: frame_book::FrameBook::load(),
            ..Self::default()
        }
    }
}

/// The layout on disk and the changes that are not there yet.
///
/// Automatic saves move `persisted`; only that baseline decides whether an
/// edit still owes a write. `unsaved` is the exact layout the last automatic
/// save refused, so the end of a frame reports the failure once and retries
/// only when the layout changes instead of on every frame. `settle` holds a
/// change until it has stood still, with the instant it was last seen in the
/// frame context's seconds.
pub(crate) struct LayoutSave {
    /// The copy the settings file holds; a write moves it only when it worked.
    pub(crate) persisted: Layout,
    /// The layout the last automatic save refused, if it is still current.
    pub(crate) unsaved: Option<Layout>,
    /// The change waiting for the debounce to close, and when it last moved.
    pub(crate) settle: Option<(Layout, f64)>,
}

impl LayoutSave {
    /// Starts a session whose file already holds `layout`.
    pub(crate) fn new(layout: &Layout) -> Self {
        Self {
            persisted: layout.clone(),
            unsaved: None,
            settle: None,
        }
    }
}

struct Shell {
    localizer: Localizer,
    open: OpenHook,
    active_layer: Option<usize>,
    /// Layers picked in the data panel: a Shift range or Ctrl toggles. The
    /// active layer is the last one clicked; the set is what the eye and the
    /// delete act on.
    layer_selection: std::collections::BTreeSet<usize>,
    /// Where a Shift range starts.
    layer_anchor: Option<usize>,
    files: Files,
    layers: Vec<LayerRow>,
    camera: CameraController,
    /// The scene the GPU was built from, kept so a colour change can repaint it
    /// without rebuilding the geometry.
    scene: Scene,
    /// The vertex buffers the pass uploaded, so a colour change rewrites the
    /// layer where it already is instead of building a pipeline and a scene.
    buffers: Option<BoardBuffers>,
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
    theme: Theme,
    /// The icon pack in force: bundled drawings with the imported pack on top.
    icons: icons::IconPack,
    /// Short git hash this binary was built from.
    build_commit: &'static str,
    /// Date of that commit.
    build_date: &'static str,
    /// The version About prints: the release, else the stage.
    build_version: &'static str,
    layout: Layout,
    /// What this session may remember and which folders it must hide.
    privacy: privacy::Privacy,
    mode: Mode,
    nets: Option<usize>,
    dfm: Option<etcharion_dfm::Report>,
    /// The folded findings of `dfm`, kept until the report, the filter or the
    /// search changes.
    finding_groups: FindingGroups,
    /// The severity counts of `dfm`, walked once per report and waiver set.
    finding_counts: FindingCounts,
    /// The aperture rows of the data dock, kept until the board changes.
    aperture_rows: ApertureRows,
    /// The searchable spelling of every component, kept per board.
    part_search: PartSearch,
    /// The Stencil panel's per-aperture override rows, kept per board.
    stencil_apertures: StencilApertures,
    /// The stackup window's preview, labels and rows, kept per stackup edit.
    stackup_view: StackupView,
    /// The drill transitions the stackup window shows, kept per board revision.
    transitions: shell_state::TransitionCache,
    /// The board and drawing sizes of the empty inspector, measured per board.
    board_sizes: panels::BoardSizes,
    /// The part frames of the board, rebuilt when a component or pad moves.
    part_frames: parts_view::PartFrames,
    /// The drill tool rows of the dock, rebuilt when the board changes.
    drill_rows: panels::DrillRows,
    /// The pad outline under each hole the pad stack has shown.
    pad_outlines: pad_stack::PadOutlines,
    /// The D-code anchors of one view and the key their buffer follows.
    label_cache: label_cache::LabelCache,
    saved: Option<String>,
    title: String,
    sources: Vec<etcharion_project::SourceFile>,
    /// Layer whose name is being edited in the layer table.
    renaming: Option<usize>,
    /// What a click or a rubber band may pick.
    filter: SelectionFilter,
    /// Object-to-net answers, rebuilt when the board changes.
    net_cache: NetCache,
    /// The pin report of the nets table, rebuilt when the board changes.
    net_report: NetReportCache,
    preferences: preferences::PreferencesUi,
    cursor: canvas::Cursor,
    overlay: paint::Overlay,
    units_mil: bool,
    filters: Filters,
    /// Armed origin and datum dialog.
    origins_ui: origins_ui::OriginsUi,
    applied_theme: Option<Theme>,
    /// The layout on disk, the failed write and the change waiting to settle.
    layout_save: LayoutSave,
    /// The layout the person last confirmed with **Apply**, or the startup one.
    /// Automatic saves move `persisted`; only this baseline decides whether
    /// Apply is still offered.
    applied: Layout,
    workspace_name: String,
    workspaces: WorkspaceBook,
    recipes: RecipeBook,
    recipe_name: String,
    history: History,
    /// The windows and tools that carry their own state.
    ui: ShellUi,
    /// The writers the interface calls: export and print.
    hooks: Hooks,
    /// What the frame measured: timing, counters and the fitted viewport.
    frame: FrameState,
    /// What happened to the surface and the device, and what to do about it.
    gpu_watch: Arc<gpu_watch::GpuWatch>,
    recovery: recovery::Recovery,
    /// Whether a resume may restart this process, and the arguments it keeps.
    launch: relaunch::Launch,
    /// The focus and occlusion the last frame saw, for transition logging.
    focused: Option<bool>,
    occluded: Option<bool>,
    /// Whether the present-failure timer has already fired for this streak.
    present_trouble: bool,
    /// Set by the shortcut, consumed once by the frame.
    rebuild_request: bool,
    /// Which menus, tabs and palettes are open.
    menus: MenuState,
    /// The draft state of the manufacturing editors.
    editors: EditorState,
}
/// One millimetre in mils: a mil is a thousandth of an inch, so a millimetre is
/// almost forty of them.
pub(crate) const MIL_PER_MM: f64 = 1000.0 / 25.4;
/// Multiplier from millimetres to the unit the interface is read in.
pub(crate) fn unit_scale(units_mil: bool) -> f64 {
    if units_mil { MIL_PER_MM } else { 1.0 }
}
/// Seconds since the Unix epoch, for the `created` field of a waiver.
///
/// A clock before 1970, which a real machine does not have, records zero rather
/// than failing the decision.
pub(crate) fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}
/// Build-channel predicates; they live beside the shell's constructor.
pub(crate) use shell_build::{allowed_in_build, dev_build};
#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
