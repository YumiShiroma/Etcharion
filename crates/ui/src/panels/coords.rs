//! The Coords panel: where the pointer is and how the view behaves.
//!
//! The sketch puts it under the layer list: the two coordinates, the grid scale,
//! snapping, zoom, units and the space origin. The command chips that used to
//! share this block stay in the thin status line under it, so a long list of
//! controls and a running command never fight for the same space.

use crate::*;

impl Shell {
    pub(crate) fn coords_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(ui, "panel-coords", "");
        self.cursor_status(ui);
        ui.separator();
        self.coords_snap(ui);
        self.coords_zoom(ui);
        self.coords_units(ui);
    }

    /// Grid and object snapping.
    fn coords_snap(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-snap"))
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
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
            ui.add(
                egui::DragValue::new(&mut self.snap_step_mm)
                    .speed(0.001)
                    .range(0.000_1..=99_999.999_9)
                    .max_decimals(4)
                    .suffix(" mm"),
            );
        });
    }

    /// Zoom slider and percentage.
    fn coords_zoom(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-zoom"))
                    .size(10.0)
                    .color(self.theme.text_tertiary()),
            );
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
            ui.label(
                egui::RichText::new(format!("{percent:.0}%"))
                    .size(9.5)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
        });
    }

    /// Millimetres or mils.
    fn coords_units(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-units"))
                    .size(9.5)
                    .color(self.theme.text_tertiary()),
            );
            ui.selectable_value(&mut self.units_mil, false, "mm");
            ui.selectable_value(&mut self.units_mil, true, "mil");
        });
    }
}
