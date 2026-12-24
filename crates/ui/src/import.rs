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
    /// Excellon drill.
    NcDrill,
    /// Excellon mill.
    NcMill,
    /// DXF.
    Dxf,
}

impl Format {
    /// Every choice, in the dialog's order.
    const ALL: [Self; 7] = [
        Self::Automatic,
        Self::Gerber,
        Self::Odb,
        Self::Ipc,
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
            Self::NcDrill => "import-ncdrill",
            Self::NcMill => "import-ncmill",
            Self::Dxf => "import-dxf",
        }
    }

    /// Whether the loader can read this format today.
    fn supported(self) -> bool {
        matches!(
            self,
            Self::Automatic
                | Self::Gerber
                | Self::Odb
                | Self::Ipc
                | Self::NcDrill
                | Self::NcMill
                | Self::Dxf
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
    /// Whether the chosen files join the open board instead of replacing it.
    pub(crate) add_to_board: bool,
}

impl Shell {
    /// Imports `paths`, asking first when the import replaces the board.
    ///
    /// Adding to the open board keeps it, so it needs no question; an import
    /// that replaces takes the board away, so it asks like an open does.
    fn import_chosen_paths(&mut self, paths: Vec<std::path::PathBuf>, merge: bool) {
        if !merge && self.ui.unsaved.pending().is_some() {
            return;
        }
        if !merge && crate::unsaved::open_step(self.board_dirty()) == crate::unsaved::OpenStep::Ask
        {
            self.ui
                .unsaved
                .ask(crate::unsaved::PendingAction::Import(paths));
            return;
        }
        self.open_paths_with(paths, merge);
    }

    /// Draws the import dialog and imports on confirmation.
    pub(crate) fn import_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut close = false;
        let mut run: Option<Vec<std::path::PathBuf>> = None;
        window_above_chrome(self.localizer.tr("import-title"))
            .open(&mut open)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
            .default_size([760.0, 470.0])
            .min_size([620.0, 380.0])
            .max_height(520.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    self.import_formats(ui);
                    ui.separator();
                    run = self.import_sources(ui, &mut close);
                });
            });
        if let Some(paths) = run {
            // Adding keeps the open board and appends the chosen layers to it,
            // so two exports of one design can be compared in place. A
            // replacement replaces the board, so it asks first like an open.
            let merge = self.files.import.add_to_board;
            self.import_chosen_paths(paths, merge);
            if self.files.dialog == FileDialog::None {
                close = true;
            }
        }
        if close || !open {
            if self.privacy.records() {
                self.layout.import_folders = self
                    .files
                    .import
                    .browser
                    .history
                    .iter()
                    .filter(|dir| !self.privacy.covers(dir))
                    .map(|dir| dir.display().to_string())
                    .collect();
            }
            self.files.dialog = FileDialog::None;
        }
    }

    /// The left column: one format per row.
    fn import_formats(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.set_width(190.0);
            ui.label(
                egui::RichText::new(self.localizer.tr("import-format").to_uppercase())
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            ui.add_space(4.0);
            egui::Frame::NONE
                .fill(self.theme.field())
                .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(178.0);
                    for format in Format::ALL {
                        let supported = format.supported();
                        let selected = self.files.import.format == format;
                        let text = egui::RichText::new(self.localizer.tr(format.key()))
                            .size(11.5)
                            .color(if supported {
                                self.theme.text()
                            } else {
                                self.theme.text_tertiary()
                            });
                        // The chosen format keeps a frame, not only a fill: the
                        // row has to say what will be imported after the menu
                        // closes.
                        let response = crate::widgets::bordered_button_sized(
                            ui,
                            egui::vec2(178.0, 22.0),
                            egui::Button::new(text).selected(selected),
                            egui::Stroke::new(
                                1.0,
                                if selected {
                                    self.theme.accent_line()
                                } else {
                                    egui::Color32::TRANSPARENT
                                },
                            ),
                            4,
                        );
                        if response.clicked() {
                            self.files.import.format = format;
                        }
                        if !supported {
                            response.on_hover_text(self.localizer.tr("import-queued"));
                        }
                    }
                });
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
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            self.import_recent_folders(ui);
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
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            let count = self.files.import.browser.selection.len();
            if count > 0 {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {count}",
                        self.localizer.tr("import-selected")
                    ))
                    .size(10.5)
                    .color(self.theme.text_secondary()),
                );
            }
            egui::Frame::NONE
                .fill(self.theme.field())
                .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_height(320.0);
                    ui.set_min_width(520.0);
                    let _ = self.files.import.browser.show(
                        ui,
                        self.theme,
                        crate::browser::Look {
                            localizer: &self.localizer,
                            icons: &self.icons,
                            privacy: &self.privacy,
                        },
                        true,
                        &self.layout.recent,
                        true,
                    );
                });
            if !self.files.import.format.supported() {
                ui.label(
                    egui::RichText::new(self.localizer.tr("import-queued"))
                        .size(10.5)
                        .color(self.theme.warn()),
                );
            }
            if let Some(paths) = self.import_footer(ui, close) {
                run = Some(paths);
            }
        });
        run
    }

    /// The add-to-board box and the run and cancel buttons, in that order.
    fn import_footer(
        &mut self,
        ui: &mut egui::Ui,
        close: &mut bool,
    ) -> Option<Vec<std::path::PathBuf>> {
        let mut run = None;
        ui.add_space(8.0);
        ui.separator();
        ui.horizontal(|ui| {
            // The box reads before the buttons: it decides what the buttons
            // will do.
            ui.checkbox(
                &mut self.files.import.add_to_board,
                egui::RichText::new(self.localizer.tr("import-add")).size(11.0),
            )
            .on_hover_text(self.localizer.tr("import-add-hint"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let typed = !self.files.import.path.trim().is_empty();
                let selected = !self.files.import.browser.selection.is_empty();
                let enabled = self.files.import.format.supported() && (typed || selected);
                if crate::widgets::bordered_enabled(
                    ui,
                    enabled,
                    egui::Button::new(
                        egui::RichText::new(self.localizer.tr("import-run")).size(11.5),
                    )
                    .min_size(egui::vec2(96.0, 28.0))
                    .fill(if enabled {
                        self.theme.accent_soft()
                    } else {
                        egui::Color32::TRANSPARENT
                    }),
                    egui::Stroke::new(1.0, self.theme.accent_line()),
                    4,
                )
                .clicked()
                {
                    run = Some(self.import_paths());
                }
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr("cancel")).size(11.5),
                        )
                        .min_size(egui::vec2(86.0, 28.0)),
                    )
                    .clicked()
                {
                    *close = true;
                }
            });
        });
        run
    }

    /// Folders visited before this one, so a fixture reopens in one click.
    fn import_recent_folders(&mut self, ui: &mut egui::Ui) {
        let folders = self.files.import.browser.recent_folders(4, &self.privacy);
        if folders.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("import-recent-folders"))
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            for dir in folders {
                let name = dir.file_name().map_or_else(
                    || dir.display().to_string(),
                    |name| name.to_string_lossy().to_string(),
                );
                if ui
                    .selectable_label(false, egui::RichText::new(name).size(10.5))
                    .on_hover_text(dir.display().to_string())
                    .clicked()
                {
                    self.files.import.browser.dir = Some(dir);
                    self.files.import.browser.selection.clear();
                }
            }
        });
    }

    /// The paths an Import click resolves to: the typed path, else the selection.
    fn import_paths(&self) -> Vec<std::path::PathBuf> {
        if !self.files.import.path.trim().is_empty() {
            return vec![std::path::PathBuf::from(self.files.import.path.trim())];
        }
        self.files.import.browser.selection.clone()
    }
}
