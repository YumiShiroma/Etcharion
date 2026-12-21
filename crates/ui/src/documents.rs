//! The boards the shell can show: the source, the panel and the stencil job.
//!
//! CAM and DFM work on the source. Panel and Stencil are stored documents of
//! their own: each has a board, a view, an undo stack and a saved depth, and a
//! switch parks the one in front instead of replacing it.

use crate::*;

use etcharion_ops::{PanelMetrics, PanelSpec, PanelSummary};

/// Which document is in front.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum DocumentId {
    /// The board as loaded and edited.
    #[default]
    Source,
    /// The last panel build.
    Panel,
    /// The stencil job, saved with the project and hidden from CAM and DFM.
    Stencil,
}

impl DocumentId {
    /// The slot this document owns in the parked-history table.
    pub(crate) const fn slot(self) -> usize {
        match self {
            Self::Source => 0,
            Self::Panel => 1,
            Self::Stencil => 2,
        }
    }
}

/// Whether the derived panel is the document in front.
///
/// The one answer to the question every command asks: a tab tool owns the keys
/// only here, a board edit is refused here, and the export writes the panel
/// document here. A predicate rather than a `Shell` method, so a test can flip
/// the state without a window.
#[must_use]
pub(crate) fn panel_in_front(active: DocumentId) -> bool {
    active == DocumentId::Panel
}

/// Whether a derived document is in front.
///
/// The panel and the stencil job are documents of their own: saving parks them
/// and writes the source, and neither is what CAM or DFM edits.
#[must_use]
pub(crate) fn derived_in_front(active: DocumentId) -> bool {
    matches!(active, DocumentId::Panel | DocumentId::Stencil)
}

/// Which document Stencil works on.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StencilTarget {
    /// A single board, the source.
    #[default]
    Source,
    /// The panel build.
    Panel,
}

/// The target a session can honour: a panel that was never built is not one.
///
/// The preference survives a restart, but the panel does not, so the stored
/// `Panel` resolves to the source until a build exists again.
pub(crate) fn resolve_target(preference: StencilTarget, panel_exists: bool) -> StencilTarget {
    if preference == StencilTarget::Panel && !panel_exists {
        StencilTarget::Source
    } else {
        preference
    }
}

/// What the stencil copy was made from: target, board identity and revision.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct StencilBaseKey {
    target: StencilTarget,
    identity: usize,
    revision: u64,
}

/// Whether a parked stencil copy is behind its target board.
///
/// A missing stored key means the build that wrote the project did not track
/// this yet, so the first Stencil entry refreshes the copy from its target.
pub(crate) fn stencil_is_stale(
    stored: Option<StencilBaseKey>,
    current: Option<StencilBaseKey>,
) -> bool {
    current.is_some() && stored != current
}

/// Builds the refreshed stencil board from `base`, keeping the stencil-only
/// layers and its own datum.
pub(crate) fn refreshed_stencil_board(base: &Board, old: Option<&Board>) -> Board {
    let mut fresh = base.clone();
    let Some(old) = old else {
        return fresh;
    };
    fresh
        .origins
        .set(OriginKind::Stencil, old.origins.stencil());
    for layer in &old.layers {
        if !fresh.layers.iter().any(|kept| kept.name == layer.name) {
            fresh.push(layer.clone());
        }
    }
    fresh
}

