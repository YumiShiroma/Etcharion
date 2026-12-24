//! Export: the format, the layers and the destination.
//!
//! Only the formats the application can write today are offered; the rest are
//! shown as a single "coming later" card instead of disabled controls that look
//! broken. ODB++ and IPC-2581 carry the whole board, so their layer list is a
//! note rather than a column of dead checkboxes.

use super::stable_window::{RectForce, WindowSize, bound_content, keep_window_rect, sized_window};
use crate::*;

use super::export_paths::{
    Fault, default_file_name, export_path_for, fault_text, next_export_path, typed_fault,
};
mod cards;
pub(crate) mod options;

use cards::{
    FORMATS, export_selection, file_count, fit_selection, folder_destination, format_card,
    format_enabled, later_card, matches_query, per_layer, progress_units, run_enabled,
    switched_path, wrote_note,
};
use options::{
    files_group, format_group, names_group, precision_group, slots_group, units_group, zeros_group,
};

/// The stable size of the export dialog: the format cards, the options line, the
/// layer table and the destination open at 800 by 560, may be dragged down to
/// 680 by 480 and never past 1200 by 900.
///
/// The height is the content, not a guess: at the old 680 the dialog showed a
/// band of empty window under the buttons on a board with few layers, and the
/// table scrolls when a board has more rows than fit.
pub(crate) const EXPORT_WINDOW: WindowSize =
    WindowSize::new([800.0, 560.0], [680.0, 480.0], [1200.0, 900.0]);

/// The height the dialog opened at before it was fitted to its content.
///
/// A window remembered at exactly this size was never resized by hand, so the
/// new default replaces it once; any other remembered size is the operator's
/// and is kept.
const OLD_DEFAULT_HEIGHT: f32 = 680.0;

/// The exporter dialog and its choices.
#[derive(Default)]
pub(crate) struct ExportUi {
    /// Forces the computed rect while egui's remembered one differs.
    pub(crate) rect_force: RectForce,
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
    /// The folder picker this dialog opens.
    pub(crate) browse: crate::browser::Browser,
    /// Whether the folder picker is open.
    pub(crate) browse_open: bool,
    /// Inline folder-name field of the folder picker, when creating one.
    new_folder: Option<String>,
    /// The scope the dialog was last opened in: board, panel or stencil.
    last_scope: String,
    /// The default path computed last time, so a typed path survives a scope change.
    last_default: String,
}

/// The remembered rectangle, unless it is the size the dialog used to open at.
///
/// A window remembered at exactly the old default was never dragged, so the
/// fitted default replaces it once; a size the operator chose is kept.
fn kept_export_size(remembered: Option<[f32; 4]>) -> Option<[f32; 4]> {
    remembered.filter(|rect| !(rect[2] == 800.0 && rect[3] == OLD_DEFAULT_HEIGHT))
}

