//! The layer list panel.
//!
//! The table follows the sketch: a header with add, delete and rename, and one
//! row per layer with its name, its type from the layer vocabulary, and the
//! two colours it draws with — a flash colour and a draw colour, because a pad
//! and the trace that reaches it are both copper.

use crate::stack_order::stack_rows;

use crate::*;

mod row;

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

/// The picked layers after a click, and where a Shift range now starts.
///
/// A plain click picks one; Ctrl adds or removes one; Shift takes every layer
/// between the anchor and the clicked one, in either direction. The anchor stays
/// where the range began, so dragging a second Shift click widens or narrows the
/// band instead of starting a new one.
fn layer_selection_after(
    current: &std::collections::BTreeSet<usize>,
    anchor: Option<usize>,
    index: usize,
    shift: bool,
    toggle: bool,
) -> (std::collections::BTreeSet<usize>, Option<usize>) {
    if shift && let Some(anchor) = anchor {
        let (low, high) = (anchor.min(index), anchor.max(index));
        return ((low..=high).collect(), Some(anchor));
    }
    if toggle {
        let mut next = current.clone();
        if !next.remove(&index) {
            next.insert(index);
        }
        return (next, Some(index));
    }
    (std::iter::once(index).collect(), Some(index))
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
                self.drop_stack_row(&plan, from, dropped, ui.ctx());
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
    fn drop_stack_row(
        &mut self,
        plan: &[StackRow],
        from: StackRow,
        to: Option<StackRow>,
        ctx: &egui::Context,
    ) {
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
            if self.refuse_locked(layer) {
                return;
            }
            if etcharion_ops::move_layer(&mut self.board, &mut self.history, layer, target).is_err()
            {
                return;
            }
            self.active_layer = Some(target);
            self.layer_selection.clear();
            self.layer_anchor = None;
            self.layer_moved(layer, target);
            ctx.request_repaint();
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
            picked: false,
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
            crate::dropdown(("part-type", top))
                .selected_text(egui::RichText::new(&label).size(10.5))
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

    /// The two colour buttons of one part overlay, side by side as on a layer.
    ///
    /// The colours live in the layout, not on the board: a part frame is a
    /// view, so a hue is a preference rather than an undoable edit of the
    /// artwork. Changing one repaints the overlay's world-space lines.
    fn part_colour_buttons(&mut self, ui: &mut egui::Ui, top: bool) {
        layer_row::fit_row_swatch(ui);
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
            picked: false,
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
            crate::dropdown("stencil-frame-type")
                .selected_text(egui::RichText::new(&label).size(10.5))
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

    /// The frame's two colours: a preference, not a board edit.
    fn frame_colour_buttons(&mut self, ui: &mut egui::Ui) {
        layer_row::fit_row_swatch(ui);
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
        let stencil = self.mode == Mode::Stencil;
        let title = if stencil {
            self.localizer.tr("panel-layers")
        } else {
            self.localizer.tr("panel-data-layers").to_uppercase()
        };
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.panel_hide_button(ui, true);
                ui.menu_button(fonts::ICON_COLUMNS, |ui| {
                    ui.checkbox(
                        &mut self.layout.layer_colours,
                        self.localizer.tr("layer-col-colours"),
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
                    && let Some(index) = self
                        .active_layer
                        .or_else(|| self.layer_selection.iter().next_back().copied())
                    && !self.panel_read_only()
                {
                    if self.refuse_locked(index) {
                        // The locked layer stays; the status names why.
                    } else {
                        self.ui.layer_delete = Some(index);
                    }
                }
                if ui
                    .small_button(fonts::ICON_PLUS)
                    .on_hover_text(self.localizer.tr("action-layer-add"))
                    .clicked()
                    && !self.panel_read_only()
                {
                    let index = self.add_layer_from_header(stencil);
                    self.active_layer = Some(index);
                    self.layer_selection = std::iter::once(index).collect();
                    self.layer_anchor = Some(index);
                    self.rebuild();
                }
                if ui
                    .small_button(fonts::ICON_PENCIL)
                    .on_hover_text(self.localizer.tr("action-layer-rename"))
                    .clicked()
                    && let Some(index) = self.active_layer
                {
                    if self.refuse_locked(index) {
                        // Locked layers keep their name.
                    } else {
                        self.renaming = Some(index);
                    }
                }
                if ui
                    .small_button(fonts::ICON_EYE_OFF)
                    .on_hover_text(self.localizer.tr("action-layers-hide-all"))
                    .clicked()
                {
                    for row in &mut self.layers {
                        if !stencil || row.on_stencil() {
                            row.visible = false;
                        }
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
                        if !stencil || row.on_stencil() {
                            row.visible = true;
                        }
                    }
                    self.cursor.layer_solo = None;
                    self.remember_layer_visibility();
                }
                // The count is board layers — the data the files hold. The two
                // part overlays are views of components and never add to it.
                let count = if stencil {
                    crate::layer_row::stencil_indices(&self.layers).len()
                } else {
                    crate::stack_order::file_layer_count(&self.layers)
                };
                ui.weak(egui::RichText::new(format!("{count}")).size(10.5));
                self.help_link(
                    ui,
                    if stencil {
                        windows::HelpTopic::Stencil
                    } else {
                        windows::HelpTopic::Cam
                    },
                );
            });
        });
    }

    /// Adds the layer the header's plus button makes: paste in Stencil, a
    /// drawing layer in CAM.
    fn add_layer_from_header(&mut self, stencil: bool) -> usize {
        let ty = if stencil {
            etcharion_model::LayerType::PasteMaskTop
        } else {
            etcharion_model::LayerType::Graphic
        };
        let index = etcharion_ops::add_layer(&mut self.board, &mut self.history, ty);
        if stencil && let Some(layer) = self.board.layers.get_mut(index) {
            crate::shell::paint_layer_colours(layer, &self.layout);
        }
        index
    }

    /// The minus button's question: one layer, or the picked set.
    ///
    /// A row answers alone; a press on a picked row asks about every picked
    /// layer, with the objects they carry. `Delete` removes them from the top
    /// down so the indices below keep their places; `Cancel` leaves the board
    /// alone. Each removal is its own undo step.
    fn layer_delete_row(&mut self, ui: &mut egui::Ui, index: usize) {
        if self.layers.get(index).is_none() {
            self.ui.layer_delete = None;
            return;
        }
        let targets: Vec<usize> =
            if self.layer_selection.contains(&index) && self.layer_selection.len() > 1 {
                self.layer_selection
                    .iter()
                    .copied()
                    .filter(|target| self.layers.get(*target).is_some())
                    .collect()
            } else {
                vec![index]
            };
        if let Some(&locked) = targets.iter().find(|target| self.layer_locked(**target)) {
            self.saved = Some(self.layer_locked_note(locked));
            self.ui.layer_delete = None;
            return;
        }
        let count: usize = targets
            .iter()
            .filter_map(|target| self.layers.get(*target))
            .map(|row| row.objects)
            .sum();
        let question = if let [only] = targets.as_slice() {
            let row = &self.layers[*only];
            layer_delete_question(&self.localizer, &row.name, row.objects)
        } else {
            self.localizer.tr_args(
                "layer-delete-many-confirm",
                &[
                    ("layers", targets.len().to_string()),
                    ("count", count.to_string()),
                ],
            )
        };
        let mut confirmed = false;
        let mut cancelled = false;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(question)
                    .size(10.5)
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
            let mut failed = None;
            // Descending: a removal shifts every row above it.
            for &target in targets.iter().rev() {
                if let Err(error) =
                    etcharion_ops::delete_layer(&mut self.board, &mut self.history, target)
                {
                    failed = Some(error.to_string());
                    break;
                }
            }
            match failed {
                None => {
                    self.active_layer = None;
                    self.layer_selection.clear();
                    self.layer_anchor = None;
                    self.saved = Some(if let [only] = targets.as_slice() {
                        let row = &self.layers[*only];
                        layer_delete_report(&self.localizer, &row.name, row.objects)
                    } else {
                        self.localizer.tr_args(
                            "layer-delete-many-done",
                            &[
                                ("layers", targets.len().to_string()),
                                ("count", count.to_string()),
                            ],
                        )
                    });
                    self.rebuild();
                }
                Some(error) => self.saved = Some(error),
            }
        }
        if confirmed || cancelled {
            self.ui.layer_delete = None;
        }
    }

    /// The list Stencil shows: the copper sides, the paste masks that share
    /// their sides and the fiducial layer, so a paste row is edited — and made
    /// the drawing layer — exactly like the copper row above it. Rows drag to
    /// reorder like the CAM stack; the move is one layer move and one undo step.
    pub(crate) fn stencil_layers(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.separator();
        self.layer_header(ui);
        let indices = layer_row::stencil_indices(&self.layers);
        // The frame sits where the mockup puts it: after the paste rows and
        // before the board outline.
        let outline = indices.iter().copied().find(|index| {
            self.layers
                .get(*index)
                .is_some_and(layer_row::LayerRow::is_outline)
        });
        let mut rows: Vec<(StackRow, egui::Rect)> = Vec::new();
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
                    let rect = self.layer_row_editor(ui, index);
                    rows.push((StackRow::Layer(index), rect));
                    ui.add_space(2.0);
                }
                if !drew_frame {
                    self.stencil_frame_row(ui);
                }
            });
        // A grip drag reorders the stack here too. The rows are the Stencil
        // subset, so the drop lands on the row under the pointer and the layer
        // moves to that board index.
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
                if let (StackRow::Layer(from), Some(StackRow::Layer(to))) = (from, dropped)
                    && from != to
                    && !self.panel_read_only()
                {
                    if self.refuse_locked(from) {
                        self.cursor.drop_row = None;
                        return;
                    }
                    match etcharion_ops::move_layer(&mut self.board, &mut self.history, from, to) {
                        Ok(()) => {
                            self.active_layer = Some(to);
                            self.layer_selection.clear();
                            self.layer_anchor = None;
                            self.layer_moved(from, to);
                            ui.ctx().request_repaint();
                        }
                        Err(error) => self.saved = Some(error.to_string()),
                    }
                }
            }
        } else {
            self.cursor.drop_row = None;
        }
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
        let en = crate::test_support::english();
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

