//! The aperture editor.
//!
//! Ported from the Python implementation's dialog: the D-code is chosen, the
//! shape and its parameters are edited on the left, and a live preview of the
//! outline the board pass draws sits on the right. Applying replaces the
//! aperture definition, so every flash of that code follows it in one undo step.

use crate::*;
use etcharion_model::{Aperture, ApertureShape, Deg, Nm};

/// The parts of the editor that are not already shell fields.
#[derive(Default)]
pub(crate) struct ApertureState {
    /// D-code being edited.
    pub(crate) code: u32,
    /// Vertices of the regular polygon.
    pub(crate) vertices: u32,
    /// Counter-clockwise rotation, degrees.
    pub(crate) rotation: f32,
    /// Whether the fields were seeded from the selection.
    pub(crate) seeded: bool,
}

impl Shell {
    /// Opens the editor, seeded from the selected flash when there is one.
    pub(crate) fn open_aperture_editor(&mut self) {
        self.aperture_state.seeded = false;
        self.show_aperture_editor = true;
    }

    /// Draws the window while `show_aperture_editor` is set.
    pub(crate) fn aperture_editor(&mut self, ctx: &egui::Context) {
        let mut open = self.show_aperture_editor;
        let mut close = false;
        egui::Window::new(self.localizer.tr("action-new-aperture"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(560.0)
            .resizable(true)
            .show(ctx, |ui| {
                self.seed_aperture();
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(250.0);
                        self.aperture_fields(ui);
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        self.aperture_preview(ui);
                        ui.add_space(8.0);
                        self.aperture_actions(ui, &mut close);
                    });
                });
            });
        self.show_aperture_editor = open && !close;
    }

    /// A layer to edit: the selection's layer, else the active one.
    fn aperture_layer(&self) -> Option<usize> {
        self.selection
            .map(|hit| hit.layer)
            .or(self.active_layer)
            .filter(|index| *index < self.board.layers.len())
    }

    /// Seeds the fields from the selected flash, once per opening.
    fn seed_aperture(&mut self) {
        if self.aperture_state.seeded {
            return;
        }
        self.aperture_state.seeded = true;
        let Some(layer) = self.aperture_layer() else {
            return;
        };
        let selected = self
            .selection
            .filter(|hit| hit.layer == layer)
            .and_then(|hit| self.board.layers[layer].objects.get(hit.object))
            .map(|object| object.aperture);
        // Without a selection the editor still opens on something: the first
        // D-code of the layer, so the fields and the preview are never empty.
        let code = selected.or_else(|| self.board.layers[layer].apertures.keys().next().copied());
        let Some(code) = code else {
            return;
        };
        if let Some(aperture) = self.board.layers[layer].apertures.get(&code).cloned() {
            self.load_aperture(&aperture);
        }
    }

    /// Copies an aperture into the dialog fields.
    fn load_aperture(&mut self, aperture: &Aperture) {
        self.aperture_state.code = aperture.code;
        let mm = |value: Nm| value.get() as f32 / 1e6;
        match &aperture.shape {
            ApertureShape::Circle { diameter } => {
                self.aperture_shape = ShapeChoice::Circle;
                self.aperture_width_mm = mm(*diameter);
            }
            ApertureShape::Rectangle { width, height } => {
                self.aperture_shape = ShapeChoice::Rectangle;
                self.aperture_width_mm = mm(*width);
                self.aperture_height_mm = mm(*height);
            }
            ApertureShape::Obround { width, height } => {
                self.aperture_shape = ShapeChoice::Obround;
                self.aperture_width_mm = mm(*width);
                self.aperture_height_mm = mm(*height);
            }
            ApertureShape::RoundedRectangle {
                width,
                height,
                radius,
                rotation,
            } => {
                self.aperture_shape = ShapeChoice::Rounded;
                self.aperture_width_mm = mm(*width);
                self.aperture_height_mm = mm(*height);
                self.aperture_radius_mm = mm(*radius);
                self.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::Polygon {
                diameter,
                vertices,
                rotation,
            } => {
                self.aperture_shape = ShapeChoice::Polygon;
                self.aperture_width_mm = mm(*diameter);
                self.aperture_state.vertices = *vertices;
                self.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::Outline { .. }
            | ApertureShape::Macro { .. }
            | ApertureShape::Unsupported => {}
        }
    }

    /// The shape the fields describe.
    pub(crate) fn aperture_shape(&self) -> ApertureShape {
        let nm = |value: f32| Nm::new((f64::from(value) * 1e6).round() as i64);
        match self.aperture_shape {
            ShapeChoice::Circle => ApertureShape::Circle {
                diameter: nm(self.aperture_width_mm),
            },
            ShapeChoice::Rectangle => ApertureShape::Rectangle {
                width: nm(self.aperture_width_mm),
                height: nm(self.aperture_height_mm),
            },
            ShapeChoice::Obround => ApertureShape::Obround {
                width: nm(self.aperture_width_mm),
                height: nm(self.aperture_height_mm),
            },
            ShapeChoice::Rounded => ApertureShape::RoundedRectangle {
                width: nm(self.aperture_width_mm),
                height: nm(self.aperture_height_mm),
                radius: nm(self.aperture_radius_mm),
                rotation: Deg::new(f64::from(self.aperture_state.rotation)),
            },
            ShapeChoice::Polygon => ApertureShape::Polygon {
                diameter: nm(self.aperture_width_mm),
                vertices: self.aperture_state.vertices.max(3),
                rotation: Deg::new(f64::from(self.aperture_state.rotation)),
            },
        }
    }

    /// D-code, shape and parameters.
    fn aperture_fields(&mut self, ui: &mut egui::Ui) {
        self.aperture_target(ui);
        self.aperture_parameters(ui);
    }

    /// The D-code and the shape family.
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

        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("panel-dcode"));
            let mut code = self.aperture_state.code;
            egui::ComboBox::from_id_salt("aperture-code")
                .selected_text(if code == 0 {
                    "—".to_owned()
                } else {
                    format!("D{code}")
                })
                .show_ui(ui, |ui| {
                    for candidate in &codes {
                        if ui
                            .selectable_label(*candidate == code, format!("D{candidate}"))
                            .clicked()
                        {
                            code = *candidate;
                        }
                    }
                });
            if code != self.aperture_state.code {
                self.aperture_state.code = code;
                if let Some(layer) = self.aperture_layer()
                    && let Some(aperture) = self.board.layers[layer].apertures.get(&code).cloned()
                {
                    self.load_aperture(&aperture);
                }
            }
        });

        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(self.localizer.tr("aperture-shape"))
                .size(10.5)
                .color(self.theme.text_tertiary()),
        );
        egui::ComboBox::from_id_salt("aperture-shape")
            .selected_text(self.shape_label(self.aperture_shape))
            .show_ui(ui, |ui| {
                let choices = [
                    ShapeChoice::Circle,
                    ShapeChoice::Rectangle,
                    ShapeChoice::Obround,
                    ShapeChoice::Rounded,
                    ShapeChoice::Polygon,
                ];
                let labels = choices.map(|choice| self.shape_label(choice));
                for (choice, label) in choices.into_iter().zip(labels) {
                    ui.selectable_value(&mut self.aperture_shape, choice, label);
                }
            });
    }

    /// The localised name of a shape choice.
    fn shape_label(&self, choice: ShapeChoice) -> String {
        self.localizer.tr(match choice {
            ShapeChoice::Circle => "shape-circle",
            ShapeChoice::Rectangle => "shape-rectangle",
            ShapeChoice::Obround => "shape-obround",
            ShapeChoice::Rounded => "shape-rounded",
            ShapeChoice::Polygon => "shape-polygon",
        })
    }

    /// The parameters the chosen shape takes.
    fn aperture_parameters(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        let length = |ui: &mut egui::Ui, label: &str, value: &mut f32, minimum: f32| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(label).size(11.0));
                ui.add(
                    egui::DragValue::new(value)
                        .speed(0.01)
                        .range(minimum..=20.0)
                        .max_decimals(4)
                        .suffix(" mm"),
                );
            });
        };
        match self.aperture_shape {
            ShapeChoice::Circle | ShapeChoice::Polygon => {
                let label = self.localizer.tr("panel-diameter");
                length(ui, &label, &mut self.aperture_width_mm, 0.01);
            }
            _ => {
                let width = self.localizer.tr("panel-width");
                length(ui, &width, &mut self.aperture_width_mm, 0.01);
                let height = self.localizer.tr("panel-height");
                length(ui, &height, &mut self.aperture_height_mm, 0.01);
            }
        }
        if self.aperture_shape == ShapeChoice::Rounded {
            let radius = self.localizer.tr("aperture-radius");
            length(ui, &radius, &mut self.aperture_radius_mm, 0.0);
        }
        if self.aperture_shape == ShapeChoice::Polygon {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(self.localizer.tr("aperture-vertices")).size(11.0));
                ui.add(
                    egui::DragValue::new(&mut self.aperture_state.vertices)
                        .speed(1.0)
                        .range(3..=64u32),
                );
            });
        }
        if matches!(
            self.aperture_shape,
            ShapeChoice::Rounded | ShapeChoice::Polygon
        ) {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(self.localizer.tr("aperture-rotation")).size(11.0));
                ui.add(
                    egui::DragValue::new(&mut self.aperture_state.rotation)
                        .speed(1.0)
                        .range(-360.0..=360.0)
                        .suffix("°"),
                );
            });
        }
    }

    /// The preview: the same outline the board pass draws, fitted to a square.
    fn aperture_preview(&mut self, ui: &mut egui::Ui) {
        let side = 210.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, egui::CornerRadius::same(6), self.theme.field());
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(6),
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );

        let Some(rings) = self.aperture_shape().outline() else {
            return;
        };
        let mut extent = (0i64, 0i64);
        for ring in &rings {
            for point in ring {
                extent.0 = extent.0.max(point.x.get().abs());
                extent.1 = extent.1.max(point.y.get().abs());
            }
        }
        let half = extent.0.max(extent.1).max(1) as f32;
        let scale = (side * 0.5 - 14.0) / half;
        let to_screen = |point: &Point| {
            egui::pos2(
                rect.center().x + point.x.get() as f32 * scale,
                rect.center().y - point.y.get() as f32 * scale,
            )
        };
        let fill = self.theme.accent_soft();
        let stroke = egui::Stroke::new(1.5, self.theme.accent());
        for ring in &rings {
            let points = ring.iter().map(to_screen).collect::<Vec<_>>();
            if points.len() >= 3 {
                painter.add(egui::Shape::convex_polygon(
                    points.clone(),
                    fill,
                    egui::Stroke::NONE,
                ));
                painter.add(egui::Shape::closed_line(points, stroke));
            }
        }
        painter.text(
            egui::pos2(rect.center().x, rect.bottom() - 12.0),
            egui::Align2::CENTER_CENTER,
            format!(
                "{:.3} × {:.3} mm",
                self.aperture_width_mm, self.aperture_height_mm
            ),
            egui::FontId::monospace(10.0),
            self.theme.text_tertiary(),
        );
    }

    /// Apply to the D-code, save to the library and close.
    fn aperture_actions(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        let shape = self.aperture_shape();
        ui.horizontal(|ui| {
            let apply = ui.add(
                egui::Button::new(
                    egui::RichText::new(self.localizer.tr("action-apply")).size(11.5),
                )
                .min_size(egui::vec2(0.0, 26.0)),
            );
            if apply.clicked()
                && let Some(layer) = self.aperture_layer()
                && self.aperture_state.code != 0
            {
                let code = self.aperture_state.code;
                if etcharion_ops::set_aperture_shape(
                    &mut self.board,
                    &mut self.history,
                    layer,
                    code,
                    shape.clone(),
                )
                .is_ok()
                {
                    self.rebuild();
                    *close = true;
                }
            }
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(self.localizer.tr("action-add-library")).size(11.5),
                    )
                    .min_size(egui::vec2(0.0, 26.0)),
                )
                .clicked()
            {
                let name = if self.aperture_name.trim().is_empty() {
                    "Custom pad".to_owned()
                } else {
                    self.aperture_name.trim().to_owned()
                };
                let id = self.add_aperture_item(&name, &shape);
                self.library_selection = Some(id);
            }
        });
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.aperture_name)
                .hint_text(self.localizer.tr("aperture-name"))
                .desired_width(200.0),
        );
    }
}