/// The parked boards and which one is active.
///
/// The active board lives in `Shell::board`; the other one is parked here. A
/// document is never cloned to switch: the two values are moved past each
/// other.
#[derive(Default)]
pub(crate) struct Documents {
    pub(crate) active: DocumentId,
    /// The source board, parked while the panel is active.
    pub(crate) source: Option<shared::SharedBoard>,
    /// The panel board, parked while the source is active.
    pub(crate) panel: Option<shared::SharedBoard>,
    /// The stencil document, saved with the project and never shown in CAM.
    pub(crate) stencil: Option<shared::SharedBoard>,
    /// The undo history of each document that is not in front, by slot.
    ///
    /// Each document has its own steps: undoing a CAM edit while the panel or
    /// the stencil is in front would replay it on the wrong board, and the
    /// other way round.
    pub(crate) parked_histories: [Option<etcharion_ops::History>; 3],
    /// The depth each parked history was last saved at, by slot.
    pub(crate) parked_saved: [usize; 3],
    /// Revision of the source the parked panel was built from.
    pub(crate) panel_revision: u64,
    /// The specification the parked panel was built from.
    pub(crate) built_spec: Option<etcharion_ops::PanelSpec>,
    /// Film compensation the document was loaded or saved with.
    ///
    /// The pass rewrites the geometry, so this note is the only record of it;
    /// it lives with the document rather than the window.
    pub(crate) film: Option<etcharion_ops::FilmNote>,
    /// Camera of the source, kept while the panel is in front.
    pub(crate) source_camera: Option<CameraController>,
    /// Camera of the panel, kept while the source is in front.
    pub(crate) panel_camera: Option<CameraController>,
    /// Camera of the stencil document, kept while it is not in front.
    pub(crate) stencil_camera: Option<CameraController>,
    /// Target board key the stencil document was last copied from.
    ///
    /// `None` asks the next Stencil entry to refresh from the target, which is
    /// how a project saved by an older build picks up CAM paste edits while
    /// keeping its fiducial layer and stencil datum.
    pub(crate) stencil_base: Option<StencilBaseKey>,
    /// Source geometry, kept while it is not in front.
    pub(crate) source_view: Option<ViewSnapshot>,
    /// Panel geometry, kept only while it is small enough to be worth it.
    pub(crate) panel_view: Option<ViewSnapshot>,
    /// Stencil geometry, kept only while it is small enough to be worth it.
    pub(crate) stencil_view: Option<ViewSnapshot>,
    /// The stencil fiducial source question and the session's answer.
    pub(crate) fiducials: crate::fiducials::FiducialUi,
}

/// Scene, picking tree and layer rows of a document that is not in front.
pub(crate) struct ViewSnapshot {
    scene: Scene,
    index: PickIndex,
    layers: Vec<LayerRow>,
    bounds: [f32; 4],
    active_layer: Option<usize>,
    nets: Option<usize>,
    pending_fit: Option<crate::shell_state::FitRequest>,
}

impl ViewSnapshot {
    fn fresh(board: &Board) -> Self {
        let scene = Scene::build(board);
        let visible = vec![true; board.layers.len()];
        let bounds = scene.bounds;
        Self {
            scene,
            index: PickIndex::build(board),
            layers: widgets::layer_rows(board, &visible),
            bounds,
            active_layer: None,
            nets: None,
            pending_fit: Some(crate::shell_state::FitRequest::Stage),
        }
    }

    fn take(shell: &mut Shell) -> Self {
        Self {
            scene: std::mem::take(&mut shell.scene),
            index: std::mem::replace(&mut shell.index, PickIndex::build(&Board::new())),
            layers: std::mem::take(&mut shell.layers),
            bounds: shell.frame.bounds,
            active_layer: shell.active_layer,
            nets: shell.nets.take(),
            pending_fit: shell.frame.pending_fit,
        }
    }

    fn put(self, shell: &mut Shell) {
        shell.scene = self.scene;
        shell.index = self.index;
        shell.layers = self.layers;
        shell.frame.bounds = self.bounds;
        shell.active_layer = self.active_layer;
        shell.nets = self.nets;
        shell.frame.pending_fit = self.pending_fit;
        shell.filter.reset_for_board(shell.layers.len());
    }
}

/// A panel rebuilt from a saved specification, with the numbers frozen with it.
pub(crate) struct RestoredPanel {
    /// The derived board.
    pub(crate) board: Board,
    /// The specification it was built from.
    pub(crate) spec: PanelSpec,
    /// Counts of what the build made.
    pub(crate) summary: PanelSummary,
    /// Size and feature counts for the settings panel.
    pub(crate) metrics: Option<PanelMetrics>,
}

impl RestoredPanel {
    /// Takes a panel exactly as the archive stored it.
    pub(crate) fn from_document(
        document: etcharion_project::PanelDocument,
        spec: PanelSpec,
    ) -> Self {
        Self {
            board: document.board,
            spec,
            summary: document.summary,
            metrics: document.metrics,
        }
    }
}