#[cfg(test)]
mod selection_tests {
    use super::layer_selection_after;
    use std::collections::BTreeSet;

    fn set(items: &[usize]) -> BTreeSet<usize> {
        items.iter().copied().collect()
    }

    #[test]
    fn a_plain_click_picks_one_row_and_moves_the_anchor() {
        let (picked, anchor) = layer_selection_after(&set(&[1, 2, 3]), Some(1), 5, false, false);
        assert_eq!(picked, set(&[5]));
        assert_eq!(anchor, Some(5));
    }

    #[test]
    fn ctrl_toggles_a_row_in_and_out() {
        let (picked, anchor) = layer_selection_after(&set(&[1, 2]), Some(1), 4, false, true);
        assert_eq!(picked, set(&[1, 2, 4]));
        assert_eq!(anchor, Some(4));
        let (picked, _) = layer_selection_after(&picked, Some(4), 2, false, true);
        assert_eq!(
            picked,
            set(&[1, 4]),
            "a second Ctrl click takes it back out"
        );
    }

    #[test]
    fn shift_takes_the_range_in_both_directions() {
        let (down, anchor) = layer_selection_after(&set(&[2]), Some(2), 5, true, false);
        assert_eq!(down, set(&[2, 3, 4, 5]));
        assert_eq!(anchor, Some(2), "the anchor stays where the range began");
        let (up, anchor) = layer_selection_after(&down, anchor, 0, true, false);
        assert_eq!(up, set(&[0, 1, 2]), "the same anchor narrows the band");
        assert_eq!(anchor, Some(2));
    }

    #[test]
    fn shift_without_an_anchor_picks_the_clicked_row() {
        let (picked, anchor) = layer_selection_after(&set(&[3]), None, 7, true, false);
        assert_eq!(picked, set(&[7]));
        assert_eq!(anchor, Some(7));
    }
}
