//! Opening, saving and the file dialogs.
//!
//! The parsers and the writers live in other crates; what is here is the path a
//! click takes: a dialog, the application's loader, and the project writer. The
//! shell never learns what a Gerber file is.

use super::*;

/// The only extension a project is written to.
pub(crate) const PROJECT_EXTENSION: &str = "etchio";

/// True when a path names a DFM template, the one kind of JSON the profile
/// window imports. Extension only: the file is validated by the reader.
pub(crate) fn is_template_file(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
}

/// True when a path names a project file rather than a source.
///
/// A Gerber directory, an ODB++ archive and an IPC-2581 file are inputs: they
/// are read and never written back, so they cannot become the save target.
pub(crate) fn is_project_file(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(PROJECT_EXTENSION))
}

/// The `.etchio` projects of a recent list, newest first.
///
/// The list mixes everything the shell opened - Gerbers, ODB++, IPC-2581 - because
/// it also feeds the import browser. The File menu offers what this program
/// itself saves, and that is only a project.
pub(crate) fn project_paths(recent: &[String], limit: usize) -> Vec<std::path::PathBuf> {
    recent
        .iter()
        .map(std::path::PathBuf::from)
        .filter(|path| is_project_file(path))
        .take(limit)
        .collect()
}

/// A folder as a person reads it: the home directory is `~`.
pub(crate) fn short_folder(path: &std::path::Path, home: Option<&std::path::Path>) -> String {
    let Some(home) = home else {
        return path.display().to_string();
    };
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// The folder a path lives in, written the way the interface shows it.
pub(crate) fn folder_of(path: &std::path::Path) -> String {
    let home = crate::layout::home_folder();
    path.parent()
        .map_or_else(String::new, |folder| short_folder(folder, home.as_deref()))
}

/// The path a project is written to, whatever was typed.
///
/// A project is always an `.etchio` file. A typed `out.zip` becomes
/// `out.etchio` rather than a project wearing a stranger's extension.
fn project_path(path: &std::path::Path) -> std::path::PathBuf {
    let mut path = path.to_path_buf();
    if !is_project_file(&path) {
        path.set_extension(PROJECT_EXTENSION);
    }
    path
}

/// The nearest folder that exists, starting at `path` and walking up.
fn existing_ancestor(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut current = Some(path);
    while let Some(folder) = current {
        if folder.is_dir() {
            return Some(folder.to_path_buf());
        }
        current = folder.parent();
    }
    None
}

/// The file a save card writes: `dir`, the typed stem and the fixed extension.
///
/// The stem is one name, not a path: a slash would silently create a folder,
/// so it becomes a dash. A typed extension is dropped rather than doubled.
pub(crate) fn save_target(
    dir: &std::path::Path,
    name: &str,
    extension: &str,
) -> std::path::PathBuf {
    let mut stem = name.trim().to_owned();
    if let Some((without, typed)) = stem.rsplit_once('.')
        && typed.eq_ignore_ascii_case(extension)
    {
        stem = without.to_owned();
    }
    let stem: String = stem
        .chars()
        .map(|character| match character {
            '/' | '\\' => '-',
            other => other,
        })
        .collect();
    let stem = stem.trim();
    let stem = if stem.is_empty() { "board" } else { stem };
    dir.join(format!("{stem}.{extension}"))
}

/// The file name a first save would use, taken from the board part of the
/// window title.
fn save_name(title: &str) -> String {
    let name = title
        .rsplit_once('—')
        .map_or(title, |(_, board)| board)
        .trim();
    let stem = name
        .chars()
        .map(|character| {
            if character.is_alphanumeric() {
                character
            } else {
                '-'
            }
        })
        .collect::<String>();
    let stem = stem.trim_matches('-');
    if stem.is_empty() {
        return format!("board.{PROJECT_EXTENSION}");
    }
    format!("{stem}.{PROJECT_EXTENSION}")
}

mod autosave;
mod write;

pub(crate) use write::{WriteDone, Writer};

/// The file dialog and where the project is saved.
#[derive(Debug, Default)]
pub(crate) struct Files {
    /// Which dialog is open, if any.
    pub(crate) dialog: FileDialog,
    /// The path typed into that dialog.
    path: String,
    /// The project file this board was opened from, once it has one.
    save_path: Option<std::path::PathBuf>,
    /// The undo depth the last save wrote; a different depth is a dirty board.
    pub(crate) saved_history: usize,
    /// Directory shown in the open dialog and in the save card.
    pub(crate) browser: crate::browser::Browser,
    /// The import dialog's state.
    pub(crate) import: crate::import::ImportState,
    /// Folder and stem shown in the save card.
    pub(crate) save_dir: Option<std::path::PathBuf>,
    /// Name typed into the save card, without the extension.
    pub(crate) save_name: String,
    /// The inline new-folder field, when it is open.
    pub(crate) new_folder: Option<String>,
    /// Whether the name field should take the keyboard on the next frame.
    pub(crate) save_focus: bool,
    /// The board being read on its own thread, if any.
    pub(crate) loader: Loader,
    /// The file being written on its own thread, if any.
    pub(crate) writer: Writer,
    /// A report, a print or a Gerber read that left the render thread.
    pub(crate) io: crate::jobs::Io,
    /// The automatic recovery copies and their timer.
    pub(crate) autosave: autosave::Autosave,
    /// A password-protected load waiting for its password.
    pub(crate) unlock: Option<windows::UnlockPrompt>,
    /// Password and confirmation typed into the share-card.
    pub(crate) share_password: String,
    pub(crate) share_confirm: String,
    /// Whether the share-card writes a plain v6 ZIP without a password.
    pub(crate) share_unprotected: bool,
    /// Whether the share-card should focus its password field.
    pub(crate) share_focus: bool,
    /// Password and confirmation typed into the recovery-password card.
    pub(crate) recovery_password: String,
    pub(crate) recovery_confirm: String,
    /// Whether this installation currently has a recovery password set.
    pub(crate) recovery_set: bool,
}

impl Files {
    /// Fills the save card from the path that `Save` would overwrite.
    pub(crate) fn set_save_origin(&mut self, path: &std::path::Path) {
        self.save_dir = path.parent().map(std::path::Path::to_path_buf);
        self.save_name = path
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().to_string());
        self.browser.dir = self
            .save_dir
            .as_deref()
            .filter(|folder| folder.is_dir())
            .map(std::path::Path::to_path_buf)
            .or_else(|| self.save_dir.as_deref().and_then(existing_ancestor));
        self.browser.selection.clear();
        self.browser.clear_search();
        self.new_folder = None;
        self.save_focus = true;
    }

    /// The file the save card will write, with its fixed extension.
    pub(crate) fn target_for(&self, extension: &str) -> std::path::PathBuf {
        let dir = self.save_dir.clone().unwrap_or_default();
        save_target(&dir, &self.save_name, extension)
    }

    /// Whether a read or a write already owns the file worker.
    pub(crate) fn busy(&self) -> bool {
        self.writer.rx.is_some() || self.loader.rx.is_some()
    }

    /// Dialog state for a board that came from `origin`, if the command line
    /// named one.
    pub(crate) fn new(origin: Option<&std::path::Path>) -> Self {
        Self {
            save_path: origin
                .filter(|path| is_project_file(path))
                .map(std::path::Path::to_path_buf),
            ..Self::default()
        }
    }
}