/// Rebuilds a panel from a project archive, or nothing when the spec no longer
/// describes a buildable panel.
pub(crate) fn restored_panel(source: &Board, spec: PanelSpec) -> Option<RestoredPanel> {
    let metrics = etcharion_ops::measure_panel(source, &spec).ok();
    let (board, summary) = etcharion_ops::panelize(source, &spec).ok()?;
    Some(RestoredPanel {
        board,
        spec,
        summary,
        metrics,
    })
}

/// Turns a camera into the three numbers the layout stores.
pub(crate) fn camera_value(camera: etcharion_render::Camera) -> [f32; 3] {
    [camera.centre[0], camera.centre[1], camera.scale]
}

/// Restores a saved camera, rejecting values that would make the view unusable.
pub(crate) fn saved_camera(value: Option<[f32; 3]>) -> Option<CameraController> {
    let [x, y, scale] = value?;
    if !x.is_finite() || !y.is_finite() || !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    Some(CameraController::new(etcharion_render::Camera {
        centre: [x, y],
        scale,
    }))
}

impl Shell {
    /// Uploads the active view's scene; the geometry is already in `self.scene`.
    fn install_view(&mut self) {
        let gpu = crate::BoardGpu::new(
            &self.render_state.device,
            &self.render_state.queue,
            self.render_state.target_format,
            &self.scene,
        );
        self.frame.bounds = gpu.bounds();
        self.frame.objects = self.board.object_count();
        self.frame.drawn_instances = gpu.drawn_instances();
        self.frame.lit_pixels = gpu.verify(&self.render_state.device, &self.render_state.queue);
        self.buffers = Some(gpu.buffers());
        if let Ok(mut pending) = self.pending_gpu.lock() {
            *pending = Some(gpu);
        }
        self.refresh_overlay();
    }

    /// Changes mode and brings the document that mode belongs to in front.
    pub(crate) fn set_mode(&mut self, mode: Mode) {
        if self.mode != mode {
            // A mode change leaves every owner of the next click first: a
            // flash, text, trace, polygon, round or library arm made in CAM
            // writes to layers the new mode hides.
            self.disarm_all();
            // A library row belongs to the window that picked it; the mode
            // switch leaves every selection behind, and a stale aperture row
            // would otherwise replace the new mode's panel.
            self.editors.library_selection = None;
            // The Trim tool starts in the gesture its mode is for: one object
            // in DFM, a line in the three manufacturing modes. The mode switch
            // drops the clicked ends and the arm rather than carrying one
            // mode's gesture into another.
            self.ui.trim.mode = TrimMode::default_for(mode);
            self.ui.trim.clear();
            self.leave_trim_object();
            self.ui.trim_object.open = false;
            if mode == Mode::Stencil {
                // Stencil draws no parts and lists none: a highlight or a list
                // left open from CAM would name something the mode cannot show.
                self.ui.parts_open = false;
                self.editors.component_selection = None;
                self.refresh_overlay();
            }
        }
        self.mode = mode;
        if mode == Mode::Stencil {
            self.show_stencil();
        } else if mode == Mode::Panelize && self.has_panel() {
            self.switch_document(DocumentId::Panel);
        } else {
            self.switch_document(DocumentId::Source);
        }
    }

    /// Closes every window and tool that would write the board.
    ///
    /// Called when the panel takes the front: a dialog left open from CAM would
    /// otherwise keep its Apply pointed at the derived board.
    pub(crate) fn leave_editing(&mut self) {
        self.disarm_all();
        self.ui.oversize.open = false;
        self.ui.align.open = false;
        self.ui.quick.open = false;
        self.ui.quick.warning = false;
        self.ui.net.open = false;
        self.ui.via.open = false;
        self.ui.connect.open = false;
        self.editors.aperture_state.editor_open = false;
        self.editors.show_footprint_editor = false;
        self.editors.show_symbol_editor = false;
        self.editors.show_recipe_editor = false;
        self.refresh_overlay();
    }

