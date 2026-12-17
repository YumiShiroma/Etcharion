//! One layer row: visibility, type, name and the two colour swatches.
//!
//! The row is the interaction surface of the data table: a click picks the
//! layer, Shift and Ctrl widen the pick, a double click shows it alone, and the
//! grip drags it through the stack. The code lives beside the table, not in the
//! panel module, so the panel file stays readable.

use super::*;

/// The lock button's column, in points.
const LOCK_WIDTH: f32 = 14.0;

impl Shell {
    /// One layer in a single row: visibility, type, name and two colours.
    ///
    /// The type sits left of the name so the stack reads as "what this layer is,
    /// then what it is called", which is the order the sketch uses.
    pub(super) fn layer_row_editor(&mut self, ui: &mut egui::Ui, index: usize) -> egui::Rect {
        let Some(row) = self.layers.get(index) else {
            return egui::Rect::NOTHING;
        };
        let name = row.name.clone();
        let ty = row.ty;
        let visible = row.visible;
        let active = self.active_layer == Some(index);
        let Some(colours) = row_layer(&self.board, index).map(|layer| layer.colors) else {
            // The row outlived its board layer (a stale plan); draw nothing
            // rather than index past the stack.
            return egui::Rect::NOTHING;
        };
        let flash = colour32(colours.flash);
        // The row itself is the target: a click selects, a double click shows or
        // hides, a drag reorders, and the body, the grip and the name all answer
        // it. The row is registered before its own widgets, so the type combo
        // and the colour buttons keep their clicks.
        // The scrollbar eats the right edge of the content area: a row that used
        // the whole width had its colour buttons and its frame cut by it.
        let spec = layer_row::RowSpec {
            id: egui::Id::new(("layer-row", index)),
            theme: self.theme,
            dot: flash,
            visible,
            name: &name,
            picked: self.layer_selection.contains(&index),
            trailing: layer_row::RowTrailing {
                colours: self.layout.layer_colours,
                objects: self.layout.layer_objects,
            },
        };
        let scaffold = layer_row::row_scaffold(ui, spec, |ui, columns, trailing, clicked| {
            if clicked {
                let targets =
                    if self.layer_selection.contains(&index) && self.layer_selection.len() > 1 {
                        self.layer_selection.iter().copied().collect::<Vec<_>>()
                    } else {
                        vec![index]
                    };
                let next = !self.layers[index].visible;
                for target in targets {
                    if let Some(row) = self.layers.get_mut(target) {
                        row.visible = next;
                    }
                }
                self.cursor.layer_solo = None;
                self.remember_layer_visibility();
            }

            self.layer_type_picker(ui, index, ty, columns.ty);
            self.layer_lock_button(ui, index);
            let gap = ui.spacing().item_spacing.x;
            let name_width = (columns.name - LOCK_WIDTH - gap).max(0.0);
            let name_rect = if self.layer_rename_field(ui, index, name_width) {
                egui::Rect::NOTHING
            } else {
                let text = egui::RichText::new(&name).size(11.5);
                let text = if visible {
                    text
                } else {
                    text.color(egui::Color32::from_gray(120))
                };
                // A plain label leaves the clicks to the row interaction; the
                // active row is framed, not filled, so the colours and the
                // visibility dot keep their contrast.
                layer_name_cell(ui, &name, text, name_width).rect
            };

            self.layer_row_trailing(ui, index, trailing.colours, trailing.objects);
            name_rect
        });
        if scaffold.gestures.clicked {
            let (shift, toggle) = ui.input(|input| {
                (
                    input.modifiers.shift,
                    input.modifiers.command || input.modifiers.ctrl,
                )
            });
            let (selection, anchor) = layer_selection_after(
                &self.layer_selection,
                self.layer_anchor,
                index,
                shift,
                toggle,
            );
            self.layer_selection = selection;
            self.layer_anchor = anchor;
            self.active_layer = if self.layer_selection.contains(&index) {
                Some(index)
            } else {
                self.layer_selection.iter().next_back().copied()
            };
        }
        if scaffold.gestures.double_clicked {
            self.solo_layer(index);
        }
        if scaffold.gestures.drag_started {
            self.cursor.drag_row = Some(StackRow::Layer(index));
        }
        if active {
            ui.painter().rect_stroke(
                scaffold.rect.shrink(0.5),
                egui::CornerRadius::same(4),
                egui::Stroke::new(1.0, self.theme.accent_line()),
                egui::StrokeKind::Inside,
            );
        }
        scaffold.rect
    }

