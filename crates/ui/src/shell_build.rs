//! Building the shell: the board pass, the startup log and the field list.
//!
//! The constructor is large because the shell is one owned struct; it lives
//! here rather than in `lib.rs` so the crate root stays a type and module map.

use super::*;

/// The status-line note for a launch with no board.
fn saved_status(options: &ViewOptions, localizer: &Localizer) -> Option<String> {
    options
        .path
        .is_none()
        .then(|| localizer.tr("status-no-board"))
}

/// The fresh filter for the stack the window is opening.
///
/// A saved filter belongs to the document it was set on; a new project starts
/// with every category, layer, code and net pickable.
fn fresh_filter(layers: usize) -> SelectionFilter {
    let mut filter = SelectionFilter::default();
    filter.fit_layers(layers);
    filter
}

/// Attaches the watch and turns scroll zoom off for the window being built.
///
/// Kept out of the constructor so the field list stays one line per surface.
fn attach_window(cc: &eframe::CreationContext<'_>, watch: &Arc<gpu_watch::GpuWatch>) {
    if let Some(render_state) = cc.wgpu_render_state.as_ref() {
        watch.attach(render_state, cc.egui_ctx.clone());
    }
    input::disable_scroll_zoom(&cc.egui_ctx);
}

/// The sample counts the canvas format offers on this adapter.
///
/// The preference may ask for four; the target walks down this exact set
/// instead of assuming that a format with four samples also has two.
fn canvas_samples(render_state: &egui_wgpu::RenderState) -> etcharion_render::SampleSupport {
    let counts = render_state
        .adapter
        .get_texture_format_features(render_state.target_format)
        .flags
        .supported_sample_counts();
    // The adapter reports its own capabilities, but wgpu validates against the
    // WebGPU minimum set ([1, 4] for a renderable format) unless the device
    // enabled adapter-specific features. The Vulkan adapter reports two
    // samples and texture creation then rejects it, so the list is narrowed to
    // what the device will actually accept.
    let specific = render_state
        .device
        .features()
        .contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES);
    let counts = counts
        .into_iter()
        .filter(|count| specific || matches!(count, 1 | 4))
        .collect::<Vec<_>>();
    etcharion_render::SampleSupport::from_counts(&counts)
}

