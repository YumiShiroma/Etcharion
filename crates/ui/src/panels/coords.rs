//! The Coords panel: where the pointer is and how the view behaves.
//!
//! One design in every mode: the units sit on the card's own header line, the
//! two coordinates share a row with the grid step that moves them, and zoom and
//! snapping follow. The label column is fixed so the rows line up.

use crate::*;

/// Width of the row label column, in points.
const LABEL_W: f32 = 44.0;

/// The narrowest card that holds the readout and the step on one line.
const STEP_ROW_MIN: f32 = 392.0;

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
        self.coords_header(ui);
        // The step belongs to the figures: both are values the pointer is read
        // and moved in, so they share a line. On a card dragged narrow there is
        // no room for two fields, and the step takes the next line rather than
        // running past the edge.
        if ui.available_width() >= STEP_ROW_MIN {
            ui.horizontal(|ui| {
                self.cursor_status(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.coords_step(ui);
                });
            });
        } else {
            self.cursor_status(ui);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.coords_step(ui);
                });
            });
        }
        ui.add_space(2.0);
        self.coords_zoom(ui);
        self.coords_snap(ui);
    }

    /// The card header: its title, and the units the whole card is read in.
    ///
    /// The unit belongs to every figure below, so it sits beside the title
    /// instead of taking a row of its own at the bottom.
    fn coords_header(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-coords").to_uppercase())
                    .size(10.5)
                    .color(theme.text_tertiary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Right to left: "mil" goes in first, so the pair reads mm | mil.
                if crate::widgets::toggle_chip(ui, theme, self.units_mil, "mil").clicked() {
                    self.units_mil = true;
                }
                if crate::widgets::toggle_chip(ui, theme, !self.units_mil, "mm").clicked() {
                    self.units_mil = false;
                }
            });
        });
        ui.separator();
    }

    /// The grid step, beside the coordinates it moves.
    ///
    /// It belongs to grid snapping: with the grid off it changes nothing, and a
    /// value that cannot act should not look live.
    fn coords_step(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let step = self.localizer.tr("panel-grid-step");
        ui.add_enabled_ui(self.snap_grid, |ui| {
            egui::Frame::NONE
                .fill(theme.field())
                .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(7, 3))
                .show(ui, |ui| {
                    // The field is placed right to left by the row; its own
                    // content reads left to right like every other label.
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(step)
                                .size(10.0)
                                .color(theme.text_tertiary()),
                        );
                        ui.scope(|ui| {
                            ui.style_mut().drag_value_text_style = egui::TextStyle::Monospace;
                            ui.style_mut()
                                .text_styles
                                .insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.0));
                            // The unit is chosen on the header, so the field
                            // carries a bare number - and it is that unit's
                            // number, not millimetres wearing another name.
                            let mut step = if self.units_mil {
                                f64::from(self.snap_step_mm) * crate::MIL_PER_MM
                            } else {
                                f64::from(self.snap_step_mm)
                            };
                            let decimals = if self.units_mil { 2 } else { 4 };
                            if ui
                                .add(
                                    egui::DragValue::new(&mut step)
                                        .speed(if self.units_mil { 0.01 } else { 0.001 })
                                        .range(0.000_1..=99_999.999_9)
                                        .max_decimals(decimals),
                                )
                                .changed()
                            {
                                // The field's range is in the unit shown; the
                                // snap code works in millimetres and keeps its
                                // own floor.
                                let mm = if self.units_mil {
                                    step / crate::MIL_PER_MM
                                } else {
                                    step
                                };
                                self.snap_step_mm = (mm as f32).max(0.000_1);
                            }
                        });
                    });
                });
        });
    }

    /// Grid and object snapping.
    fn coords_snap(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let label = self.localizer.tr("panel-snap");
        let grid = self.localizer.tr("panel-grid");
        let object = self.localizer.tr("panel-snap-object-short");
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
}
