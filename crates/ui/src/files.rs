//! Opening, saving and the file dialogs.
//!
//! The parsers and the writers live in other crates; what is here is the path a
//! click takes: a dialog, the application's loader, and the project writer. The
//! shell never learns what a Gerber file is.

use super::*;

/// The only extension a project is written to.
const PROJECT_EXTENSION: &str = "etchio";

/// True when a path names a project file rather than a source.
///
/// A Gerber directory, an ODB++ archive and an IPC-2581 file are inputs: they
/// are read and never written back, so they cannot become the save target.
fn is_project_file(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(PROJECT_EXTENSION))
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

/// What the import dialog is looking for.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum ImportFormat {
    /// Let the loader detect the format.
    #[default]
    Automatic,
    /// Gerber X2.
    Gerber,
    /// ODB++.
    Odb,
    /// IPC-2581.
    Ipc,
    /// PADS ASCII.
    Pads,
    /// Excellon drill.
    NcDrill,
    /// Excellon mill.
    NcMill,
    /// DXF.
    Dxf,
}

impl ImportFormat {
    /// Every choice, in the dialog's order.
    const ALL: [Self; 8] = [
        Self::Automatic,
        Self::Gerber,
        Self::Odb,
        Self::Ipc,
        Self::Pads,
        Self::NcDrill,
        Self::NcMill,
        Self::Dxf,
    ];

    /// Translation key for the label.
    fn key(self) -> &'static str {
        match self {
            Self::Automatic => "import-auto",
            Self::Gerber => "import-gerber",
            Self::Odb => "import-odb",
            Self::Ipc => "import-ipc",
            Self::Pads => "import-pads",
            Self::NcDrill => "import-ncdrill",
            Self::NcMill => "import-ncmill",
            Self::Dxf => "import-dxf",
        }
    }

    /// Whether the loader can read this format today.
    fn supported(self) -> bool {
        matches!(
            self,
            Self::Automatic | Self::Gerber | Self::Odb | Self::Ipc | Self::NcDrill
        )
    }
}

/// The file dialog and where the project is saved.
#[derive(Debug, Default)]
pub(crate) struct Files {
    /// Which dialog is open, if any.
    dialog: FileDialog,
    /// The path typed into that dialog.
    path: String,
    /// The project file this board was opened from, once it has one.
    save_path: Option<std::path::PathBuf>,
    /// Directory shown in the open and import dialogs.
    browse: Option<std::path::PathBuf>,
    /// What the import dialog is looking for.
    import_format: ImportFormat,
}

impl Files {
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
    let stem = name.strip_suffix(".etchio").unwrap_or(name);
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    home.join("Documents")
        .join("Etcharion")
        .join("Projects")
        .join(stem)
        .join(format!("{stem}.etchio"))
}

impl Shell {
    /// File name a first save would use, derived from the title.
    pub(crate) fn default_save_name(&self) -> String {
        save_name(&self.title)
    }

    /// Where `Save` writes: the project this board came from, if it came from
    /// one, and otherwise the name a first save would propose.
    pub(crate) fn current_save_path(&self) -> std::path::PathBuf {
        self.files
            .save_path
            .clone()
            .unwrap_or_else(|| default_project_path(&self.default_save_name()))
    }

