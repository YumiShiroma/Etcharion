//! The Coords panel: where the pointer is and how the view behaves.
//!
//! One design in every mode: the two coordinates first, then three aligned
//! rows — snap and grid step, zoom, units. The label column is fixed so the
//! controls line up, and the grid step appears once, in the row it belongs to,
//! instead of being printed under the coordinates as well.

use crate::*;

/// Width of the row label column, in points.
const LABEL_W: f32 = 44.0;

/// One row of the card: the quiet label, then the control.
fn coords_row(
    ui: &mut egui::Ui,
    label: String,
    colour: egui::Color32,
    content: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [LABEL_W, 18.0],
            egui::Label::new(egui::RichText::new(label).size(9.0).color(colour)),
        );
        content(ui);
    });
}

impl Shell {
    pub(crate) fn coords_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(ui, "panel-coords", "");
        self.cursor_status(ui);
        ui.add_space(2.0);
        self.coords_snap(ui);
        self.coords_zoom(ui);
        self.coords_units(ui);
    }

    /// Grid and object snapping, with the grid step that belongs to them.
    fn coords_snap(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let label = self.localizer.tr("panel-snap");
        let grid = self.localizer.tr("panel-grid");
        let object = self.localizer.tr("panel-snap-object-short");
        let step = self.localizer.tr("panel-grid-step");
        let grid_hint = self.localizer.tr("panel-snap-grid");
        let object_hint = self.localizer.tr("panel-snap-object");
        coords_row(ui, label, theme.text_tertiary(), |ui| {
            if crate::widgets::toggle_chip(ui, theme, self.snap_grid, grid)
                .on_hover_text(grid_hint)
                .clicked()
            {
                self.snap_grid = !self.snap_grid;
            }
            if crate::widgets::toggle_chip(ui, theme, self.snap_object, object)
                .on_hover_text(object_hint)
                .clicked()
            {
                self.snap_object = !self.snap_object;
            }
            // The step belongs to grid snapping: with the grid off it changes
            // nothing, and a value that cannot act should not look live. It sits
            // in a field of its own, at the size the coordinates are read at:
            // as quiet text at the far edge it was not clear that it is a value
            // one can change.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::Frame::NONE
                    .fill(theme.field())
                    .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
                    .corner_radius(egui::CornerRadius::same(4))
                    .inner_margin(egui::Margin::symmetric(7, 3))
                    .show(ui, |ui| {
                        ui.scope(|ui| {
                            ui.style_mut().drag_value_text_style = egui::TextStyle::Monospace;
                            ui.style_mut()
                                .text_styles
                                .insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.0));
                            ui.add_enabled(
                                self.snap_grid,
                                egui::DragValue::new(&mut self.snap_step_mm)
                                    .speed(0.001)
                                    .range(0.000_1..=99_999.999_9)
                                    .max_decimals(4)
                                    .suffix(" mm"),
                            );
                        });
                    });
                ui.label(
                    egui::RichText::new(step)
                        .size(10.0)
                        .color(theme.text_tertiary()),
                );
            });
        });
    }

    /// Zoom slider and percentage.
    ///
    /// The slider takes the whole row: the zoom is dragged often, and a short
    /// track makes a small correction a matter of luck.
    fn coords_zoom(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let label = self.localizer.tr("panel-zoom");
        let percent = if self.fit_scale > 0.0 {
            self.camera.scale / self.fit_scale * 100.0
        } else {
            100.0
        };
        coords_row(ui, label, theme.text_tertiary(), |ui| {
            let reserved = 38.0;
            ui.spacing_mut().slider_width = (ui.available_width() - reserved).max(60.0);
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
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{percent:.0}%"))
                        .size(10.0)
                        .monospace()
                        .color(theme.text_secondary()),
                );
            });
        });
    }

    /// Millimetres or mils.
    fn coords_units(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let label = self.localizer.tr("panel-units");
        coords_row(ui, label, theme.text_tertiary(), |ui| {
            if crate::widgets::toggle_chip(ui, theme, !self.units_mil, "mm").clicked() {
                self.units_mil = false;
            }
            if crate::widgets::toggle_chip(ui, theme, self.units_mil, "mil").clicked() {
                self.units_mil = true;
            }
        });
    }
}
