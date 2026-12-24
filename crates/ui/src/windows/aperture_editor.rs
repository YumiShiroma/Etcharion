//! The aperture editor.
//!
//! One rail of parameters beside the preview, actions pinned to the bottom.
//! The rail is the only part that scrolls: a thermal or a D-pack takes more
//! rows than the window has, and Apply must not leave the screen because of it.
//!
//! The D-code row says how many objects the code is on, because Apply rewrites
//! all of them; the shape picker shows every family at once instead of hiding
//! them in a combo, and a row that moved shows what it was loaded as.

use crate::widgets::scroll_content_width;
use crate::*;
use etcharion_model::{Aperture, ApertureShape, Deg, Nm};

/// Width of the parameter rail.
const RAIL: f32 = 348.0;

impl Shell {
    /// Opens the editor, seeded from the selected flash when there is one.
    pub(crate) fn open_aperture_editor(&mut self) {
        self.editors.aperture_state.seeded = false;
        self.editors.aperture_state.outline_scale = 100.0;
        self.editors.aperture_state.cut_note = None;
        self.editors.aperture_state.corner_note = None;
        self.editors.aperture_state.dpack_corner_note = None;
        if self.editors.aperture_state.library_path.is_empty() {
            self.editors.aperture_state.library_path = "apertures.json".to_owned();
        }
        if self.editors.aperture_state.spokes == 0 {
            self.editors.aperture_state.spokes = 4;
            self.editors.aperture_state.spoke_angle = 45.0;
            self.editors.aperture_state.columns = 3;
            self.editors.aperture_state.rows = 3;
            self.editors.aperture_state.gap_mm = 0.25;
            self.editors.aperture_state.inner_mm = 0.6;
            self.editors.aperture_state.thickness_mm = 0.2;
            self.editors.aperture_state.cut_mm = 0.3;
        }
        self.editors.aperture_state.editor_open = true;
    }

