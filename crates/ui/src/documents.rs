//! The boards the shell can show: the source and the panel built from it.
//!
//! CAM, DFM and Stencil work on the source. Panel has its own board, built as a
//! derived document; the source is parked, not replaced, so an edit in CAM is
//! still the edit the panel was made from.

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
    /// Source geometry, kept while it is not in front.
    pub(crate) source_view: Option<ViewSnapshot>,
    /// Panel geometry, kept only while it is small enough to be worth it.
    pub(crate) panel_view: Option<ViewSnapshot>,
}

/// Scene, picking tree and layer rows of a document that is not in front.
pub(crate) struct ViewSnapshot {
    scene: Scene,
    index: PickIndex,
    layers: Vec<LayerRow>,
    bounds: [f32; 4],
    active_layer: Option<usize>,
    nets: Option<usize>,
    needs_fit: bool,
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
            needs_fit: true,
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
            needs_fit: shell.frame.needs_fit,
        }
    }

    fn put(self, shell: &mut Shell) {
        shell.scene = self.scene;
        shell.index = self.index;
        shell.layers = self.layers;
        shell.frame.bounds = self.bounds;
        shell.active_layer = self.active_layer;
        shell.nets = self.nets;
        shell.frame.needs_fit = self.needs_fit;
        shell.filter.layers.resize(shell.layers.len(), true);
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
            // The Trim tool starts in the gesture its mode is for: one object
            // in DFM, a line in the three manufacturing modes. A mode switch
            // drops the clicked ends and the arm rather than carrying one
            // mode's gesture into another.
            self.ui.trim.mode = TrimMode::default_for(mode);
            self.ui.trim.clear();
            self.leave_trim_object();
            self.ui.trim_object.open = false;
            if matches!(self.pending, Some(Pending::Trim(_))) {
                self.pending = None;
            }
            if mode == Mode::Dfm {
                // DFM is a report: a measurement armed in CAM would keep
                // consuming clicks and draw into the checklist column, which
                // has rows for findings and none for a distance.
                self.measure.clear();
                self.ui.measure_ui.popup = false;
                if self.tool_mode == ToolMode::Measure {
                    self.tool_mode = ToolMode::Select;
                }
            }
            if mode == Mode::Stencil {
                // Stencil draws no parts and lists none: a highlight or a list
                // left open from CAM would name something the mode cannot show.
                self.ui.parts_open = false;
                self.editors.component_selection = None;
                self.refresh_overlay();
            }
        }
        self.mode = mode;
        let wants_panel = (mode == Mode::Panelize
            || (mode == Mode::Stencil && self.ui.stencil_target == StencilTarget::Panel))
            && self.has_panel();
        let target = if wants_panel {
            DocumentId::Panel
        } else {
            DocumentId::Source
        };
        self.switch_document(target);
    }

    /// Closes every window and tool that would write the board.
    ///
    /// Called when the panel takes the front: a dialog left open from CAM would
    /// otherwise keep its Apply pointed at the derived board.
    pub(crate) fn leave_editing(&mut self) {
        self.pending = None;
        self.cancel_move();
        if self.ui.flash.armed() {
            self.leave_flash_place();
        }
        if self.ui.library_place.armed() {
            self.leave_library_place();
        }
        if self.ui.text.layer.is_some() {
            self.leave_text_tool();
        }
        if self.polygon_armed() {
            self.leave_polygon();
        }
        if self.round_armed() {
            self.leave_round();
        }
        if self.trace_armed() {
            self.leave_trace();
        }
        self.ui.text = windows::TextUi::default();
        self.ui.trim_object.open = false;
        self.leave_trim_object();
        self.ui.oversize.open = false;
        self.ui.align.open = false;
        self.ui.quick.open = false;
        self.ui.quick.warning = false;
        self.ui.net.open = false;
        self.ui.via.open = false;
        self.ui.connect.open = false;
        self.editors.aperture_state.editor_open = false;
        self.editors.show_footprint_editor = false;
        self.refresh_overlay();
    }

    /// Moves the requested document into the shell and parks the other one.
    pub(crate) fn switch_document(&mut self, target: DocumentId) {
        if target == self.ui.documents.active {
            return;
        }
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
        if target == DocumentId::Panel {
            self.leave_editing();
        }
        let camera = self.camera;
        if panel_in_front(self.ui.documents.active) {
            self.layout.panel_camera = Some(camera_value(*camera));
        }
        let keep = self.ui.documents.active == DocumentId::Source
            || self.frame.objects <= self.layout.panel_scene_limit;
        let view = ViewSnapshot::take(self);
        match self.ui.documents.active {
            DocumentId::Source => self.ui.documents.source_view = keep.then_some(view),
            DocumentId::Panel => self.ui.documents.panel_view = keep.then_some(view),
        }
        match target {
            DocumentId::Panel => {
                self.ui.documents.source_camera = Some(camera);
                let Some(panel) = self.ui.documents.panel.take() else {
                    return;
                };
                let source = std::mem::replace(&mut self.board, panel);
                self.ui.documents.source = Some(source);
                self.ui.documents.active = DocumentId::Panel;
            }
            DocumentId::Source => {
                self.ui.documents.panel_camera = Some(camera);
                let Some(source) = self.ui.documents.source.take() else {
                    return;
                };
                let panel = std::mem::replace(&mut self.board, source);
                self.ui.documents.panel = Some(panel);
                self.ui.documents.active = DocumentId::Source;
            }
        }
        // A build of the document that just left is not this document's scene,
        // and the parked view already carries the pixels this one needs.
        self.frame.scene_worker.abandon();
        self.frame.nets_worker.abandon();
        let view = match self.ui.documents.active {
            DocumentId::Source => self.ui.documents.source_view.take(),
            DocumentId::Panel => self.ui.documents.panel_view.take(),
        };
        match view {
            Some(view) => view.put(self),
            None => ViewSnapshot::fresh(&self.board).put(self),
        }
        self.install_view();
        let camera = match self.ui.documents.active {
            DocumentId::Source => self.ui.documents.source_camera,
            DocumentId::Panel => self.ui.documents.panel_camera,
        };
        if let Some(camera) = camera {
            self.camera = camera;
            self.frame.needs_fit = false;
        } else {
            self.frame.needs_fit = true;
        }
        self.clear_selection();
        self.disarm_warp();
        // Overrides name layers of the document they were set on.
        self.ui.stencil_overrides.clear();
        // The other document has its own nets, and it starts at revision zero
        // just like the one that left the screen.
        self.refresh_nets();
        // A report names the document it was built from, so it follows the
        // switch instead of keeping the parked board's rows.
        self.refresh_open_report();
    }

    /// Whether a panel exists, parked or in front.
    ///
    /// A build leaves the panel active and the parked slot empty, so testing
    /// the slot alone would claim there is no panel right after a build.
    pub(crate) fn has_panel(&self) -> bool {
        self.ui.documents.panel.is_some() || panel_in_front(self.ui.documents.active)
    }

    /// Parks the active source view before the panel takes its place.
    pub(crate) fn cache_source_view(&mut self) {
        let view = ViewSnapshot::take(self);
        self.ui.documents.source_view = Some(view);
    }

    /// Chooses the document Stencil works on and shows it at once.
    /// Refuses a command while the panel is in front.
    ///
    /// The panel is built from the source and rebuilt on every Build, so an
    /// edit made on it would vanish without a trace. Commands that write the
    /// board ask this first; the status line says where the edit belongs.
    pub(crate) fn panel_read_only(&mut self) -> bool {
        if !panel_in_front(self.ui.documents.active) {
            return false;
        }
        self.saved = Some(self.localizer.tr("panel-source-edit"));
        true
    }

    /// Refuses a datum edit on the panel, naming who owns the datum.
    pub(crate) fn panel_datum_read_only(&mut self) -> bool {
        if !panel_in_front(self.ui.documents.active) {
            return false;
        }
        self.saved = Some(self.localizer.tr("datum-panel-read-only"));
        true
    }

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
            self.switch_document(match target {
                StencilTarget::Source => DocumentId::Source,
                StencilTarget::Panel => DocumentId::Panel,
            });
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

