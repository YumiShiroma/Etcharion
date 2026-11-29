//! The actions the menus and the ribbon invoke.

use crate::documents::DocumentId;
use crate::*;
use etcharion_model::Layer;

impl Tool {
    /// Whether the tool writes the board.
    ///
    /// The panel is built from the source, so these must not run while it is
    /// in front; view commands, the build and the stencil export stay.
    pub(crate) const fn edits_board(self) -> bool {
        matches!(
            self,
            Self::Pour
                | Self::Undo
                | Self::Redo
                | Self::NewAperture
                | Self::NewFootprint
                | Self::Apply
                | Self::Move
                | Self::Delete
                | Self::Net
                | Self::Via
                | Self::Connect
                | Self::Trim
                | Self::DrawTrace
        )
    }
}

impl Shell {
    /// Pours the active copper layer, or the first visible one.
    ///
    /// The target is a layer, not a selection: a pour covers the whole layer,
    /// so a stale pick must not decide which one it writes.
    pub(crate) fn pour(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let visible = self.visible_flags();
        let copper = |index: usize| {
            self.board
                .layers
                .get(index)
                .is_some_and(|layer| layer.kind() == LayerKind::Copper)
                && visible.get(index).copied().unwrap_or(true)
        };
        let target = self
            .active_layer
            .filter(|index| copper(*index))
            .or_else(|| (0..self.board.layers.len()).find(|index| copper(*index)));
        let Some(layer) = target else {
            return;
        };
        if etcharion_ops::pour_layer(&mut self.board, &mut self.history, layer).is_ok() {
            self.selection = None;
            self.multi_selection.clear();
            self.rebuild();
        }
    }

    pub(crate) fn run_tool(&mut self, tool: Tool) {
        // History is not a board edit: in Panel mode it carries the tab steps,
        // and the panel's own read-only guard must not refuse it.
        if tool.edits_board() && !matches!(tool, Tool::Undo | Tool::Redo) && self.panel_read_only()
        {
            return;
        }
        match tool {
            Tool::Fit => self.fit(),
            Tool::FitWindow => self.fit_window(),
            Tool::Pour => self.pour(),
            Tool::Dfm => self.run_dfm(),
            Tool::Stackup => self.menus.show_stackup = true,
            Tool::Labels => self.layout.show_labels = !self.layout.show_labels,
            Tool::Undo => self.undo_last(),
            Tool::Redo => self.redo_last(),
            Tool::BuildPanel => self.build_panel(),
            Tool::PlaceTab => self.arm_place_tab(),
            Tool::SelectTabs => self.arm_panel_tool(crate::panels::PanelTool::Select),
            Tool::RotateTabs => self.arm_panel_tool(crate::panels::PanelTool::Rotate),
            Tool::DeleteTabs => self.arm_panel_tool(crate::panels::PanelTool::Delete),
            Tool::Collect => {
                self.collect_library();
            }
            // Stencil's opening is built over pads the operator picks afterwards:
            // the command comes first, the pads second, the right button last.
            Tool::NewAperture => {
                if self.mode == Mode::Stencil {
                    self.arm_command(Command::StencilAperture);
                } else {
                    self.open_aperture_editor();
                }
            }
            Tool::ApertureLibrary => self.editors.aperture_state.manager_open = true,
            Tool::NewFootprint => self.editors.show_footprint_editor = true,
            Tool::Apply => self.apply_library_item(),
            Tool::GeneratePaste => self.build_paste(),
            Tool::SaveRecipe => self.save_stencil_recipe(),
            Tool::ExtractNets => self.extract_nets(),
            Tool::Move => self.arm_move(),
            Tool::Delete => self.arm_command(Command::Delete),
            Tool::Net => self.arm_command(Command::Net),
            Tool::Via => self.arm_command(Command::Via),
            Tool::Connect => self.arm_command(Command::Connect),
            Tool::Trim => self.arm_command(Command::Trim(self.ui.trim.mode)),
            Tool::Checklist => {
                self.layout.right.collapsed = false;
                self.focus_find();
            }
            Tool::FocusCopper => self.focus_layer_kind(LayerKind::Copper),
            Tool::FocusSilk => self.focus_layer_kind(LayerKind::Silkscreen),
            Tool::FocusMask => self.focus_layer_kind(LayerKind::SolderMask),
            Tool::DrawTrace => self.arm_trace(),
        }
    }