    /// The closed/open padlock that locks the layer against editing.
    fn layer_lock_button(&mut self, ui: &mut egui::Ui, index: usize) {
        let locked = self.layer_locked(index);
        let (glyph, key, colour) = if locked {
            (fonts::ICON_LOCK, "layer-unlock-hint", self.theme.warn())
        } else {
            (
                fonts::ICON_UNLOCK,
                "layer-lock-hint",
                self.theme.text_tertiary(),
            )
        };
        let hint = self.localizer.tr(key);
        let response = ui
            .add_sized(
                [LOCK_WIDTH, 18.0],
                egui::Button::new(egui::RichText::new(glyph).size(10.5).color(colour)).frame(false),
            )
            .on_hover_text(hint);
        if response.clicked() {
            self.set_layer_locked(index, !locked);
        }
    }

    /// The object count and the two swatches at a layer row's right edge.
    ///
    /// The fixed columns are placed from the right, so whatever room the name
    /// did or did not take cannot move them: the swatches keep the row's right
    /// edge in every panel width.
    pub(super) fn layer_row_trailing(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        show_colours: bool,
        show_objects: bool,
    ) {
        if !show_colours && !show_objects {
            return;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if show_colours {
                self.layer_colour_buttons(ui, index);
            }
            if show_objects {
                let objects = self.layers[index].objects;
                let text = format!("{objects}");
                let mut cell = crate::panels::table_rows::cell(ui, layer_row::OBJECTS_WIDTH, 20.0);
                cell.add(
                    egui::Label::new(
                        egui::RichText::new(&text)
                            .size(10.5)
                            .monospace()
                            .color(self.theme.text_tertiary()),
                    )
                    .truncate(),
                )
                .on_hover_text(text);
            }
        });
    }

    /// The type combo for one row, and the layer-type change it makes.
    pub(super) fn layer_type_picker(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        ty: etcharion_model::LayerType,
        width: f32,
    ) {
        let mut picked = None;
        // The picker is a fixed column: the cell keeps the width even when the
        // selected type is longer than a narrow panel can show, and the label
        // truncates inside it instead of pushing the name and the swatches.
        let mut cell = crate::panels::table_rows::cell(ui, width, 20.0);
        egui::ComboBox::from_id_salt(("layer-type", index))
            .selected_text(
                egui::RichText::new(crate::object_info::layer_type_name(&self.localizer, ty))
                    .size(10.5),
            )
            .width(width)
            .wrap_mode(egui::TextWrapMode::Truncate)
            .show_ui(&mut cell, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for candidate in etcharion_model::LayerType::ALL {
                            if ui
                                .selectable_label(
                                    candidate == ty,
                                    crate::object_info::layer_type_name(&self.localizer, candidate),
                                )
                                .clicked()
                            {
                                picked = Some(candidate);
                            }
                        }
                    });
            })
            .response
            .on_hover_text(crate::object_info::layer_type_name(&self.localizer, ty));
        if let Some(candidate) = picked {
            if self.refuse_locked(index) {
                return;
            }
            if !self.panel_read_only()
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
        }
    }

    /// The rename field for a row, when that row is being renamed.
    ///
    /// Returns whether it drew: the caller draws the plain name otherwise.
    pub(super) fn layer_rename_field(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        width: f32,
    ) -> bool {
        if self.renaming != Some(index) {
            return false;
        }
        let Some(row) = self.layers.get_mut(index) else {
            return false;
        };
        let response = ui.add(
            egui::TextEdit::singleline(&mut row.name)
                .desired_width(width)
                .hint_text(self.localizer.tr("action-layer-rename")),
        );
        // The row is searched by its stored lowercase name, so typing a new one
        // updates it without waiting for the rebuild.
        row.name_lower = row.name.to_lowercase();
        if response.lost_focus() {
            let name = row.name.clone();
            self.renaming = None;
            let Some((side, kind)) =
                row_layer(&self.board, index).map(|layer| (layer.side, layer.kind()))
            else {
                // The row outlived its board layer; keep the field open rather
                // than renaming a layer that is no longer there.
                return true;
            };
            if self.refuse_locked(index) {
                return true;
            }
            if !self.panel_read_only()
                && etcharion_ops::set_layer_properties(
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
        true
    }

    /// The two colour buttons on the right of a row.
    ///
    /// They are added to the row's right-to-left layout, draw first so it sits
    /// at the outer edge. A colour lands on the layer, on the canvas and in the
    /// history at once: the scene is patched in place, only the layer's
    /// vertices are rewritten on the GPU, and the picker's frames fold into one
    /// undo step. Nothing here scans, rebuilds or re-runs the board.
    pub(super) fn layer_colour_buttons(&mut self, ui: &mut egui::Ui, index: usize) {
        let Some(layer) = self.board.layers.get(index) else {
            return;
        };
        layer_row::fit_row_swatch(ui);
        let stored = layer.colors;
        if self.layer_locked(index) {
            let hint = self.localizer.tr("layer-locked-action");
            let mut draw = colour32(stored.draw);
            let mut flash = colour32(stored.flash);
            ui.add_enabled_ui(false, |ui| {
                ui.color_edit_button_srgba(&mut draw)
                    .on_hover_text(hint.as_str());
                ui.color_edit_button_srgba(&mut flash)
                    .on_hover_text(hint.as_str());
            });
            return;
        }
        // A picker reports every frame of a drag; the frames belong to the step
        // the drag began, so they are coalesced while the pointer is down.
        let coalesce = self.colour_coalesce(ui);
        let mut draw = colour32(stored.draw);
        let mut changed = ui
            .color_edit_button_srgba(&mut draw)
            .on_hover_text(self.localizer.tr("layer-draw-colour"))
            .changed();
        let mut flash = colour32(stored.flash);
        changed |= ui
            .color_edit_button_srgba(&mut flash)
            .on_hover_text(self.localizer.tr("layer-flash-colour"))
            .changed();
        if changed {
            let colours = etcharion_model::LayerColors {
                flash: rgba(flash),
                draw: rgba(draw),
            };
            self.apply_layer_colours(&[(index, colours)], coalesce);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;

    #[test]
    fn a_row_swatch_sits_inside_the_row_outline() {
        let mut harness = Harness::new_ui_state(
            |ui, state: &mut (Vec<egui::Rect>, egui::Rect)| {
                crate::Theme::Dark.apply(ui.ctx());
                ui.set_width(340.0);
                let theme = crate::Theme::Dark;
                let spec = layer_row::RowSpec {
                    id: egui::Id::new("probe-row"),
                    theme,
                    dot: egui::Color32::RED,
                    visible: true,
                    name: "Top",
                    picked: false,
                    trailing: layer_row::RowTrailing {
                        colours: true,
                        objects: true,
                    },
                };
                let mut local = Vec::new();
                let scaffold =
                    layer_row::row_scaffold(ui, spec, |ui, columns, _trailing, _clicked| {
                        let name_rect = layer_name_cell(
                            ui,
                            "Top",
                            egui::RichText::new("Top").size(11.5),
                            columns.name,
                        )
                        .rect;
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            layer_row::fit_row_swatch(ui);
                            let mut draw = egui::Color32::RED;
                            let r1 = ui.color_edit_button_srgba(&mut draw);
                            let mut flash = egui::Color32::BLUE;
                            let r2 = ui.color_edit_button_srgba(&mut flash);
                            local.push(r1.rect);
                            local.push(r2.rect);
                        });
                        name_rect
                    });
                state.0 = local;
                state.1 = scaffold.rect;
            },
            (Vec::new(), egui::Rect::NOTHING),
        );
        harness.run();
        let (swatches, row) = harness.state();
        for swatch in swatches {
            assert!(swatch.top() >= row.top() && swatch.bottom() <= row.bottom());
            let top = swatch.top() - row.top();
            let bottom = row.bottom() - swatch.bottom();
            assert!(
                (top - bottom).abs() <= 0.5,
                "swatch is off centre: {top} / {bottom}"
            );
        }
    }
}