    /// Opens a dialog, pre-filled with the most useful path.
    pub(crate) fn start_dialog(&mut self, dialog: FileDialog) {
        self.files.path = match dialog {
            FileDialog::Save => self.current_save_path().display().to_string(),
            FileDialog::Import => String::new(),
            FileDialog::Open | FileDialog::None => {
                self.layout.recent.first().cloned().unwrap_or_default()
            }
        };
        if matches!(dialog, FileDialog::Open | FileDialog::Import) {
            let path = std::path::PathBuf::from(&self.files.path);
            self.files.browse = Some(path.clone())
                .filter(|path| path.is_dir())
                .or_else(|| path.parent().map(std::path::Path::to_path_buf))
                .filter(|path| path.is_dir())
                .or_else(|| {
                    std::env::var_os("HOME")
                        .or_else(|| std::env::var_os("USERPROFILE"))
                        .map(std::path::PathBuf::from)
                });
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
        match etcharion_project::write_board(&path, &self.title, &self.sources, &self.board) {
            Ok(()) => {
                self.saved = Some(format!(
                    "{}: {}",
                    self.localizer.tr("status-saved"),
                    path.display()
                ));
                crate::layout::remember(&mut self.layout.recent, &path.display().to_string());
                self.files.save_path = Some(path);
            }
            Err(error) => {
                self.saved = Some(format!("save failed: {error}"));
            }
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
        self.lit_pixels = gpu.verify(&self.render_state.device, &self.render_state.queue);
        self.bounds = gpu.bounds();
        self.drawn_instances = gpu.drawn_instances();
        self.render_state
            .renderer
            .write()
            .callback_resources
            .insert(gpu);

        self.board = shared::SharedBoard::new(board);
        self.index = PickIndex::build(&self.board);
        self.objects = self.board.object_count();
        self.object_count = self.objects;
        self.sources = sources;
        self.title = format!("Etcharion — {name}");
        self.history = History::new(100);
        self.selection = None;
        self.multi_selection.clear();
        self.pick_cycle = canvas::PickCycle::default();
        self.selected_pin = None;
        self.component_selection = None;
        self.library_selection = None;
        self.nets = None;
        self.dfm = None;
        self.rebuild_layers();
        self.needs_fit = true;
    }

    /// Loads another board through the application loader.
    pub(crate) fn open_board(&mut self, path: std::path::PathBuf) {
        let opened = match (self.open)(&path) {
            Ok(opened) => opened,
            Err(message) => {
                self.saved = Some(message);
                return;
            }
        };
        self.install_board(opened.board, opened.name, opened.sources);
        crate::layout::remember(&mut self.layout.recent, &path.display().to_string());
        self.files.save_path = is_project_file(&path).then(|| path.clone());
        self.saved = Some(format!("opened {}", path.display()));
    }

    /// Starts an empty project in CAM mode.
    pub(crate) fn new_project(&mut self) {
        self.install_board(
            etcharion_model::Board::new(),
            "Untitled".to_owned(),
            Vec::new(),
        );
        self.files = Files::new(None);
        self.mode = Mode::Cam;
        self.saved = Some(self.localizer.tr("status-new-project"));
    }

    /// The file dialog: a path field, the recent list, or both.
    pub(crate) fn file_window(&mut self, ctx: &egui::Context) {
        if self.files.dialog == FileDialog::None {
            return;
        }
        if self.files.dialog == FileDialog::Import {
            self.import_window(ctx);
            return;
        }
        let saving = self.files.dialog == FileDialog::Save;
        let mut open = true;
        let mut chosen: Option<std::path::PathBuf> = None;
        let title = if saving { "save-title" } else { "open-title" };
        egui::Window::new(self.localizer.tr(title))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(self.localizer.tr("open-path"));
                chosen = self.dialog_field(ui);
                if !saving {
                    ui.separator();
                    if chosen.is_none() {
                        chosen = self.browse_list(ui);
                    }
                }
                if !saving {
                    ui.separator();
                    if chosen.is_none() {
                        chosen = self.dialog_recent(ui);
                    }
                }
            });
        match chosen {
            Some(path) if saving => {
                self.save_to(path);
                self.files.dialog = FileDialog::None;
            }
            Some(path) => {
                self.open_board(path);
                self.files.dialog = FileDialog::None;
            }
            None if !open => self.files.dialog = FileDialog::None,
            None => {}
        }
    }

