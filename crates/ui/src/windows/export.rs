//! Export: the format, the layers and the destination.
//!
//! Only the formats the application can write today are offered; the rest are
//! listed and disabled with the reason, so the dialog never pretends to have a
//! writer it lacks. ODB++ and IPC-2581 carry the whole board, so their layer
//! list is disabled.

use crate::*;

/// The export dialog and its choices.
#[derive(Default)]
pub(crate) struct ExportUi {
    /// Whether the dialog is open.
    pub(crate) open: bool,
    /// 0 Gerber, 1 ODB++, 2 IPC-2581, 3 NC Drill, 4 DXF.
    pub(crate) format: usize,
    /// Per-layer selection, in board order.
    pub(crate) selected: Vec<bool>,
    /// Where the export writes.
    pub(crate) path: String,
}

impl Shell {
    /// Opens the dialog with every layer selected.
    pub(crate) fn open_export(&mut self) {
        if self.ui.export.selected.len() != self.board.layers.len() {
            self.ui.export.selected = vec![true; self.board.layers.len()];
        }
        if self.ui.export.path.is_empty() {
            self.ui.export.path = self.default_export_path();
        }
        self.ui.export.open = true;
    }

    /// A destination beside the project, or in the working directory.
    fn default_export_path(&self) -> String {
        let base = self
            .current_save_path()
            .parent()
            .map(std::path::Path::to_path_buf)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();
        match self.ui.export.format {
            0 => base.join("export"),
            1 => base.join("odb"),
            2 => base.join("board.ipc2581"),
            4 => base.join("board.dxf"),
            _ => base.join("export"),
        }
        .display()
        .to_string()
    }

    /// The dialog.
    pub(crate) fn export_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.export.open;
        let mut run = false;
        let quiet = self.theme.text_tertiary();
        egui::Window::new(self.localizer.tr("action-export"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(560.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("export-format"))
                        .size(10.0)
                        .color(quiet),
                );
                for (index, key) in [
                    (0, "export-gerber"),
                    (1, "export-odb"),
                    (2, "export-ipc"),
                    (3, "export-ncdrill"),
                    (4, "export-dxf"),
                ] {
                    if ui
                        .selectable_label(self.ui.export.format == index, self.localizer.tr(key))
                        .clicked()
                    {
                        self.ui.export.format = index;
                        self.ui.export.path = self.default_export_path();
                    }
                }
                for key in ["export-pads", "export-ncmill"] {
                    ui.add_enabled(false, egui::Button::new(self.localizer.tr(key)))
                        .on_disabled_hover_text(self.localizer.tr("action-not-yet"));
                }
                ui.separator();
                ui.label(
                    egui::RichText::new(self.localizer.tr("export-layers"))
                        .size(10.0)
                        .color(quiet),
                );
                // Gerber and DXF take a layer selection; the others carry the
                // whole board or every drill layer.
                let per_layer = matches!(self.ui.export.format, 0 | 4);
                if !per_layer {
                    ui.weak(self.localizer.tr("export-whole-board"));
                }
                egui::ScrollArea::vertical()
                    .id_salt("export-layers")
                    .max_height(180.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (index, layer) in self.board.layers.iter().enumerate() {
                            if self.ui.export.selected.len() != self.board.layers.len() {
                                break;
                            }
                            let mut on = self.ui.export.selected[index];
                            if ui
                                .add_enabled(per_layer, egui::Checkbox::new(&mut on, &layer.name))
                                .changed()
                            {
                                self.ui.export.selected[index] = on;
                            }
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("export-path"))
                            .size(10.0)
                            .color(quiet),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.ui.export.path).desired_width(360.0),
                    );
                    if ui.button(self.localizer.tr("export-run")).clicked() {
                        run = true;
                    }
                });
            });
        if run {
            self.export_now();
        }
        self.ui.export.open = open;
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
        // formats: its checkboxes are disabled anyway.
        let layers = if format == ExportFormat::NcDrill {
            (0..self.board.layers.len()).collect::<Vec<_>>()
        } else {
            layers
        };
        if matches!(
            format,
            ExportFormat::Gerber | ExportFormat::NcDrill | ExportFormat::Dxf
        ) && layers.is_empty()
        {
            self.saved = Some(self.localizer.tr("export-nothing"));
            return;
        }
        let path = std::path::PathBuf::from(&self.ui.export.path);
        if matches!(
            format,
            ExportFormat::Gerber | ExportFormat::Odb | ExportFormat::NcDrill
        ) && let Err(error) = std::fs::create_dir_all(&path)
        {
            self.saved = Some(format!("{}: {error}", path.display()));
            return;
        }
        let export = std::sync::Arc::clone(&self.hooks.export);
        match export(&self.board, &layers, format, &path) {
            Ok(count) => {
                self.saved = Some(format!(
                    "{}: {count} · {}",
                    self.localizer.tr("status-exported"),
                    path.display()
                ));
            }
            Err(error) => self.saved = Some(error),
        }
    }
}
