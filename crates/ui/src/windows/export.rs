//! Export: the format, the layers and the destination.
//!
//! Only the formats the application can write today are offered; the rest are
//! shown as a single "coming later" card instead of disabled controls that look
//! broken. ODB++ and IPC-2581 carry the whole board, so their layer list is a
//! note rather than a column of dead checkboxes.

use crate::*;

use super::export_paths::{Fault, export_path_for, fault_text, typed_fault};

/// One format as the cards show it.
struct FormatInfo {
    /// Short name in the card.
    title: &'static str,
    /// One-line description of the result.
    desc: &'static str,
    /// The output name or extension.
    out: &'static str,
    /// Whether the destination is a folder or a single file.
    folder: bool,
}

/// The five writers, in card order.
const FORMATS: [FormatInfo; 5] = [
    FormatInfo {
        title: "export-gerber",
        desc: "export-desc-gerber",
        out: "export-out-gerber",
        folder: true,
    },
    FormatInfo {
        title: "export-odb",
        desc: "export-desc-odb",
        out: "export-out-odb",
        folder: true,
    },
    FormatInfo {
        title: "export-ipc",
        desc: "export-desc-ipc",
        out: "export-out-ipc",
        folder: false,
    },
    FormatInfo {
        title: "export-ncdrill",
        desc: "export-desc-ncdrill",
        out: "export-out-ncdrill",
        folder: true,
    },
    FormatInfo {
        title: "export-dxf",
        desc: "export-desc-dxf",
        out: "export-out-dxf",
        folder: false,
    },
];

/// Layers grouped the way the panel groups them.
const GROUPS: [(LayerKind, &str); 8] = [
    (LayerKind::Copper, "layer-kind-copper"),
    (LayerKind::SolderMask, "layer-kind-mask"),
    (LayerKind::Silkscreen, "layer-kind-silk"),
    (LayerKind::Paste, "layer-kind-paste"),
    (LayerKind::Drill, "layer-kind-drill"),
    (LayerKind::Outline, "layer-kind-outline"),
    (LayerKind::Mechanical, "layer-kind-mechanical"),
    (LayerKind::Other, "layer-kind-other"),
];

/// The state of a group's selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tri {
    /// Nothing in the group is on.
    None,
    /// Some layers are on.
    Partial,
    /// Every layer is on.
    All,
}

/// Reads the group's checkboxes into one tri-state.
fn tri_state(selected: &[bool], indices: &[usize]) -> Tri {
    let on = indices
        .iter()
        .filter(|index| selected.get(**index).copied().unwrap_or(false))
        .count();
    if on == 0 {
        Tri::None
    } else if on == indices.len() {
        Tri::All
    } else {
        Tri::Partial
    }
}

/// Resizes a stale layer selection to the board on screen.
fn fit_selection(selected: &mut Vec<bool>, layers: usize) {
    if selected.len() != layers {
        *selected = vec![true; layers];
    }
}

/// True when the format writes one file per layer.
fn per_layer(format: usize) -> bool {
    matches!(format, 0 | 4)
}

/// True when the destination is a folder rather than a single file.
fn folder_destination(format: usize) -> bool {
    FORMATS.get(format).is_some_and(|info| info.folder)
}

/// True when a layer name survives the search field.
fn matches_query(name: &str, query: &str) -> bool {
    query.is_empty() || name.to_lowercase().contains(query)
}

/// The exporter dialog and its choices.
pub(crate) struct ExportUi {
    /// Whether the dialog is open.
    pub(crate) open: bool,
    /// 0 Gerber, 1 ODB++, 2 IPC-2581, 3 NC Drill, 4 DXF.
    pub(crate) format: usize,
    /// Per-layer selection, in board order.
    pub(crate) selected: Vec<bool>,
    /// Where the export writes.
    pub(crate) path: String,
    /// Layer name filter.
    search: String,
    /// Which groups are unfolded.
    expanded: [bool; 8],
    /// The folder picker shown under the destination.
    pub(crate) browse: crate::browser::Browser,
    /// Whether the folder picker is open.
    pub(crate) browse_open: bool,
    /// The scope the dialog was last opened in: board, panel or stencil.
    last_scope: String,
    /// The default path computed last time, so a typed path survives a scope change.
    last_default: String,
}