/// Creates the projects folder an operator looks for after installing.
///
/// The save dialog used to create it on the first save, so a fresh install had
/// no `Documents/Etcharion` at all and the person had nothing to find. An empty
/// folder costs nothing and says where projects go; a failure is not worth
/// stopping a launch for.
pub(crate) fn ensure_projects_folder() {
    let Some(documents) = crate::layout::home_folder().map(|home| home.join("Documents")) else {
        return;
    };
    let _ = ensure_projects_under(&documents);
}

/// The same, under a chosen `Documents`, so the folder is tested without
/// touching the user's home.
fn ensure_projects_under(documents: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(documents.join("Etcharion").join("Projects"))
}

/// The default project path: `~/Documents/Etcharion/Projects/<name>/<name>.etchio`.
fn default_project_path(name: &str) -> std::path::PathBuf {
    default_project_path_in(None, name)
}

/// The same path under a chosen folder, or the built-in one when it is empty.
fn default_project_path_in(folder: Option<&std::path::Path>, name: &str) -> std::path::PathBuf {
    let stem = name.strip_suffix(".etchio").unwrap_or(name);
    let base = folder
        .filter(|path| !path.as_os_str().is_empty())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| {
            crate::layout::home_folder()
                .unwrap_or_default()
                .join("Documents")
                .join("Etcharion")
                .join("Projects")
        });
    base.join(stem).join(format!("{stem}.etchio"))
}

