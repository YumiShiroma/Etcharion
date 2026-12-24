//! Standalone editor for documentation symbols in the project library.

use crate::*;

type SymbolEntry = (String, String, Vec<(String, String)>);

impl Shell {
    /// Draws the symbol editor: a list of symbols and the selected draft.
    pub(crate) fn symbol_editor(&mut self, ctx: &egui::Context) {
        let mut open = self.editors.show_symbol_editor;
        let mut close = false;
        let entries = self.symbol_entries();
        let pin_label = self.localizer.tr("footprint-pin");
        let pin_name_label = self.localizer.tr("footprint-pin-name");
        window_above_chrome(self.localizer.tr("symbol-editor-title"))
            .open(&mut open)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
            .default_size([560.0, 420.0])
            .show(ctx, |ui| {
                if self.symbol_editor_header(ui) {
                    self.symbol_new_draft();
                }
                ui.separator();
                ui.horizontal_top(|ui| {
                    self.symbol_editor_list(ui, &entries);
                    ui.separator();
                    self.symbol_editor_form(ui, &pin_label, &pin_name_label);
                });
                ui.add_space(8.0);
                ui.separator();
                close = self.symbol_editor_footer(ui);
            });
        self.editors.show_symbol_editor = open && !close;
    }

    /// The library's symbols with their saved pin lists.
    fn symbol_entries(&self) -> Vec<SymbolEntry> {
        self.board
            .library
            .by_kind(etcharion_model::LibraryKind::Symbol)
            .into_iter()
            .map(|item| {
                (
                    item.id.clone(),
                    item.name.clone(),
                    etcharion_ops::symbol_pins_of(item).unwrap_or_default(),
                )
            })
            .collect()
    }

    /// Top line with New; returns whether New was clicked.
    fn symbol_editor_header(&mut self, ui: &mut egui::Ui) -> bool {
        ui.horizontal(|ui| ui.button(self.localizer.tr("symbol-new")).clicked())
            .inner
    }

    /// The library symbol list on the left.
    fn symbol_editor_list(&mut self, ui: &mut egui::Ui, entries: &[SymbolEntry]) {
        ui.allocate_ui_with_layout(
            egui::vec2(170.0, 300.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                if entries.is_empty() {
                    ui.weak(self.localizer.tr("symbol-editor-empty"));
                }
                for (id, name, pins) in entries {
                    let selected = self.editors.symbol_editor_id.as_deref() == Some(id.as_str());
                    if ui.selectable_label(selected, name).clicked() {
                        self.editors.symbol_editor_id = Some(id.clone());
                        self.editors.symbol_name = name.clone();
                        self.editors.symbol_pins = pins
                            .iter()
                            .map(|(number, pin_name)| [number.clone(), pin_name.clone()])
                            .collect();
                        if self.editors.symbol_pins.is_empty() {
                            self.editors
                                .symbol_pins
                                .push(["1".to_owned(), String::new()]);
                        }
                    }
                }
            },
        );
    }

    /// The name field and editable pin rows on the right.
    fn symbol_editor_form(&mut self, ui: &mut egui::Ui, pin_label: &str, pin_name_label: &str) {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(self.localizer.tr("stackup-name"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.editors.symbol_name).desired_width(220.0),
                );
            });
            ui.add_space(6.0);
            let mut remove = None;
            egui::Grid::new("symbol-pins")
                .num_columns(3)
                .striped(true)
                .show(ui, |ui| {
                    ui.label(pin_label);
                    ui.label(pin_name_label);
                    ui.label("");
                    ui.end_row();
                    for (index, pin) in self.editors.symbol_pins.iter_mut().enumerate() {
                        ui.add(egui::TextEdit::singleline(&mut pin[0]).desired_width(60.0));
                        ui.add(egui::TextEdit::singleline(&mut pin[1]).desired_width(160.0));
                        if ui.small_button(fonts::ICON_MINUS).clicked() {
                            remove = Some(index);
                        }
                        ui.end_row();
                    }
                });
            if let Some(index) = remove {
                self.editors.symbol_pins.remove(index);
            }
            if ui.button(self.localizer.tr("symbol-add-pin")).clicked() {
                let number = (self.editors.symbol_pins.len() + 1).to_string();
                self.editors.symbol_pins.push([number, String::new()]);
            }
        });
    }

    /// Resets the draft to a fresh symbol.
    fn symbol_new_draft(&mut self) {
        self.editors.symbol_editor_id = None;
        self.editors.symbol_name = "Symbol".to_owned();
        self.editors.symbol_pins = vec![["1".to_owned(), String::new()]];
    }

    /// Footer actions; returns whether the window should close.
    fn symbol_editor_footer(&mut self, ui: &mut egui::Ui) -> bool {
        let mut close = false;
        let mut delete = false;
        let mut save = false;
        ui.horizontal(|ui| {
            if ui.button(self.localizer.tr("action-delete")).clicked() {
                delete = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(self.localizer.tr("aperture-close")).clicked() {
                    close = true;
                }
                if ui.button(self.localizer.tr("action-save-symbol")).clicked() {
                    save = true;
                }
            });
        });
        if delete {
            self.symbol_delete_selected();
        }
        if save {
            self.symbol_save_draft();
        }
        close
    }

    /// Deletes the selected symbol as one undo step.
    fn symbol_delete_selected(&mut self) {
        let Some(id) = self.editors.symbol_editor_id.clone() else {
            return;
        };
        if etcharion_ops::delete_library_item(&mut self.board, &mut self.history, &id) {
            self.symbol_new_draft();
            self.saved = Some(self.localizer.tr("symbol-deleted"));
        }
    }

    /// Stores the draft, replacing the selected symbol in place when editing.
    fn symbol_save_draft(&mut self) {
        let name = if self.editors.symbol_name.trim().is_empty() {
            "Symbol".to_owned()
        } else {
            self.editors.symbol_name.trim().to_owned()
        };
        let pins = self
            .editors
            .symbol_pins
            .iter()
            .filter_map(|pin| {
                let number = pin[0].trim();
                let name = pin[1].trim();
                if number.is_empty() && name.is_empty() {
                    return None;
                }
                Some((number.to_owned(), name.to_owned()))
            })
            .collect::<Vec<_>>();
        let before = self.board.library.clone();
        if let Some(old) = self.editors.symbol_editor_id.take() {
            self.board.library.items.retain(|item| item.id != old);
        }
        let id = etcharion_ops::add_symbol(&mut self.board.library, &name, &pins);
        self.record_library("edit symbol", before);
        self.editors.symbol_editor_id = Some(id);
        self.saved = Some(self.localizer.tr("symbol-saved"));
    }
}
