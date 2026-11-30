//! The layer list panel.
//!
//! The table follows the sketch: a header with add, delete and rename, and one
//! row per layer with its name, its type from the 44-word vocabulary, and the
//! two colours it draws with — a flash colour and a draw colour, because a pad
//! and the trace that reaches it are both copper.

use crate::stack_order::stack_rows;

use crate::*;

/// The question the minus button asks before a layer goes.
///
/// It names the layer and how many objects go with it: a one-point glyph is not
/// a place for a delete that takes a whole layer and its artwork on one click.
pub(crate) fn layer_delete_question(localizer: &Localizer, name: &str, count: usize) -> String {
    localizer.tr_args(
        "layer-delete-confirm",
        &[("name", name.to_owned()), ("count", count.to_string())],
    )
}

/// What the status line says after a confirmed layer delete.
pub(crate) fn layer_delete_report(localizer: &Localizer, name: &str, count: usize) -> String {
    localizer.tr_args(
        "layer-delete-done",
        &[("name", name.to_owned()), ("count", count.to_string())],
    )
}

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
        let stencil = self.mode == Mode::Stencil;
        let (top_count, bottom_count) = self.part_counts();
        let kind = self.localizer.tr("layer-kind-parts").to_lowercase();
        let matches =
            |name: &str| filter.is_empty() || name.contains(&filter) || kind.contains(&filter);
        // Stencil is about the paste: a part frame is not board data and has no
        // row there, so neither overlay is drawn or listed in that mode.
        let top_parts = !stencil
            && top_count > 0
            && matches(&self.localizer.tr("view-top-parts").to_lowercase());
        let bottom_parts = !stencil
            && bottom_count > 0
            && matches(&self.localizer.tr("view-bottom-parts").to_lowercase());
        let allowed = self
            .layers
            .iter()
            .map(|layer| {
                (!stencil || layer.on_stencil())
                    && (filter.is_empty() || layer.name_lower.contains(&filter))
            })
            .collect::<Vec<_>>();
        let plan = stack_rows(
            &self.layers,
            top_parts,
            bottom_parts,
            self.layout.parts_order,
        );
        // The board outline is the cut edge, not a search hit: its row stays
        // while the name filter narrows the stack. Every mode that lists it —
        // CAM, DFM and Panel as part of the stack, Stencil because the paste is
        // aligned to the board it is cut for — keeps it that way.
        let outline = crate::stack_order::outline_rows(&plan, &self.layers)
            .into_iter()
            .find_map(|row| match row {
                StackRow::Layer(index) => Some(index),
                StackRow::TopParts | StackRow::BottomParts => None,
            });
        let mut rows: Vec<(StackRow, egui::Rect)> = Vec::new();
        // The list scrolls inside the panel: the rows never grow over the
        // status panel under it.
        egui::ScrollArea::vertical()
            .id_salt("layer-list")
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // One flat list in board order: the layer type is a column, not
                // a heading, and grouping by it split the stack the user had
                // just arranged. The part rows are rows like any other: they
                // carry the same columns and move by the same grip.
                for entry in &plan {
                    match *entry {
                        StackRow::Layer(index) => {
                            let shown = allowed.get(index).copied().unwrap_or(false);
                            let border = outline == Some(index);
                            if !shown && !border {
                                continue;
                            }
                            let rect = self.layer_row_editor(ui, index);
                            rows.push((*entry, rect));
                        }
                        StackRow::TopParts => {
                            let rect = self.part_layer_row(ui, true, top_count);
                            rows.push((*entry, rect));
                        }
                        StackRow::BottomParts => {
                            let rect = self.part_layer_row(ui, false, bottom_count);
                            rows.push((*entry, rect));
                        }
                    }
                    ui.add_space(2.0);
                }
            });

        // A row is moved by dragging its grip: the drop lands on whichever row
        // the pointer is over, and the stack plan, the board and the layout's
        // part anchors are rearranged together. A layer move is one undo step;
        // a part row only changes the layout.
        if let Some(from) = self.cursor.drag_row {
            let pointer = ui.ctx().pointer_latest_pos();
            self.cursor.drop_row = crate::stack_order::drop_target(&rows, pointer);
            if let Some(target) = self.cursor.drop_row
                && let Some((_, rect)) = rows.iter().find(|(row, _)| *row == target)
            {
                ui.painter().rect_stroke(
                    rect.expand(1.0),
                    egui::CornerRadius::same(3),
                    egui::Stroke::new(1.5, self.theme.accent()),
                    egui::StrokeKind::Outside,
                );
            }
            if ui.ctx().input(|input| input.pointer.any_released()) {
                let dropped = self.cursor.drop_row;
                self.cursor.drag_row = None;
                self.cursor.drop_row = None;
                self.drop_stack_row(&plan, from, dropped);
            }
        }

        self.layer_properties(ui);
    }

    /// Applies a dropped row to the board and the layout together.
    ///
    /// The plan is the full stack, not only the rows the filter left on
    /// screen, so a move through a filtered list still has one well-defined
    /// answer. A failed layer move leaves the layout untouched; a part row
    /// changes only the layout's part order, and the end of the frame writes
    /// it once like every other setting.
    fn drop_stack_row(&mut self, plan: &[StackRow], from: StackRow, to: Option<StackRow>) {
        let Some((from, to)) = crate::stack_order::drag_move(from, to) else {
            return;
        };
        if self.panel_read_only() {
            return;
        }
        let Some(from_pos) = plan.iter().position(|row| *row == from) else {
            return;
        };
        let Some(to_pos) = plan.iter().position(|row| *row == to) else {
            return;
        };
        let Some(step) =
            crate::stack_order::move_row(plan, from_pos, to_pos, self.layout.parts_order)
        else {
            return;
        };
        if let Some((layer, target)) = step.layer {
            if etcharion_ops::move_layer(&mut self.board, &mut self.history, layer, target).is_err()
            {
                return;
            }
            self.active_layer = Some(target);
            self.rebuild();
        }
        self.layout.parts_order = step.order;
    }

    /// How many placed parts are on each side.
    fn part_counts(&self) -> (usize, usize) {
        self.board
            .components
            .iter()
            .fold((0, 0), |counts, component| {
                if component.side == etcharion_model::LayerSide::Bottom {
                    (counts.0, counts.1 + 1)
                } else {
                    (counts.0 + 1, counts.1)
                }
            })
    }

    /// One part layer in the stack: the same row a copper layer draws.
    ///
    /// The row is not a board layer and is never written: the type cell names
    /// the overlay and its side instead of a pickable layer type, the swatches
    /// paint the overlay's own colours, and the grip moves it through the stack
    /// like any other row. Both swatches matter: the frame is the draw colour,
    /// the centroid crosshair the flash colour.
    fn part_layer_row(&mut self, ui: &mut egui::Ui, top: bool, count: usize) -> egui::Rect {
        let side = layer_row::part_side(top);
        let name = self.localizer.tr(side.name_key);
        let kind = self.localizer.tr("layer-kind-parts");
        let side_word = self.localizer.tr(side.side_key);
        let label = format!("{kind} · {side_word}");
        let mut visible = (side.shown)(&self.layout);
        let was = visible;
        let spec = layer_row::RowSpec {
            id: egui::Id::new(("part-row", top)),
            theme: self.theme,
            dot: self.theme.accent(),
            visible,
            name: &name,
            trailing: layer_row::RowTrailing {
                colours: self.layout.layer_colours,
                objects: self.layout.layer_objects,
            },
        };
        let scaffold = layer_row::row_scaffold(ui, spec, |ui, columns, trailing, clicked| {
            if clicked {
                visible = !visible;
            }
            // The type column is a combo with one entry: the chevron and
            // the cell are there because the row is a row, and the single
            // entry says there is no board type to pick.
            let mut cell = super::table_rows::cell(ui, columns.ty, 20.0);
            egui::ComboBox::from_id_salt(("part-type", top))
                .selected_text(egui::RichText::new(&label).size(9.5))
                .width(columns.ty)
                .wrap_mode(egui::TextWrapMode::Truncate)
                .show_ui(&mut cell, |ui| {
                    let _ = ui.selectable_label(true, &kind);
                })
                .response
                .on_hover_text(&label);
            let text = egui::RichText::new(&name).size(11.5);
            let text = if visible {
                text
            } else {
                text.color(egui::Color32::from_gray(120))
            };
            let name_rect = layer_name_cell(ui, &name, text, columns.name).rect;
            self.part_row_trailing(ui, top, count, trailing.colours, trailing.objects);
            name_rect
        });
        (side.set_shown)(&mut self.layout, visible);
        if was != visible {
            self.refresh_overlay();
        }
        if scaffold.gestures.drag_started {
            self.cursor.drag_row = Some(side.row);
        }
        scaffold.rect
    }

    /// The object count and the two swatches at a part row's right edge.
    ///
    /// They are added right to left on the same columns a layer row uses, so
    /// the draw swatch keeps the outer edge in either row.
    fn part_row_trailing(
        &mut self,
        ui: &mut egui::Ui,
        top: bool,
        count: usize,
        show_colours: bool,
        show_objects: bool,
    ) {
        if !show_colours && !show_objects {
            return;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if show_colours {
                self.part_colour_buttons(ui, top);
            }
            if show_objects {
                let text = format!("{count}");
                let mut cell = super::table_rows::cell(ui, layer_row::OBJECTS_WIDTH, 20.0);
                cell.add(
                    egui::Label::new(
                        egui::RichText::new(&text)
                            .size(9.5)
                            .monospace()
                            .color(self.theme.text_tertiary()),
                    )
                    .truncate(),
                )
                .on_hover_text(text);
            }
        });
    }

    /// The two colour buttons of one part overlay, side by side as on a layer.
    ///
    /// The colours live in the layout, not on the board: a part frame is a
    /// view, so a hue is a preference rather than an undoable edit of the
    /// artwork. Changing one repaints the overlay's world-space lines.
    fn part_colour_buttons(&mut self, ui: &mut egui::Ui, top: bool) {
        let stored = self.part_colours(top);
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
            if top {
                self.layout.top_parts_colours = colours;
            } else {
                self.layout.bottom_parts_colours = colours;
            }
            self.refresh_overlay();
        }
    }

    /// The stencil frame's row in the Stencil layer list.
    ///
    /// It is a row of this list, not a board layer: its type cell names the
    /// tooling, its name is the frame's, and its dot takes the frame off the
    /// canvas and out of the stencil export together. The row never enters the
    /// stack plan, so no drag or edit command can reach it.
    fn stencil_frame_row(&mut self, ui: &mut egui::Ui) -> egui::Rect {
        let Some(entry) = self.current_frame() else {
            return egui::Rect::NOTHING;
        };
        let name = entry.name.clone();
        let objects = entry.counts().map_or(0, |(segments, arcs)| segments + arcs);
        let mut visible = self.layout.show_stencil_frame;
        let was = visible;
        let dot = colour32(self.layout.stencil_frame_colours.flash);
        let spec = layer_row::RowSpec {
            id: egui::Id::new("stencil-frame-row"),
            theme: self.theme,
            dot,
            visible,
            name: &name,
            trailing: layer_row::RowTrailing {
                colours: self.layout.layer_colours,
                objects: self.layout.layer_objects,
            },
        };
        let scaffold = layer_row::row_scaffold(ui, spec, |ui, columns, trailing, clicked| {
            if clicked {
                visible = !visible;
            }
            let label = self.localizer.tr("panel-frame");
            let mut cell = super::table_rows::cell(ui, columns.ty, 20.0);
            egui::ComboBox::from_id_salt("stencil-frame-type")
                .selected_text(egui::RichText::new(&label).size(9.5))
                .width(columns.ty)
                .wrap_mode(egui::TextWrapMode::Truncate)
                .show_ui(&mut cell, |ui| {
                    let _ = ui.selectable_label(true, &label);
                })
                .response
                .on_hover_text(&label);
            let text = egui::RichText::new(&name).size(11.5);
            let text = if visible {
                text
            } else {
                text.color(egui::Color32::from_gray(120))
            };
            let name_rect = layer_name_cell(ui, &name, text, columns.name).rect;
            self.frame_row_trailing(ui, objects, trailing.colours, trailing.objects);
            name_rect
        });
        if was != visible {
            self.layout.show_stencil_frame = visible;
        }
        scaffold.rect
    }

    /// The count and the two swatches at the frame row's right edge.
    fn frame_row_trailing(
        &mut self,
        ui: &mut egui::Ui,
        count: usize,
        show_colours: bool,
        show_objects: bool,
    ) {
        if !show_colours && !show_objects {
            return;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if show_colours {
                self.frame_colour_buttons(ui);
            }
            if show_objects {
                let text = format!("{count}");
                let mut cell = super::table_rows::cell(ui, layer_row::OBJECTS_WIDTH, 20.0);
                cell.add(
                    egui::Label::new(
                        egui::RichText::new(&text)
                            .size(9.5)
                            .monospace()
                            .color(self.theme.text_tertiary()),
                    )
                    .truncate(),
                )
                .on_hover_text(text);
            }
        });
    }

    /// The frame's two colours: a preference, not a board edit.
    fn frame_colour_buttons(&mut self, ui: &mut egui::Ui) {
        let stored = self.layout.stencil_frame_colours;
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
            self.layout.stencil_frame_colours = etcharion_model::LayerColors {
                flash: rgba(flash),
                draw: rgba(draw),
            };
        }
    }

    /// The panel header: the name, the count and the row actions.
    fn layer_header(&mut self, ui: &mut egui::Ui) {
        if let Some(index) = self.ui.layer_delete {
            self.layer_delete_row(ui, index);
            return;
        }
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-data-layers").to_uppercase())
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button(fonts::ICON_COLUMNS, |ui| {
                    ui.checkbox(
                        &mut self.layout.layer_types,
                        self.localizer.tr("layer-col-type"),
                    );
                    ui.checkbox(
                        &mut self.layout.layer_colours,
                        self.localizer.tr("layer-col-colours"),
                    );
                    ui.checkbox(
                        &mut self.layout.layer_side,
                        self.localizer.tr("layer-col-side"),
                    );
                    ui.checkbox(
                        &mut self.layout.layer_objects,
                        self.localizer.tr("layer-col-objects"),
                    );
                })
                .response
                .on_hover_text(self.localizer.tr("layer-columns"));
                if ui
                    .small_button(fonts::ICON_MINUS)
                    .on_hover_text(self.localizer.tr("action-layer-delete"))
                    .clicked()
                    && let Some(index) = self.active_layer
                    && !self.panel_read_only()
                {
                    self.ui.layer_delete = Some(index);
                }
                if ui
                    .small_button(fonts::ICON_PLUS)
                    .on_hover_text(self.localizer.tr("action-layer-add"))
                    .clicked()
                    && !self.panel_read_only()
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
                if ui
                    .small_button(fonts::ICON_EYE_OFF)
                    .on_hover_text(self.localizer.tr("action-layers-hide-all"))
                    .clicked()
                {
                    for row in &mut self.layers {
                        row.visible = false;
                    }
                    self.cursor.layer_solo = None;
                    self.remember_layer_visibility();
                }
                if ui
                    .small_button(fonts::ICON_EYE)
                    .on_hover_text(self.localizer.tr("action-layers-show-all"))
                    .clicked()
                {
                    for row in &mut self.layers {
                        row.visible = true;
                    }
                    self.cursor.layer_solo = None;
                    self.remember_layer_visibility();
                }
                // The count is board layers — the data the files hold. The two
                // part overlays are views of components and never add to it.
                let count = crate::stack_order::file_layer_count(&self.layers);
                ui.weak(egui::RichText::new(format!("{count}")).size(10.0));
                self.help_link(ui, windows::HelpTopic::Cam);
            });
        });
    }

    /// The minus button's question: the layer's name and its object count.
    ///
    /// The answer is a row, not a window: `Delete` removes the layer and every
    /// object on it as one undo step, `Cancel` leaves the board alone.
    fn layer_delete_row(&mut self, ui: &mut egui::Ui, index: usize) {
        let Some(row) = self.layers.get(index) else {
            self.ui.layer_delete = None;
            return;
        };
        let name = row.name.clone();
        let count = row.objects;
        let question = layer_delete_question(&self.localizer, &name, count);
        let mut confirmed = false;
        let mut cancelled = false;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(question)
                    .size(10.0)
                    .color(self.theme.warn()),
            );
            if ui
                .small_button(self.localizer.tr("action-delete"))
                .clicked()
            {
                confirmed = true;
            }
            if ui.small_button(self.localizer.tr("cancel")).clicked() {
                cancelled = true;
            }
        });
        if confirmed && !self.panel_read_only() {
            match etcharion_ops::delete_layer(&mut self.board, &mut self.history, index) {
                Ok(()) => {
                    self.active_layer = None;
                    self.saved = Some(layer_delete_report(&self.localizer, &name, count));
                    self.rebuild();
                }
                Err(error) => self.saved = Some(error.to_string()),
            }
        }
        if confirmed || cancelled {
            self.ui.layer_delete = None;
        }
    }

    /// The list Stencil shows, without reordering: the copper sides and the
    /// paste masks that share their sides, so a paste row is edited — and made
    /// the drawing layer — exactly like the copper row above it.
    pub(crate) fn stencil_layers(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.separator();
        ui.strong(self.localizer.tr("panel-layers"));
        let indices = layer_row::stencil_indices(&self.layers);
        // The frame sits where the mockup puts it: after the paste rows and
        // before the board outline.
        let outline = indices.iter().copied().find(|index| {
            self.layers
                .get(*index)
                .is_some_and(layer_row::LayerRow::is_outline)
        });
        egui::ScrollArea::vertical()
            .id_salt("stencil-layers")
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut drew_frame = false;
                for index in indices {
                    if outline == Some(index) {
                        self.stencil_frame_row(ui);
                        drew_frame = true;
                        ui.add_space(2.0);
                    }
                    self.layer_row_editor(ui, index);
                    ui.add_space(2.0);
                }
                if !drew_frame {
                    self.stencil_frame_row(ui);
                }
            });
        // Dragging is for the CAM stack; Stencil does not reorder.
        self.cursor.drag_row = None;
        self.cursor.drop_row = None;
    }

    /// What a double click on a layer does: isolate it, add it, or step back.
    ///
    /// The rule is pure and lives in `layer_row::double_click_visibility`; this
    /// only applies its answer to the rows.
    fn solo_layer(&mut self, index: usize) {
        let visible = self
            .layers
            .iter()
            .map(|row| row.visible)
            .collect::<Vec<_>>();
        let (next, restore) =
            layer_row::double_click_visibility(&visible, index, self.cursor.layer_solo.as_deref());
        for (row, on) in self.layers.iter_mut().zip(next) {
            row.visible = on;
        }
        self.cursor.layer_solo = restore;
        self.remember_layer_visibility();
    }

    /// One layer in a single row: visibility, type, name and two colours.
    ///
    /// The type sits left of the name so the stack reads as "what this layer is,
    /// then what it is called", which is the order the sketch uses.
    fn layer_row_editor(&mut self, ui: &mut egui::Ui, index: usize) -> egui::Rect {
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
            trailing: layer_row::RowTrailing {
                colours: self.layout.layer_colours,
                objects: self.layout.layer_objects,
            },
        };
        let scaffold = layer_row::row_scaffold(ui, spec, |ui, columns, trailing, clicked| {
            if clicked {
                self.layers[index].visible = !self.layers[index].visible;
                self.cursor.layer_solo = None;
                self.remember_layer_visibility();
            }

            self.layer_type_picker(ui, index, ty, columns.ty);

            let name_rect = if self.layer_rename_field(ui, index, columns.name) {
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
                layer_name_cell(ui, &name, text, columns.name).rect
            };

            self.layer_row_trailing(ui, index, trailing.colours, trailing.objects);
            name_rect
        });
        if scaffold.gestures.clicked {
            self.active_layer = Some(index);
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

    /// The object count and the two swatches at a layer row's right edge.
    ///
    /// The fixed columns are placed from the right, so whatever room the name
    /// did or did not take cannot move them: the swatches keep the row's right
    /// edge in every panel width.
    fn layer_row_trailing(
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
                let mut cell = super::table_rows::cell(ui, layer_row::OBJECTS_WIDTH, 20.0);
                cell.add(
                    egui::Label::new(
                        egui::RichText::new(&text)
                            .size(9.5)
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
    fn layer_type_picker(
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
        let mut cell = super::table_rows::cell(ui, width, 20.0);
        egui::ComboBox::from_id_salt(("layer-type", index))
            .selected_text(egui::RichText::new(ty.to_string()).size(9.5))
            .width(width)
            .wrap_mode(egui::TextWrapMode::Truncate)
            .show_ui(&mut cell, |ui| {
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
            })
            .response
            .on_hover_text(ty.to_string());
        if let Some(candidate) = picked
            && !self.panel_read_only()
            && etcharion_ops::set_layer_type(&mut self.board, &mut self.history, index, candidate)
                .is_ok()
        {
            self.rebuild();
        }
    }

    /// The rename field for a row, when that row is being renamed.
    ///
    /// Returns whether it drew: the caller draws the plain name otherwise.
    fn layer_rename_field(&mut self, ui: &mut egui::Ui, index: usize, width: f32) -> bool {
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
    fn layer_colour_buttons(&mut self, ui: &mut egui::Ui, index: usize) {
        let Some(layer) = self.board.layers.get(index) else {
            return;
        };
        let stored = layer.colors;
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

/// A name drawn in the column its row leaves it.
///
/// The box is exactly `width` wide, so a long name truncates with the label's
/// ellipsis and the swatches after it keep their place; the hover names the
/// whole thing. An empty name still gets its box, so the columns of the rows
/// below do not move. The layer stack and a Preferences card title share it.
pub(crate) fn layer_name_cell(
    ui: &mut egui::Ui,
    name: &str,
    text: egui::RichText,
    width: f32,
) -> egui::Response {
    let mut cell = super::table_rows::cell(ui, width, 20.0);
    cell.add(egui::Label::new(text).truncate().selectable(false))
        .on_hover_text(name);
    // The whole column, not only the glyphs: the row's drag area is the cell.
    cell.response()
}

/// The board layer a row stands for, or nothing when the plan is stale.
///
/// A plan is built from the rows at the top of the frame, but the board can
/// move underneath it — an undo, a load, a layer removed in another window —
/// and leave an index past the stack. Every lookup by index refuses instead of
/// indexing, so a stale row draws nothing rather than panicking.
fn row_layer(board: &etcharion_model::Board, index: usize) -> Option<&etcharion_model::Layer> {
    board.layers.get(index)
}

/// A stored layer colour as an egui colour.
pub(crate) fn colour32(colour: [u8; 4]) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(colour[0], colour[1], colour[2], colour[3])
}

/// An egui colour as a stored layer colour.
pub(crate) fn rgba(colour: egui::Color32) -> [u8; 4] {
    colour.to_srgba_unmultiplied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stale_row_index_is_refused_instead_of_panicking() {
        let mut board = etcharion_model::Board::new();
        board.push(etcharion_model::Layer::new(
            "F.Cu",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        ));
        assert!(row_layer(&board, 0).is_some(), "the live row resolves");
        assert!(
            row_layer(&board, 1).is_none(),
            "a plan older than the board is refused, not indexed"
        );
    }

    #[test]
    fn a_long_name_truncates_in_its_column_and_an_empty_one_keeps_the_box() {
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui, widths: &mut [f32; 2]| {
                crate::Theme::Dark.apply(ui.ctx());
                let width = 120.0;
                for (slot, name) in widths.iter_mut().zip([
                    "",
                    "a layer name long enough to run out of any sensible panel",
                ]) {
                    let text = egui::RichText::new(name).size(11.5);
                    *slot = layer_name_cell(ui, name, text, width).rect.width();
                }
            },
            [0.0; 2],
        );
        harness.run();
        let widths = *harness.state();
        assert!(
            widths[0] <= 120.5 && widths[1] <= 120.5,
            "a name left its column: {widths:?}"
        );
        assert!(
            widths[1] > widths[0],
            "the long name drew the full column and the empty one no box: {widths:?}"
        );
    }
}

#[cfg(test)]
mod delete_tests {
    use super::*;

    #[test]
    fn the_layer_delete_question_names_the_layer_and_its_objects() {
        let en = Localizer::new("en").expect("the test locale loads");
        let question = layer_delete_question(&en, "top", 11_763);
        assert!(question.contains("\"top\""), "{question}");
        assert!(question.contains("11763"), "{question}");
        assert!(question.ends_with('?'), "{question}");

        let done = layer_delete_report(&en, "top", 11_763);
        assert!(done.contains("\"top\"") && done.contains("11763"), "{done}");
    }

    #[test]
    fn the_russian_question_also_names_the_layer_and_its_objects() {
        let ru = Localizer::new("ru").expect("the test locale loads");
        let question = layer_delete_question(&ru, "top", 11_763);
        assert!(
            question.contains("top") && question.contains("11763"),
            "{question}"
        );
    }
}