    /// Moves the requested document into the shell and parks the active one.
    ///
    /// A document is never cloned to switch: the values are moved past each
    /// other, and the view and camera of the one that leaves stay with it.
    pub(crate) fn switch_document(&mut self, target: DocumentId) {
        if target == self.ui.documents.active {
            return;
        }
        let next = match target {
            DocumentId::Source => self.ui.documents.source.take(),
            DocumentId::Panel => self.ui.documents.panel.take(),
            DocumentId::Stencil => self.ui.documents.stencil.take(),
        };
        let Some(next) = next else {
            return;
        };
        // Every document owns its undo stack: a step taken on the board is
        // never replayed on the panel or the stencil copy, and the other way
        // round.
        self.swap_document_history(target);
        // A paste summary names apertures of the document that was in front.
        self.editors.stencil = None;
        // A tab tool belongs to the panel and stages its edit in the
        // specification. Cancel it while the panel is still in front, so a drag
        // is restored and the rebuilt board is the one that gets parked.
        if super::panels::panel_mode::tabs_actions::switch_cancels_panel_tool(
            target,
            self.ui.documents.active,
        ) {
            self.cancel_panel_tool();
        }
        // A switch leaves every owner in both directions: a trace or a library
        // placement armed on one board must not write to another.
        self.disarm_all();
        if target == DocumentId::Panel {
            self.leave_editing();
        }
        let camera = self.camera;
        let keep = self.ui.documents.active != DocumentId::Panel
            || self.frame.objects <= self.layout.panel_scene_limit;
        let view = ViewSnapshot::take(self);
        match self.ui.documents.active {
            DocumentId::Source => {
                self.ui.documents.source_camera = Some(camera);
                self.ui.documents.source_view = keep.then_some(view);
            }
            DocumentId::Panel => {
                self.ui.documents.panel_camera = Some(camera);
                self.layout.panel_camera = Some(camera_value(*camera));
                self.ui.documents.panel_view = keep.then_some(view);
            }
            DocumentId::Stencil => {
                self.ui.documents.stencil_camera = Some(camera);
                self.ui.documents.stencil_view = keep.then_some(view);
            }
        }
        let previous = std::mem::replace(&mut self.board, next);
        match self.ui.documents.active {
            DocumentId::Source => self.ui.documents.source = Some(previous),
            DocumentId::Panel => self.ui.documents.panel = Some(previous),
            DocumentId::Stencil => self.ui.documents.stencil = Some(previous),
        }
        self.ui.documents.active = target;
        // A build of the document that just left is not this document's scene,
        // and the parked view already carries the pixels this one needs.
        self.frame.scene_worker.abandon();
        self.frame.nets_worker.abandon();
        let view = match self.ui.documents.active {
            DocumentId::Source => self.ui.documents.source_view.take(),
            DocumentId::Panel => self.ui.documents.panel_view.take(),
            DocumentId::Stencil => self.ui.documents.stencil_view.take(),
        };
        match view {
            Some(view) => view.put(self),
            None => ViewSnapshot::fresh(&self.board).put(self),
        }
        self.install_view();
        let camera = match self.ui.documents.active {
            DocumentId::Source => self.ui.documents.source_camera,
            DocumentId::Panel => self.ui.documents.panel_camera,
            DocumentId::Stencil => self.ui.documents.stencil_camera,
        };
        if let Some(camera) = camera {
            self.camera = camera;
            self.frame.pending_fit = None;
        } else {
            self.frame.pending_fit = Some(crate::shell_state::FitRequest::Stage);
        }
        self.clear_selection();
        self.disarm_warp();
        // Overrides name layers of the document they were set on.
        self.ui.stencil_overrides.clear();
        // The other document has its own nets, and it starts at revision zero
        // just like the one that left the screen.
        self.forget_stale_nets();
        // A report names the document it was built from, so it follows the
        // switch instead of keeping the parked board's rows.
        self.refresh_open_report();
    }

    /// Parks the active history and brings the target's stack forward.
    fn swap_document_history(&mut self, target: DocumentId) {
        let leaving = self.ui.documents.active.slot();
        let entering = target.slot();
        if leaving == entering {
            return;
        }
        let saved = std::mem::replace(
            &mut self.files.saved_history,
            self.ui.documents.parked_saved[entering],
        );
        self.ui.documents.parked_saved[leaving] = saved;
        let history = std::mem::replace(
            &mut self.history,
            self.ui.documents.parked_histories[entering]
                .take()
                .unwrap_or_else(|| etcharion_ops::History::new(100)),
        );
        self.ui.documents.parked_histories[leaving] = Some(history);
    }