/// A board being read on its own thread.
#[derive(Debug, Default)]
pub(crate) struct Loader {
    /// Where the worker reports, while a load runs.
    pub(crate) rx: Option<crossbeam_channel::Receiver<LoadResult>>,
    /// The paths the running load was asked for.
    pub(crate) paths: Vec<std::path::PathBuf>,
    /// What the loading card says.
    pub(crate) label: Option<String>,
    /// When the load started, for the elapsed line.
    pub(crate) started: Option<std::time::Instant>,
    /// Whether the load merges into the open board.
    pub(crate) merge: bool,
}

impl Shell {
    /// File name a first save would use, derived from the title.
    pub(crate) fn default_save_name(&self) -> String {
        save_name(&self.title)
    }

    /// A path as the status line may show it: a private job keeps its name out
    /// of the window.
    fn status_path(&self, path: &std::path::Path) -> String {
        let private = self.localizer.tr("status-private-job");
        self.privacy.display_path(path, &private)
    }

    /// Where `Save` writes: the project this board came from, if it came from
    /// one, and otherwise the name a first save would propose.
    pub(crate) fn current_save_path(&self) -> std::path::PathBuf {
        self.files.save_path.clone().unwrap_or_else(|| {
            let name = self.default_save_name();
            let folder = self.layout.project_folder.trim();
            if folder.is_empty() {
                default_project_path(&name)
            } else {
                default_project_path_in(Some(std::path::Path::new(folder)), &name)
            }
        })
    }

    /// Opens a dialog, pre-filled with the most useful path.
    pub(crate) fn start_dialog(&mut self, dialog: FileDialog) {
        self.files.path = match dialog {
            FileDialog::Save
            | FileDialog::SaveReport
            | FileDialog::SaveProblem
            | FileDialog::Share
            | FileDialog::None => String::new(),
            FileDialog::Import => String::new(),
            FileDialog::Netlist => String::new(),
            FileDialog::Template => String::new(),
            FileDialog::Open => self.layout.recent.first().cloned().unwrap_or_default(),
        };
        match dialog {
            FileDialog::Save | FileDialog::Share => {
                let path = self.current_save_path();
                self.files.set_save_origin(&path);
                if dialog == FileDialog::Share {
                    self.files.share_password.clear();
                    self.files.share_confirm.clear();
                    self.files.share_unprotected = false;
                    self.files.share_focus = true;
                }
            }
            FileDialog::SaveReport => {
                let path = self.report_save_path();
                self.files.set_save_origin(&path);
            }
            FileDialog::SaveProblem => {
                let path = self.problem_save_path();
                self.files.set_save_origin(&path);
            }
            FileDialog::Import => {
                self.files.import.path.clear();
                let browser = &mut self.files.import.browser;
                browser.history = self
                    .layout
                    .import_folders
                    .iter()
                    .map(std::path::PathBuf::from)
                    .filter(|dir| dir.is_dir())
                    .collect();
                // The last folder is where the work was; home is the fallback
                // for a first visit or a folder that has since been removed.
                match browser.history.first().cloned() {
                    Some(dir) => browser.dir = Some(dir),
                    None => browser.home(),
                }
            }
            FileDialog::Open => {
                let path = self.files.path.clone();
                self.files.browser.point_at(&path);
            }
            FileDialog::Netlist => {
                let folder = self
                    .files
                    .save_path
                    .as_ref()
                    .and_then(|path| path.parent())
                    .map(std::path::Path::to_path_buf)
                    .or_else(|| self.layout.recent.first().map(std::path::PathBuf::from));
                self.ui.netlist.open_picker(folder);
            }
            FileDialog::Template => {
                // The same browser as the netlist picker, kept to `.json`.
                let folder = self
                    .files
                    .save_path
                    .as_ref()
                    .and_then(|path| path.parent())
                    .map(std::path::Path::to_path_buf)
                    .or_else(|| self.layout.recent.first().map(std::path::PathBuf::from));
                let browser = &mut self.ui.profiles.picker;
                browser.set_suffixes(Some(&["json"]));
                if browser.dir.is_none() {
                    match folder.filter(|path| path.is_dir()) {
                        Some(folder) => browser.dir = Some(folder),
                        None => browser.home(),
                    }
                }
            }
            FileDialog::None => {}
        }
        self.files.dialog = dialog;
    }

