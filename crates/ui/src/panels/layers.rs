//! The layer list panel.
//!
//! The table follows the sketch: a header with add, delete and rename, and one
//! row per layer with its name, its type from the 44-word vocabulary, and the
//! two colours it draws with — a flash colour and a draw colour, because a pad
//! and the trace that reaches it are both copper.

use crate::*;

impl Shell {
    pub(crate) fn layer_panel(&mut self, ui: &mut egui::Ui) {
        self.layer_header(ui);
        let filter_field = ui.add(
            egui::TextEdit::singleline(&mut self.filters.layer)
                .hint_text(self.localizer.tr("panel-filter"))
                .desired_width(f32::INFINITY),
        );
        if self.cursor.focus_filter {
            filter_field.request_focus();
            self.cursor.focus_filter = false;
        }
        ui.add_space(2.0);
        let filter = self.filters.layer.trim().to_lowercase();
        // The list scrolls inside the panel: the rows never grow over the
        // status panel under it.
        egui::ScrollArea::vertical()
            .id_salt("layer-list")
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // One flat list in board order: the layer type is a column, not
                // a heading, and grouping by it split the stack the user had
                // just arranged.
                let indices = self
                    .layers
                    .iter()
                    .enumerate()
                    .filter(|(_, layer)| {
                        filter.is_empty() || layer.name.to_lowercase().contains(&filter)
                    })
                    .map(|(index, _)| index)
                    .collect::<Vec<_>>();
                for index in indices {
                    self.layer_row_editor(ui, index);
                    ui.add_space(2.0);
                }
            });
        self.layer_properties(ui);
    }

    /// The panel header: the name, the count and the row actions.
    fn layer_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-data-layers").to_uppercase())
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(fonts::ICON_MINUS)
                    .on_hover_text(self.localizer.tr("action-layer-delete"))
                    .clicked()
                    && let Some(index) = self.active_layer
                    && etcharion_ops::delete_layer(&mut self.board, &mut self.history, index)
                        .is_ok()
                {
                    self.active_layer = None;
                    self.rebuild();
                }
                if ui
                    .small_button(fonts::ICON_PLUS)
                    .on_hover_text(self.localizer.tr("action-layer-add"))
                    .clicked()
                {
                    let index = etcharion_ops::add_layer(
                        &mut self.board,
                        &mut self.history,
                        etcharion_model::LayerType::Graphic,
                    );
                    self.active_layer = Some(index);
                    self.rebuild();
                }
                if ui
                    .small_button(fonts::ICON_PENCIL)
                    .on_hover_text(self.localizer.tr("action-layer-rename"))
                    .clicked()
                {
                    self.renaming = self.active_layer;
                }
                ui.weak(egui::RichText::new(format!("{}", self.layers.len())).size(10.0));
            });
        });
    }

    /// One layer in a single row: visibility, type, name and two colours.
    ///
    /// The type sits left of the name so the stack reads as "what this layer is,
    /// then what it is called", which is the order the sketch uses.
    fn layer_row_editor(&mut self, ui: &mut egui::Ui, index: usize) {
        let Some(row) = self.layers.get(index) else {
            return;
        };
        let name = row.name.clone();
        let ty = row.ty;
        let visible = row.visible;
        let active = self.active_layer == Some(index);
        let colours = self.board.layers[index].colors;
        let flash = colour32(colours.flash);

        ui.horizontal(|ui| {
            if crate::properties::visibility_toggle(ui, flash, visible) {
                self.layers[index].visible = !self.layers[index].visible;
            }

            let mut picked = None;
            egui::ComboBox::from_id_salt(("layer-type", index))
                .selected_text(egui::RichText::new(ty.to_string()).size(9.5))
                .width(112.0)
                .show_ui(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            for candidate in etcharion_model::LayerType::ALL {
                                if ui
                                    .selectable_label(candidate == ty, candidate.to_string())
                                    .clicked()
                                {
                                    picked = Some(candidate);
                                }
                            }
                        });
                });
            if let Some(candidate) = picked
                && etcharion_ops::set_layer_type(
                    &mut self.board,
                    &mut self.history,
                    index,
                    candidate,
                )
                .is_ok()
            {
                self.rebuild();
            }

            if self.renaming == Some(index)
                && let Some(row) = self.layers.get_mut(index)
            {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut row.name)
                        .desired_width(110.0)
                        .hint_text(self.localizer.tr("action-layer-rename")),
                );
                if response.lost_focus() {
                    let name = row.name.clone();
                    self.renaming = None;
                    let side = self.board.layers[index].side;
                    let kind = self.board.layers[index].kind();
                    if etcharion_ops::set_layer_properties(
                        &mut self.board,
                        &mut self.history,
                        index,
                        &name,
                        kind,
                        side,
                    )
                    .is_ok()
                    {
                        self.rebuild();
                    }
                }
            } else {
                let text = egui::RichText::new(&name).size(11.5);
                let text = if visible {
                    text
                } else {
                    text.color(egui::Color32::from_gray(120))
                };
                if ui
                    .add(
                        egui::Button::new(text)
                            .selected(active)
                            .frame_when_inactive(false),
                    )
                    .clicked()
                {
                    self.active_layer = Some(index);
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut draw = colour32(self.board.layers[index].colors.draw);
                if ui
                    .color_edit_button_srgba(&mut draw)
                    .on_hover_text(self.localizer.tr("layer-draw-colour"))
                    .changed()
                {
                    self.board.layers[index].colors.draw = rgba(draw);
                    self.cursor.colours_dirty = true;
                }
                let mut flash = colour32(self.board.layers[index].colors.flash);
                if ui
                    .color_edit_button_srgba(&mut flash)
                    .on_hover_text(self.localizer.tr("layer-flash-colour"))
                    .changed()
                {
                    self.board.layers[index].colors.flash = rgba(flash);
                    self.cursor.colours_dirty = true;
                }
            });
        });
    }
}

/// A stored layer colour as an egui colour.
fn colour32(colour: [u8; 4]) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(colour[0], colour[1], colour[2], colour[3])
}

/// An egui colour as a stored layer colour.
fn rgba(colour: egui::Color32) -> [u8; 4] {
    colour.to_srgba_unmultiplied()
}
