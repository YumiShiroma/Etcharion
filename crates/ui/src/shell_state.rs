//! The shell's grouped state: what a frame measured, which menus are open and
//! what the manufacturing editors are building.
//!
//! [`Shell`](crate::Shell) keeps the fields that one surface reads together in
//! these structs, so the constructor is a short list of groups instead of more
//! than a hundred single fields.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::{JobKind, JobResult, ShapeChoice, panels, windows};

/// What the frame measured: its timing, the counters the GPU reported and the
/// viewport they were measured in.
///
/// The numbers that only a painted frame knows live together, so a status line
/// or an exit check reads them from one place and the constructor passes the
/// GPU's report once.
pub(crate) struct FrameState {
    /// Frames drawn per second, averaged over the recent frame times.
    pub(crate) fps: f32,
    /// When the previous frame began.
    pub(crate) last_frame: Option<Instant>,
    /// The adapter's name, backend and driver, for About.
    pub(crate) adapter: String,
    /// Objects in the board and the instances the GPU drew for them.
    pub(crate) objects: usize,
    pub(crate) drawn_instances: usize,
    /// Pixels the verification pass lit, in x and y.
    pub(crate) lit_pixels: (u32, u32),
    /// Board bounds and viewport size in points.
    pub(crate) bounds: [f32; 4],
    pub(crate) viewport: [f32; 2],
    /// The free area the last fit targeted and the scale it produced.
    pub(crate) fit_target: egui::Rect,
    pub(crate) fit_scale: f32,
    /// The board still has to be fitted to the window.
    pub(crate) needs_fit: bool,
    /// The free area of the previous frame, for a resize.
    pub(crate) last_screen: Option<egui::Rect>,
    /// Frames drawn and their durations, for the average and the exit count.
    pub(crate) frames: u64,
    pub(crate) frame_times: VecDeque<Duration>,
    /// How long the last board rebuild took.
    pub(crate) rebuild_ms: f64,
    /// D-code labels drawn in the current frame.
    pub(crate) labels_drawn: u64,
    /// Objects in the board, as the statistics panel counts them.
    pub(crate) object_count: usize,
    /// The background job in flight and where its results arrive.
    pub(crate) job: Option<JobKind>,
    pub(crate) job_started: Option<Instant>,
    pub(crate) job_rx: Option<crossbeam_channel::Receiver<JobResult>>,
    /// Close the window after this many frames, for measurement runs.
    pub(crate) exit_after: Option<u32>,
}

impl FrameState {
    /// The counters reported by a freshly built board.
    pub(crate) fn measured(
        adapter: String,
        objects: usize,
        drawn_instances: usize,
        lit_pixels: (u32, u32),
        bounds: [f32; 4],
        fit_scale: f32,
        exit_after: Option<u32>,
    ) -> Self {
        Self {
            adapter,
            objects,
            drawn_instances,
            lit_pixels,
            bounds,
            fit_scale,
            exit_after,
            object_count: objects,
            ..Self::default()
        }
    }
}

impl Default for FrameState {
    fn default() -> Self {
        Self {
            fps: 0.0,
            last_frame: None,
            adapter: String::new(),
            objects: 0,
            drawn_instances: 0,
            lit_pixels: (0, 0),
            bounds: [0.0; 4],
            viewport: [1600.0, 900.0],
            fit_target: egui::Rect::NOTHING,
            fit_scale: 0.0,
            needs_fit: true,
            last_screen: None,
            frames: 0,
            frame_times: VecDeque::new(),
            rebuild_ms: 0.0,
            labels_drawn: 0,
            object_count: 0,
            job: None,
            job_started: None,
            job_rx: None,
            exit_after: None,
        }
    }
}

/// Which menus, tabs, palettes and pages the user opened.
///
/// Every flag starts closed and every selection starts at its first entry, so
/// the whole surface is one `Default`.
#[derive(Default)]
pub(crate) struct MenuState {
    /// The windows the top bar and the menus open.
    pub(crate) show_tables: bool,
    pub(crate) show_dfm: bool,
    pub(crate) show_stackup: bool,
    pub(crate) show_film: bool,
    pub(crate) show_about: bool,
    pub(crate) show_help: bool,
    pub(crate) show_shortcuts: bool,
    pub(crate) show_workspaces: bool,
    /// The command palette, its query and the highlighted entry.
    pub(crate) palette_open: bool,
    pub(crate) palette_focus: bool,
    pub(crate) palette_query: String,
    pub(crate) palette_selection: usize,
    /// The data dock's tab, the tables window's tab and the CAM stage.
    pub(crate) table_tab: usize,
    pub(crate) tables_tab: usize,
    pub(crate) cam_stage: usize,
}

/// The draft state of the editors that build manufacturing output: the
/// aperture and footprint libraries, stencil and film compensation, and the
/// panel specification.
///
/// The numbers are the editor's last values, not the board's, so they survive
/// a document switch and start from the same place every session.
pub(crate) struct EditorState {
    /// The aperture editor's shape, numbers and the library's last pick.
    pub(crate) aperture_state: windows::ApertureState,
    pub(crate) aperture_name: String,
    pub(crate) aperture_shape: ShapeChoice,
    pub(crate) aperture_width_mm: f32,
    pub(crate) aperture_height_mm: f32,
    pub(crate) aperture_radius_mm: f32,
    /// The footprint editor and the pads it is building.
    pub(crate) show_footprint_editor: bool,
    pub(crate) footprint_name: String,
    pub(crate) footprint_pads: Vec<[f32; 3]>,
    /// Stencil expansion and thickness, and the last paste summary.
    pub(crate) stencil_expansion_mm: f32,
    pub(crate) stencil_thickness_mm: f32,
    pub(crate) stencil: Option<etcharion_ops::StencilSummary>,
    /// Etch and film compensation: what a plot is compensated with.
    pub(crate) film_spec: etcharion_ops::FilmSpec,
    pub(crate) film: Option<etcharion_ops::FilmSummary>,
    /// Pixels per point, which the aperture preview and the canvas share.
    pub(crate) ppp: f32,
    /// The DFM profile the checklist runs.
    pub(crate) profile: String,
    /// The panel specification and the last build, frozen while its board is
    /// in use.
    pub(crate) panel_spec: etcharion_ops::PanelSpec,
    pub(crate) panel_build: panels::PanelBuild,
    /// The picked library part, component and pin.
    pub(crate) library_selection: Option<String>,
    pub(crate) component_selection: Option<usize>,
    pub(crate) selected_pin: Option<usize>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            aperture_state: windows::ApertureState::default(),
            aperture_name: "Custom pad".to_owned(),
            aperture_shape: ShapeChoice::Rectangle,
            aperture_width_mm: 1.6,
            aperture_height_mm: 0.9,
            aperture_radius_mm: 0.15,
            show_footprint_editor: false,
            footprint_name: "0603".to_owned(),
            footprint_pads: vec![[-0.5, 0.0, 0.6], [0.5, 0.0, 0.6]],
            stencil_expansion_mm: 0.0,
            stencil_thickness_mm: 0.12,
            stencil: None,
            film_spec: etcharion_ops::FilmSpec::default(),
            film: None,
            ppp: 1.0,
            profile: "jlcpcb".to_owned(),
            panel_spec: etcharion_ops::PanelSpec::default(),
            panel_build: panels::PanelBuild::default(),
            library_selection: None,
            component_selection: None,
            selected_pin: None,
        }
    }
}
