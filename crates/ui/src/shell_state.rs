//! The shell's grouped state: what a frame measured, which menus are open and
//! what the manufacturing editors are building.
//!
//! [`Shell`](crate::Shell) keeps the fields that one surface reads together in
//! these structs, so the constructor is a short list of groups instead of more
//! than a hundred single fields.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::shared::{BoardKey, SharedBoard};
use crate::{JobKind, JobResult, ShapeChoice, panels, windows};

/// The stackup window's drill transitions, rebuilt only when the board moves.
///
/// The report walks every drill and queries the connectivity pass's own copper
/// index, which is tens of milliseconds on a dense board. The window asks for it
/// on every frame it is open, so it is kept by the board's identity and
/// revision, exactly as the aperture and drill rows are; a stackup edit is data
/// and does not move either, and therefore does not rebuild it.
#[derive(Default)]
pub(crate) struct TransitionCache {
    key: Option<(usize, u64)>,
    summary: Option<Arc<etcharion_netlist::spans::SpanSummary>>,
    /// Holes the last call built, for the cache test.
    pub(crate) built: usize,
}

impl TransitionCache {
    /// The transitions of the board in front, rebuilt only when its key moved.
    pub(crate) fn summary(
        &mut self,
        board: &SharedBoard,
    ) -> Arc<etcharion_netlist::spans::SpanSummary> {
        self.built = 0;
        let key = (board.identity(), board.revision());
        if self.key == Some(key)
            && let Some(summary) = &self.summary
        {
            return Arc::clone(summary);
        }
        let summary = Arc::new(etcharion_netlist::spans::report(board));
        self.built = summary.holes.len();
        self.summary = Some(Arc::clone(&summary));
        self.key = Some(key);
        summary
    }
}

/// A fit waiting for the scene worker to install the board's latest bounds.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum FitRequest {
    /// Fit the free stage (`F` or the Fit button).
    Stage,
    /// Fit the whole window (`Shift+F` or Fit window).
    Window,
}

/// What the frame measured: its timing, the counters the GPU reported and the
/// viewport they were measured in.
///
/// The numbers that only a painted frame knows live together, so a status line
/// or an exit check reads them from one place and the constructor passes the
/// GPU's report once.
pub(crate) struct FrameState {
    /// When the previous frame began.
    pub(crate) last_frame: Option<Instant>,
    /// The adapter's name, backend and driver, for About.
    pub(crate) adapter: String,
    /// The canvas sample counts the adapter offers for the format.
    ///
    /// The preference may ask for four; the offscreen target walks down this
    /// set when the format supports less, and the pipeline set follows the
    /// count the target actually got.
    pub(crate) samples: etcharion_render::SampleSupport,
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
    /// Which fit the frame still owes, waiting for the scene worker when busy.
    pub(crate) pending_fit: Option<FitRequest>,
    /// The free area of the previous frame, for a resize.
    pub(crate) last_screen: Option<egui::Rect>,
    /// Frames drawn and their durations, for the average and the exit count.
    pub(crate) frames: u64,
    pub(crate) frame_times: VecDeque<Duration>,
    /// D-code labels drawn in the current frame.
    pub(crate) labels_drawn: u64,
    /// The background job in flight and where its results arrive.
    pub(crate) job: Option<JobKind>,
    pub(crate) job_started: Option<Instant>,
    pub(crate) job_rx: Option<crossbeam_channel::Receiver<JobResult>>,
    /// The board key the running job was started from, so a result can say
    /// whether the board in front is still the one it describes.
    pub(crate) job_key: Option<BoardKey>,
    /// Close the window after this many frames, for measurement runs.
    pub(crate) exit_after: Option<u32>,
    /// The `--frames` run has asked to close; a late input event must not draw
    /// or count one more frame before the window goes away.
    pub(crate) closing: bool,
    /// The scene, pass and pick index rebuild of the board, off the frame
    /// thread: the click that edits the board starts one and returns.
    pub(crate) scene_worker: crate::refresh::Worker<crate::refresh::Geometry>,
    /// The connectivity and pin report of the board, off the frame thread. A
    /// full extraction measured 1 230 ms in debug, so it cannot run in a frame.
    pub(crate) nets_worker: crate::refresh::Worker<crate::refresh::Nets>,
    /// The pad stack's holes and the buffer they are built into.
    pub(crate) pad_stack: crate::pad_stack::PadStack,
}