impl Default for ExportUi {
    fn default() -> Self {
        let mut expanded = [false; 8];
        expanded[0] = true;
        Self {
            open: false,
            format: 0,
            selected: Vec::new(),
            path: String::new(),
            search: String::new(),
            expanded,
            browse: crate::browser::Browser::default(),
            browse_open: false,
            last_scope: String::new(),
            last_default: String::new(),
        }
    }
}

impl Shell {
    /// Opens the dialog with the mode's usual selection.
    ///
    /// Panel and Stencil write their own documents, so their exports go to
    /// separate folders; a stencil export starts on the paste layers, which is
    /// what a stencil order needs.
    pub(crate) fn open_export(&mut self) {
        let scope = self.export_scope();
        // A stencil order is paste artwork, so the dialog does not offer the
        // whole-board packages there; the last board format comes back after.
        self.ui.export.format = if scope == "stencil" {
            0
        } else {
            self.layout.export_format.min(FORMATS.len() - 1)
        };
        let layers = self.board.layers.len();
        if self.ui.export.selected.len() != layers || self.ui.export.last_scope != scope {
            self.ui.export.selected = export_selection(&self.board, scope);
        }
        self.ui.export.last_scope = scope.to_owned();
        let default = self.default_export_path();
        self.ui.export.path =
            next_export_path(&self.ui.export.path, &self.ui.export.last_default, &default);
        self.ui.export.last_default = default;
        self.ui.export.search.clear();
        self.ui.export.browse_open = false;
        self.ui.export.open = true;
    }

