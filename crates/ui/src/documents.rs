//! The boards the shell can show: the source and the panel built from it.
//!
//! CAM, DFM and Stencil work on the source. Panel has its own board, built as a
//! derived document; the source is parked, not replaced, so an edit in CAM is
//! still the edit the panel was made from.

use crate::*;

/// Which document is in front.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum DocumentId {
    /// The board as loaded and edited.
    #[default]
    Source,
    /// The last panel build.
    Panel,
}

/// Which document Stencil works on.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum StencilTarget {
    /// A single board, the source.
    #[default]
    Source,
    /// The panel build.
    Panel,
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
    /// Camera of the source, kept while the panel is in front.
    pub(crate) source_camera: Option<CameraController>,
    /// Camera of the panel, kept while the source is in front.
    pub(crate) panel_camera: Option<CameraController>,
}

impl Shell {
    /// Changes mode and brings the document that mode belongs to in front.
    pub(crate) fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        let wants_panel = (mode == Mode::Panelize
            || (mode == Mode::Stencil && self.ui.stencil_target == StencilTarget::Panel))
            && self.ui.documents.panel.is_some();
        let target = if wants_panel {
            DocumentId::Panel
        } else {
            DocumentId::Source
        };
        self.switch_document(target);
    }

    /// Moves the requested document into the shell and parks the other one.
    pub(crate) fn switch_document(&mut self, target: DocumentId) {
        if target == self.ui.documents.active {
            return;
        }
        let camera = self.camera;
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
        self.rebuild();
        let camera = match target {
            DocumentId::Source => self.ui.documents.source_camera,
            DocumentId::Panel => self.ui.documents.panel_camera,
        };
        if let Some(camera) = camera {
            self.camera = camera;
            self.needs_fit = false;
        } else {
            self.needs_fit = true;
        }
        self.clear_selection();
    }

    /// Chooses the document Stencil works on and shows it at once.
    pub(crate) fn set_stencil_target(&mut self, target: StencilTarget) {
        if target == StencilTarget::Panel && self.ui.documents.panel.is_none() {
            return;
        }
        self.ui.stencil_target = target;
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
        if self.ui.stencil_target == StencilTarget::Panel {
            self.ui.stencil_target = StencilTarget::Source;
        }
        self.panel_spec = etcharion_ops::PanelSpec::default();
        self.panel_build = panels::PanelBuild::default();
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
            .is_some_and(|built| built != &self.panel_spec)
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
