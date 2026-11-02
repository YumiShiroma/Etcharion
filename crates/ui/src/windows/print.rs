//! The print dialog: which layers, colour or mono, and where the PDF goes.
//!
//! No layer is checked when the dialog opens: the sheet is what the user
//! chooses, not what the stack happens to hold. A printer job needs a spooler
//! the program does not have, so the dialog offers a PDF and says why.

use crate::*;

/// The print dialog and its choices.
#[derive(Default)]
pub(crate) struct PrintUi {
    /// Whether the dialog is open.
    pub(crate) open: bool,
    /// Per-layer selection, in board order.
    pub(crate) selected: Vec<bool>,
    /// Colour from the layer palette, or black.
    pub(crate) colour: bool,
    /// Where the plot sits on the sheet.
    pub(crate) placement: PrintPlacement,
    /// Where the PDF goes.
    pub(crate) path: String,
}

impl Shell {
    /// Opens the dialog with nothing checked.
    pub(crate) fn open_print(&mut self) {
        if self.ui.print.selected.len() != self.board.layers.len() {
            self.ui.print.selected = vec![false; self.board.layers.len()];
        }
        if self.ui.print.path.is_empty() {
            self.ui.print.path = self.default_print_path();
        }
        self.ui.print.open = true;
    }

    /// `board.pdf` beside the project, or in the working directory.
    fn default_print_path(&self) -> String {
        let base = self
            .current_save_path()
            .parent()
            .map(std::path::Path::to_path_buf)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();
        base.join("board.pdf").display().to_string()
    }

    /// The dialog.
    pub(crate) fn print_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.print.open;
        let mut run = false;
        let quiet = self.theme.text_tertiary();
        egui::Window::new(self.localizer.tr("action-print"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(520.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("print-layers"))
                            .size(10.0)
                            .color(quiet),
                    );
                    if ui.button(self.localizer.tr("print-all")).clicked() {
                        self.ui.print.selected.fill(true);
                    }
                    if ui.button(self.localizer.tr("print-none")).clicked() {
                        self.ui.print.selected.fill(false);
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("print-layers")
                    .max_height(220.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (index, layer) in self.board.layers.iter().enumerate() {
                            if self.ui.print.selected.len() != self.board.layers.len() {
                                break;
                            }
                            let mut on = self.ui.print.selected[index];
                            if ui.checkbox(&mut on, &layer.name).changed() {
                                self.ui.print.selected[index] = on;
                            }
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.ui.print.colour, self.localizer.tr("print-colour"));
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new(self.localizer.tr("print-placement"))
                            .size(10.0)
                            .color(quiet),
                    );
                    egui::ComboBox::from_id_salt("print-placement")
                        .selected_text(egui::RichText::new(
                            self.localizer.tr(self.ui.print.placement.key()),
                        ))
                        .width(140.0)
                        .show_ui(ui, |ui| {
                            for placement in PrintPlacement::ALL {
                                ui.selectable_value(
                                    &mut self.ui.print.placement,
                                    placement,
                                    self.localizer.tr(placement.key()),
                                );
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("print-file"))
                            .size(10.0)
                            .color(quiet),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.ui.print.path).desired_width(320.0),
                    );
                });
                ui.add_enabled(false, egui::Button::new(self.localizer.tr("print-printer")))
                    .on_disabled_hover_text(self.localizer.tr("print-printer-later"));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(self.localizer.tr("print-run")).size(12.0),
                                )
                                .min_size(egui::vec2(96.0, 28.0))
                                .fill(self.theme.accent_soft())
                                .stroke(egui::Stroke::new(1.0, self.theme.accent_line())),
                            )
                            .clicked()
                        {
                            run = true;
                        }
                    });
                });
            });
        if run {
            self.print_now();
        }
        self.ui.print.open = open;
    }

    /// Writes the PDF and reports the result.
    fn print_now(&mut self) {
        let layers = self
            .ui
            .print
            .selected
            .iter()
            .enumerate()
            .filter(|(_, on)| **on)
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        if layers.is_empty() {
            self.saved = Some(self.localizer.tr("print-nothing"));
            return;
        }
        let options = PrintOptions {
            layers,
            colour: self.ui.print.colour,
            placement: self.ui.print.placement,
            path: std::path::PathBuf::from(&self.ui.print.path),
        };
        let print = std::sync::Arc::clone(&self.hooks.print);
        match print(&self.board, &options) {
            Ok(count) => {
                self.saved = Some(format!(
                    "{}: {count} · {}",
                    self.localizer.tr("status-printed"),
                    options.path.display()
                ));
            }
            Err(error) => self.saved = Some(error),
        }
    }
}