    /// Saves the project.
    ///
    /// Only a board that came from a project file is overwritten in place; a
    /// board built from Gerber, ODB++ or IPC-2581 has no file of its own, so
    /// `Save` asks where to put one instead of inventing a name in the working
    /// directory.
    pub(crate) fn save_project(&mut self) {
        match self.files.save_path.clone() {
            Some(path) => self.save_to(path),
            None => self.start_dialog(FileDialog::Save),
        }
    }

    /// The project this board came from or was last saved to.
    pub(crate) fn project_path(&self) -> Option<&std::path::Path> {
        self.files.save_path.as_deref()
    }

    /// Writes the board synchronously to `path`, for a recovery copy.
    ///
    /// Unlike [`Self::save_to`] this must be finished before the process
    /// starts again, so it runs on this thread. It is used once, on the frame a
    /// resume is detected, and the copy lives beside the layout rather than in
    /// the job's own folder.
    pub(crate) fn write_recovery(&self, path: &std::path::Path) -> Result<(), String> {
        let source = if crate::documents::derived_in_front(self.ui.documents.active) {
            self.ui
                .documents
                .source
                .as_ref()
                .map(shared::SharedBoard::snapshot)
        } else {
            Some(self.board.snapshot())
        };
        let Some(board) = source else {
            return Err("no board to write".to_owned());
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let stencil = self
            .board_of(crate::documents::DocumentId::Stencil)
            .map(shared::SharedBoard::snapshot);
        let panel = self
            .board_of(crate::documents::DocumentId::Panel)
            .map(|panel| etcharion_project::PanelWrite {
                board: panel,
                summary: self.editors.panel_build.summary.unwrap_or_default(),
                metrics: self.editors.panel_build.metrics,
            });
        etcharion_project::write_board_with_documents(
            path,
            &self.document_name(),
            &self.sources,
            &board,
            etcharion_project::Extras {
                panel: self.ui.documents.built_spec.as_ref(),
                film: self.ui.documents.film.as_ref(),
            },
            panel,
            stencil.as_deref(),
        )
        .map_err(|error| error.to_string())
    }

    /// Reads the answers of file tasks and puts them where the window shows.
    pub(crate) fn poll_io(&mut self, ctx: &egui::Context) {
        match self.files.io.poll() {
            Some(IoResult::ReportSaved { path, result }) => {
                let shown = self.status_path(&path);
                let message = match result {
                    Ok(()) => format!("{} · {shown}", self.localizer.tr("status-report-saved")),
                    Err(error) => format!("{shown}: {error}"),
                };
                self.saved = Some(self.privacy.redact(&message));
            }
            Some(IoResult::ReportPrinted { rows, result }) => {
                if result.is_ok() {
                    self.note_action("printed a report");
                }
                self.saved = Some(match result {
                    Ok(()) => format!("{}: {rows}", self.localizer.tr("status-printed")),
                    Err(error) => error,
                });
            }
            Some(IoResult::Apertures { path, result }) => self.apply_imported(&path, result),
            Some(IoResult::Lost) => {
                self.saved = Some(self.localizer.tr("status-io-lost"));
            }
            Some(IoResult::Crashed(error)) => {
                self.saved = Some(self.privacy.redact(&error));
            }
            None => {}
        }
        if self.files.io.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Replaces the whole board and everything derived from it.
    fn install_board(
        &mut self,
        board: etcharion_model::Board,
        name: String,
        sources: Vec<etcharion_project::SourceFile>,
    ) {
        let scene = Scene::build(&board);
        let gpu = BoardGpu::new(
            &self.render_state.device,
            &self.render_state.queue,
            self.render_state.target_format,
            &scene,
        );
        self.install_loaded(
            crate::OpenedBoard {
                board,
                name,
                sources,
                panel_spec: None,
                panel: None,
                film: None,
                stencil: None,
            },
            scene,
            gpu,
        );
    }

    /// Installs a board whose scene and buffers were built off the interface
    /// thread by the loader.
    fn install_loaded(&mut self, opened: crate::OpenedBoard, scene: Scene, gpu: BoardGpu) {
        // The rows belong to the board that is leaving.
        self.layer_selection.clear();
        self.layer_anchor = None;
        let crate::OpenedBoard {
            mut board,
            name,
            sources,
            panel_spec,
            panel: panel_document,
            film,
            stencil,
        } = opened;
        let themed = crate::shell::apply_layout_colours(&mut board, &self.layout);
        // The summary belongs to the board that was open, not the one arriving.
        self.editors.stencil = None;
        self.ui.documents.film = film;
        // A stored panel is shown as it was built; an archive written before
        // panels were stored still rebuilds it from the specification.
        let rebuilt = match panel_document {
            Some(document) => Some(crate::documents::RestoredPanel::from_document(
                document,
                panel_spec.clone().unwrap_or_default(),
            )),
            None => panel_spec.and_then(|spec| crate::documents::restored_panel(&board, spec)),
        };
        self.frame.lit_pixels = gpu.verify(&self.render_state.device, &self.render_state.queue);
        self.frame.bounds = gpu.bounds();
        // The old fit belongs to the old board: the zoom label reads the new
        // scale against it until the fit below runs.
        self.frame.fit_scale = 0.0;
        // The load's own hitch is not a frame time for the HUD's median.
        self.frame.frame_times.clear();
        self.frame.drawn_instances = gpu.drawn_instances();
        // The scene is the shell's now: a colour change repaints it instead of
        // rebuilding the board, and a scene left over from the previous project
        // would repaint that project's geometry.
        self.scene = scene;
        // The paint callback installs the buffers: taking the renderer lock from
        // the interface thread is what deadlocked the open path before.
        self.buffers = Some(gpu.buffers());
        if let Ok(mut pending) = self.pending_gpu.lock() {
            *pending = Some(gpu);
        }

        // A parsed job is datumed where an operator expects it: the import
        // formats carry no datum, and a CAD export can sit two hundred
        // millimetres from the zero it does carry. A drawing with no outline
        // keeps a centred zero; a project keeps the origins it saved.
        let zero = board.origins.space();
        if zero.x.get() == 0
            && zero.y.get() == 0
            && let Some(corner) = board.import_datum()
            && (corner.x.get() != 0 || corner.y.get() != 0)
        {
            board
                .origins
                .set(etcharion_model::OriginKind::Space, Some(corner));
        }
        // A build of the board that was just replaced has nothing to say about
        // this one, and the loader brought its own scene and pass.
        self.frame.scene_worker.abandon();
        self.frame.nets_worker.abandon();
        self.board = shared::SharedBoard::new(board);
        self.recolour_loaded(&themed);
        self.index = PickIndex::build(&self.board);
        self.frame.objects = self.board.object_count();
        self.sources = sources;
        self.title = format!("Etcharion — {name}");
        self.history = History::new(100);
        self.files.saved_history = 0;
        self.ui.documents = crate::documents::Documents::default();
        crate::layer_lock::reset_for_open_board(&mut self.layout);
        // The stencil document is loaded as it was saved, so its edits outlive
        // a restart without ever appearing in CAM or DFM.
        self.ui.documents.stencil = stencil.map(shared::SharedBoard::new);
        // Another board's layer names must not hide tools in this one.
        self.ui.drill.hidden.clear();
        self.editors.panel_build = crate::panels::PanelBuild::default();
        self.ui.stencil_target =
            crate::documents::resolve_target(self.layout.stencil_target, false);
        self.ui.stencil_overrides.clear();
        self.selection = None;
        self.multi_selection.clear();
        self.pick_cycle = canvas::PickCycle::default();
        self.editors.selected_pin = None;
        self.editors.component_selection = None;
        self.editors.library_selection = None;
        self.nets = None;
        self.ui.netlist.clear();
        self.set_dfm(None);
        self.install_restored_panel(rebuilt);
        self.record_loaded_stencil_source_layers();
        self.filter.reset_for_board(self.board.layers.len());
        self.rebuild_layers();
        self.apply_layer_visibility();
        // The net answers name objects of the board that just went away, and a
        // fresh board starts at revision zero just like the old one did.
        self.forget_stale_nets();
        // The camera and the view snapshot belong to the board that was on
        // screen: restoring them over a new board put its geometry out of
        // sight, which reads as an empty window with the layers listed.
        self.ui.documents.source_camera = None;
        self.ui.documents.source_view = None;
        self.frame.pending_fit = Some(crate::shell_state::FitRequest::Stage);
        // The pointer that was on the old board has not touched this one: a
        // warp pending from there must not land on the loaded geometry.
        self.disarm_warp();
        // The mode was remembered from the last session, so the document it
        // owns comes forward now: Stencil edits its own copy, Panelize shows
        // the restored array, and CAM shows the source.
        self.set_mode(self.mode);
        // A newly opened or imported board starts on its first layer rather
        // than on whichever row index the previous board happened to leave
        // active.
        self.active_layer = crate::shell::initial_active_layer(self.board.layers.len());
        // An open Reports window belongs to the board that was in front; a
        // new project must replace its table, not just the canvas.
        self.refresh_open_report();
    }

    /// Parks a panel read from an archive and adopts the recipe that made it.
    fn install_restored_panel(&mut self, panel: Option<crate::documents::RestoredPanel>) {
        let Some(panel) = panel else {
            return;
        };
        self.ui.documents.panel = Some(shared::SharedBoard::new(panel.board));
        // The settings follow the archive, so Build starts from the recipe
        // that made the panel on screen rather than from the local layout.
        self.editors.panel_spec = panel.spec.clone();
        self.ui.documents.built_spec = Some(panel.spec);
        self.ui.documents.panel_camera = crate::documents::saved_camera(self.layout.panel_camera);
        // The numbers are frozen with the build, exactly as after pressing
        // Build: measuring the panel itself would array the array.
        self.editors.panel_build.summary = Some(panel.summary);
        self.editors.panel_build.metrics = panel.metrics;
        self.ui.stencil_target = crate::documents::resolve_target(self.layout.stencil_target, true);
    }

    /// Loads one path.
    pub(crate) fn open_board(&mut self, path: std::path::PathBuf) {
        self.open_paths(vec![path]);
    }

    /// Starts reading one source, a folder, or a selection of files as one board.
    ///
    /// The read and the scene build take minutes on a large board, so they run on
    /// their own thread and the window stays alive; the result is installed when
    /// it arrives. One load at a time: a second request while the first runs
    /// would race to replace the board.
    pub(crate) fn open_paths(&mut self, paths: Vec<std::path::PathBuf>) {
        if self.ui.unsaved.pending().is_some() {
            return;
        }
        if crate::unsaved::open_step(self.board_dirty()) == crate::unsaved::OpenStep::Ask {
            self.ui
                .unsaved
                .ask(crate::unsaved::PendingAction::Open(paths));
            return;
        }
        self.spawn_load(paths);
    }

    /// Reads `paths` and adds what it finds to the open board.
    pub(crate) fn open_paths_with(&mut self, paths: Vec<std::path::PathBuf>, merge: bool) {
        // The board an import joins is the source; a derived document is not
        // an import target, even when it is the one on screen.
        if merge && self.ui.documents.active != crate::documents::DocumentId::Source {
            self.set_mode(Mode::Cam);
        }
        self.spawn_load_with(paths, merge);
    }

    /// Starts the loader for `paths`, replacing nothing until it reports.
    /// The board's display name, without the window prefix.
    pub(crate) fn document_name(&self) -> String {
        etcharion_project::display_name(&self.title)
    }

    pub(crate) fn spawn_load(&mut self, paths: Vec<std::path::PathBuf>) {
        self.spawn_load_with(paths, false);
    }

    /// Starts the loader, merging the result into the open board when `merge`.
    pub(crate) fn spawn_load_with(&mut self, paths: Vec<std::path::PathBuf>, merge: bool) {
        self.spawn_load_with_password(paths, merge, None);
    }

    /// Starts the loader with a password for a shared project.
    pub(crate) fn spawn_load_with_password(
        &mut self,
        paths: Vec<std::path::PathBuf>,
        merge: bool,
        password: Option<String>,
    ) {
        let Some(first) = paths.first().cloned() else {
            return;
        };
        self.disarm_warp();
        if self.files.loader.rx.is_some() {
            self.saved = Some(self.localizer.tr("status-loading"));
            return;
        }
        let (tx, rx) = crossbeam_channel::bounded(1);
        let open = std::sync::Arc::clone(&self.open);
        // An import that adds to the open board carries it into the worker, so
        // the merge and the scene build both happen off the interface thread.
        let base = merge.then(|| crate::OpenBase {
            board: self.board.snapshot(),
            name: self.document_name(),
            panel_spec: self.ui.documents.built_spec.clone(),
            panel: self
                .board_of(crate::documents::DocumentId::Panel)
                .map(|board| etcharion_project::PanelDocument {
                    board: (*board.snapshot()).clone(),
                    summary: self.editors.panel_build.summary.unwrap_or_default(),
                    metrics: self.editors.panel_build.metrics,
                }),
            // An import rewrites the source; the stencil copy is a document of
            // its own and travels through unchanged.
            stencil: self
                .board_of(crate::documents::DocumentId::Stencil)
                .map(shared::SharedBoard::snapshot),
        });
        let device = self.render_state.device.clone();
        let queue = self.render_state.queue.clone();
        let format = self.render_state.target_format;
        let requested = paths.clone();
        let spawned = std::thread::Builder::new()
            .name("open".to_owned())
            .spawn(move || {
                let result = crate::panic_guard::guard("open", move || {
                    (open)(&paths, base, password.as_deref()).map(|opened| {
                        let scene = Scene::build(&opened.board);
                        let gpu = BoardGpu::new(&device, &queue, format, &scene);
                        (opened, scene, gpu)
                    })
                });
                let _ = tx.send(match result {
                    Ok(answer) => answer,
                    Err(error) => Err(crate::OpenError::Message(error)),
                });
            });
        if let Err(error) = spawned {
            self.saved = Some(self.privacy.redact(&format!("open: {error}")));
            return;
        }
        self.files.loader.paths = requested;
        self.files.loader.merge = merge;
        self.files.loader.label = Some(self.status_path(&first));
        self.files.loader.rx = Some(rx);
        self.files.loader.started = Some(std::time::Instant::now());
        self.files.unlock = None;
        self.saved = Some(self.localizer.tr("status-loading"));
    }

    /// Installs a finished load, or reports why it failed.
    pub(crate) fn poll_load(&mut self) {
        let Some(receiver) = self.files.loader.rx.take() else {
            return;
        };
        let result = receiver.try_recv();
        match result {
            Ok(Ok((opened, scene, gpu))) => {
                self.install_loaded(opened, scene, gpu);
                self.note_action("opened a document");
                let first = self.files.loader.paths.first().cloned();
                if let Some(first) = first {
                    let shown = self.status_path(&first);
                    if self.privacy.may_remember(&first) {
                        let limit = self.layout.recent_count;
                        crate::layout::remember(
                            &mut self.layout.recent,
                            &first.display().to_string(),
                            limit,
                        );
                    }
                    self.files.save_path = (is_project_file(&first)).then_some(first.clone());
                    self.saved = Some(format!("opened {shown}"));
                    if first.is_dir() {
                        self.attach_detected_netlist(&first);
                    }
                }
                self.files.dialog = FileDialog::None;
                self.files.loader.label = None;
                self.files.loader.started = None;
                self.files.loader.paths.clear();
            }
            Ok(Err(error)) => {
                let paths = std::mem::take(&mut self.files.loader.paths);
                let merge = self.files.loader.merge;
                self.files.loader.label = None;
                self.files.loader.started = None;
                self.files.dialog = FileDialog::None;
                match error {
                    crate::OpenError::PasswordRequired => {
                        self.files.unlock = Some(windows::UnlockPrompt::new(paths, merge, false));
                    }
                    crate::OpenError::WrongPassword => {
                        self.files.unlock = Some(windows::UnlockPrompt::new(paths, merge, true));
                    }
                    crate::OpenError::Message(message) => {
                        self.saved = Some(self.privacy.redact(&message));
                    }
                }
            }
            Err(crossbeam_channel::TryRecvError::Empty) => {
                self.files.loader.rx = Some(receiver);
            }
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                self.saved = Some(self.localizer.tr("status-load-lost"));
                self.files.loader.label = None;
                self.files.loader.started = None;
                self.files.loader.paths.clear();
            }
        }
    }

    /// The File → New path: asks before an edited board is replaced.
    ///
    /// New installs an empty board at once and there is no undo across that,
    /// so it takes the same question an open does. `Cancel` leaves the board
    /// and its history exactly where they were.
    pub(crate) fn request_new_project(&mut self) {
        if self.ui.unsaved.pending().is_some() {
            return;
        }
        if crate::unsaved::open_step(self.board_dirty()) == crate::unsaved::OpenStep::Ask {
            self.ui.unsaved.ask(crate::unsaved::PendingAction::New);
            return;
        }
        self.new_project();
    }

    /// Starts an empty project in CAM mode.
    pub(crate) fn new_project(&mut self) {
        self.install_board(
            etcharion_model::Board::new(),
            "Untitled".to_owned(),
            Vec::new(),
        );
        self.files = Files::new(None);
        self.set_mode(Mode::Cam);
        self.saved = Some(self.localizer.tr("status-new-project"));
    }

    /// The open dialog: a path field and the browser.
    ///
    /// Saving has its own card in `windows/save.rs`: it needs a name apart from
    /// the folder, a filter and an overwrite warning, which this dialog has no
    /// room for.
    pub(crate) fn file_window(&mut self, ctx: &egui::Context) {
        self.unlock_window(ctx);
        match self.files.dialog {
            FileDialog::None => return,
            FileDialog::Import => {
                self.import_window(ctx);
                return;
            }
            FileDialog::Save
            | FileDialog::SaveReport
            | FileDialog::SaveProblem
            | FileDialog::Share => {
                self.save_window(ctx);
                return;
            }
            FileDialog::Netlist => {
                self.netlist_window(ctx);
                return;
            }
            FileDialog::Template => {
                self.template_window(ctx);
                return;
            }
            FileDialog::Open => {}
        }
        let mut open = true;
        let mut chosen: Option<std::path::PathBuf> = None;
        let offset = crate::window_center_offset(&self.layout, ctx);
        window_above_chrome(self.localizer.tr("open-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, offset)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(self.localizer.tr("open-path"));
                chosen = self.dialog_field(ui);
                ui.separator();
                if chosen.is_none() {
                    let selected_before = self.files.browser.selection.clone();
                    chosen = self.files.browser.show(
                        ui,
                        self.theme,
                        crate::browser::Look {
                            localizer: &self.localizer,
                            icons: &self.icons,
                            privacy: &self.privacy,
                        },
                        false,
                        &self.layout.recent,
                        false,
                    );
                    if chosen.is_none()
                        && self.files.browser.selection != selected_before
                        && let Some(path) = self
                            .files
                            .browser
                            .selection
                            .first()
                            .filter(|path| path.is_file())
                    {
                        self.files.path = path.display().to_string();
                    }
                }
            });
        match chosen {
            Some(path) => {
                self.open_board(path);
                self.files.dialog = FileDialog::None;
            }
            None if !open => self.files.dialog = FileDialog::None,
            None => {}
        }
    }

    /// Where a report save starts: beside the project, or in the working
    /// directory for a board opened from sources.
    pub(crate) fn report_save_path(&self) -> std::path::PathBuf {
        let base = self
            .files
            .save_path
            .as_ref()
            .and_then(|path| path.parent())
            .map(std::path::Path::to_path_buf)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();
        base.join("report.csv")
    }

    /// Where a problem report save starts: beside the project, or in the
    /// working directory for a board opened from sources.
    pub(crate) fn problem_save_path(&self) -> std::path::PathBuf {
        let base = self
            .files
            .save_path
            .as_ref()
            .and_then(|path| path.parent())
            .map(std::path::Path::to_path_buf)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();
        base.join("problem-report.txt")
    }

    /// The path field with its confirm button; reports the chosen path.
    fn dialog_field(&mut self, ui: &mut egui::Ui) -> Option<std::path::PathBuf> {
        let mut path = self.files.path.clone();
        let mut chosen = None;
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut path).desired_width(ui.available_width() - 80.0),
            );
            if ui.button(self.localizer.tr("action-confirm")).clicked() && !path.trim().is_empty() {
                chosen = Some(std::path::PathBuf::from(path.trim()));
            }
        });
        self.files.path = path;
        chosen
    }
}

#[cfg(test)]
mod tests;
