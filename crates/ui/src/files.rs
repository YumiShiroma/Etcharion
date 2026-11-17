//! Opening, saving and the file dialogs.
//!
//! The parsers and the writers live in other crates; what is here is the path a
//! click takes: a dialog, the application's loader, and the project writer. The
//! shell never learns what a Gerber file is.

use super::*;

/// The only extension a project is written to.
pub(crate) const PROJECT_EXTENSION: &str = "etchio";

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
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// The folder a path lives in, written the way the interface shows it.
pub(crate) fn folder_of(path: &std::path::Path) -> String {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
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
            if character.is_ascii_alphanumeric() {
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

/// The file dialog and where the project is saved.
#[derive(Debug, Default)]
pub(crate) struct Files {
    /// Which dialog is open, if any.
    pub(crate) dialog: FileDialog,
    /// The path typed into that dialog.
    path: String,
    /// The project file this board was opened from, once it has one.
    save_path: Option<std::path::PathBuf>,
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

    /// The file the save card will write.
    pub(crate) fn target(&self, report: bool) -> std::path::PathBuf {
        let extension = if report { "csv" } else { PROJECT_EXTENSION };
        let dir = self.save_dir.clone().unwrap_or_default();
        save_target(&dir, &self.save_name, extension)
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
            std::env::var_os("HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_default()
                .join("Documents")
                .join("Etcharion")
                .join("Projects")
        });
    base.join(stem).join(format!("{stem}.etchio"))
}

/// A file being written on its own thread.
#[derive(Debug, Default)]
pub(crate) struct Writer {
    /// Where the worker reports, while a write runs.
    pub(crate) rx: Option<crossbeam_channel::Receiver<Result<WriteDone, String>>>,
    /// How far the write has come, when it can say.
    pub(crate) progress: Option<std::sync::Arc<crate::jobs::Progress>>,
    /// What the task card names.
    pub(crate) label: Option<String>,
    /// When the write started, for the elapsed line.
    pub(crate) started: Option<std::time::Instant>,
}

/// What a finished write wants the shell to do besides saying so.
#[derive(Debug, Default)]
pub(crate) struct WriteDone {
    /// The status line.
    pub(crate) note: String,
    /// A path to remember as recently used.
    pub(crate) recent: Option<std::path::PathBuf>,
    /// The project file this board now has.
    pub(crate) save_path: Option<std::path::PathBuf>,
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
}

impl Shell {
    /// File name a first save would use, derived from the title.
    pub(crate) fn default_save_name(&self) -> String {
        save_name(&self.title)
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
            FileDialog::Save | FileDialog::SaveReport | FileDialog::None => String::new(),
            FileDialog::Import => String::new(),
            FileDialog::Open => self.layout.recent.first().cloned().unwrap_or_default(),
        };
        match dialog {
            FileDialog::Save => {
                let path = self.current_save_path();
                self.files.set_save_origin(&path);
            }
            FileDialog::SaveReport => {
                let path = self.report_save_path();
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

    pub(crate) fn save_to(&mut self, path: std::path::PathBuf) {
        let path = project_path(&path);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // The archive on a large board is hundreds of megabytes of geometry; a
        // window that freezes while it is written reads as a crash.
        // The archive is the source document; the panel is derived and travels
        // as its specification, so saving while the panel is in front must not
        // store the array as the board.
        let source = if self.ui.documents.active == crate::documents::DocumentId::Panel {
            self.ui
                .documents
                .source
                .as_ref()
                .map(shared::SharedBoard::snapshot)
        } else {
            Some(self.board.snapshot())
        };
        let Some(source) = source else {
            return;
        };
        let title = self.title.clone();
        let sources = self.sources.clone();
        let panel = self.ui.documents.built_spec.clone();
        let film = self.ui.documents.film.clone();
        let note = self.localizer.tr("status-saved");
        let _ = self.write_board_in_background(source, move |board| {
            etcharion_project::write_board_with(
                &path,
                &title,
                &sources,
                &board,
                etcharion_project::Extras {
                    panel: panel.as_ref(),
                    film: film.as_ref(),
                },
            )
            .map_err(|error| format!("save failed: {error}"))?;
            Ok(WriteDone {
                note: format!("{note}: {}", path.display()),
                recent: Some(path.clone()),
                save_path: Some(path),
            })
        });
    }

    /// Writes a file on its own thread; false when another job holds the slot.
    pub(crate) fn write_in_background(
        &mut self,
        work: impl FnOnce(std::sync::Arc<etcharion_model::Board>) -> Result<WriteDone, String>
        + Send
        + 'static,
    ) -> bool {
        let board = self.board.snapshot();
        self.write_board_in_background(board, work)
    }

    /// The same job with a chosen board snapshot.
    fn write_board_in_background(
        &mut self,
        board: std::sync::Arc<etcharion_model::Board>,
        work: impl FnOnce(std::sync::Arc<etcharion_model::Board>) -> Result<WriteDone, String>
        + Send
        + 'static,
    ) -> bool {
        self.write_with_progress(
            board,
            std::sync::Arc::new(crate::jobs::Progress::new(0)),
            String::new(),
            move |board, _| work(board),
        )
    }

    /// Writes a board and reports how far it has come.
    pub(crate) fn write_with_progress(
        &mut self,
        board: std::sync::Arc<etcharion_model::Board>,
        progress: std::sync::Arc<crate::jobs::Progress>,
        label: String,
        work: impl FnOnce(
            std::sync::Arc<etcharion_model::Board>,
            std::sync::Arc<crate::jobs::Progress>,
        ) -> Result<WriteDone, String>
        + Send
        + 'static,
    ) -> bool {
        if self.files.writer.rx.is_some() || self.files.loader.rx.is_some() {
            self.saved = Some(self.localizer.tr("status-busy").to_owned());
            return false;
        }
        self.files.writer.progress = Some(std::sync::Arc::clone(&progress));
        self.files.writer.label = Some(label);
        self.files.writer.started = Some(std::time::Instant::now());
        let (tx, rx) = crossbeam_channel::bounded(1);
        let worker = std::sync::Arc::clone(&progress);
        let spawned = std::thread::Builder::new()
            .name("write".to_owned())
            .spawn(move || {
                let _ = tx.send(work(board, worker));
            });
        match spawned {
            Ok(_) => {
                self.files.writer.rx = Some(rx);
                self.saved = Some(self.localizer.tr("status-writing").to_owned());
                true
            }
            Err(error) => {
                self.files.writer.progress = None;
                self.files.writer.label = None;
                self.files.writer.started = None;
                self.saved = Some(format!("write: {error}"));
                false
            }
        }
    }

    /// Installs a finished write, or reports why it failed.
    pub(crate) fn poll_write(&mut self) {
        let Some(receiver) = self.files.writer.rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(done)) => {
                self.files.writer.progress = None;
                self.files.writer.label = None;
                self.files.writer.started = None;
                self.saved = Some(done.note);
                if let Some(path) = done.recent {
                    let limit = self.layout.recent_count;
                    crate::layout::remember(
                        &mut self.layout.recent,
                        &path.display().to_string(),
                        limit,
                    );
                }
                if let Some(path) = done.save_path {
                    self.files.save_path = Some(path);
                }
            }
            Ok(Err(message)) => {
                self.saved = Some(if message == "cancelled" {
                    self.localizer.tr("status-cancelled").to_owned()
                } else {
                    message
                });
                self.files.writer.progress = None;
                self.files.writer.label = None;
                self.files.writer.started = None;
            }
            Err(crossbeam_channel::TryRecvError::Empty) => {
                self.files.writer.rx = Some(receiver);
            }
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                self.saved = Some(self.localizer.tr("status-write-lost").to_owned());
            }
        }
    }

    /// Reads the answers of file tasks and puts them where the window shows.
    pub(crate) fn poll_io(&mut self, ctx: &egui::Context) {
        match self.files.io.poll() {
            Some(IoResult::ReportSaved { path, result }) => {
                self.saved = Some(match result {
                    Ok(()) => format!(
                        "{} · {}",
                        self.localizer.tr("status-report-saved"),
                        path.display()
                    ),
                    Err(error) => format!("{}: {error}", path.display()),
                });
            }
            Some(IoResult::ReportPrinted { rows, result }) => {
                self.saved = Some(match result {
                    Ok(()) => format!("{}: {rows}", self.localizer.tr("status-printed")),
                    Err(error) => error,
                });
            }
            Some(IoResult::Apertures { path, result }) => self.apply_imported(&path, result),
            Some(IoResult::Lost) => {
                self.saved = Some(self.localizer.tr("status-io-lost").to_owned());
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
                film: None,
            },
            scene,
            gpu,
        );
    }

    /// Installs a board whose scene and buffers were built off the interface
    /// thread by the loader.
    fn install_loaded(&mut self, opened: crate::OpenedBoard, scene: Scene, gpu: BoardGpu) {
        let crate::OpenedBoard {
            board,
            name,
            sources,
            panel_spec,
            film,
        } = opened;
        self.ui.documents.film = film;
        let rebuilt = panel_spec.and_then(|spec| crate::documents::restored_panel(&board, spec));
        self.lit_pixels = gpu.verify(&self.render_state.device, &self.render_state.queue);
        self.bounds = gpu.bounds();
        self.drawn_instances = gpu.drawn_instances();
        // The scene is the shell's now: a colour change repaints it instead of
        // rebuilding the board, and a scene left over from the previous project
        // would repaint that project's geometry.
        self.scene = scene;
        // The paint callback installs the buffers: taking the renderer lock from
        // the interface thread is what deadlocked the open path before.
        if let Ok(mut pending) = self.pending_gpu.lock() {
            *pending = Some(gpu);
        }

        self.board = shared::SharedBoard::new(board);
        self.index = PickIndex::build(&self.board);
        self.objects = self.board.object_count();
        self.object_count = self.objects;
        self.sources = sources;
        self.title = format!("Etcharion — {name}");
        self.history = History::new(100);
        self.ui.documents = crate::documents::Documents::default();
        // Another board's layer names must not hide tools in this one.
        self.ui.drill.hidden.clear();
        self.panel_build = crate::panels::PanelBuild::default();
        self.ui.stencil_target =
            crate::documents::resolve_target(self.layout.stencil_target, false);
        self.ui.stencil_overrides.clear();
        self.selection = None;
        self.multi_selection.clear();
        self.pick_cycle = canvas::PickCycle::default();
        self.selected_pin = None;
        self.component_selection = None;
        self.library_selection = None;
        self.nets = None;
        self.set_dfm(None);
        if let Some(panel) = rebuilt {
            self.ui.documents.panel = Some(shared::SharedBoard::new(panel.board));
            // The settings follow the archive, so Build starts from the recipe
            // that made the panel on screen rather than from the local layout.
            self.panel_spec = panel.spec.clone();
            self.ui.documents.built_spec = Some(panel.spec);
            self.ui.documents.panel_camera =
                crate::documents::saved_camera(self.layout.panel_camera);
            // The numbers are frozen with the build, exactly as after pressing
            // Build: measuring the panel itself would array the array.
            self.panel_build.summary = Some(panel.summary);
            self.panel_build.metrics = panel.metrics;
            self.ui.stencil_target =
                crate::documents::resolve_target(self.layout.stencil_target, true);
        }
        self.rebuild_layers();
        // The camera and the view snapshot belong to the board that was on
        // screen: restoring them over a new board put its geometry out of
        // sight, which reads as an empty window with the layers listed.
        self.ui.documents.source_camera = None;
        self.ui.documents.source_view = None;
        self.needs_fit = true;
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
        self.spawn_load(paths);
    }

    /// Reads `paths` and adds what it finds to the open board.
    pub(crate) fn open_paths_with(&mut self, paths: Vec<std::path::PathBuf>, merge: bool) {
        self.spawn_load_with(paths, merge);
    }

    /// Starts the loader for `paths`, replacing nothing until it reports.
    /// The board's display name, without the window prefix.
    pub(crate) fn document_name(&self) -> String {
        self.title
            .split_once('—')
            .map_or_else(|| self.title.clone(), |(_, name)| name.trim().to_owned())
    }

    pub(crate) fn spawn_load(&mut self, paths: Vec<std::path::PathBuf>) {
        self.spawn_load_with(paths, false);
    }

    /// Starts the loader, merging the result into the open board when `merge`.
    pub(crate) fn spawn_load_with(&mut self, paths: Vec<std::path::PathBuf>, merge: bool) {
        let Some(first) = paths.first().cloned() else {
            return;
        };
        if self.files.loader.rx.is_some() {
            self.saved = Some(self.localizer.tr("status-loading").to_owned());
            return;
        }
        let (tx, rx) = crossbeam_channel::bounded(1);
        let open = std::sync::Arc::clone(&self.open);
        // An import that adds to the open board carries it into the worker, so
        // the merge and the scene build both happen off the interface thread.
        let base = merge.then(|| (self.board.snapshot(), self.document_name()));
        let device = self.render_state.device.clone();
        let queue = self.render_state.queue.clone();
        let format = self.render_state.target_format;
        let spawned = std::thread::Builder::new()
            .name("open".to_owned())
            .spawn(move || {
                let result = (open)(&paths, base).map(|opened| {
                    let scene = Scene::build(&opened.board);
                    let gpu = BoardGpu::new(&device, &queue, format, &scene);
                    (opened, scene, gpu)
                });
                let _ = tx.send(result);
            });
        if let Err(error) = spawned {
            self.saved = Some(format!("open: {error}"));
            return;
        }
        self.files.loader.paths = vec![first];
        self.files.loader.label = self
            .files
            .loader
            .paths
            .first()
            .map(|path| path.display().to_string());
        self.files.loader.rx = Some(rx);
        self.files.loader.started = Some(std::time::Instant::now());
        self.saved = Some(self.localizer.tr("status-loading").to_owned());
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
                let first = self.files.loader.paths.first().cloned();
                if let Some(first) = first {
                    let limit = self.layout.recent_count;
                    crate::layout::remember(
                        &mut self.layout.recent,
                        &first.display().to_string(),
                        limit,
                    );
                    self.files.save_path = (is_project_file(&first)).then_some(first.clone());
                    self.saved = Some(format!("opened {}", first.display()));
                }
                self.files.dialog = FileDialog::None;
                self.files.loader.label = None;
                self.files.loader.started = None;
                self.files.loader.paths.clear();
            }
            Ok(Err(message)) => {
                self.saved = Some(message);
                self.files.loader.label = None;
                self.files.loader.started = None;
                self.files.loader.paths.clear();
                self.files.dialog = FileDialog::None;
            }
            Err(crossbeam_channel::TryRecvError::Empty) => {
                self.files.loader.rx = Some(receiver);
            }
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                self.saved = Some(self.localizer.tr("status-load-lost").to_owned());
                self.files.loader.label = None;
                self.files.loader.started = None;
                self.files.loader.paths.clear();
            }
        }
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
        match self.files.dialog {
            FileDialog::None => return,
            FileDialog::Import => {
                self.import_window(ctx);
                return;
            }
            FileDialog::Save | FileDialog::SaveReport => {
                self.save_window(ctx);
                return;
            }
            FileDialog::Open => {}
        }
        let mut open = true;
        let mut chosen: Option<std::path::PathBuf> = None;
        egui::Window::new(self.localizer.tr("open-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(self.localizer.tr("open-path"));
                chosen = self.dialog_field(ui);
                ui.separator();
                if chosen.is_none() {
                    chosen = self.files.browser.show(
                        ui,
                        self.theme,
                        &self.localizer,
                        false,
                        &self.layout.recent,
                        false,
                    );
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
mod tests {
    use super::*;

    #[test]
    fn the_recent_menu_lists_projects_only() {
        let recent = vec![
            "/work/board.gbl".to_owned(),
            "/work/panel.etchio".to_owned(),
            "/work/odb".to_owned(),
            "/work/PLATE.ETCHIO".to_owned(),
        ];
        let paths = project_paths(&recent, 5);
        assert_eq!(paths.len(), 2, "{paths:?}");
        assert_eq!(paths[0], std::path::PathBuf::from("/work/panel.etchio"));
        assert_eq!(project_paths(&recent, 1).len(), 1);
        assert!(project_paths(&[], 5).is_empty());
    }

    #[test]
    fn a_folder_under_home_is_written_with_a_tilde() {
        use std::path::Path;
        let home = Path::new("/home/ann");
        assert_eq!(
            short_folder(Path::new("/home/ann/work/cam"), Some(home)),
            "~/work/cam"
        );
        assert_eq!(short_folder(Path::new("/home/ann"), Some(home)), "~");
        assert_eq!(short_folder(Path::new("/srv/cam"), Some(home)), "/srv/cam");
        assert_eq!(short_folder(Path::new("/home/ann"), None), "/home/ann");
    }

    #[test]
    fn only_a_project_file_is_a_save_target() {
        use std::path::Path;
        assert!(
            Files::new(Some(Path::new("board.etchio")))
                .save_path
                .is_some()
        );
        assert!(
            Files::new(Some(Path::new("board.ETCHIO")))
                .save_path
                .is_some()
        );
        for source in [
            "gerbers",
            "gerbers/board.gbl",
            "board.zip",
            "odb.tgz",
            "board.xml",
        ] {
            assert!(
                Files::new(Some(Path::new(source))).save_path.is_none(),
                "{source} is an input, not a project"
            );
        }
        assert!(Files::new(None).save_path.is_none());
    }

    #[test]
    fn a_project_folder_replaces_the_built_in_root() {
        let path =
            default_project_path_in(Some(std::path::Path::new("/tmp/projects")), "board.etchio");
        assert_eq!(
            path,
            std::path::Path::new("/tmp/projects/board/board.etchio")
        );
    }

    #[test]
    fn a_first_save_goes_to_the_projects_folder() {
        let path = default_project_path("openair-max.etchio");
        assert!(
            path.ends_with("Documents/Etcharion/Projects/openair-max/openair-max.etchio"),
            "{}",
            path.display()
        );
    }

    #[test]
    fn saving_always_writes_a_project_file() {
        use std::path::{Path, PathBuf};
        assert_eq!(project_path(Path::new("out")), PathBuf::from("out.etchio"));
        assert_eq!(
            project_path(Path::new("out.zip")),
            PathBuf::from("out.etchio")
        );
        assert_eq!(
            project_path(Path::new("out.etchio")),
            PathBuf::from("out.etchio")
        );
        assert_eq!(
            project_path(Path::new("/tmp/a.b/out")),
            PathBuf::from("/tmp/a.b/out.etchio")
        );
    }

    #[test]
    fn a_save_target_has_one_extension_and_no_slashes() {
        use std::path::{Path, PathBuf};
        let dir = Path::new("/tmp/projects");
        assert_eq!(
            save_target(dir, "board", "etchio"),
            PathBuf::from("/tmp/projects/board.etchio")
        );
        assert_eq!(
            save_target(dir, "board.etchio", "etchio"),
            PathBuf::from("/tmp/projects/board.etchio")
        );
        assert_eq!(
            save_target(dir, "BOARD.ETCHIO", "etchio"),
            PathBuf::from("/tmp/projects/BOARD.etchio")
        );
        assert_eq!(
            save_target(dir, "a/b", "etchio"),
            PathBuf::from("/tmp/projects/a-b.etchio")
        );
        assert_eq!(
            save_target(dir, "   ", "etchio"),
            PathBuf::from("/tmp/projects/board.etchio")
        );
        assert_eq!(
            save_target(dir, "report", "csv"),
            PathBuf::from("/tmp/projects/report.csv")
        );
    }

    #[test]
    fn a_save_name_comes_from_the_board_part_of_the_title() {
        assert_eq!(save_name("Etcharion — openair-max"), "openair-max.etchio");
        assert_eq!(save_name("Etcharion — Board 1/2"), "Board-1-2.etchio");
        assert_eq!(save_name("Etcharion — "), "board.etchio");
        assert_eq!(save_name(""), "board.etchio");
    }
}