    /// The parked or active board of one document.
    pub(crate) fn board_of(&self, id: DocumentId) -> Option<&shared::SharedBoard> {
        if self.ui.documents.active == id {
            Some(&self.board)
        } else {
            match id {
                DocumentId::Source => self.ui.documents.source.as_ref(),
                DocumentId::Panel => self.ui.documents.panel.as_ref(),
                DocumentId::Stencil => self.ui.documents.stencil.as_ref(),
            }
        }
    }

    /// The source board, whichever document is in front.
    pub(crate) fn source_board(&self) -> Option<&shared::SharedBoard> {
        self.board_of(DocumentId::Source)
    }

    /// The panel board, whichever document is in front.
    pub(crate) fn panel_board(&self) -> Option<&shared::SharedBoard> {
        self.board_of(DocumentId::Panel)
    }

    /// The target board key the stencil copy is copied from.
    fn current_stencil_base(&self) -> Option<StencilBaseKey> {
        let target = self.ui.stencil_target;
        let board = match target {
            StencilTarget::Panel => self.panel_board().or_else(|| self.source_board())?,
            StencilTarget::Source => self.source_board()?,
        };
        Some(StencilBaseKey {
            target,
            identity: board.identity(),
            revision: board.revision(),
        })
    }

    /// Shows the stencil document, creating or refreshing it from its target.
    ///
    /// A CAM edit to the paste layers bumps the source revision; entering
    /// Stencil then refreshes the copy so the edits arrive, while stencil-only
    /// layers and the stencil datum stay. A repeat entry with no target edit
    /// keeps the copy's own edits.
    fn show_stencil(&mut self) {
        let key = self.current_stencil_base();
        if self.ui.documents.stencil.is_some()
            && stencil_is_stale(self.ui.documents.stencil_base, key)
        {
            self.refresh_stencil_from_base();
        } else if self.ui.documents.stencil.is_none() {
            let Some(base) = self.stencil_base() else {
                self.switch_document(DocumentId::Source);
                return;
            };
            self.ui.documents.stencil = Some(shared::SharedBoard::from_snapshot(base));
            self.ui.documents.stencil_base = key;
        }
        self.switch_document(DocumentId::Stencil);
    }

    /// Refreshes the stencil copy from its target while keeping stencil-only
    /// layers and the stencil datum.
    fn refresh_stencil_from_base(&mut self) {
        let key = self.current_stencil_base();
        let Some(base) = self.stencil_base() else {
            return;
        };
        let old = self
            .ui
            .documents
            .stencil
            .as_ref()
            .map(|board| board.snapshot());
        let refreshed = refreshed_stencil_board(&base, old.as_deref());
        let fresh = shared::SharedBoard::from_snapshot(std::sync::Arc::new(refreshed));
        if self.ui.documents.active == DocumentId::Stencil {
            self.board = fresh;
            self.history = etcharion_ops::History::new(100);
            self.files.saved_history = usize::MAX;
            self.ui.documents.stencil_view = None;
            self.ui.documents.stencil_camera = None;
            self.clear_selection();
            self.filter.reset_for_board(self.board.layers.len());
            self.rebuild();
            self.frame.pending_fit = Some(crate::shell_state::FitRequest::Stage);
        } else {
            self.ui.documents.stencil = Some(fresh);
            let slot = DocumentId::Stencil.slot();
            self.ui.documents.parked_histories[slot] = Some(etcharion_ops::History::new(100));
            self.ui.documents.parked_saved[slot] = usize::MAX;
            self.ui.documents.stencil_view = None;
            self.ui.documents.stencil_camera = None;
        }
        self.ui.documents.stencil_base = key;
    }

    /// The board a new stencil document starts from.
    fn stencil_base(&self) -> Option<std::sync::Arc<Board>> {
        let board = match self.ui.stencil_target {
            StencilTarget::Panel => self.panel_board().or_else(|| self.source_board())?,
            StencilTarget::Source => self.source_board()?,
        };
        Some(board.snapshot())
    }

