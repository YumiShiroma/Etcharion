//! Shape parameters of the aperture editor.
//!
//! Split from `aperture_editor.rs`, which grew past its file limit when the
//! reference's extra shapes — donut, thermal, D-pack and home plate — arrived
//! with their own parameters.

use crate::*;
use etcharion_model::{ApertureShape, Nm, Point};

impl Shell {
    /// The parameters the chosen shape takes, one label column wide.
    pub(crate) fn aperture_parameters(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        let marks = self.field_marks();
        let warn = self.theme.warn();
        let quiet = self.theme.text_tertiary();
        let length =
            |ui: &mut egui::Ui, label: &str, value: &mut f32, minimum: f32, changed: bool| {
                let colour = if changed { warn } else { quiet };
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [84.0, 18.0],
                        egui::Label::new(egui::RichText::new(label).size(10.5).color(colour)),
                    );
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
                length(ui, &label, &mut self.aperture_width_mm, 0.01, marks.width);
            }
            ShapeChoice::Outline => {}
            ShapeChoice::Donut
            | ShapeChoice::Thermal
            | ShapeChoice::DPack
            | ShapeChoice::HomePlate => {
                let width = self
                    .localizer
                    .tr(if self.aperture_shape == ShapeChoice::Thermal {
                        "panel-diameter"
                    } else {
                        "panel-width"
                    });
                length(ui, &width, &mut self.aperture_width_mm, 0.01, marks.width);
                if self.aperture_shape != ShapeChoice::Thermal {
                    let height = self.localizer.tr("panel-height");
                    length(
                        ui,
                        &height,
                        &mut self.aperture_height_mm,
                        0.01,
                        marks.height,
                    );
                }
            }
            _ => {
                let width = self.localizer.tr("panel-width");
                length(ui, &width, &mut self.aperture_width_mm, 0.01, marks.width);
                let height = self.localizer.tr("panel-height");
                length(
                    ui,
                    &height,
                    &mut self.aperture_height_mm,
                    0.01,
                    marks.height,
                );
            }
        }
        if self.aperture_shape == ShapeChoice::Rounded {
            let radius = self.localizer.tr("aperture-radius");
            length(ui, &radius, &mut self.aperture_radius_mm, 0.0, marks.radius);
        }
        if self.aperture_shape == ShapeChoice::Polygon {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [84.0, 18.0],
                    egui::Label::new(
                        egui::RichText::new(self.localizer.tr("aperture-vertices"))
                            .size(10.5)
                            .color(if marks.vertices { warn } else { quiet }),
                    ),
                );
                ui.add(
                    egui::DragValue::new(&mut self.aperture_state.vertices)
                        .speed(1.0)
                        .range(3..=64u32),
                );
            });
        }
        if matches!(
            self.aperture_shape,
            ShapeChoice::Rectangle
                | ShapeChoice::Obround
                | ShapeChoice::Rounded
                | ShapeChoice::Polygon
        ) {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [84.0, 18.0],
                    egui::Label::new(
                        egui::RichText::new(self.localizer.tr("aperture-rotation"))
                            .size(10.5)
                            .color(if marks.rotation { warn } else { quiet }),
                    ),
                );
                ui.add(
                    egui::DragValue::new(&mut self.aperture_state.rotation)
                        .speed(1.0)
                        .range(-360.0..=360.0)
                        .suffix("°"),
                );
            });
        }
        self.extra_parameters(ui);
        if self.aperture_shape == ShapeChoice::Outline {
            self.outline_editor(ui);
        }
    }

    /// The parameters only the reference's extra shapes take.
    fn extra_parameters(&mut self, ui: &mut egui::Ui) {
        let quiet = self.theme.text_tertiary();
        let length = |ui: &mut egui::Ui, label: &str, value: &mut f32, minimum: f32| {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [84.0, 18.0],
                    egui::Label::new(egui::RichText::new(label).size(10.5).color(quiet)),
                );
                ui.add(
                    egui::DragValue::new(value)
                        .speed(0.01)
                        .range(minimum..=20.0)
                        .max_decimals(4)
                        .suffix(" mm"),
                );
            });
        };
        let count = |ui: &mut egui::Ui, label: String, value: &mut u32, maximum: u32| {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [84.0, 18.0],
                    egui::Label::new(egui::RichText::new(label).size(10.5).color(quiet)),
                );
                ui.add(egui::DragValue::new(value).speed(0.2).range(1..=maximum));
            });
        };
        match self.aperture_shape {
            ShapeChoice::Donut => {
                let thickness = self.localizer.tr("aperture-thickness");
                length(ui, &thickness, &mut self.aperture_state.thickness_mm, 0.01);
            }
            ShapeChoice::Thermal => {
                let inner = self.localizer.tr("aperture-inner");
                length(ui, &inner, &mut self.aperture_state.inner_mm, 0.01);
                let gap = self.localizer.tr("aperture-gap");
                length(ui, &gap, &mut self.aperture_state.gap_mm, 0.01);
                let spokes = self.localizer.tr("aperture-spokes");
                count(ui, spokes, &mut self.aperture_state.spokes, 24);
            }
            ShapeChoice::DPack => {
                let gap_x = self.localizer.tr("aperture-gap-x");
                length(ui, &gap_x, &mut self.aperture_state.gap_x_mm, 0.0);
                let gap_y = self.localizer.tr("aperture-gap-y");
                length(ui, &gap_y, &mut self.aperture_state.gap_y_mm, 0.0);
                let columns = self.localizer.tr("aperture-columns");
                count(ui, columns, &mut self.aperture_state.columns, 64);
                let rows = self.localizer.tr("aperture-rows");
                count(ui, rows, &mut self.aperture_state.rows, 64);
            }
            ShapeChoice::HomePlate => {
                let cut = self.localizer.tr("aperture-cut");
                length(ui, &cut, &mut self.aperture_state.cut_mm, 0.0);
            }
            _ => {}
        }
        if matches!(
            self.aperture_shape,
            ShapeChoice::Donut | ShapeChoice::Thermal | ShapeChoice::HomePlate
        ) {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [84.0, 18.0],
                    egui::Label::new(
                        egui::RichText::new(self.localizer.tr("aperture-rotation"))
                            .size(10.5)
                            .color(quiet),
                    ),
                );
                ui.add(
                    egui::DragValue::new(&mut self.aperture_state.rotation)
                        .speed(1.0)
                        .range(-360.0..=360.0)
                        .suffix("°"),
                );
            });
        }
    }

    /// The vertex table of a custom outline.
    fn outline_editor(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_sized(
                [84.0, 18.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("aperture-scale"))
                        .size(10.5)
                        .color(self.theme.text_tertiary()),
                ),
            );
            let mut scale = self.aperture_state.outline_scale.max(1.0);
            if ui
                .add(
                    egui::DragValue::new(&mut scale)
                        .speed(1.0)
                        .range(1.0..=1000.0)
                        .suffix(" %"),
                )
                .changed()
            {
                let factor = scale / self.aperture_state.outline_scale.max(1.0);
                self.aperture_state.outline_scale = scale;
                for vertex in &mut self.aperture_state.outline {
                    vertex[0] *= factor;
                    vertex[1] *= factor;
                }
            }
            if ui
                .button(self.localizer.tr("aperture-fit"))
                .on_hover_text(self.localizer.tr("aperture-fit-hint"))
                .clicked()
            {
                self.fit_outline();
            }
        });

        ui.add_space(4.0);
        let mut remove = None;
        egui::ScrollArea::vertical()
            .id_salt("outline-vertices")
            .max_height(150.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("outline-grid")
                    .num_columns(3)
                    .spacing([6.0, 2.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for (index, vertex) in self.aperture_state.outline.iter_mut().enumerate() {
                            ui.add(
                                egui::DragValue::new(&mut vertex[0])
                                    .speed(0.01)
                                    .max_decimals(4),
                            );
                            ui.add(
                                egui::DragValue::new(&mut vertex[1])
                                    .speed(0.01)
                                    .max_decimals(4),
                            );
                            if ui.small_button("×").clicked() {
                                remove = Some(index);
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(index) = remove
            && self.aperture_state.outline.len() > 3
        {
            self.aperture_state.outline.remove(index);
        }
        if ui
            .button(self.localizer.tr("aperture-add-vertex"))
            .clicked()
        {
            let last = self
                .aperture_state
                .outline
                .last()
                .copied()
                .unwrap_or([0.0, 0.0]);
            self.aperture_state.outline.push([last[0], last[1]]);
        }
    }

    /// Fits the outline back onto a standard shape: a circle when it is one, a
    /// rectangle otherwise, taken from the outline's own bounding box.
    fn fit_outline(&mut self) {
        let Some(rings) = ApertureShape::Outline {
            points: self
                .aperture_state
                .outline
                .iter()
                .map(|[x, y]| {
                    Point::new(
                        Nm::new((f64::from(*x) * 1e6) as i64),
                        Nm::new((f64::from(*y) * 1e6) as i64),
                    )
                })
                .collect(),
        }
        .outline() else {
            return;
        };
        let mut extent = (0i64, 0i64);
        for ring in &rings {
            for point in ring {
                extent.0 = extent.0.max(point.x.get().abs());
                extent.1 = extent.1.max(point.y.get().abs());
            }
        }
        let width = extent.0 as f32 / 1e6 * 2.0;
        let height = extent.1 as f32 / 1e6 * 2.0;
        if (width - height).abs() <= width.max(height) * 0.05 {
            self.aperture_shape = ShapeChoice::Circle;
            self.aperture_width_mm = width;
        } else {
            self.aperture_shape = ShapeChoice::Rectangle;
            self.aperture_width_mm = width;
            self.aperture_height_mm = height;
        }
    }
}
