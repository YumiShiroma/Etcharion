//! The aperture editor window.

use crate::*;

impl Shell {
    /// Builds a custom aperture and stores it in the project library.
    pub(crate) fn aperture_editor(&mut self, ctx: &egui::Context) {
        let mut open = self.show_aperture_editor;
        let mut close = false;
        egui::Window::new(self.localizer.tr("action-new-aperture"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([360.0, 260.0])
            .show(ctx, |ui| {
                self.aperture_fields(ui);
                ui.separator();
                self.aperture_store(ui, &mut close);
            });
        self.show_aperture_editor = open && !close;
    }

    /// Name, shape and dimensions.
    fn aperture_fields(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("aperture-editor")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label(self.localizer.tr("stackup-name"));
                ui.add(egui::TextEdit::singleline(&mut self.aperture_name).desired_width(180.0));
                ui.end_row();
                ui.label(self.localizer.tr("aperture-shape"));
                egui::ComboBox::from_id_salt("aperture-shape")
                    .selected_text(match self.aperture_shape {
                        ShapeChoice::Circle => self.localizer.tr("shape-circle"),
                        ShapeChoice::Rectangle => self.localizer.tr("shape-rectangle"),
                        ShapeChoice::Obround => self.localizer.tr("shape-obround"),
                        ShapeChoice::Rounded => self.localizer.tr("shape-rounded"),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.aperture_shape,
                            ShapeChoice::Circle,
                            self.localizer.tr("shape-circle"),
                        );
                        ui.selectable_value(
                            &mut self.aperture_shape,
                            ShapeChoice::Rectangle,
                            self.localizer.tr("shape-rectangle"),
                        );
                        ui.selectable_value(
                            &mut self.aperture_shape,
                            ShapeChoice::Obround,
                            self.localizer.tr("shape-obround"),
                        );
                        ui.selectable_value(
                            &mut self.aperture_shape,
                            ShapeChoice::Rounded,
                            self.localizer.tr("shape-rounded"),
                        );
                    });
                ui.end_row();

                if self.aperture_shape != ShapeChoice::Circle {
                    ui.label(self.localizer.tr("panel-width"));
                    ui.add(
                        egui::DragValue::new(&mut self.aperture_width_mm)
                            .speed(0.01)
                            .range(0.05..=20.0)
                            .suffix(" mm"),
                    );
                    ui.end_row();

                    ui.label(self.localizer.tr("panel-height"));
                    ui.add(
                        egui::DragValue::new(&mut self.aperture_height_mm)
                            .speed(0.01)
                            .range(0.05..=20.0)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                }

                if matches!(
                    self.aperture_shape,
                    ShapeChoice::Circle | ShapeChoice::Rounded
                ) {
                    ui.label(if self.aperture_shape == ShapeChoice::Circle {
                        self.localizer.tr("panel-diameter")
                    } else {
                        self.localizer.tr("panel-radius")
                    });
                    let value = if self.aperture_shape == ShapeChoice::Circle {
                        &mut self.aperture_width_mm
                    } else {
                        &mut self.aperture_radius_mm
                    };
                    ui.add(
                        egui::DragValue::new(value)
                            .speed(0.01)
                            .range(0.01..=10.0)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                }
            });
    }

    /// Stores the custom aperture in the project library.
    fn aperture_store(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        if ui.button(self.localizer.tr("action-add-library")).clicked() {
            let nm = |value: f32| Nm::new((f64::from(value) * 1e6).round() as i64);
            let shape = match self.aperture_shape {
                ShapeChoice::Circle => etcharion_model::ApertureShape::Circle {
                    diameter: nm(self.aperture_width_mm),
                },
                ShapeChoice::Rectangle => etcharion_model::ApertureShape::Rectangle {
                    width: nm(self.aperture_width_mm),
                    height: nm(self.aperture_height_mm),
                },
                ShapeChoice::Obround => etcharion_model::ApertureShape::Obround {
                    width: nm(self.aperture_width_mm),
                    height: nm(self.aperture_height_mm),
                },
                ShapeChoice::Rounded => etcharion_model::ApertureShape::RoundedRectangle {
                    width: nm(self.aperture_width_mm),
                    height: nm(self.aperture_height_mm),
                    radius: nm(self.aperture_radius_mm),
                    rotation: etcharion_model::Deg::ZERO,
                },
            };
            let name = if self.aperture_name.trim().is_empty() {
                "Custom pad".to_owned()
            } else {
                self.aperture_name.trim().to_owned()
            };
            let id = self.add_aperture_item(&name, &shape);
            self.library_selection = Some(id);
            self.mode = Mode::Aperture;
            *close = true;
        }
    }
}
