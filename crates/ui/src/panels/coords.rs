//! The Coords panel: where the pointer is and how the view behaves.
//!
//! One design in every mode: the two coordinates first, then three aligned
//! rows — snap and grid step, zoom, units. The label column is fixed so the
//! controls line up, and the grid step appears once, in the row it belongs to,
//! instead of being printed under the coordinates as well.

use crate::*;

/// Width of the row label column, in points.
const LABEL_W: f32 = 44.0;

impl Shell {
    pub(crate) fn coords_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(ui, "panel-coords", "");
        self.cursor_status(ui);
        ui.add_space(2.0);
        self.coords_snap(ui);
        self.coords_zoom(ui);
        self.coords_units(ui);
    }

    /// The label cell every row starts with.
    pub(crate) fn coords_text(&self, ui: &mut egui::Ui, text: &str) {
        ui.add_sized(
            [LABEL_W, 16.0],
            egui::Label::new(
                egui::RichText::new(text)
                    .size(9.0)
                    .color(self.theme.text_tertiary()),
            ),
        );
    }

    /// The label cell, translated.
    fn coords_label(&self, ui: &mut egui::Ui, key: &str) {
        self.coords_text(ui, &self.localizer.tr(key));
    }

    /// Grid and object snapping, with the grid step that belongs to them.
    fn coords_snap(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            self.coords_label(ui, "panel-snap");
            if ui
                .selectable_label(self.snap_grid, self.localizer.tr("panel-grid"))
                .on_hover_text(self.localizer.tr("panel-snap-grid"))
                .clicked()
            {
                self.snap_grid = !self.snap_grid;
            }
            if ui
                .selectable_label(
                    self.snap_object,
                    self.localizer.tr("panel-snap-object-short"),
                )
                .on_hover_text(self.localizer.tr("panel-snap-object"))
                .clicked()
            {
                self.snap_object = !self.snap_object;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(
                    egui::DragValue::new(&mut self.snap_step_mm)
                        .speed(0.001)
                        .range(0.000_1..=99_999.999_9)
                        .max_decimals(4)
                        .suffix(" mm"),
                );
                ui.label(
                    egui::RichText::new(self.localizer.tr("panel-grid-step"))
                        .size(9.0)
                        .color(self.theme.text_tertiary()),
                );
            });
        });
    }

    /// Zoom slider and percentage.
    fn coords_zoom(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            self.coords_label(ui, "panel-zoom");
            let mut log = self.camera.scale.max(1e-5).log10();
            if ui
                .add(
                    egui::Slider::new(&mut log, -3.0..=4.0)
                        .show_value(false)
                        .trailing_fill(true),
                )
                .changed()
            {
                self.set_zoom(10.0_f32.powf(log));
            }
            let percent = if self.fit_scale > 0.0 {
                self.camera.scale / self.fit_scale * 100.0
            } else {
                100.0
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{percent:.0}%"))
                        .size(9.5)
                        .monospace()
                        .color(self.theme.text_secondary()),
                );
            });
        });
    }

    /// Millimetres or mils.
    fn coords_units(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            self.coords_label(ui, "panel-units");
            ui.selectable_value(&mut self.units_mil, false, "mm");
            ui.selectable_value(&mut self.units_mil, true, "mil");
        });
    }
}