/// How many recent frame times the camera HUD's median reads.
pub(crate) const HUD_FRAME_SAMPLES: usize = 60;

/// How many frame times the exit summary keeps.
pub(crate) const FRAME_SAMPLES: usize = 2400;

/// The median of `times`, sorting them in place, or `None` under three samples.
///
/// An even count averages the two middle samples, so the result is the middle
/// of the sorted list rather than whichever of the pair happens to sort last.
pub(crate) fn median_duration(times: &mut [Duration]) -> Option<Duration> {
    if times.len() < 3 {
        return None;
    }
    times.sort_unstable();
    let middle = times.len() / 2;
    Some(if times.len().is_multiple_of(2) {
        (times[middle - 1] + times[middle]) / 2
    } else {
        times[middle]
    })
}

impl FrameState {
    /// Whether a fit can run now, or queues behind a busy scene worker.
    ///
    /// A fit requested while the edit's geometry is still being built records
    /// the request instead of using the previous bounds; the queued request is
    /// consumed by [`Self::take_ready_fit`] once the new geometry is installed.
    pub(crate) fn request_fit(&mut self, request: FitRequest, busy: bool) -> bool {
        if busy {
            self.pending_fit = Some(request);
            false
        } else {
            self.pending_fit = None;
            true
        }
    }

    /// Takes the queued fit when the worker is idle and the stage is measurable.
    pub(crate) fn take_ready_fit(
        &mut self,
        busy: bool,
        bounds: [f32; 4],
        target: egui::Rect,
    ) -> Option<FitRequest> {
        let request = self.pending_fit?;
        if busy || !crate::canvas::fit_ready(bounds, target) {
            return None;
        }
        self.pending_fit = None;
        Some(request)
    }

    /// The median of the most recent [`HUD_FRAME_SAMPLES`] frame times.
    ///
    /// The samples are copied to a fixed buffer before the sort, so the HUD
    /// reads the deque without changing the order the exit summary prints from.
    pub(crate) fn frame_median(&self) -> Option<Duration> {
        let mut samples = [Duration::ZERO; HUD_FRAME_SAMPLES];
        let count = self.frame_times.len().min(HUD_FRAME_SAMPLES);
        for (slot, time) in samples.iter_mut().zip(self.frame_times.iter().rev()) {
            *slot = *time;
        }
        median_duration(&mut samples[..count])
    }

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
            ..Self::default()
        }
    }
}