impl Shell {
    /// Adopts the saved tool defaults, sets the mode and records the adapter's
    /// canvas sample ceiling before the first frame.
    fn finish(&mut self, samples: etcharion_render::SampleSupport, ctx: &egui::Context) {
        self.frame.samples = samples;
        self.adopt_tool_defaults();
        self.set_mode(self.mode);
        self.report_load_note();
        self.prepare_updates(ctx);
    }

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
        startup::note(&format!("gpu: using {adapter}"));
        (gpu, scene, lit_pixels, drawn_instances, adapter)
    }

    /// Puts a kept settings file's new path in the status line at startup.
    fn report_load_note(&mut self) {
        if let Some(note) = self.layout.load_note.clone() {
            self.saved = Some(note.text(&self.localizer));
        }
        self.report_book_notes();
    }

    /// Reports a profile, workspace, recipe or frame book that lost an entry.
    ///
    /// The layout's own note has priority; the books are read after it, so a
    /// session with two damaged files says at least where the first copy is.
    fn report_book_notes(&mut self) {
        if self.saved.is_some() {
            return;
        }
        let note = self
            .ui
            .profiles
            .book
            .load_note
            .clone()
            .or_else(|| self.workspaces.load_note.clone())
            .or_else(|| self.recipes.load_note.clone())
            .or_else(|| self.ui.frame_book.load_note.clone());
        if let Some(note) = note {
            self.saved = Some(note.text(&self.localizer));
        }
    }

    /// The layout for this board, with its origins adopted from the saved data.
    pub(crate) fn initial_layout(
        board: &mut Board,
        options: &ViewOptions,
        privacy: &crate::privacy::Privacy,
    ) -> Layout {
        let layout = Layout::load_for(options.path.as_deref(), privacy);
        origins_ui::OriginsUi::adopt_layout(board, &layout);
        layout
    }

    /// Hands the built scene to the paint callback, and keeps the state the
    /// frame needs.
    fn install_gpu(render_state: &egui_wgpu::RenderState, gpu: BoardGpu) -> egui_wgpu::RenderState {
        render_state.renderer.write().callback_resources.insert(gpu);
        (*render_state).clone()
    }

    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        mut board: Board,
        localizer: Localizer,
        options: &ViewOptions,
        open: OpenHook,
        hooks: Hooks,
    ) -> Result<Self, String> {
        let Some(render_state) = cc.wgpu_render_state.as_ref() else {
            return Err("the wgpu render state is unavailable".to_owned());
        };
        attach_window(cc, &hooks.watch);
        let privacy = crate::privacy::Privacy::from_env(options.no_recent);
        let (mut layout, localizer) = language::start(&mut board, options, localizer, &privacy);
        let (gpu, scene, lit_pixels, drawn_instances, adapter) =
            Self::build_gpu(render_state, &board);
        let visible = default_visibility(gpu.layers());
        let (bounds, camera) = (scene.bounds, camera::initial(gpu.bounds(), options.zoom));
        let (mut layers, objects) = (widgets::layer_rows(&board, &visible), board.object_count());
        startup::note_config(&layout, &localizer.language().to_string());
        crate::pointer_trace::announce();
        layout.show_labels |= options.labels;
        crate::layer_row::apply_visibility(&mut layers, &layout.layer_visibility);
        let (saved, buffers) = (saved_status(options, &localizer), Some(gpu.buffers()));
        let filter = fresh_filter(layers.len());
        let max_samples = canvas_samples(render_state);
        let render_state = Self::install_gpu(render_state, gpu);
        let mut shell = Self {
            localizer,
            open,
            active_layer: crate::shell::initial_active_layer(board.layers.len()),
            layer_selection: std::collections::BTreeSet::new(),
            layer_anchor: None,
            files: Files::new(options.path.as_deref()),
            layers,
            camera: CameraController::new(camera),
            scene,
            buffers,
            index: PickIndex::build(&board),
            board: shared::SharedBoard::new(board),
            render_state,
            pending: None,
            pending_gpu: Arc::new(Mutex::new(None)),
            pending_layers: Arc::new(Mutex::new(None)),
            selection: None,
            pick_cycle: canvas::PickCycle::default(),
            drag_select: None,
            multi_selection: Vec::new(),
            measure: Vec::new(),
            tool_mode: ToolMode::Select,
            theme: Theme::from_name(&layout.theme),
            icons: icons::IconPack::load(),
            build_commit: options.commit,
            build_date: options.built,
            build_version: options.version,
            layout: layout.clone(),
            privacy,
            mode: layout.mode,
            nets: None,
            dfm: None,
            finding_groups: FindingGroups::default(),
            finding_counts: FindingCounts::default(),
            aperture_rows: ApertureRows::default(),
            part_search: PartSearch::default(),
            stencil_apertures: StencilApertures::default(),
            stackup_view: StackupView::default(),
            transitions: shell_state::TransitionCache::default(),
            board_sizes: panels::BoardSizes::default(),
            part_frames: parts_view::PartFrames::default(),
            drill_rows: panels::DrillRows::default(),
            pad_outlines: pad_stack::PadOutlines::default(),
            label_cache: label_cache::LabelCache::default(),
            saved,
            title: options.title.clone(),
            sources: options.sources.clone(),
            renaming: None,
            filter,
            net_cache: NetCache::default(),
            net_report: NetReportCache::default(),
            preferences: preferences::PreferencesUi::default(),
            cursor: canvas::Cursor::default(),
            overlay: paint::Overlay::default(),
            units_mil: layout.units_mil,
            filters: Filters::default(),
            origins_ui: origins_ui::OriginsUi::default(),
            applied_theme: None,
            layout_save: LayoutSave::new(&layout),
            applied: layout.clone(),
            workspace_name: String::new(),
            workspaces: WorkspaceBook::load(),
            recipes: RecipeBook::load(),
            recipe_name: String::new(),
            history: History::new(100),
            ui: ShellUi::with_books(),
            gpu_watch: Arc::clone(&hooks.watch),
            hooks,
            frame: FrameState::measured(
                adapter,
                objects,
                drawn_instances,
                lit_pixels,
                bounds,
                camera.scale,
                options.exit_after,
            ),
            recovery: recovery::Recovery::default(),
            launch: relaunch::Launch::new(options),
            focused: None,
            occluded: None,
            present_trouble: false,
            rebuild_request: false,
            menus: MenuState::default(),
            editors: EditorState {
                panel_spec: layout.panel_spec.clone(),
                ..EditorState::default()
            },
        };
        shell.finish(max_samples, &cc.egui_ctx);
        Ok(shell)
    }
}

/// Whether this build is a developer build.
///
/// The channel is fixed while the crate is compiled (`build.rs`): the
/// placeholder `0.0.1` in `Cargo.toml` means a day's build, a raised version
/// means a release. Developer surfaces — the camera HUD, its switch and its
/// Help entry — are compiled into a day's build and stay out of a release, and
/// no environment variable can turn them back on there.
pub(crate) fn dev_build() -> bool {
    option_env!("ETCHARION_CHANNEL") == Some("dev")
}

/// Whether a saved switch may draw, given the build it is read in.
///
/// The layout remembers the switch so a developer does not set it every time,
/// but a release build must not honour it.
pub(crate) fn allowed_in_build(dev: bool, saved: bool) -> bool {
    dev && saved
}