    /// Which document the export will write, as a folder suffix.
    fn export_scope(&self) -> &'static str {
        if self.mode == Mode::Stencil {
            "stencil"
        } else if self.ui.documents.active == crate::documents::DocumentId::Panel {
            "panel"
        } else {
            "board"
        }
    }

    /// The board name without the project extension, for a file export.
    fn export_file_stem(&self) -> String {
        let name = self.default_save_name();
        name.strip_suffix(".etchio").unwrap_or(&name).to_owned()
    }

    /// A destination beside the project, or in the working directory.
    fn default_export_path(&self) -> String {
        let base = self
            .current_save_path()
            .parent()
            .map(std::path::Path::to_path_buf)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();
        export_path_for(
            &base,
            &self.export_file_stem(),
            self.ui.export.format,
            self.export_scope(),
        )
        .display()
        .to_string()
    }

    /// Points the destination at a folder chosen in the picker.
    fn apply_export_dir(&mut self, dir: std::path::PathBuf) {
        if folder_destination(self.ui.export.format) {
            self.ui.export.path = dir.display().to_string();
        } else {
            let name = std::path::Path::new(&self.ui.export.path)
                .file_name()
                .map_or_else(
                    || default_file_name(self.ui.export.format),
                    ToOwned::to_owned,
                );
            self.ui.export.path = dir.join(name).display().to_string();
        }
    }

    /// The dialog.
    pub(crate) fn export_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.export.open;
        let mut close = false;
        let mut run = false;
        let quiet = self.theme.text_tertiary();
        egui::Window::new(self.localizer.tr("export-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(780.0)
            .min_width(680.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("export-format"))
                        .size(10.0)
                        .color(quiet),
                );
                self.export_format_cards(ui);
                ui.separator();
                if per_layer(self.ui.export.format) {
                    self.export_layer_table(ui);
                } else {
                    self.export_whole_board(ui);
                }
                ui.separator();
                self.export_destination(ui);
                ui.separator();
                self.export_footer(ui, &mut close, &mut run);
            });
        if run {
            self.export_now();
        }
        if close || !open {
            self.ui.export.open = false;
        }
    }

    /// The five format cards and the one that is not written yet.
    fn export_format_cards(&mut self, ui: &mut egui::Ui) {
        let gap = 7.0;
        let width = ((ui.available_width() - gap * 2.0) / 3.0).max(150.0);
        let mut clicked = None;
        for (row_index, row) in FORMATS.chunks(3).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (column, info) in row.iter().enumerate() {
                    let index = row_index * 3 + column;
                    let selected = self.ui.export.format == index;
                    let enabled = format_enabled(self.export_scope(), index);
                    if format_card(
                        ui,
                        self.theme,
                        &self.localizer,
                        info,
                        width,
                        selected,
                        enabled,
                    )
                    .clicked()
                    {
                        clicked = Some(index);
                    }
                }
                if row_index == 1 && row.len() == 2 {
                    later_card(ui, self.theme, &self.localizer, width);
                }
            });
            ui.add_space(gap);
        }
        if self.export_scope() == "stencil" {
            ui.add_space(4.0);
            ui.weak(self.localizer.tr("export-stencil-gerber"));
        }
        if let Some(index) = clicked {
            if index != self.ui.export.format {
                let previous = self.ui.export.format;
                let typed = std::mem::take(&mut self.ui.export.path);
                self.ui.export.format = index;
                self.layout.export_format = index;
                // A destination typed by hand is not thrown away: the folder
                // stays and only the name or extension the new format needs
                // changes. An empty one still starts from the default.
                self.ui.export.path = switched_path(&typed, previous, index)
                    .unwrap_or_else(|| self.default_export_path());
            }
            self.ui.export.browse_open = false;
        }
    }

    /// Groups of layer checkboxes with an all/partial/none header.
    fn export_layer_table(&mut self, ui: &mut egui::Ui) {
        // A board can be opened while the dialog is still up; the old selection
        // would index past the new layer list.
        fit_selection(&mut self.ui.export.selected, self.board.layers.len());
        let total = self.board.layers.len();
        let selected = self.ui.export.selected.iter().filter(|on| **on).count();
        let quiet = self.theme.text_tertiary();
        let secondary = self.theme.text_secondary();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("export-layers"))
                    .size(10.0)
                    .color(quiet),
            );
            ui.label(
                egui::RichText::new(format!("{selected} / {total}"))
                    .size(9.5)
                    .color(secondary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button(self.localizer.tr("export-clear")).clicked() {
                    self.ui.export.selected.fill(false);
                }
                if ui.small_button(self.localizer.tr("export-all")).clicked() {
                    self.ui.export.selected.fill(true);
                }
                if self
                    .board
                    .layers
                    .iter()
                    .any(|layer| layer.kind() == etcharion_model::LayerKind::Paste)
                    && ui
                        .small_button(self.localizer.tr("export-select-paste"))
                        .clicked()
                {
                    for (index, layer) in self.board.layers.iter().enumerate() {
                        self.ui.export.selected[index] =
                            layer.kind() == etcharion_model::LayerKind::Paste;
                    }
                }
            });
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.ui.export.search)
                .hint_text(self.localizer.tr("export-search-layer"))
                .desired_width(240.0),
        );
        let query = self.ui.export.search.trim().to_lowercase();
        let theme = self.theme;
        egui::ScrollArea::vertical()
            .id_salt("export-layers")
            .max_height(200.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (group_index, (kind, key)) in GROUPS.iter().enumerate() {
                    let all = self
                        .board
                        .layers
                        .iter()
                        .enumerate()
                        .filter(|(_, layer)| layer.kind() == *kind)
                        .map(|(index, _)| index)
                        .collect::<Vec<_>>();
                    if all.is_empty() {
                        continue;
                    }
                    let visible = all
                        .iter()
                        .copied()
                        .filter(|index| matches_query(&self.board.layers[*index].name, &query))
                        .collect::<Vec<_>>();
                    if visible.is_empty() {
                        continue;
                    }
                    let state = tri_state(&self.ui.export.selected, &all);
                    let expanded = !query.is_empty() || self.ui.export.expanded[group_index];
                    ui.horizontal(|ui| {
                        if tri_box(ui, theme, state).clicked() {
                            let turn_on = state != Tri::All;
                            for index in &all {
                                self.ui.export.selected[*index] = turn_on;
                            }
                        }
                        let arrow = if expanded { "▾" } else { "▸" };
                        if ui
                            .selectable_label(false, format!("{arrow} {}", self.localizer.tr(key)))
                            .clicked()
                            && query.is_empty()
                        {
                            self.ui.export.expanded[group_index] = !expanded;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!("{}", all.len()))
                                    .size(9.5)
                                    .color(quiet),
                            );
                        });
                    });
                    if expanded {
                        for index in visible {
                            ui.horizontal(|ui| {
                                ui.add_space(24.0);
                                let mut on = self.ui.export.selected[index];
                                if ui
                                    .checkbox(&mut on, &self.board.layers[index].name)
                                    .changed()
                                {
                                    self.ui.export.selected[index] = on;
                                }
                            });
                        }
                    }
                }
            });
    }

    /// The whole-board formats: what is included instead of dead checkboxes.
    fn export_whole_board(&mut self, ui: &mut egui::Ui) {
        let quiet = self.theme.text_tertiary();
        ui.label(
            egui::RichText::new(self.localizer.tr("export-whole-board"))
                .size(10.0)
                .color(quiet),
        );
        if self.ui.export.format == 3 {
            let drills = self
                .board
                .layers
                .iter()
                .filter(|layer| layer.kind() == LayerKind::Drill)
                .map(|layer| layer.name.clone())
                .collect::<Vec<_>>();
            ui.label(
                egui::RichText::new(format!(
                    "{}: {}",
                    self.localizer.tr("export-drill-layers"),
                    drills.join(", ")
                ))
                .size(10.0)
                .color(self.theme.text_secondary()),
            );
        } else {
            ui.label(
                egui::RichText::new(format!(
                    "{}: {}",
                    self.localizer.tr("export-layers"),
                    self.board.layers.len()
                ))
                .size(10.0)
                .color(self.theme.text_secondary()),
            );
        }
    }

    /// Destination field, its hint and the optional folder picker.
    fn export_destination(&mut self, ui: &mut egui::Ui) {
        let quiet = self.theme.text_tertiary();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("export-path"))
                    .size(10.0)
                    .color(quiet),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.ui.export.path)
                    .desired_width((ui.available_width() - 90.0).max(220.0)),
            );
            if ui.button(self.localizer.tr("export-browse")).clicked() {
                self.ui.export.browse_open = true;
                self.ui.export.browse.point_at(&self.ui.export.path);
                self.ui.export.browse.selection.clear();
            }
        });
        let hint = match self.ui.export.format {
            0 => "export-hint-gerber",
            1 => "export-hint-odb",
            2 => "export-hint-ipc",
            3 => "export-hint-ncdrill",
            _ => "export-hint-dxf",
        };
        ui.label(
            egui::RichText::new(self.localizer.tr(hint))
                .size(9.5)
                .color(quiet),
        );
        // A destination that cannot be written is said here, before the run,
        // instead of after a progress card and an operating-system message.
        // An empty field is the state the dialog opens in after a clear, so it
        // waits for the click rather than nagging under the field.
        let folder = folder_destination(self.ui.export.format);
        if let Some(fault) =
            typed_fault(&self.ui.export.path, folder).filter(|fault| *fault != Fault::Empty)
        {
            ui.label(
                egui::RichText::new(fault_text(&self.localizer, fault))
                    .size(9.5)
                    .color(self.theme.warn()),
            );
        }
        if self.ui.export.browse_open {
            self.export_browse(ui);
        }
    }

    /// The shared browser, used only to choose the destination folder.
    fn export_browse(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(self.localizer.tr("export-browse-title")).size(10.0));
            if ui.small_button(self.localizer.tr("cancel")).clicked() {
                self.ui.export.browse_open = false;
            }
        });
        let mut chosen = None;
        let theme = self.theme;
        egui::Frame::NONE
            .fill(theme.field())
            .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.set_height(200.0);
                ui.set_min_width(480.0);
                let _ = self
                    .ui
                    .export
                    .browse
                    .show(ui, theme, &self.localizer, false, &[], true);
                if let Some(dir) = self.ui.export.browse.selection.first().cloned() {
                    chosen = Some(dir);
                }
            });
        if let Some(dir) = chosen {
            self.apply_export_dir(dir);
            self.ui.export.browse.selection.clear();
            self.ui.export.browse_open = false;
        }
    }

    /// The summary line and the two actions.
    fn export_footer(&mut self, ui: &mut egui::Ui, close: &mut bool, run: &mut bool) {
        let count = self.export_file_count();
        let label = format!("{}: {count}", self.localizer.tr("export-files"));
        let format = self.localizer.tr(FORMATS
            .get(self.ui.export.format)
            .map_or("export-gerber", |info| info.title));
        let theme = self.theme;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(label)
                    .size(10.0)
                    .color(theme.text_secondary()),
            );
            ui.label(
                egui::RichText::new("·")
                    .size(10.0)
                    .color(theme.text_tertiary()),
            );
            ui.label(
                egui::RichText::new(format)
                    .size(10.0)
                    .color(theme.text_secondary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(self.localizer.tr("cancel")).clicked() {
                    *close = true;
                }
                let selected = self.ui.export.selected.iter().filter(|on| **on).count();
                let can_run = !self.ui.export.path.trim().is_empty()
                    && self.export_file_count() > 0
                    && (!per_layer(self.ui.export.format) || selected > 0);
                if crate::widgets::bordered_enabled(
                    ui,
                    can_run,
                    egui::Button::new(
                        egui::RichText::new(self.localizer.tr("export-run"))
                            .strong()
                            .color(theme.accent_strong()),
                    )
                    .fill(theme.accent_soft()),
                    egui::Stroke::new(1.0, theme.accent_line()),
                    4,
                )
                .clicked()
                {
                    *run = true;
                }
            });
        });
    }

    /// How many files the chosen format will write.
    fn export_file_count(&self) -> usize {
        match self.ui.export.format {
            0 => self.ui.export.selected.iter().filter(|on| **on).count(),
            1 | 2 | 4 => 1,
            3 => self
                .board
                .layers
                .iter()
                .filter(|layer| layer.kind() == LayerKind::Drill)
                .count(),
            _ => 0,
        }
    }

    /// Writes the board and reports what happened.
    fn export_now(&mut self) {
        let format = match self.ui.export.format {
            0 => ExportFormat::Gerber,
            1 => ExportFormat::Odb,
            2 => ExportFormat::Ipc,
            3 => ExportFormat::NcDrill,
            _ => ExportFormat::Dxf,
        };
        let layers = self
            .ui
            .export
            .selected
            .iter()
            .enumerate()
            .filter(|(_, on)| **on)
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        // NC Drill writes every drill layer of the board, like the whole-board
        // formats: its layer list is a note rather than a selection.
        let layers = if format == ExportFormat::NcDrill {
            (0..self.board.layers.len()).collect::<Vec<_>>()
        } else {
            layers
        };
        if matches!(format, ExportFormat::Gerber | ExportFormat::Dxf) && layers.is_empty() {
            self.saved = Some(self.localizer.tr("export-nothing"));
            return;
        }
        if let Some(fault) = typed_fault(
            &self.ui.export.path,
            folder_destination(self.ui.export.format),
        ) {
            self.saved = Some(fault_text(&self.localizer, fault));
            return;
        }
        let path = std::path::PathBuf::from(self.ui.export.path.trim());
        let directory = if folder_destination(self.ui.export.format) {
            path.clone()
        } else {
            path.parent()
                .map(std::path::Path::to_path_buf)
                .unwrap_or_default()
        };
        if !directory.as_os_str().is_empty()
            && let Err(error) = std::fs::create_dir_all(&directory)
        {
            self.saved = Some(format!("{}: {error}", directory.display()));
            return;
        }
        // A plot of a million objects takes seconds to write; the window keeps
        // painting while the worker does it.
        let export = std::sync::Arc::clone(&self.hooks.export);
        let note = self.localizer.tr("status-exported");
        let target = path.clone();
        let units = if matches!(
            format,
            ExportFormat::Gerber | ExportFormat::Dxf | ExportFormat::NcDrill
        ) {
            layers.len().max(1)
        } else {
            1
        };
        let progress = std::sync::Arc::new(crate::jobs::Progress::new(units));
        let label = path.display().to_string();
        let board = self.board.snapshot();
        if self.write_with_progress(board, progress, label, move |board, progress| {
            let count = export(&board, &layers, format, &path, &progress)?;
            Ok(crate::files::WriteDone {
                note: format!("{note}: {count} · {}", target.display()),
                ..crate::files::WriteDone::default()
            })
        }) {
            self.ui.export.open = false;
        }
    }
}