/// The folder suffix the export writes for the document in front.
///
/// Each document has its own scope: the stencil job writes its copy, the panel
/// writes the array, and the board writes its source. The mode is not asked,
/// because a mode can be entered before its document exists.
fn export_scope_name(active: crate::documents::DocumentId) -> &'static str {
    match active {
        crate::documents::DocumentId::Stencil => "stencil",
        crate::documents::DocumentId::Panel => "panel",
        crate::documents::DocumentId::Source => "board",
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
        self.ui.export.new_folder = None;
        self.ui.export.open = true;
    }

    /// Which document the export will write, as a folder suffix.
    fn export_scope(&self) -> &'static str {
        export_scope_name(self.ui.documents.active)
    }

    /// The board name without the project extension, for a file export.
    fn export_file_stem(&self) -> String {
        let name = self.default_save_name();
        name.strip_suffix(".etchio").unwrap_or(&name).to_owned()
    }

    /// The folder an export starts from: the last one used, else the project's.
    ///
    /// A board is opened from wherever it lives, but its Gerbers belong where
    /// the previous ones went; the project's own folder is the fallback for the
    /// first export on a machine.
    fn default_export_path(&self) -> String {
        let remembered = std::path::Path::new(&self.layout.export_folder);
        let base = if remembered.is_dir() {
            remembered.to_path_buf()
        } else {
            self.current_save_path()
                .parent()
                .map(std::path::Path::to_path_buf)
                .or_else(|| std::env::current_dir().ok())
                .unwrap_or_default()
        };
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
        let screen = crate::window_area(&self.layout, ctx);
        let remembered = kept_export_size(self.layout.windows.get("export").copied());
        let target = EXPORT_WINDOW.open_rect(remembered, screen);
        let forcing = self.ui.export.rect_force.step(open, target);
        let shown = sized_window(
            self.localizer.tr("export-title"),
            "export",
            EXPORT_WINDOW,
            target,
            forcing,
        )
        .open(&mut open)
        .show(ctx, |ui| {
            let height = bound_content(ui, target);
            egui::ScrollArea::vertical()
                .id_salt("export-body")
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(crate::widgets::scroll_content_width(
                        ui.available_width(),
                        &ui.spacing().scroll,
                    ));
                    ui.label(
                        egui::RichText::new(self.localizer.tr("export-format"))
                            .size(10.5)
                            .color(quiet),
                    );
                    self.export_format_cards(ui);
                    self.export_options_row(ui);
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
        });
        let keep = keep_window_rect(
            &mut self.ui.export.rect_force,
            EXPORT_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("export") != Some(&keep) {
            self.layout.windows.insert("export".to_owned(), keep);
        }
        if run {
            self.export_now();
        }
        if close || !open {
            self.ui.export.open = false;
            self.ui.export.browse_open = false;
        }
        if self.ui.export.open && self.ui.export.browse_open {
            self.export_folder_window(ctx);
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

    /// The options line under the format cards.
    ///
    /// One quiet row of segmented choices, no cards: every value is a plain
    /// word with the active one in the accent, and the group labels are the
    /// same metadata size as the section headings.
    fn export_options_row(&mut self, ui: &mut egui::Ui) {
        let format = self.ui.export.format;
        if !matches!(format, 0 | 3 | 4) {
            return;
        }
        let localizer = &self.localizer;
        let quiet = self.theme.text_tertiary();
        let options = &mut self.layout.export_options;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            ui.label(
                egui::RichText::new(localizer.tr("export-options"))
                    .size(10.5)
                    .color(quiet),
            );
            ui.add_space(10.0);
            match format {
                0 => {
                    units_group(ui, localizer, quiet, &mut options.gerber_units);
                    ui.add_space(10.0);
                    precision_group(ui, localizer, quiet, &mut options.gerber_precision);
                    ui.add_space(10.0);
                    names_group(ui, localizer, quiet, &mut options.gerber_names);
                    ui.add_space(10.0);
                    ui.checkbox(&mut options.x2_attributes, localizer.tr("export-x2"));
                }
                3 => {
                    units_group(ui, localizer, quiet, &mut options.drill_units);
                    ui.add_space(10.0);
                    zeros_group(ui, localizer, quiet, &mut options.drill_zeros);
                    ui.add_space(10.0);
                    format_group(ui, localizer, quiet, &mut options.drill_format);
                    ui.add_space(10.0);
                    files_group(ui, localizer, quiet, &mut options.drill_files);
                    ui.add_space(10.0);
                    slots_group(ui, localizer, quiet, &mut options.drill_slots);
                }
                _ => units_group(ui, localizer, quiet, &mut options.dxf_units),
            }
        });
    }

    /// The board layers the stencil scope offers, or every layer otherwise.
    fn offered_layers(&self) -> Vec<usize> {
        let stencil = self.export_scope() == "stencil";
        self.board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| !stencil || crate::layer_row::in_stencil_scope(layer.ty))
            .map(|(index, _)| index)
            .collect()
    }

    /// The frame this export writes, or none when it cannot be read.
    ///
    /// The footer, the progress card and the writer all ask this one function:
    /// a frame whose Gerber is missing contributes no file and no step, so the
    /// count the dialog promises is the count the folder receives.
    fn export_frame(&mut self) -> Option<etcharion_model::Layer> {
        if self.export_scope() != "stencil"
            || self.ui.export.format != 0
            || !self.layout.show_stencil_frame
        {
            return None;
        }
        self.stencil_frame_layer()
    }

    /// The fiducial layer this stencil export writes beside the selected paste.
    ///
    /// The layer is board data, but a stencil order needs it even when the
    /// operator ticked only the paste rows. It is added once: a ticked layer is
    /// already in the selection and is not written twice. A hidden or empty
    /// layer contributes nothing, so the footer's count is still the folder's.
    fn export_fiducials(&self) -> Option<etcharion_model::Layer> {
        if self.export_scope() != "stencil" || self.ui.export.format != 0 {
            return None;
        }
        let index = self
            .board
            .layers
            .iter()
            .position(|layer| layer.ty == etcharion_model::LayerType::Fiducial)?;
        if self.ui.export.selected.get(index).copied().unwrap_or(false) {
            return None;
        }
        if !self.layers.get(index).is_some_and(|row| row.visible) {
            return None;
        }
        let layer = self.board.layers.get(index)?;
        if layer.is_empty() {
            return None;
        }
        // The order names the file after the layer, so a renamed row still
        // produces the `Fiducials.gbr` the stencil job is documented with.
        let mut layer = layer.clone();
        layer.name = etcharion_ops::FIDUCIAL_LAYER_NAME.to_owned();
        Some(layer)
    }

    fn export_layer_table(&mut self, ui: &mut egui::Ui) {
        fit_selection(&mut self.ui.export.selected, self.board.layers.len());
        let offered = self.offered_layers();
        let total = offered.len();
        let selected = offered
            .iter()
            .filter(|index| self.ui.export.selected[**index])
            .count();
        let quiet = self.theme.text_tertiary();
        self.export_layer_header(ui, selected, total, &offered);
        ui.add(
            egui::TextEdit::singleline(&mut self.ui.export.search)
                .hint_text(self.localizer.tr("export-search-layer"))
                .desired_width(240.0),
        );
        let query = self.ui.export.search.trim().to_lowercase();
        let rows = offered
            .iter()
            .filter_map(|&index| {
                let layer = self.board.layers.get(index)?;
                matches_query(&layer.name, &query).then(|| {
                    (
                        index,
                        layer.name.clone(),
                        crate::object_info::kind_key(layer.kind()),
                    )
                })
            })
            .collect::<Vec<_>>();
        egui::ScrollArea::vertical()
            .id_salt("export-layers")
            .max_height(200.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(crate::widgets::scroll_content_width(
                    ui.available_width(),
                    &ui.spacing().scroll,
                ));
                for (index, name, kind) in rows {
                    ui.horizontal(|ui| {
                        let mut on = self.ui.export.selected[index];
                        if ui.checkbox(&mut on, name).changed() {
                            self.ui.export.selected[index] = on;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(self.localizer.tr(kind))
                                    .size(10.5)
                                    .color(quiet),
                            );
                        });
                    });
                }
            });
    }

    /// The layer count and the all, none and paste buttons above the table.
    fn export_layer_header(
        &mut self,
        ui: &mut egui::Ui,
        selected: usize,
        total: usize,
        offered: &[usize],
    ) {
        let quiet = self.theme.text_tertiary();
        let secondary = self.theme.text_secondary();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("export-layers"))
                    .size(10.5)
                    .color(quiet),
            );
            ui.label(
                egui::RichText::new(format!("{selected} / {total}"))
                    .size(10.5)
                    .color(secondary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button(self.localizer.tr("export-clear")).clicked() {
                    self.ui.export.selected.fill(false);
                }
                if ui.small_button(self.localizer.tr("export-all")).clicked() {
                    self.ui.export.selected.fill(false);
                    for index in offered {
                        self.ui.export.selected[*index] = true;
                    }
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
    }

    /// The whole-board formats: what is included instead of dead checkboxes.
    fn export_whole_board(&mut self, ui: &mut egui::Ui) {
        let quiet = self.theme.text_tertiary();
        ui.label(
            egui::RichText::new(self.localizer.tr("export-whole-board"))
                .size(10.5)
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
                .size(10.5)
                .color(self.theme.text_secondary()),
            );
        } else {
            ui.label(
                egui::RichText::new(format!(
                    "{}: {}",
                    self.localizer.tr("export-layers"),
                    self.board.layers.len()
                ))
                .size(10.5)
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
                    .size(10.5)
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
                self.ui.export.new_folder = None;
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
                .size(10.5)
                .color(quiet),
        );
        let folder = folder_destination(self.ui.export.format);
        if let Some(fault) =
            typed_fault(&self.ui.export.path, folder).filter(|fault| *fault != Fault::Empty)
        {
            ui.label(
                egui::RichText::new(fault_text(&self.localizer, fault))
                    .size(10.5)
                    .color(self.theme.warn()),
            );
        }
    }

    fn export_folder_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut close = false;
        let mut chosen = None;
        let title = self.localizer.tr("export-browse-title");
        window_above_chrome(title)
            .id(egui::Id::new("export-browse-folder"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
            .default_width(540.0)
            .show(ctx, |ui| {
                ui.set_width(520.0);
                self.export_folder_body(ui, &mut chosen, &mut close);
            });
        if let Some(dir) = chosen {
            self.apply_export_dir(dir);
            self.ui.export.browse.selection.clear();
            self.ui.export.browse_open = false;
            self.ui.export.new_folder = None;
        } else if close || !open {
            self.ui.export.browse_open = false;
            self.ui.export.new_folder = None;
        }
    }

    fn export_folder_body(
        &mut self,
        ui: &mut egui::Ui,
        chosen: &mut Option<std::path::PathBuf>,
        close: &mut bool,
    ) {
        let theme = self.theme;
        let new_label = self.localizer.tr("save-new-folder");
        if let Some(mut name) = self.ui.export.new_folder.clone() {
            let hint = self.localizer.tr("save-folder-name");
            let create = self.localizer.tr("save-create");
            let cancel = self.localizer.tr("cancel");
            ui.horizontal(|ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .hint_text(hint)
                        .desired_width(200.0),
                );
                let entered =
                    field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                let made = ui.button(create).clicked() || entered;
                if ui.button(cancel).clicked() {
                    self.ui.export.new_folder = None;
                } else if made && !name.trim().is_empty() {
                    let Some(folder) = super::save::folder_name(&name) else {
                        self.saved = Some(self.localizer.tr("save-folder-invalid"));
                        self.ui.export.new_folder = Some(name.clone());
                        return;
                    };
                    let target = self
                        .ui
                        .export
                        .browse
                        .dir
                        .clone()
                        .unwrap_or_else(|| std::path::PathBuf::from("."))
                        .join(folder);
                    match std::fs::create_dir_all(&target) {
                        Ok(()) => {
                            self.ui
                                .export
                                .browse
                                .point_at(&target.display().to_string());
                            self.ui.export.browse.selection.clear();
                            self.ui.export.new_folder = None;
                        }
                        Err(error) => {
                            self.saved = Some(format!("{}: {error}", target.display()));
                            self.ui.export.new_folder = Some(name.clone());
                        }
                    }
                } else {
                    self.ui.export.new_folder = Some(name);
                }
            });
        }
        let picked = self.ui.export.browse.show(
            ui,
            theme,
            crate::browser::Look {
                localizer: &self.localizer,
                icons: &self.icons,
                privacy: &self.privacy,
            },
            false,
            &[],
            false,
        );
        if let Some(path) = picked.filter(|path| path.is_dir()) {
            *chosen = Some(path);
        } else if let Some(path) = self
            .ui
            .export
            .browse
            .selection
            .first()
            .filter(|path| path.is_dir())
            .cloned()
        {
            *chosen = Some(path);
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(new_label.as_str()).clicked() {
                self.ui.export.new_folder = Some(String::new());
            }
            if ui.button(self.localizer.tr("import-use-folder")).clicked()
                && let Some(dir) = self.ui.export.browse.dir.clone()
            {
                *chosen = Some(dir);
            }
            if ui.button(self.localizer.tr("cancel")).clicked() {
                *close = true;
            }
        });
    }

    /// The summary line and the two actions.
    fn export_footer(&mut self, ui: &mut egui::Ui, close: &mut bool, run: &mut bool) {
        let frame = self.export_frame().is_some();
        let fiducials = self.export_fiducials().is_some();
        let count = self.export_file_count(frame, fiducials);
        let label = format!("{}: {count}", self.localizer.tr("export-files"));
        let format = self.localizer.tr(FORMATS
            .get(self.ui.export.format)
            .map_or("export-gerber", |info| info.title));
        let theme = self.theme;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(label)
                    .size(10.5)
                    .color(theme.text_secondary()),
            );
            ui.label(
                egui::RichText::new("·")
                    .size(10.5)
                    .color(theme.text_tertiary()),
            );
            ui.label(
                egui::RichText::new(format)
                    .size(10.5)
                    .color(theme.text_secondary()),
            );
            if frame {
                ui.label(
                    egui::RichText::new("·")
                        .size(10.5)
                        .color(theme.text_tertiary()),
                );
                ui.label(
                    egui::RichText::new(self.localizer.tr("export-frame-included"))
                        .size(10.5)
                        .color(theme.text_secondary()),
                );
            }
            if fiducials {
                ui.label(
                    egui::RichText::new("·")
                        .size(10.5)
                        .color(theme.text_tertiary()),
                );
                ui.label(
                    egui::RichText::new(self.localizer.tr("export-fiducials-included"))
                        .size(10.5)
                        .color(theme.text_secondary()),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(self.localizer.tr("cancel")).clicked() {
                    *close = true;
                }
                let selected = self.ui.export.selected.iter().filter(|on| **on).count();
                let can_run = run_enabled(
                    &self.ui.export.path,
                    self.ui.export.format,
                    selected,
                    frame,
                    self.export_file_count(frame, fiducials),
                );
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

    /// Steps the progress card expects for the layers and extras this run
    /// writes.
    fn export_units(
        &self,
        format_index: usize,
        layers: usize,
        frame: bool,
        fiducials: bool,
    ) -> usize {
        if format_index == 3 && self.layout.export_options.drill_files == DrillFiles::Single {
            return 1;
        }
        let drills = self
            .board
            .layers
            .iter()
            .filter(|layer| layer.kind() == LayerKind::Drill)
            .count();
        progress_units(format_index, layers, drills, frame, fiducials)
    }

    /// How many files the chosen format will write, with `frame` and the
    /// stencil's extra fiducial layer already decided.
    fn export_file_count(&self, frame: bool, fiducials: bool) -> usize {
        if self.ui.export.format == 3
            && self.layout.export_options.drill_files == DrillFiles::Single
        {
            return 1;
        }
        let selected = self.ui.export.selected.iter().filter(|on| **on).count();
        let drills = self
            .board
            .layers
            .iter()
            .filter(|layer| layer.kind() == LayerKind::Drill)
            .count();
        file_count(
            self.ui.export.format,
            self.export_scope(),
            selected,
            drills,
            frame,
            fiducials,
        )
    }

    /// Writes the board and reports what happened.
    /// The datum sentence a finished export carries.
    ///
    /// Every format writes from a datum: the stencil job from its own origin,
    /// else the grid, else Space; the rest from Space. Naming the point as well
    /// as the origin lets an operator shift an import in CAM by that vector
    /// when the job already holds the same board at another origin.
    fn datum_note(&self, format: ExportFormat) -> String {
        let (key, point) = if format == ExportFormat::StencilGerber {
            (
                crate::origins_ui::datum_key(self.mode, self.board.origins),
                self.board.origins.stencil_or_grid(),
            )
        } else {
            ("origin-space", self.board.origins.space())
        };
        let at = format!("{:.3} · {:.3} mm", point.x.to_mm(), point.y.to_mm());
        self.localizer.tr_args(
            "export-datum-point",
            &[("origin", self.localizer.tr(key)), ("at", at)],
        )
    }

    fn export_now(&mut self) {
        let stencil = self.export_scope() == "stencil";
        let format_index = self.ui.export.format;
        let format = match self.ui.export.format {
            0 if stencil => ExportFormat::StencilGerber,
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
        if stencil
            && layers.iter().any(|index| {
                self.board
                    .layers
                    .get(*index)
                    .is_some_and(|layer| layer.kind() == LayerKind::Drill)
            })
        {
            self.saved = Some(self.localizer.tr("export-stencil-drill"));
            return;
        }
        // The frame is a file of its own: a stencil order may carry it alone.
        let frame = self.export_frame();
        if matches!(
            format,
            ExportFormat::Gerber | ExportFormat::StencilGerber | ExportFormat::Dxf
        ) && layers.is_empty()
            && frame.is_none()
        {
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
        // The next export starts here, whether this one writes or fails later.
        self.layout.export_folder = directory.display().to_string();
        self.save_layout_now();
        // A plot of a million objects takes seconds to write; the window keeps
        // painting while the worker does it.
        let export = std::sync::Arc::clone(&self.hooks.export);
        let note = self.localizer.tr("status-exported");
        // The report names the datum its coordinates came from, point and all.
        let datum_note = self.datum_note(format);
        let target = path.clone();
        // The frame is tooling, not board data: it is built here, on the
        // stencil datum, and handed to the writer beside the selected paste.
        // The footer asked the same function, so a frame it could not read is
        // neither counted nor handed to the writer. The fiducial layer is board
        // data, but a stencil order needs it without ticking its row.
        let fiducials = self.export_fiducials();
        let units = self.export_units(
            format_index,
            layers.len(),
            frame.is_some(),
            fiducials.is_some(),
        );
        let progress = std::sync::Arc::new(crate::jobs::Progress::new(units));
        let options = self.layout.export_options;
        let label = path.display().to_string();
        let board = self.board.snapshot();
        let written = wrote_note(
            &self.localizer,
            format_index,
            self.export_file_count(frame.is_some(), fiducials.is_some()),
        );
        if self.write_with_progress(board, progress, label, move |board, progress| {
            export(
                &board, &layers, frame, fiducials, format, options, &path, &progress,
            )?;
            let note = format!("{note}: {written} · {} · {datum_note}", target.display());
            Ok(crate::files::WriteDone {
                note,
                ..crate::files::WriteDone::default()
            })
        }) {
            self.ui.export.open = false;
        }
    }
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