    /// Draws the window while `show_aperture_editor` is set.
    pub(crate) fn aperture_editor(&mut self, ctx: &egui::Context) {
        let mut open = self.editors.aperture_state.editor_open;
        let mut close = false;
        // A fixed window with one scrolling column: the footer cannot be pushed
        // off the screen by a shape with many parameters, and the size does not
        // wander between apertures. A short screen makes the body shorter and
        // the rail scroll further.
        let area = crate::window_area(&self.layout, ctx);
        let height = crate::window_height(area.height(), 430.0, 700.0);
        window_above_chrome(self.localizer.tr("aperture-editor"))
            .open(&mut open)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
            .fixed_size(egui::vec2(956.0, height))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                self.seed_aperture();
                let body = (ui.available_height() - 52.0).max(300.0);
                self.aperture_header(ui);
                ui.add_space(4.0);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(RAIL, body),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_width(RAIL);
                            egui::ScrollArea::vertical()
                                .id_salt("aperture-rail")
                                .max_height(body)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    // The bar floats over the content, so the
                                    // rows stop short of it: a right-aligned
                                    // value or a "changed" count must not end
                                    // under the handle.
                                    let width = scroll_content_width(
                                        ui.available_width(),
                                        &ui.spacing().scroll,
                                    );
                                    ui.set_width(width);
                                    self.aperture_rail(ui);
                                });
                        },
                    );
                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(6.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), body),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_width(ui.available_width());
                            self.aperture_preview(ui);
                        },
                    );
                });
                ui.add_space(6.0);
                self.aperture_actions(ui, &mut close);
            });
        self.editors.aperture_state.editor_open = open && !close;
    }

    /// The line above the rail: which layer and how much of it this code owns.
    fn aperture_header(&mut self, ui: &mut egui::Ui) {
        let quiet = self.theme.text_tertiary();
        let layer = self.aperture_layer();
        let code = self.editors.aperture_state.code;
        let usage = layer.map_or(0, |index| self.aperture_usage(index, code));
        let name = layer
            .map(|index| self.board.layers[index].name.clone())
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(name)
                    .size(11.0)
                    .color(self.theme.text_secondary()),
            );
            ui.label(
                egui::RichText::new(format!(
                    "· {} {}",
                    usage,
                    self.localizer.tr("aperture-objects")
                ))
                .size(11.0)
                .color(quiet),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.field_marks().any() {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} {}",
                            self.field_marks().count(),
                            self.localizer.tr("aperture-changed")
                        ))
                        .size(10.5)
                        .color(self.theme.warn()),
                    );
                }
            });
        });
    }

    /// The rail itself: target, shape, parameters, library.
    fn aperture_rail(&mut self, ui: &mut egui::Ui) {
        self.aperture_target(ui);
        self.aperture_tiles(ui);
        self.aperture_parameters(ui);
        self.aperture_library_section(ui);
    }

    /// A layer to edit: the selection's, the active one, else the first with
    /// apertures. A new aperture opened with nothing picked still needs a target
    /// or the window has nowhere to write.
    pub(crate) fn aperture_layer(&self) -> Option<usize> {
        if let Some(index) = self
            .selection
            .map(|hit| hit.layer)
            .or(self.active_layer)
            .filter(|index| *index < self.board.layers.len())
        {
            return Some(index);
        }
        self.board
            .layers
            .iter()
            .position(|layer| !layer.apertures.is_empty())
            .or(if self.board.layers.is_empty() {
                None
            } else {
                Some(0)
            })
    }

    /// How many objects on the layer use a D-code.
    fn aperture_usage(&self, layer: usize, code: u32) -> usize {
        if code == 0 {
            return 0;
        }
        self.board
            .layers
            .get(layer)
            .map(|layer| {
                layer
                    .objects
                    .iter()
                    .filter(|object| object.aperture == code)
                    .count()
            })
            .unwrap_or(0)
    }

    /// The D-code, its neighbours and a way to define a new one.
    fn aperture_target(&mut self, ui: &mut egui::Ui) {
        let codes = self
            .aperture_layer()
            .map(|layer| {
                let mut codes = self.board.layers[layer]
                    .apertures
                    .keys()
                    .copied()
                    .collect::<Vec<_>>();
                codes.sort_unstable();
                codes
            })
            .unwrap_or_default();
        let quiet = self.theme.text_tertiary();
        let usage = self.aperture_layer().map_or(0, |layer| {
            self.aperture_usage(layer, self.editors.aperture_state.code)
        });
        ui.label(
            egui::RichText::new(self.localizer.tr("panel-dcode").to_uppercase())
                .size(10.5)
                .color(quiet),
        );
        self.aperture_code_row(ui, &codes, usage, quiet);
        ui.add_space(6.0);
        self.aperture_code_actions(ui);
    }

    /// The combo, the arrows and how many objects the code owns.
    fn aperture_code_row(
        &mut self,
        ui: &mut egui::Ui,
        codes: &[u32],
        usage: usize,
        quiet: egui::Color32,
    ) {
        ui.horizontal(|ui| {
            let mut chosen = self.editors.aperture_state.code;
            egui::ComboBox::from_id_salt("aperture-code")
                .width(76.0)
                .selected_text(if chosen == 0 {
                    "—".to_owned()
                } else {
                    format!("D{chosen}")
                })
                .show_ui(ui, |ui| {
                    for candidate in codes {
                        if ui
                            .selectable_label(*candidate == chosen, format!("D{candidate}"))
                            .clicked()
                        {
                            chosen = *candidate;
                        }
                    }
                });
            // Only the combo's own choice is applied here. Applying "the local
            // code" after the arrows had already moved the state put it back,
            // which is why the arrows looked dead.
            if chosen != self.editors.aperture_state.code {
                self.choose_code(chosen);
            }
            let current = self.editors.aperture_state.code;
            let step = |delta: isize| {
                let position = codes.iter().position(|candidate| *candidate == current)?;
                let next = position as isize + delta;
                let next = next.rem_euclid(codes.len() as isize) as usize;
                codes.get(next).copied()
            };
            let previous = ui.add(egui::Button::new("‹").min_size(egui::vec2(22.0, 20.0)));
            previous.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    self.localizer.tr("aperture-code-prev"),
                )
            });
            if previous
                .on_hover_text(self.localizer.tr("aperture-code-prev"))
                .clicked()
                && let Some(next) = step(-1)
            {
                self.choose_code(next);
            }
            let next_button = ui.add(egui::Button::new("›").min_size(egui::vec2(22.0, 20.0)));
            next_button.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    self.localizer.tr("aperture-code-next"),
                )
            });
            if next_button
                .on_hover_text(self.localizer.tr("aperture-code-next"))
                .clicked()
                && let Some(next) = step(1)
            {
                self.choose_code(next);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("aperture-objects"))
                        .size(10.5)
                        .color(quiet),
                );
                ui.label(
                    egui::RichText::new(usage.to_string())
                        .size(12.0)
                        .monospace()
                        .color(self.theme.text()),
                );
            });
        });
    }

    /// Define a code from these fields, or take one from a Gerber.
    fn aperture_code_actions(&mut self, ui: &mut egui::Ui) {
        // With no code selected this is the only way forward, so it carries the
        // accent; with one it is a plain secondary action.
        let empty = self.editors.aperture_state.code == 0;
        let button = egui::Button::new(
            egui::RichText::new(self.localizer.tr("aperture-create-code"))
                .size(10.5)
                .color(if empty {
                    self.theme.accent_strong()
                } else {
                    self.theme.text_secondary()
                }),
        )
        .fill(if empty {
            self.theme.accent_soft()
        } else {
            self.theme.field()
        })
        .min_size(egui::vec2(RAIL - 24.0, 24.0));
        if crate::widgets::bordered_button(
            ui,
            button,
            egui::Stroke::new(
                1.0,
                if empty {
                    self.theme.accent_line()
                } else {
                    self.theme.panel_stroke()
                },
            ),
            4,
        )
        .clicked()
        {
            self.create_aperture_code();
        }
        ui.add_space(4.0);
        let from_file = egui::Button::new(
            egui::RichText::new(self.localizer.tr("aperture-import-open"))
                .size(10.5)
                .color(self.theme.text_secondary()),
        )
        .fill(self.theme.field())
        .min_size(egui::vec2(RAIL - 24.0, 24.0));
        if crate::widgets::bordered_button(
            ui,
            from_file,
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            4,
        )
        .clicked()
        {
            self.editors.aperture_state.import_open = true;
        }
    }

    /// Loads a code into the fields for editing.
    fn choose_code(&mut self, code: u32) {
        self.editors.aperture_state.code = code;
        if let Some(layer) = self.aperture_layer()
            && let Some(aperture) = self.board.layers[layer].apertures.get(&code).cloned()
        {
            self.load_aperture(&aperture);
        }
    }

    /// Defines the current shape under a fresh code and switches to it.
    fn create_aperture_code(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let Some(layer) = self.aperture_layer() else {
            return;
        };
        let shape = self.aperture_shape();
        if let Ok(code) = etcharion_ops::add_aperture_definition(
            &mut self.board,
            &mut self.history,
            layer,
            shape.clone(),
        ) {
            self.rebuild();
            self.load_aperture(&Aperture { code, shape });
            self.saved = Some(format!("{} D{code}", self.localizer.tr("aperture-created")));
        }
    }

    /// The shape families as tiles: every one is visible and one click away.
    fn aperture_tiles(&mut self, ui: &mut egui::Ui) {
        // "Rounded rectangle" is not a family of its own: the rectangle's round
        // corners with a corner size draw the same pad (0.0.173). Thermal and
        // home plate are families, and were only missing from this list.
        const TILES: [ShapeChoice; 9] = ShapeChoice::ALL;
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(self.localizer.tr("aperture-shape").to_uppercase())
                .size(10.5)
                .color(self.theme.text_tertiary()),
        );
        ui.add_space(4.0);
        let outline = self.editors.aperture_state.outline.clone();
        let mut chosen = None;
        // Three columns: nine families make a square block, and a wider tile
        // leaves room for a two-word label like "Home plate".
        egui::Grid::new("aperture-shapes")
            .num_columns(3)
            .spacing([5.0, 5.0])
            .show(ui, |ui| {
                for (index, choice) in TILES.iter().enumerate() {
                    if self.shape_tile(ui, *choice, &outline).clicked() {
                        chosen = Some(*choice);
                    }
                    if index % 3 == 2 {
                        ui.end_row();
                    }
                }
            });
        if let Some(choice) = chosen {
            self.switch_aperture_shape(choice);
        }
    }

    /// Changes the shape family while carrying its size and angle across.
    fn switch_aperture_shape(&mut self, choice: ShapeChoice) {
        let previous = self.editors.aperture_shape;
        if choice == previous {
            return;
        }
        let frame = super::aperture_state::shape_frame(&self.aperture_shape());
        self.editors.aperture_shape = choice;
        if let Some(frame) = frame {
            let width = frame.width.max(0.01);
            let height = frame.height.max(0.01);
            match choice {
                ShapeChoice::Circle => {
                    self.editors.aperture_width_mm = width.max(height);
                    self.editors.aperture_state.rotation = 0.0;
                }
                ShapeChoice::Polygon | ShapeChoice::Thermal => {
                    self.editors.aperture_width_mm = width.max(height);
                    self.editors.aperture_state.rotation = frame.rotation;
                }
                _ => {
                    self.editors.aperture_width_mm = width;
                    self.editors.aperture_height_mm = height;
                    self.editors.aperture_state.rotation = frame.rotation;
                }
            }
        }
        // Switching to a custom outline starts from the shape that was there,
        // rotated with it, so its table shows real geometry to edit.
        if choice == ShapeChoice::Outline {
            self.outline_from_parameters();
            self.editors.aperture_state.outline_scale = 100.0;
        }
    }

    /// Paints one shape tile and returns its click target.
    fn shape_tile(
        &self,
        ui: &mut egui::Ui,
        choice: ShapeChoice,
        outline: &[[f32; 2]],
    ) -> egui::Response {
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(100.0, 50.0), egui::Sense::click());
        let selected = self.editors.aperture_shape == choice;
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            egui::CornerRadius::same(5),
            if selected {
                self.theme.accent_soft()
            } else {
                self.theme.field()
            },
        );
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(5),
            egui::Stroke::new(
                1.0,
                if selected {
                    self.theme.accent_line()
                } else {
                    self.theme.panel_stroke()
                },
            ),
            egui::StrokeKind::Inside,
        );
        let colour = if selected {
            self.theme.accent()
        } else {
            self.theme.text_secondary()
        };
        // The icon is the shape's own outline, shrunk: the tile cannot promise
        // a shape the board pass does not draw.
        let icon = egui::Rect::from_center_size(
            egui::pos2(rect.center().x, rect.top() + 18.0),
            egui::vec2(19.0, 19.0),
        );
        for ring in shape_icon(choice, outline) {
            let mut points = ring
                .iter()
                .map(|[x, y]| {
                    egui::pos2(
                        icon.center().x + x * icon.width() * 0.5,
                        icon.center().y - y * icon.height() * 0.5,
                    )
                })
                .collect::<Vec<_>>();
            if let Some(first) = points.first().copied() {
                points.push(first);
            }
            if points.len() > 2 {
                painter.add(egui::Shape::line(points, egui::Stroke::new(1.2, colour)));
            }
        }
        // The whole label, not its first word: three columns are wide enough
        // for "Home plate" and the tile should name the shape it draws.
        painter.text(
            egui::pos2(rect.center().x, rect.bottom() - 10.0),
            egui::Align2::CENTER_CENTER,
            self.shape_label(choice),
            egui::FontId::proportional(10.5),
            if selected {
                self.theme.accent_strong()
            } else {
                self.theme.text_tertiary()
            },
        );
        response
    }

    /// The library as a file, folded away: it edits nothing on the board.
    fn aperture_library_section(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        let open = self.editors.aperture_state.library_open;
        let response = ui
            .horizontal(|ui| {
                caret(ui, open, self.theme.text_tertiary());
                ui.label(
                    egui::RichText::new(self.localizer.tr("aperture-library-file").to_uppercase())
                        .size(10.5)
                        .color(self.theme.text_tertiary()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(self.editors.aperture_state.library_path.clone())
                            .size(10.5)
                            .monospace()
                            .color(self.theme.text_tertiary()),
                    );
                });
            })
            .response;
        if response.interact(egui::Sense::click()).clicked() {
            self.editors.aperture_state.library_open = !open;
        }
        if !open {
            return;
        }
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.editors.aperture_name)
                .hint_text(self.localizer.tr("aperture-name"))
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.editors.aperture_state.library_path)
                    .desired_width(RAIL - 180.0),
            );
            if ui.button(self.localizer.tr("aperture-export")).clicked() {
                let path = self.editors.aperture_state.library_path.clone();
                match etcharion_ops::export_apertures_to(&self.board, &path) {
                    Ok(count) => self.saved = Some(format!("{count} apertures → {path}")),
                    Err(error) => self.saved = Some(format!("{path}: {error}")),
                }
            }
            if ui.button(self.localizer.tr("aperture-import")).clicked() {
                let path = self.editors.aperture_state.library_path.clone();
                match etcharion_ops::import_apertures_from(
                    &mut self.board,
                    &mut self.history,
                    &path,
                ) {
                    Ok(report) => {
                        self.saved = Some(format!(
                            "{} {} · {} {}",
                            report.added,
                            self.localizer.tr("aperture-added"),
                            report.replaced,
                            self.localizer.tr("aperture-replaced")
                        ));
                    }
                    Err(error) => self.saved = Some(format!("{path}: {error}")),
                }
            }
        });
        if let Some(note) = &self.saved {
            ui.label(
                egui::RichText::new(note)
                    .size(10.5)
                    .color(self.theme.text_secondary()),
            );
        }
    }

    /// The localised name of a shape choice.
    fn shape_label(&self, choice: ShapeChoice) -> String {
        self.localizer.tr(choice.key())
    }

    /// Revert, library and apply, pinned under the window.
    fn aperture_actions(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        let shape = self.aperture_shape();
        let marks = self.field_marks();
        let code = self.editors.aperture_state.code;
        let usage = self
            .aperture_layer()
            .map_or(0, |layer| self.aperture_usage(layer, code));
        ui.separator();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let revert = ui.add_enabled(
                marks.any(),
                egui::Button::new(
                    egui::RichText::new(self.localizer.tr("aperture-revert")).size(11.0),
                )
                .min_size(egui::vec2(0.0, 28.0)),
            );
            if revert.clicked()
                && let Some(original) = self.editors.aperture_state.original.clone()
            {
                self.load_aperture(&Aperture {
                    code: self.editors.aperture_state.code,
                    shape: original,
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = format!(
                    "{} D{code} · {usage} {}",
                    self.localizer.tr("aperture-apply-to"),
                    self.localizer.tr("aperture-objects")
                );
                let apply = egui::Button::new(
                    egui::RichText::new(label)
                        .size(11.5)
                        .color(self.theme.accent_strong()),
                )
                .fill(self.theme.accent_soft())
                .min_size(egui::vec2(0.0, 30.0));
                let applied = crate::widgets::bordered_enabled(
                    ui,
                    marks.any() && code != 0,
                    apply,
                    egui::Stroke::new(1.0, self.theme.accent_line()),
                    4,
                )
                .on_hover_text(self.localizer.tr("aperture-apply-hint"))
                .clicked();
                if applied
                    && let Some(layer) = self.aperture_layer()
                    && etcharion_ops::set_aperture_shape(
                        &mut self.board,
                        &mut self.history,
                        layer,
                        code,
                        shape.clone(),
                    )
                    .is_ok()
                {
                    self.rebuild();
                    self.saved = Some(format!(
                        "{} D{code} · {usage} {}",
                        self.localizer.tr("aperture-applied"),
                        self.localizer.tr("aperture-objects")
                    ));
                    *close = true;
                }
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr("action-add-library")).size(11.0),
                        )
                        .min_size(egui::vec2(0.0, 28.0)),
                    )
                    .clicked()
                {
                    let name = if self.editors.aperture_name.trim().is_empty() {
                        "Custom pad".to_owned()
                    } else {
                        self.editors.aperture_name.trim().to_owned()
                    };
                    let id = self.add_aperture_item(&name, &shape);
                    self.editors.library_selection = Some(id);
                }
                ui.label(
                    egui::RichText::new(self.localizer.tr("aperture-apply-hint"))
                        .size(10.5)
                        .color(self.theme.text_tertiary()),
                );
            });
        });
    }
}