impl Default for FrameState {
    fn default() -> Self {
        Self {
            last_frame: None,
            adapter: String::new(),
            samples: etcharion_render::SampleSupport::single(),
            objects: 0,
            drawn_instances: 0,
            lit_pixels: (0, 0),
            bounds: [0.0; 4],
            viewport: [1600.0, 900.0],
            fit_target: egui::Rect::NOTHING,
            fit_scale: 0.0,
            pending_fit: Some(FitRequest::Stage),
            last_screen: None,
            frames: 0,
            frame_times: VecDeque::new(),
            labels_drawn: 0,
            job: None,
            job_started: None,
            job_rx: None,
            job_key: None,
            exit_after: None,
            closing: false,
            scene_worker: crate::refresh::Worker::default(),
            nets_worker: crate::refresh::Worker::default(),
            pad_stack: crate::pad_stack::PadStack::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    #[test]
    fn an_odd_count_takes_the_middle_of_an_unsorted_list() {
        let mut times = [ms(5), ms(1), ms(3), ms(2), ms(4)];
        assert_eq!(median_duration(&mut times), Some(ms(3)));
    }

    #[test]
    fn an_even_count_averages_the_two_middle_samples() {
        let mut times = [ms(40), ms(10), ms(30), ms(20)];
        assert_eq!(median_duration(&mut times), Some(ms(25)));
    }

    #[test]
    fn fewer_than_three_samples_have_no_median() {
        assert_eq!(median_duration(&mut []), None);
        assert_eq!(median_duration(&mut [ms(7)]), None);
        assert_eq!(median_duration(&mut [ms(9), ms(3)]), None);
    }
}

/// Which menus, tabs, palettes and pages the user opened.
///
/// Every flag starts closed and every selection starts at its first entry, so
/// the whole surface is one `Default`.
#[derive(Default)]
pub(crate) struct MenuState {
    /// The windows the top bar and the menus open.
    pub(crate) show_dfm: bool,
    pub(crate) show_stackup: bool,
    pub(crate) show_film: bool,
    /// Forces the film window's computed rect while egui's differs.
    pub(crate) film_rect_force: windows::stable_window::RectForce,
    pub(crate) show_about: bool,
    pub(crate) show_help: bool,
    pub(crate) show_shortcuts: bool,
    /// Whether the shortcut window was drawn last frame, so a fresh opening
    /// can put the table back at its first row.
    pub(crate) shortcuts_shown: bool,
    /// Forces the shortcut window's computed rect while egui's differs.
    pub(crate) shortcuts_rect_force: windows::stable_window::RectForce,
    pub(crate) show_workspaces: bool,
    /// Forces the workspaces window's computed rect while egui's differs.
    pub(crate) workspaces_rect_force: windows::stable_window::RectForce,
    /// The command palette, its query and the highlighted entry.
    pub(crate) palette_open: bool,
    pub(crate) palette_focus: bool,
    pub(crate) palette_query: String,
    pub(crate) palette_selection: usize,
    /// The data dock's tab.
    pub(crate) table_tab: usize,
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
    /// The footprint editor, its pads, pins and symbol reference.
    pub(crate) show_footprint_editor: bool,
    pub(crate) footprint_name: String,
    pub(crate) footprint_pads: Vec<[f32; 3]>,
    pub(crate) footprint_pins: Vec<[String; 2]>,
    pub(crate) footprint_symbol: String,
    /// The standalone symbol editor and its draft.
    pub(crate) show_symbol_editor: bool,
    pub(crate) symbol_editor_id: Option<String>,
    pub(crate) symbol_name: String,
    pub(crate) symbol_pins: Vec<[String; 2]>,
    /// The standalone stencil recipe editor and its draft.
    pub(crate) show_recipe_editor: bool,
    pub(crate) recipe_editor_original: Option<String>,
    pub(crate) recipe_editor_name: String,
    pub(crate) recipe_editor_expansion_mm: f32,
    pub(crate) recipe_editor_thickness_mm: f32,
    pub(crate) recipe_editor_overrides: Vec<crate::recipe::StencilOverride>,
    /// Stencil expansion and thickness live in [`Layout`](crate::layout::Layout);
    /// the last paste summary is session-only, because it describes a build.
    pub(crate) stencil: Option<etcharion_ops::StencilSummary>,
    /// Etch and film compensation: what a plot is compensated with.
    pub(crate) film_spec: etcharion_ops::FilmSpec,
    pub(crate) film: Option<etcharion_ops::FilmSummary>,
    /// Pixels per point, which the aperture preview and the canvas share.
    pub(crate) ppp: f32,
    /// The panel specification and the last build, frozen while its board is
    /// in use.
    pub(crate) panel_spec: etcharion_ops::PanelSpec,
    pub(crate) panel_build: panels::PanelBuild,
    /// The picked library part, component and pin.
    pub(crate) library_selection: Option<String>,
    pub(crate) component_selection: Option<usize>,
    pub(crate) selected_pin: Option<usize>,
    /// The part whose pin list is open under its `Pins` row.
    pub(crate) pins_open: Option<usize>,
    /// The parts the DeletePart tool has collected, in board order.
    pub(crate) part_picks: Vec<usize>,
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
            footprint_pins: vec![
                ["1".to_owned(), String::new()],
                ["2".to_owned(), String::new()],
            ],
            footprint_symbol: String::new(),
            show_symbol_editor: false,
            symbol_editor_id: None,
            symbol_name: "Symbol".to_owned(),
            symbol_pins: vec![["1".to_owned(), String::new()]],
            show_recipe_editor: false,
            recipe_editor_original: None,
            recipe_editor_name: "Recipe".to_owned(),
            recipe_editor_expansion_mm: 0.0,
            recipe_editor_thickness_mm: 0.12,
            recipe_editor_overrides: Vec::new(),
            stencil: None,
            film_spec: etcharion_ops::FilmSpec::default(),
            film: None,
            ppp: 1.0,
            panel_spec: etcharion_ops::PanelSpec::default(),
            panel_build: panels::PanelBuild::default(),
            library_selection: None,
            component_selection: None,
            selected_pin: None,
            pins_open: None,
            part_picks: Vec::new(),
        }
    }
}