    /// Starts the stencil document again from its target, dropping its edits.
    fn rebuild_stencil(&mut self) {
        let key = self.current_stencil_base();
        let Some(base) = self.stencil_base() else {
            return;
        };
        let fresh = shared::SharedBoard::from_snapshot(base);
        if self.ui.documents.active == DocumentId::Stencil {
            self.board = fresh;
            // The old steps name objects the new copy no longer has, so the
            // stack starts empty; the marker names a depth no stack reaches,
            // because starting again is an unsaved change of the document.
            self.history = etcharion_ops::History::new(100);
            self.files.saved_history = usize::MAX;
            self.ui.documents.stencil_view = None;
            self.ui.documents.stencil_camera = None;
            self.clear_selection();
            self.filter.reset_for_board(self.board.layers.len());
            self.rebuild();
            self.frame.pending_fit = Some(crate::shell_state::FitRequest::Stage);
        } else {
            self.ui.documents.stencil = Some(fresh);
            let slot = DocumentId::Stencil.slot();
            if self.ui.documents.parked_histories[slot].is_some() {
                self.ui.documents.parked_histories[slot] = Some(etcharion_ops::History::new(100));
                self.ui.documents.parked_saved[slot] = usize::MAX;
            }
        }
        self.ui.documents.stencil_base = key;
    }

    /// Whether a panel exists, parked or in front.
    ///
    /// A build leaves the panel active and the parked slot empty, so testing
    /// the slot alone would claim there is no panel right after a build.
    pub(crate) fn has_panel(&self) -> bool {
        self.ui.documents.panel.is_some() || panel_in_front(self.ui.documents.active)
    }

    /// Whether an edit must be refused on the document in front.
    ///
    /// The panel is a stored document now: an edit is written with the project
    /// and stays until Build replaces the array, so nothing is refused. The
    /// call sites stay because a result that cannot be edited would answer
    /// here again.
    pub(crate) const fn panel_read_only(&self) -> bool {
        false
    }

    /// Chooses the document Stencil works on and shows it at once.
    pub(crate) fn set_stencil_target(&mut self, target: StencilTarget) {
        if target == StencilTarget::Panel && !self.has_panel() {
            return;
        }
        // The summary describes a paste build of the document that was in
        // front; another target means another board.
        self.editors.stencil = None;
        self.ui.stencil_target = target;
        self.layout.stencil_target = target;
        if self.mode == Mode::Stencil {
            // The target is the board a new stencil document starts from; the
            // operator picked it, so the document starts again from it.
            self.rebuild_stencil();
        }
    }

    /// Drops the panel and returns to the source, with fresh settings.
    pub(crate) fn reset_panel(&mut self) {
        self.switch_document(DocumentId::Source);
        self.ui.documents.panel = None;
        self.ui.documents.built_spec = None;
        self.ui.documents.panel_revision = 0;
        self.ui.documents.panel_camera = None;
        self.ui.documents.source_view = None;
        self.ui.documents.panel_view = None;
        if self.ui.stencil_target == StencilTarget::Panel {
            self.ui.stencil_target = StencilTarget::Source;
        }
        self.editors.panel_spec = etcharion_ops::PanelSpec::default();
        self.editors.panel_build = panels::PanelBuild::default();
        self.ui.panel_steps = panels::PanelSteps::default();
    }

    /// Whether the parked panel was built from an older source.
    pub(crate) fn panel_is_stale(&self) -> bool {
        let Some(_) = self.ui.documents.panel else {
            return false;
        };
        if self
            .ui
            .documents
            .built_spec
            .as_ref()
            .is_some_and(|built| built != &self.editors.panel_spec)
        {
            return true;
        }
        let revision = if let Some(source) = &self.ui.documents.source {
            source.revision()
        } else {
            self.board.revision()
        };
        self.ui.documents.panel_revision != revision
    }
}

/// The panel Reset question: arming it changes nothing until `confirm`.
///
/// The footer says the same sentence the layer delete uses: a one-click reset
/// would discard the specification, the built panel and both views with no way
/// to read what went.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct PanelReset {
    pending: bool,
}

impl PanelReset {
    /// Asks the question; the panel stays as it was.
    pub(crate) fn ask(&mut self) {
        self.pending = true;
    }

    /// Whether a question is waiting for its answer.
    pub(crate) fn pending(&self) -> bool {
        self.pending
    }