/// The destination after a format switch, keeping what the user typed.
///
/// Formats disagree about whether the destination is a folder or a file, so the
/// move keeps the directory and changes only the part the new format owns.
/// `None` means there was nothing typed and the caller should use its default.
fn switched_path(current: &str, previous: usize, chosen: usize) -> Option<String> {
    let typed = current.trim();
    if typed.is_empty() {
        return None;
    }
    let path = std::path::PathBuf::from(typed);
    let kept = if folder_destination(chosen) {
        if path.is_dir() {
            path
        } else {
            path.parent()
                .map_or(path.clone(), std::path::Path::to_path_buf)
        }
    } else if folder_destination(previous) || path.extension().is_none() {
        path.join(default_file_name(chosen))
    } else {
        path.with_extension(file_extension(chosen))
    };
    Some(kept.display().to_string())
}

/// What the dialog selects when it opens for a document.
///
/// A stencil order is the paste layers; everything else starts with the whole
/// board, and a stencil without paste has nothing to narrow to.
fn export_selection(board: &Board, scope: &str) -> Vec<bool> {
    let paste = board
        .layers
        .iter()
        .map(|layer| layer.kind() == etcharion_model::LayerKind::Paste)
        .collect::<Vec<_>>();
    if scope == "stencil" && paste.iter().any(|on| *on) {
        paste
    } else {
        vec![true; board.layers.len()]
    }
}