    /// The path field with its confirm button; reports the chosen path.
    /// The import dialog: a type on the left, a file browser on the right.
    fn import_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut chosen: Option<std::path::PathBuf> = None;
        let mut close = false;
        egui::Window::new(self.localizer.tr("import-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(780.0)
            .min_width(640.0)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(200.0);
                        ui.label(
                            egui::RichText::new(self.localizer.tr("import-format"))
                                .size(10.0)
                                .color(self.theme.text_tertiary()),
                        );
                        for format in ImportFormat::ALL {
                            let supported = format.supported();
                            let selected = self.files.import_format == format;
                            let response =
                                ui.selectable_label(selected, self.localizer.tr(format.key()));
                            if response.clicked() {
                                self.files.import_format = format;
                            }
                            if !supported {
                                response.on_hover_text(self.localizer.tr("import-queued"));
                            }
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(self.localizer.tr("import-sources"))
                                .size(10.0)
                                .color(self.theme.text_tertiary()),
                        );
                        chosen = self.dialog_field(ui);
                        ui.label(
                            egui::RichText::new(self.localizer.tr("import-hint"))
                                .size(9.5)
                                .color(self.theme.text_tertiary()),
                        );
                        if chosen.is_none() {
                            chosen = self.browse_list(ui);
                        }
                        if !self.files.import_format.supported() {
                            ui.label(
                                egui::RichText::new(self.localizer.tr("import-queued"))
                                    .size(9.5)
                                    .color(self.theme.warn()),
                            );
                        }
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button(self.localizer.tr("cancel")).clicked() {
                                close = true;
                            }
                            let enabled = self.files.import_format.supported();
                            if ui
                                .add_enabled(
                                    enabled,
                                    egui::Button::new(self.localizer.tr("import-run")),
                                )
                                .clicked()
                            {
                                let path = std::path::PathBuf::from(self.files.path.trim());
                                if !self.files.path.trim().is_empty() {
                                    chosen = Some(path);
                                }
                            }
                        });
                    });
                });
            });
        if let Some(path) = chosen {
            self.open_board(path);
            close = true;
        }
        if close || !open {
            self.files.dialog = FileDialog::None;
        }
    }

    /// A small directory browser: folders first, then files.
    ///
    /// There is no native picker dependency in the build, and a bare path field
    /// is not an import dialog. Clicking a folder enters it; clicking a file
    /// chooses it, so one click is the whole gesture.
    fn browse_list(&mut self, ui: &mut egui::Ui) -> Option<std::path::PathBuf> {
        let dir = self.files.browse.clone()?;
        ui.horizontal(|ui| {
            if ui.small_button("..").clicked()
                && let Some(parent) = dir.parent()
            {
                self.files.browse = Some(parent.to_path_buf());
            }
            ui.label(
                egui::RichText::new(dir.display().to_string())
                    .size(9.5)
                    .color(self.theme.text_tertiary()),
            );
        });

        let mut dirs = Vec::new();
        let mut files = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten().take(2_000) {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    dirs.push((name, entry.path()));
                } else {
                    files.push((name, entry.path()));
                }
            }
        }
        dirs.sort_by(|a, b| a.0.cmp(&b.0));
        files.sort_by(|a, b| a.0.cmp(&b.0));

        let mut chosen = None;
        egui::ScrollArea::vertical()
            .max_height(220.0)
            .show(ui, |ui| {
                for (name, path) in dirs {
                    if ui.selectable_label(false, format!("{name}/")).clicked() {
                        self.files.browse = Some(path);
                    }
                }
                for (name, path) in files {
                    if ui.selectable_label(false, name).clicked() {
                        chosen = Some(path);
                    }
                }
            });
        chosen
    }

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

    /// The recent list; reports the entry that was clicked.
    fn dialog_recent(&mut self, ui: &mut egui::Ui) -> Option<std::path::PathBuf> {
        ui.label(self.localizer.tr("open-recent"));
        if self.layout.recent.is_empty() {
            ui.weak(self.localizer.tr("open-empty"));
            return None;
        }
        let recent = self.layout.recent.clone();
        let mut chosen = None;
        for entry in &recent {
            if ui.selectable_label(false, entry).clicked() {
                chosen = Some(std::path::PathBuf::from(entry.clone()));
            }
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_save_name_comes_from_the_board_part_of_the_title() {
        assert_eq!(save_name("Etcharion — openair-max"), "openair-max.etchio");
        assert_eq!(save_name("Etcharion — Board 1/2"), "Board-1-2.etchio");
        assert_eq!(save_name("Etcharion — "), "board.etchio");
        assert_eq!(save_name(""), "board.etchio");
    }
}