/// The outline of a shape family, normalised to a unit box, for the tiles.
///
/// The picker shows the geometry the board pass draws rather than a drawing of
/// its own, so a tile cannot promise a shape the file will not contain.
fn shape_icon(choice: ShapeChoice, outline: &[[f32; 2]]) -> Vec<Vec<[f32; 2]>> {
    let nm = |value: f32| Nm::from_mm(f64::from(value));
    let rotation = Deg::ZERO;
    let shape = match choice {
        ShapeChoice::Circle => ApertureShape::Circle { diameter: nm(1.3) },
        ShapeChoice::Rectangle => ApertureShape::Rectangle {
            width: nm(1.4),
            height: nm(0.9),
            rotation,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        },
        ShapeChoice::Obround => ApertureShape::Obround {
            width: nm(1.4),
            height: nm(0.8),
            rotation,
        },
        ShapeChoice::Polygon => ApertureShape::Polygon {
            diameter: nm(1.3),
            vertices: 6,
            rotation,
        },
        ShapeChoice::Outline => ApertureShape::Outline {
            points: if outline.len() >= 3 {
                outline
                    .iter()
                    .map(|[x, y]| Point::new(nm(*x), nm(*y)))
                    .collect()
            } else {
                vec![
                    Point::new(nm(0.0), nm(0.6)),
                    Point::new(nm(0.6), nm(0.2)),
                    Point::new(nm(0.4), nm(-0.6)),
                    Point::new(nm(-0.4), nm(-0.6)),
                    Point::new(nm(-0.6), nm(0.2)),
                ]
            },
        },
        ShapeChoice::Donut => ApertureShape::Donut {
            width: nm(1.3),
            height: nm(1.3),
            thickness: nm(0.35),
            rotation,
        },
        ShapeChoice::Thermal => ApertureShape::Thermal {
            outer: nm(1.3),
            inner: nm(0.6),
            spokes: 4,
            spoke_angle: Deg::new(45.0),
            gap: nm(0.2),
            rotation,
        },
        ShapeChoice::DPack => ApertureShape::DPack {
            width: nm(1.3),
            height: nm(1.3),
            gap_x: nm(0.15),
            gap_y: nm(0.15),
            columns: 3,
            rows: 3,
            corner: Nm::ZERO,
            rotation,
        },
        ShapeChoice::HomePlate => ApertureShape::HomePlate {
            width: nm(1.3),
            height: nm(1.0),
            cut: nm(0.3),
            corner_radius: Nm::ZERO,
            rotation,
            variant: etcharion_model::HomePlateVariant::Plain,
        },
    };
    let Some(rings) = shape.outline() else {
        return Vec::new();
    };
    let mut extent = 1i64;
    for ring in &rings {
        for point in ring {
            extent = extent.max(point.x.get().abs()).max(point.y.get().abs());
        }
    }
    rings
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|point| {
                    [
                        point.x.get() as f32 / extent as f32,
                        point.y.get() as f32 / extent as f32,
                    ]
                })
                .collect()
        })
        .collect()
}