/// Keeps a typed destination, replaces one that was only the previous default.
fn next_export_path(current: &str, last_default: &str, new_default: &str) -> String {
    if current.trim().is_empty() || current == last_default {
        new_default.to_owned()
    } else {
        current.to_owned()
    }
}

/// The extension a single-file format writes.
fn file_extension(format: usize) -> &'static str {
    match format {
        2 => "ipc2581",
        4 => "dxf",
        _ => "",
    }
}

/// The file name used when a file format has no path yet.
fn default_file_name(format: usize) -> std::ffi::OsString {
    match format {
        2 => "board.ipc2581".into(),
        4 => "board.dxf".into(),
        _ => "export".into(),
    }
}

/// Paints one format card and returns its click.
/// Only Gerber describes a stencil; the whole-board packages do not.
fn format_enabled(scope: &str, index: usize) -> bool {
    scope != "stencil" || index == 0
}

fn format_card(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &etcharion_i18n::Localizer,
    info: &FormatInfo,
    width: f32,
    selected: bool,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 76.0), sense);
    paint_card(
        ui,
        rect,
        theme,
        selected && enabled,
        response.hovered() && enabled,
    );
    let painter = ui.painter_at(rect);
    let pad = 9.0;
    painter.text(
        egui::pos2(rect.left() + pad, rect.top() + pad),
        egui::Align2::LEFT_TOP,
        localizer.tr(info.title),
        egui::FontId::proportional(11.5),
        if enabled {
            theme.text()
        } else {
            theme.text_tertiary()
        },
    );
    let inner = rect.shrink2(egui::vec2(pad, pad));
    painter.with_clip_rect(inner).text(
        egui::pos2(rect.left() + pad, rect.top() + pad + 16.0),
        egui::Align2::LEFT_TOP,
        localizer.tr(info.desc),
        egui::FontId::proportional(9.5),
        theme.text_tertiary(),
    );
    let (foreground, background) = if info.folder {
        (theme.accent(), theme.accent_soft())
    } else {
        (
            egui::Color32::from_rgb(0x7f, 0xb2, 0xff),
            egui::Color32::from_rgba_unmultiplied(0x7f, 0xb2, 0xff, 30),
        )
    };
    let badge = localizer.tr(if info.folder {
        "export-badge-folder"
    } else {
        "export-badge-file"
    });
    let badge = paint_badge(
        &painter,
        egui::pos2(rect.left() + pad, rect.bottom() - pad - 12.0),
        &badge,
        foreground,
        background,
    );
    painter.text(
        egui::pos2(badge.right() + 6.0, badge.center().y),
        egui::Align2::LEFT_CENTER,
        localizer.tr(info.out),
        egui::FontId::monospace(9.0),
        theme.text_tertiary(),
    );
    response
}