    pub(crate) fn apply_library_item(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let Some(id) = self.editors.library_selection.clone() else {
            return;
        };
        let Some(layer) = self.target_layer() else {
            return;
        };
        let before = self.snapshot_layer(layer);
        // What the item is decides what placing it means; the mode used to, but
        // the library windows are not modes any more.
        let kind = self.board.library.get(&id).map(|item| item.kind);
        let changed = match kind {
            Some(etcharion_model::LibraryKind::Aperture) => {
                etcharion_ops::apply_aperture(&mut self.board, layer, &id).is_ok()
            }
            Some(etcharion_model::LibraryKind::Part) => {
                let centre = self
                    .board
                    .bounds()
                    .map_or(Point::ORIGIN, |bounds| bounds.centre());
                etcharion_ops::place_footprint(&mut self.board, layer, &id, centre).is_ok()
            }
            _ => false,
        };
        if changed {
            self.record_layer("place", before);
            self.rebuild();
        }
    }

    /// Fills the library from the apertures already on the board.
    pub(crate) fn collect_library(&mut self) -> usize {
        let before = self.board.library.clone();
        let added = etcharion_ops::collect_apertures(&mut self.board);
        self.record_library("collect apertures", before);
        self.saved = Some(format!("+{added}"));
        added
    }

    /// Stores an aperture in the library and returns its id.
    pub(crate) fn add_aperture_item(
        &mut self,
        name: &str,
        shape: &etcharion_model::ApertureShape,
    ) -> String {
        let before = self.board.library.clone();
        let id = etcharion_ops::add_aperture(&mut self.board.library, name, shape);
        self.record_library("new aperture", before);
        id
    }

    /// Stores a footprint in the library and returns its id.
    pub(crate) fn add_footprint_item(
        &mut self,
        name: &str,
        pads: &[etcharion_ops::FootprintPad],
    ) -> String {
        let before = self.board.library.clone();
        let id = etcharion_ops::add_footprint(&mut self.board.library, name, pads);
        self.record_library("new footprint", before);
        id
    }

    /// Compensates copper for etch and film shrink, keeping the layers for undo.
    ///
    /// The spec is the window's own state, so the same numbers can be applied
    /// again, and the release gate can record them as they were used.
    pub(crate) fn film_compensate(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let spec = self.editors.film_spec.clone();
        let touches: Vec<(usize, Option<Layer>)> = self
            .board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
            .map(|(index, layer)| (index, Some(layer.clone())))
            .collect();
        match etcharion_ops::compensate(&mut self.board, &spec) {
            Ok(summary) => {
                self.record_layers("film", touches);
                // The geometry changed for good, so the document remembers what
                // it carries: a second pass would stack on top of this one.
                self.ui
                    .documents
                    .film
                    .get_or_insert_with(Default::default)
                    .record(&spec, &summary);
                self.editors.film = Some(summary);
                self.rebuild();
            }
            Err(error) => self.saved = Some(format!("film: {error}")),
        }
    }

    /// Layers appended by a command, recorded so undo removes them again.
    pub(crate) fn record_new_layers(&mut self, label: &str, before_len: usize) {
        let edits = (before_len..self.board.layers.len())
            .map(|index| etcharion_ops::LayerEdit {
                index,
                before: None,
                after: self.board.layers.get(index).cloned(),
            })
            .collect::<Vec<_>>();
        if !edits.is_empty() {
            self.history
                .push(etcharion_ops::Commit::layers(label, edits));
        }
    }

    pub(crate) fn snapshot_layer(&self, index: usize) -> (usize, Option<Layer>) {
        (index, self.board.layers.get(index).cloned())
    }

    pub(crate) fn record_layer(&mut self, label: &str, before: (usize, Option<Layer>)) {
        self.record_layers(label, vec![before]);
    }

    pub(crate) fn record_layers(&mut self, label: &str, before: Vec<(usize, Option<Layer>)>) {
        let edits = before
            .into_iter()
            .map(|(index, old)| etcharion_ops::LayerEdit {
                index,
                before: old,
                after: self.board.layers.get(index).cloned(),
            })
            .collect::<Vec<_>>();
        self.history
            .push(etcharion_ops::Commit::layers(label, edits));
    }

    pub(crate) fn record_library(&mut self, label: &str, before: etcharion_model::Library) {
        self.history.push(etcharion_ops::Commit::library(
            label,
            before,
            self.board.library.clone(),
        ));
    }

