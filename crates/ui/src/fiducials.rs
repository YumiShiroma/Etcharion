//! The stencil's fiducial layer and the collection that fills it.
//!
//! The layer belongs to the source board, so it is saved with the project and
//! every later panel build copies it. A collection made while the built panel is
//! in front therefore writes the source, not the derived document: the picks are
//! mapped back through the panel instance before the source is brought forward.

use crate::documents::DocumentId;
use crate::*;

/// Which view the collection picks flashes from.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum FiducialSource {
    /// The source board's own view.
    Board,
    /// The built panel, mapped back to the source instance.
    Panel,
}

/// The source question and its answer, kept for the session.
#[derive(Default)]
pub(crate) struct FiducialUi {
    /// Whether the Board/Panel question is waiting for its answer.
    pub(crate) asking: bool,
    /// The answer, once asked. `None` means the session has not asked yet.
    pub(crate) source: Option<FiducialSource>,
}

impl Shell {
    /// Creates the fiducial layer when needed and arms the collection on it.
    ///
    /// A layer is source data: while the panel is in front the source is
    /// brought forward first, so the row and every later build agree on where
    /// the layer lives. The tool is the collection, not the empty row: a
    /// worker who picks this one wants to click the pads next, and the confirm
    /// writes the layer with them. Pressing it again on a board that already
    /// has the layer asks for no rebuild, since nothing changed.
    pub(crate) fn arm_fiducial_layer(&mut self) {
        if crate::documents::panel_in_front(self.ui.documents.active) {
            self.switch_document(DocumentId::Source);
        }
        // Choosing a tool takes the next click, even when the tool only makes
        // the layer: a command left armed from before must not keep it.
        self.disarm_all();
        if self.panel_read_only() {
            return;
        }
        if let Some(index) = etcharion_ops::fiducial_layer(&self.board)
            && self.refuse_locked(index)
        {
            return;
        }
        let created = etcharion_ops::fiducial_layer(&self.board).is_none();
        let index = etcharion_ops::ensure_fiducial_layer(&mut self.board, &mut self.history);
        self.select_fiducial_layer(index);
        let name = self
            .board
            .layers
            .get(index)
            .map_or_else(String::new, |layer| layer.name.clone());
        self.saved = Some(
            self.localizer
                .tr_args("fiducial-layer-exists", &[("name", name)]),
        );
        if created {
            self.rebuild();
        }
        // The layer is on the source now, so this arms the click on it.
        self.begin_collect_fiducials();
    }

    /// Starts the collection, asking where to pick when a panel is in front.
    pub(crate) fn begin_collect_fiducials(&mut self) {
        // The tool owns the next click from the moment it is chosen. Without
        // this, asking the source question left the previous command armed:
        // the confirm that was meant for the fiducials ran that command — a
        // Stencil aperture opened over the picked pads and no layer was made.
        self.disarm_all();
        if crate::documents::panel_in_front(self.ui.documents.active)
            && self.ui.documents.fiducials.source.is_none()
        {
            self.ui.documents.fiducials.asking = true;
            return;
        }
        let source = self
            .ui
            .documents
            .fiducials
            .source
            .unwrap_or(FiducialSource::Board);
        self.start_fiducial_collection(source);
    }

    /// Answers the Board/Panel question and arms the collection.
    pub(crate) fn answer_fiducial_source(&mut self, source: FiducialSource) {
        self.ui.documents.fiducials.asking = false;
        self.ui.documents.fiducials.source = Some(source);
        self.start_fiducial_collection(source);
    }

    /// Brings the picked view forward and arms the collection.
    fn start_fiducial_collection(&mut self, source: FiducialSource) {
        if source == FiducialSource::Board
            && crate::documents::panel_in_front(self.ui.documents.active)
        {
            self.switch_document(DocumentId::Source);
        }
        self.arm_command(Command::CollectFiducials);
    }

    /// Copies the collected flashes onto the source board's fiducial layer.
    pub(crate) fn collect_fiducial_picks(&mut self) {
        let locked = self.locked_flags();
        let picks: Vec<(usize, usize)> = self
            .picks()
            .targets()
            .into_iter()
            .filter(|(layer, _)| !locked.get(*layer).copied().unwrap_or(false))
            .collect();
        if picks.is_empty() {
            self.saved = Some(self.localizer.tr("fiducial-needs-flash").to_owned());
            return;
        }
        if let Some(index) = etcharion_ops::fiducial_layer(&self.board)
            && self.refuse_locked(index)
        {
            return;
        }
        // Confirming the picks makes the layer when it is not there yet: the
        // collection writes it, and only when it has something to write. An
        // empty layer left behind by a set every pick was refused for reads as
        // "the tool did nothing but make a row".
        if crate::documents::panel_in_front(self.ui.documents.active) {
            self.collect_fiducials_from_panel(&picks);
        } else {
            let report =
                etcharion_ops::collect_fiducials(&mut self.board, &mut self.history, &picks);
            self.report_fiducials(report);
        }
    }

    /// Maps panel picks back to the source, then shows the source when it gained
    /// objects.
    fn collect_fiducials_from_panel(&mut self, picks: &[(usize, usize)]) {
        let spec = self
            .ui
            .documents
            .built_spec
            .clone()
            .unwrap_or_else(|| self.editors.panel_spec.clone());
        let Some(mut source) = self.ui.documents.source.take() else {
            return;
        };
        let report = etcharion_ops::collect_fiducials_from_panel(
            &mut source,
            &self.board,
            &spec,
            &mut self.history,
            picks,
        );
        self.ui.documents.source = Some(source);
        if report.added == 0 {
            self.report_fiducials(report);
            return;
        }
        // The layer was written on the source; the panel parked by the switch
        // predates it and is rebuilt by the next Build.
        self.switch_document(DocumentId::Source);
        self.report_fiducials(report);
    }

    /// Makes the layer the drawing row and reports the collection.
    fn report_fiducials(&mut self, report: etcharion_ops::FiducialReport) {
        if let Some(index) = etcharion_ops::fiducial_layer(&self.board) {
            self.select_fiducial_layer(index);
        }
        self.saved = Some(self.localizer.tr_args(
            "fiducial-collected",
            &[
                ("added", report.added.to_string()),
                ("skipped", report.skipped.to_string()),
            ],
        ));
        self.clear_selection();
        self.rebuild();
    }

    /// Selects and shows one layer row.
    fn select_fiducial_layer(&mut self, index: usize) {
        self.active_layer = Some(index);
        self.layer_selection.clear();
        self.layer_selection.insert(index);
        if let Some(row) = self.layers.get_mut(index) {
            row.visible = true;
        }
        self.remember_layer_visibility();
    }
}