/// The sixth card: the writers that do not exist yet, without a dead button.
fn later_card(ui: &mut egui::Ui, theme: Theme, localizer: &etcharion_i18n::Localizer, width: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 76.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(6), theme.field());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(6),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    let pad = 9.0;
    let title = format!(
        "{} · {}",
        localizer.tr("export-pads"),
        localizer.tr("export-ncmill")
    );
    painter.text(
        egui::pos2(rect.left() + pad, rect.top() + pad),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(11.0),
        theme.text_tertiary(),
    );
    let inner = rect.shrink2(egui::vec2(pad, pad));
    painter.with_clip_rect(inner).text(
        egui::pos2(rect.left() + pad, rect.top() + pad + 16.0),
        egui::Align2::LEFT_TOP,
        localizer.tr("action-not-yet"),
        egui::FontId::proportional(9.5),
        theme.text_tertiary(),
    );
    let yes = theme.text_tertiary();
    let no = theme.row_alt();
    paint_badge(
        &painter,
        egui::pos2(rect.left() + pad, rect.bottom() - pad - 12.0),
        &localizer.tr("export-soon"),
        yes,
        no,
    );
}

/// Card background: accent when chosen, hover when pointed at.
fn paint_card(ui: &egui::Ui, rect: egui::Rect, theme: Theme, selected: bool, hovered: bool) {
    let fill = if selected {
        theme.accent_soft()
    } else if hovered {
        theme.hover()
    } else {
        theme.field()
    };
    let stroke = if selected {
        theme.accent_line()
    } else {
        theme.panel_stroke()
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(6), fill);
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(6),
        egui::Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
}

