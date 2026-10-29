//! Opening, saving and the file dialogs.
//!
//! The parsers and the writers live in other crates; what is here is the path a
//! click takes: a dialog, the application's loader, and the project writer. The
//! shell never learns what a Gerber file is.

use super::*;

/// The file dialog and where the project is saved.
#[derive(Debug, Default)]
pub(crate) struct Files {
    /// Which dialog is open, if any.
    dialog: FileDialog,
    /// The path typed into that dialog.
    path: String,
    /// The archive this board is saved to, once it has one.
    save_path: Option<std::path::PathBuf>,
}

impl Files {
    /// Dialog state for a board that came from `origin`, if the command line
    /// named one.
    pub(crate) fn new(origin: Option<&std::path::Path>) -> Self {
        Self {
            save_path: origin
                .filter(|path| is_archive(path))
                .map(std::path::Path::to_path_buf),
            ..Self::default()
        }
    }
}

impl Shell {
    /// File name a first save would use, derived from the title.
    pub(crate) fn default_save_name(&self) -> String {
        let stem = self
            .title
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>();
        format!("{stem}.etcharion")
    }

    /// Where `Save` writes: the file this board came from, or a new name.
    pub(crate) fn current_save_path(&self) -> std::path::PathBuf {
        self.files
            .save_path
            .clone()
            .unwrap_or_else(|| std::path::PathBuf::from(self.default_save_name()))
    }

    /// Opens a dialog, pre-filled with the most useful path.
    pub(crate) fn start_dialog(&mut self, dialog: FileDialog) {
        self.files.path = match dialog {
            FileDialog::Save => self.current_save_path().display().to_string(),
            _ => self.layout.recent.first().cloned().unwrap_or_default(),
        };
        self.files.dialog = dialog;
    }

    pub(crate) fn save_project(&mut self) {
        let path = self.current_save_path();
        self.save_to(path);
    }

    pub(crate) fn save_to(&mut self, mut path: std::path::PathBuf) {
        if path.extension().is_none() {
            path.set_extension("etcharion");
        }
        match etcharion_project::write_board(&path, &self.title, &self.sources, &self.board) {
            Ok(()) => {
                self.saved = Some(format!(
                    "{}: {}",
                    self.localizer.tr("status-saved"),
                    path.display()
                ));
                self.files.save_path = Some(path);
            }
            Err(error) => {
                self.saved = Some(format!("save failed: {error}"));
            }
        }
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
        let scene = Scene::build(&opened.board);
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

        self.board = shared::SharedBoard::new(opened.board);
        self.index = PickIndex::build(&self.board);
        self.objects = self.board.object_count();
        self.object_count = self.objects;
        self.sources = opened.sources;
        self.title = format!("Etcharion — {}", opened.name);
        self.history = History::new(100);
        self.selection = None;
        self.selected_pin = None;
        self.component_selection = None;
        self.library_selection = None;
        self.nets = None;
        self.dfm = None;
        self.rebuild_layers();
        self.needs_fit = true;
        crate::layout::remember(&mut self.layout.recent, &path.display().to_string());
        self.files.save_path = is_archive(&path).then(|| path.clone());
        self.saved = Some(format!("opened {}", path.display()));
    }

    /// The file dialog: a path field, the recent list, or both.
    pub(crate) fn file_window(&mut self, ctx: &egui::Context) {
        if self.files.dialog == FileDialog::None {
            return;
        }
        let saving = self.files.dialog == FileDialog::Save;
        let mut open = true;
        let mut chosen: Option<std::path::PathBuf> = None;
        egui::Window::new(
            self.localizer
                .tr(if saving { "save-title" } else { "open-title" }),
        )
        .open(&mut open)
        .default_width(520.0)
        .show(ctx, |ui| {
            ui.label(self.localizer.tr("open-path"));
            chosen = self.dialog_field(ui);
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
