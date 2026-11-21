//! The Coords panel: where the pointer is and how the view behaves.
//!
//! One design in every mode: the units sit on the card's own header line, the
//! two coordinates share a row with the grid step that moves them, and zoom and
//! snapping follow. The label column is fixed so the rows line up.

use crate::*;

/// Width of the row label column, in points.
const LABEL_W: f32 = 44.0;

/// The narrowest card that holds the readout and the step on one line.
const STEP_ROW_MIN: f32 = 372.0;

/// A typed grid step as the millimetres the snap code works in.
///
/// The field shows the unit the card's header chose; the grid is spaced in
/// millimetres, and it keeps its own floor so a typed zero cannot collapse the
/// grid to nothing.
fn step_in_mm(typed: f64, mils: bool) -> f32 {
    let mm = if mils {
        typed / crate::MIL_PER_MM
    } else {
        typed
    };
    (mm as f32).max(0.000_1)
}

/// The grid step as a field: the label, then the figure in the chosen unit.
///
/// The step is a property of the grid, not of the snap mode. Turning snapping
/// off changes what a click does, not the spacing the grid is drawn at, so the
/// field is always live and editing it re-spaces the grid at once. `None` means
/// nobody touched the figure this frame.
pub(crate) fn grid_step_field(
    ui: &mut egui::Ui,
    theme: Theme,
    label: &str,
    step_mm: f32,
    mils: bool,
) -> Option<f32> {
    let mut typed = if mils {
        f64::from(step_mm) * crate::MIL_PER_MM
    } else {
        f64::from(step_mm)
    };
    let mut chosen = None;
    egui::Frame::NONE
        .fill(theme.field())
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .size(12.0)
                        .color(theme.text_tertiary()),
                );
                ui.scope(|ui| {
                    ui.style_mut().drag_value_text_style = egui::TextStyle::Monospace;
                    ui.style_mut()
                        .text_styles
                        .insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.0));
                    // The field's range is in the unit shown; the millimetres
                    // are what the snap code keeps.
                    if ui
                        .add(
                            egui::DragValue::new(&mut typed)
                                .speed(if mils { 0.01 } else { 0.001 })
                                .range(0.000_1..=99_999.999_9)
                                .max_decimals(if mils { 2 } else { 4 }),
                        )
                        .changed()
                    {
                        chosen = Some(step_in_mm(typed, mils));
                    }
                });
            });
        });
    chosen
}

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
                ui.add_space(4.0);
                self.coords_step(ui);
            });
        } else {
            self.cursor_status(ui);
            self.coords_step(ui);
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
                    self.layout.units_mil = true;
                    self.layout.save();
                }
                if crate::widgets::toggle_chip(ui, theme, !self.units_mil, "mm").clicked() {
                    self.units_mil = false;
                    self.layout.units_mil = false;
                    self.layout.save();
                }
            });
        });
        ui.separator();
    }

    /// The grid step, beside the coordinates it moves.
    ///
    /// The spacing belongs to the grid, so the field is editable with grid
    /// snapping off: the Snap chips below decide what a click does, not how far
    /// apart the grid's lines are drawn.
    fn coords_step(&mut self, ui: &mut egui::Ui) {
        let label = self.localizer.tr("panel-grid-step");
        if let Some(mm) = grid_step_field(
            ui,
            self.theme,
            &label,
            self.layout.snap_step_mm,
            self.units_mil,
        ) {
            self.layout.snap_step_mm = mm;
        }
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
            if crate::widgets::toggle_chip(ui, theme, self.layout.snap_grid, grid)
                .on_hover_text(grid_hint)
                .clicked()
            {
                self.layout.snap_grid = !self.layout.snap_grid;
            }
            if crate::widgets::toggle_chip(ui, theme, self.layout.snap_object, object)
                .on_hover_text(object_hint)
                .clicked()
            {
                self.layout.snap_object = !self.layout.snap_object;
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
        let percent = if self.frame.fit_scale > 0.0 {
            self.camera.scale / self.frame.fit_scale * 100.0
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

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT, Queryable};

    /// The card's state for the step test: the two snap toggles and the step.
    #[derive(Default)]
    struct StepProbe {
        snap_grid: bool,
        snap_object: bool,
        step_mm: f32,
    }

    #[test]
    fn a_typed_step_is_millimetres_whatever_unit_is_shown() {
        assert!((step_in_mm(1000.0, true) - 25.4).abs() < 1e-6);
        assert!((step_in_mm(2.5, false) - 2.5).abs() < f32::EPSILON);
        assert_eq!(step_in_mm(0.0, false), 0.000_1);
    }

    #[test]
    fn the_grid_step_stays_editable_with_both_snap_toggles_off() {
        for (grid, object) in [(false, false), (true, false), (false, true), (true, true)] {
            let probe = StepProbe {
                snap_grid: grid,
                snap_object: object,
                step_mm: 1.0,
            };
            let mut harness = egui_kittest::Harness::new_ui_state(
                |ui, probe: &mut StepProbe| {
                    crate::Theme::Dark.apply(ui.ctx());
                    // The two chips the step used to hang on, drawn in the
                    // state each case names. Neither click may reach the field.
                    if crate::widgets::toggle_chip(ui, crate::Theme::Dark, probe.snap_grid, "Grid")
                        .clicked()
                    {
                        probe.snap_grid = !probe.snap_grid;
                    }
                    if crate::widgets::toggle_chip(
                        ui,
                        crate::Theme::Dark,
                        probe.snap_object,
                        "Object",
                    )
                    .clicked()
                    {
                        probe.snap_object = !probe.snap_object;
                    }
                    grid_step_field(ui, crate::Theme::Dark, "Grid step", probe.step_mm, false);
                },
                probe,
            );
            harness.run();
            let field = harness.get_by_role(egui::accesskit::Role::SpinButton);
            assert!(
                !field.accesskit_node().is_disabled(),
                "snap grid {grid}, object {object}: the step field was disabled"
            );
        }
    }
}
