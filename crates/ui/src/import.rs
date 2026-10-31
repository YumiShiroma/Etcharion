//! The Import dialog: pick a format, then one or more sources.
//!
//! Kept out of `files.rs`: opening a project and importing sources are two
//! gestures with different state, and the format list, the browser and the
//! selection were turning the file dialog into a second screen.

use super::*;
use crate::browser::Browser;

/// What the import dialog is looking for.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Format {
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

impl Format {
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

/// State of the import dialog.
#[derive(Debug, Default)]
pub(crate) struct ImportState {
    /// Chosen format.
    pub(crate) format: Format,
    /// Typed path, used before the selection.
    pub(crate) path: String,
    /// Browser and its multi-selection.
    pub(crate) browser: Browser,
}

impl Shell {
    /// Draws the import dialog and imports on confirmation.
    pub(crate) fn import_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut close = false;
        let mut run: Option<Vec<std::path::PathBuf>> = None;
        egui::Window::new(self.localizer.tr("import-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(780.0)
            .min_width(640.0)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    self.import_formats(ui);
                    ui.separator();
                    run = self.import_sources(ui, &mut close);
                });
            });
        if let Some(paths) = run {
            self.open_paths(paths);
            if self.files.dialog == FileDialog::None {
                close = true;
            }
        }
        if close || !open {
            self.files.dialog = FileDialog::None;
        }
    }

    /// The left column: one format per row.
    fn import_formats(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.set_width(200.0);
            ui.label(
                egui::RichText::new(self.localizer.tr("import-format"))
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
            for format in Format::ALL {
                let supported = format.supported();
                let selected = self.files.import.format == format;
                let response = ui.selectable_label(selected, self.localizer.tr(format.key()));
                if response.clicked() {
                    self.files.import.format = format;
                }
                if !supported {
                    response.on_hover_text(self.localizer.tr("import-queued"));
                }
            }
        });
    }

    /// The right column: path, browser, selection and buttons.
    fn import_sources(
        &mut self,
        ui: &mut egui::Ui,
        close: &mut bool,
    ) -> Option<Vec<std::path::PathBuf>> {
        let mut run = None;
        ui.vertical(|ui| {
            ui.set_width(520.0);
            ui.label(
                egui::RichText::new(self.localizer.tr("import-sources"))
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
            let mut path = self.files.import.path.clone();
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut path)
                        .desired_width(ui.available_width() - 110.0),
                );
                if ui.button(self.localizer.tr("import-use-path")).clicked()
                    && !path.trim().is_empty()
                {
                    run = Some(vec![std::path::PathBuf::from(path.trim())]);
                }
            });
            self.files.import.path = path;
            ui.label(
                egui::RichText::new(self.localizer.tr("import-hint"))
                    .size(9.5)
                    .color(self.theme.text_tertiary()),
            );
            ui.horizontal(|ui| {
                if ui.button(self.localizer.tr("import-use-folder")).clicked()
                    && let Some(dir) = self.files.import.browser.dir.clone()
                {
                    self.files.import.browser.selection = vec![dir];
                }
                let count = self.files.import.browser.selection.len();
                if count > 0 {
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {count}",
                            self.localizer.tr("import-selected")
                        ))
                        .size(9.5)
                        .color(self.theme.text_secondary()),
                    );
                }
            });
            let _ = self
                .files
                .import
                .browser
                .show(ui, self.theme, &self.localizer, true);
            if !self.files.import.format.supported() {
                ui.label(
                    egui::RichText::new(self.localizer.tr("import-queued"))
                        .size(9.5)
                        .color(self.theme.warn()),
                );
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(self.localizer.tr("cancel")).clicked() {
                    *close = true;
                }
                let typed = !self.files.import.path.trim().is_empty();
                let selected = !self.files.import.browser.selection.is_empty();
                let enabled = self.files.import.format.supported() && (typed || selected);
                if ui
                    .add_enabled(enabled, egui::Button::new(self.localizer.tr("import-run")))
                    .clicked()
                {
                    run = Some(self.import_paths());
                }
            });
        });
        run
    }

    /// The paths an Import click resolves to: the typed path, else the selection.
    fn import_paths(&self) -> Vec<std::path::PathBuf> {
        if !self.files.import.path.trim().is_empty() {
            return vec![std::path::PathBuf::from(self.files.import.path.trim())];
        }
        self.files.import.browser.selection.clone()
    }
}