    /// Drops the question without touching the panel.
    pub(crate) fn cancel(&mut self) {
        self.pending = false;
    }

    /// Answers the question: true when the reset may run, false after Cancel.
    pub(crate) fn confirm(&mut self) -> bool {
        std::mem::take(&mut self.pending)
    }
}

/// Writes a datum into the document in front.
///
/// The panel and the stencil are stored documents of their own, so each keeps
/// the origin its build or its operator set until Build replaces the array.
/// Both entry points — the pending point on the canvas and the Datum dialog's
/// Apply and Clear — go through here; `false` means the datum was left alone.
pub(crate) fn write_datum(
    board: &mut Board,
    active: DocumentId,
    kind: OriginKind,
    point: Option<Point>,
) -> bool {
    let _ = active;
    board.origins.set(kind, point);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_in_front_is_one_answer_for_every_call_site() {
        assert!(!panel_in_front(DocumentId::Source));
        assert!(panel_in_front(DocumentId::Panel));
        assert!(
            crate::panels::panel_mode::tabs_actions::switch_cancels_panel_tool(
                DocumentId::Source,
                DocumentId::Panel
            ),
            "a switch away from the panel must still cancel its tool"
        );
        let mut board = Board::new();
        let point = Point::new(Nm::new(1_000_000), Nm::new(2_000_000));
        assert!(write_datum(
            &mut board,
            DocumentId::Panel,
            OriginKind::Space,
            Some(point)
        ));
        assert_eq!(board.origins.space(), point);
        assert!(write_datum(
            &mut board,
            DocumentId::Source,
            OriginKind::Space,
            Some(point)
        ));
    }

    #[test]
    fn a_datum_edit_on_a_stored_panel_is_accepted() {
        let mut board = Board::new();
        let set = Point::new(Nm::new(1_000_000), Nm::new(2_000_000));
        let other = Point::new(Nm::new(3_000_000), Nm::new(4_000_000));
        board.origins.set(OriginKind::Stencil, Some(set));

        // The canvas entry point: a pending datum point.
        assert!(write_datum(
            &mut board,
            DocumentId::Panel,
            OriginKind::Stencil,
            Some(other)
        ));
        assert_eq!(board.origins.stencil(), Some(other));

        // The dialog entry point: Clear.
        assert!(write_datum(
            &mut board,
            DocumentId::Panel,
            OriginKind::Stencil,
            None
        ));
        assert_eq!(board.origins.stencil(), None, "the datum was not cleared");

        // The source still accepts the same edit.
        assert!(write_datum(
            &mut board,
            DocumentId::Source,
            OriginKind::Stencil,
            Some(other)
        ));
        assert_eq!(board.origins.stencil(), Some(other));
    }

    #[test]
    fn the_panel_reset_asks_before_anything_changes() {
        let mut reset = PanelReset::default();
        assert!(!reset.pending(), "nothing was asked before the button");
        reset.ask();
        assert!(reset.pending(), "Reset asks before it discards anything");
    }

    #[test]
    fn cancelling_the_panel_reset_runs_no_reset() {
        let mut reset = PanelReset::default();
        reset.ask();
        reset.cancel();
        assert!(!reset.pending());
        assert!(
            !reset.confirm(),
            "Cancel answers no, so the caller runs no reset"
        );
    }

    #[test]
    fn confirming_the_panel_reset_answers_once() {
        let mut reset = PanelReset::default();
        reset.ask();
        assert!(reset.confirm(), "Reset runs on the confirmed answer");
        assert!(!reset.pending(), "the question is spent");
        assert!(!reset.confirm(), "one question, one answer");
    }

    #[test]
    fn a_panel_preference_waits_for_a_panel() {
        assert_eq!(
            resolve_target(StencilTarget::Panel, false),
            StencilTarget::Source
        );
        assert_eq!(
            resolve_target(StencilTarget::Panel, true),
            StencilTarget::Panel
        );
        assert_eq!(
            resolve_target(StencilTarget::Source, true),
            StencilTarget::Source
        );
    }

    fn small_board() -> Board {
        let mut board = Board::new();
        board.push(etcharion_model::Layer::new(
            "F.Cu",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        ));
        let mut outline = etcharion_model::Layer::new(
            "Outline",
            etcharion_model::LayerKind::Outline,
            etcharion_model::LayerSide::None,
        );
        let mm = |value: i64| etcharion_model::Nm::new(value * 1_000_000);
        outline.add_object(
            etcharion_model::ObjectKind::Region,
            0,
            etcharion_model::Nm::ZERO,
            &[
                etcharion_model::Point::new(etcharion_model::Nm::ZERO, etcharion_model::Nm::ZERO),
                etcharion_model::Point::new(mm(10), etcharion_model::Nm::ZERO),
                etcharion_model::Point::new(mm(10), mm(10)),
                etcharion_model::Point::new(etcharion_model::Nm::ZERO, mm(10)),
            ],
            &[],
        );
        board.push(outline);
        board
    }

    #[test]
    fn a_saved_camera_round_trips_or_is_rejected() {
        let camera = etcharion_render::Camera {
            centre: [12.5, -3.0],
            scale: 8.0,
        };
        let restored = saved_camera(Some(camera_value(camera))).expect("camera");
        assert_eq!(restored.centre, camera.centre);
        assert_eq!(restored.scale, camera.scale);
        assert!(saved_camera(Some([1.0, 2.0, 0.0])).is_none());
        assert!(saved_camera(Some([1.0, 2.0, f32::NAN])).is_none());
    }

    #[test]
    fn a_restored_panel_keeps_the_numbers_of_its_build() {
        let spec = PanelSpec {
            columns: 2,
            rows: 2,
            ..PanelSpec::default()
        };
        let restored = restored_panel(&small_board(), spec.clone()).expect("panel");
        assert_eq!(restored.spec, spec);
        assert_eq!(restored.summary.instances, 4);
        assert!(restored.board.layers.len() > 2);
        assert!(restored.metrics.is_some());
    }
    #[test]
    fn a_changed_target_makes_the_stencil_copy_stale() {
        let key = |identity, revision| {
            Some(StencilBaseKey {
                target: StencilTarget::Source,
                identity,
                revision,
            })
        };
        assert!(!stencil_is_stale(key(1, 0), key(1, 0)));
        assert!(stencil_is_stale(key(1, 0), key(1, 1)));
        assert!(stencil_is_stale(key(1, 0), key(2, 0)));
        assert!(stencil_is_stale(None, key(1, 0)));
        assert!(!stencil_is_stale(key(1, 0), None));
    }

    #[test]
    fn refreshing_the_stencil_keeps_fiducials_and_its_datum() {
        let mut base = small_board();
        let paste = etcharion_model::Layer::new(
            "F.Paste",
            etcharion_model::LayerKind::Paste,
            etcharion_model::LayerSide::Top,
        );
        base.push(paste);
        let mut old = base.clone();
        old.layers
            .iter_mut()
            .find(|layer| layer.name == "F.Paste")
            .expect("paste layer")
            .add_object(
                etcharion_model::ObjectKind::Flash,
                10,
                etcharion_model::Nm::ZERO,
                &[etcharion_model::Point::ORIGIN],
                &[],
            );
        let fid = etcharion_model::Point::new(
            etcharion_model::Nm::new(12_000_000),
            etcharion_model::Nm::new(34_000_000),
        );
        old.origins
            .set(etcharion_model::OriginKind::Stencil, Some(fid));
        let mut fiducials = etcharion_model::Layer::new(
            "Fiducials",
            etcharion_model::LayerKind::Other,
            etcharion_model::LayerSide::Top,
        );
        fiducials.ty = etcharion_model::LayerType::Fiducial;
        fiducials.add_object(
            etcharion_model::ObjectKind::Flash,
            1,
            etcharion_model::Nm::ZERO,
            &[etcharion_model::Point::ORIGIN],
            &[],
        );
        old.push(fiducials);
        let refreshed = refreshed_stencil_board(&base, Some(&old));
        let paste = refreshed
            .layers
            .iter()
            .find(|layer| layer.name == "F.Paste")
            .expect("paste layer");
        assert_eq!(paste.objects.len(), 0, "the target paste wins");
        assert!(
            refreshed
                .layers
                .iter()
                .any(|layer| layer.name == "Fiducials")
        );
        assert_eq!(refreshed.origins.stencil(), Some(fid));
    }
}