    pub(crate) fn build_panel(&mut self) {
        let spec = self.editors.panel_spec.clone();
        // The source is the active board in CAM, and the parked one in Panel.
        let (revision, built, metrics) = {
            let source = if self.ui.documents.active == DocumentId::Panel {
                match &self.ui.documents.source {
                    Some(board) => board,
                    None => return,
                }
            } else {
                &self.board
            };
            let metrics = etcharion_ops::measure_panel(source, &spec).ok();
            (
                source.revision(),
                etcharion_ops::panelize(source, &spec),
                metrics,
            )
        };
        match built {
            Ok((board, summary)) => {
                let panel = crate::shared::SharedBoard::new(board);
                if self.ui.documents.active == DocumentId::Panel {
                    self.board = panel;
                } else {
                    self.leave_editing();
                    self.ui.documents.source_camera = Some(self.camera);
                    self.cache_source_view();
                    let source = std::mem::replace(&mut self.board, panel);
                    self.ui.documents.source = Some(source);
                    self.ui.documents.active = DocumentId::Panel;
                    self.ui.documents.panel = None;
                    self.ui.documents.panel_view = None;
                }
                self.editors.panel_build.summary = Some(summary);
                // The preference is only real while a panel exists.
                self.ui.stencil_target =
                    crate::documents::resolve_target(self.layout.stencil_target, true);
                // Freeze the numbers with the build: the source they came from
                // is no longer the active board.
                self.editors.panel_build.metrics = metrics;
                self.ui.documents.panel_revision = revision;
                self.ui.documents.built_spec = Some(spec);
                self.ui.documents.panel_camera = None;
                // The array is set once the panel exists: fold it and show what
                // came out.
                self.ui.panel_steps.0 = [true, false, false];
                self.selection = None;
                self.multi_selection.clear();
                self.editors.component_selection = None;
                self.nets = None;
                self.menus.show_dfm = false;
                self.rebuild();
                self.refresh_nets();
                self.frame.needs_fit = true;
                // The panel is the document in front now, so an open report
                // reads the array rather than the source it came from.
                self.refresh_open_report();
            }
            Err(error) => self.saved = Some(format!("panel: {error}")),
        }
    }

    pub(crate) fn build_paste(&mut self) {
        let expansion = (f64::from(self.editors.stencil_expansion_mm) * 1e6) as i64;
        let thickness = (f64::from(self.editors.stencil_thickness_mm) * 1e6) as i64;
        let paste_before = self
            .board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind() == LayerKind::Paste)
            .map(|(index, layer)| (index, Some(layer.clone())))
            .collect::<Vec<_>>();
        let before_len = self.board.layers.len();
        let overrides = self
            .ui
            .stencil_overrides
            .iter()
            .map(|(&(layer, code), value)| ((layer, code), Nm::from_mm(f64::from(*value)).get()))
            .collect::<std::collections::BTreeMap<_, _>>();
        match etcharion_ops::generate_paste_with(&mut self.board, expansion, thickness, &overrides)
        {
            Ok(summary) => {
                if self.ui.documents.active == DocumentId::Source {
                    // The generated layers replace every paste layer. When the
                    // old ones sit at the tail, a layer commit restores them;
                    // interleaved ones fall back to the new-layer record.
                    let count = paste_before.len();
                    let tail = paste_before
                        .iter()
                        .all(|(index, _)| *index + count >= before_len);
                    let mut edits = paste_before;
                    if tail {
                        for index in before_len..self.board.layers.len() {
                            if !edits.iter().any(|(old, _)| *old == index) {
                                edits.push((index, None));
                            }
                        }
                    } else {
                        edits.clear();
                    }
                    if edits.is_empty() {
                        self.record_new_layers("paste", before_len);
                    } else {
                        self.record_layers("paste", edits);
                    }
                }
                self.editors.stencil = Some(summary);
                self.rebuild();
            }
            Err(error) => self.saved = Some(format!("stencil: {error}")),
        }
    }

    pub(crate) fn save_stencil_recipe(&mut self) {
        let name = if self.recipe_name.trim().is_empty() {
            format!("Recipe {}", self.recipes.recipes.len() + 1)
        } else {
            self.recipe_name.trim().to_owned()
        };
        let overrides = self
            .ui
            .stencil_overrides
            .iter()
            .filter_map(|(&(layer, code), expansion)| {
                self.board
                    .layers
                    .get(layer)
                    .map(|row| crate::recipe::StencilOverride {
                        layer: row.name.clone(),
                        code,
                        expansion_mm: *expansion,
                    })
            })
            .collect();
        let write = self.recipes.put(StencilRecipe {
            name: name.clone(),
            expansion_mm: self.editors.stencil_expansion_mm,
            thickness_mm: self.editors.stencil_thickness_mm,
            overrides,
        });
        self.recipe_name = name;
        self.report_write(write);
    }
}