/// A small triangle, because the font cannot be trusted to carry the caret
/// glyphs: `▸` fell back to an empty box.
fn caret(ui: &mut egui::Ui, open: bool, colour: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, 12.0), egui::Sense::hover());
    let centre = rect.center();
    let points = if open {
        vec![
            egui::pos2(centre.x - 3.5, centre.y - 1.5),
            egui::pos2(centre.x + 3.5, centre.y - 1.5),
            egui::pos2(centre.x, centre.y + 2.5),
        ]
    } else {
        vec![
            egui::pos2(centre.x - 1.5, centre.y - 3.5),
            egui::pos2(centre.x + 2.5, centre.y),
            egui::pos2(centre.x - 1.5, centre.y + 3.5),
        ]
    };
    ui.painter().add(egui::Shape::convex_polygon(
        points,
        colour,
        egui::Stroke::NONE,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_tile_has_a_picture() {
        for choice in ShapeChoice::ALL {
            let rings = shape_icon(choice, &[]);
            assert!(!rings.is_empty(), "{choice:?} draws nothing in the picker");
        }
    }

    #[test]
    fn the_rail_keeps_the_scrollbar_clear_of_its_rows() {
        let mut floating = egui::style::ScrollStyle::floating();
        floating.bar_width = 6.0;
        floating.bar_inner_margin = 4.0;
        assert!((scroll_content_width(RAIL, &floating) - (RAIL - 10.0)).abs() < 1e-6);
        // The value ends before the bar starts, with the inner margin to spare.
        assert!(
            scroll_content_width(RAIL, &floating) + floating.bar_width + floating.bar_inner_margin
                <= RAIL
        );
        // A rail narrower than the bar keeps a zero width rather than a negative
        // one, which egui would read as unbounded.
        assert_eq!(scroll_content_width(4.0, &floating), 0.0);
        // A solid bar already takes its own space out of the content.
        let solid = egui::style::ScrollStyle::solid();
        assert!(scroll_content_width(RAIL, &solid) <= RAIL - solid.bar_width);
    }

    #[test]
    fn a_right_aligned_value_stays_clear_of_the_bar() {
        use egui_kittest::Harness;
        use egui_kittest::kittest::Queryable;
        let text = "0.20 mm";
        let mut harness = Harness::builder()
            .with_size(egui::vec2(RAIL, 200.0))
            .build_ui(|ui| {
                egui::ScrollArea::vertical()
                    .id_salt("rail")
                    .max_height(200.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let width =
                            scroll_content_width(ui.available_width(), &ui.spacing().scroll);
                        ui.set_width(width);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(text);
                        });
                    });
            });
        harness.run();
        let rect = harness.get_by_label(text).rect();
        let bar = harness
            .ctx
            .style_of(egui::Theme::Dark)
            .spacing
            .scroll
            .bar_width;
        assert!(
            rect.right() <= RAIL - bar,
            "the value ends at {} but the bar starts at {}",
            rect.right(),
            RAIL - bar
        );
    }
}