/// Writes a datum unless the panel is in front.
///
/// The panel is derived and rebuilt from the source, so a datum edit made on it
/// moves the marker only until the next Build drops it. Both entry points — the
/// pending point on the canvas and the Datum dialog's Apply and Clear — go
/// through here; `false` means the datum was left alone.
pub(crate) fn write_datum(
    board: &mut Board,
    active: DocumentId,
    kind: OriginKind,
    point: Option<Point>,
) -> bool {
    if panel_in_front(active) {
        return false;
    }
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
        let point = Some(Point::new(Nm::new(1_000_000), Nm::new(2_000_000)));
        assert!(
            !write_datum(&mut board, DocumentId::Panel, OriginKind::Space, point),
            "the datum was written on the panel"
        );
        assert!(write_datum(
            &mut board,
            DocumentId::Source,
            OriginKind::Space,
            point
        ));
    }

    #[test]
    fn a_datum_edit_on_a_built_panel_is_refused() {
        let mut board = Board::new();
        let set = Point::new(Nm::new(1_000_000), Nm::new(2_000_000));
        let other = Point::new(Nm::new(3_000_000), Nm::new(4_000_000));
        board.origins.set(OriginKind::Stencil, Some(set));

        // The canvas entry point: a pending datum point.
        assert!(!write_datum(
            &mut board,
            DocumentId::Panel,
            OriginKind::Stencil,
            Some(other)
        ));
        assert_eq!(board.origins.stencil(), Some(set), "the marker moved");

        // The dialog entry point: Clear.
        assert!(!write_datum(
            &mut board,
            DocumentId::Panel,
            OriginKind::Stencil,
            None
        ));
        assert_eq!(board.origins.stencil(), Some(set), "the datum was cleared");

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
}