/// A small label with a background, for "folder", "file" and "soon".
fn paint_badge(
    painter: &egui::Painter,
    pos: egui::Pos2,
    text: &str,
    foreground: egui::Color32,
    background: egui::Color32,
) -> egui::Rect {
    let galley =
        painter.layout_no_wrap(text.to_owned(), egui::FontId::proportional(8.5), foreground);
    let rect = egui::Rect::from_min_size(
        pos,
        egui::vec2(galley.size().x + 10.0, galley.size().y + 2.0),
    );
    painter.rect_filled(rect, egui::CornerRadius::same(3), background);
    painter.galley(rect.left_top() + egui::vec2(5.0, 1.0), galley, foreground);
    rect
}

/// A group checkbox that shows all, some or none.
fn tri_box(ui: &mut egui::Ui, theme: Theme, state: Tri) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
    let painter = ui.painter_at(rect);
    let radius = egui::CornerRadius::same(3);
    painter.rect_filled(rect, radius, theme.field());
    match state {
        Tri::All => {
            painter.rect_filled(rect, radius, theme.accent());
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(rect.left() + 3.5, rect.center().y),
                    egui::pos2(rect.left() + 6.0, rect.bottom() - 3.5),
                    egui::pos2(rect.right() - 3.0, rect.top() + 3.5),
                ],
                egui::Stroke::new(1.4, theme.background()),
            ));
        }
        Tri::Partial => {
            painter.rect_stroke(
                rect,
                radius,
                egui::Stroke::new(1.0, theme.accent_line()),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.left() + 3.5, rect.center().y),
                    egui::pos2(rect.right() - 3.5, rect.center().y),
                ],
                egui::Stroke::new(1.5, theme.accent()),
            );
        }
        Tri::None => {
            painter.rect_stroke(
                rect,
                radius,
                egui::Stroke::new(1.0, theme.panel_stroke()),
                egui::StrokeKind::Inside,
            );
        }
    }
    response
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
