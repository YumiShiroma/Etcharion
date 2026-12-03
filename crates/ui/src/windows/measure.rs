//! Point-to-point measurement: the readout and the Panel-mode popup.
//!
//! The measure tool picks two points; the third panel of the mode shows the
//! distance and its components, and Panel mode raises the same numbers as a
//! popup because its third panel is the panelization settings, not the
//! inspector. Rules mode has no measure tool at all: the spec says it would not
//! work there.

use crate::*;

/// A finished measurement in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Measurement {
    /// Straight-line distance between the points.
    pub(crate) distance: f32,
    /// Horizontal component.
    pub(crate) dx: f32,
    /// Vertical component.
    pub(crate) dy: f32,
}

/// Measures the two picked points, or nothing while the pair is incomplete.
pub(crate) fn measured(points: &[[f32; 2]]) -> Option<Measurement> {
    let [from, to] = points else {
        return None;
    };
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    Some(Measurement {
        distance: (dx * dx + dy * dy).sqrt(),
        dx,
        dy,
    })
}

/// Whether a mode offers the measure tool.
pub(crate) fn available(mode: Mode) -> bool {
    mode != Mode::Dfm
}

/// The Panel-mode popup and whether it is open.
#[derive(Default)]
pub(crate) struct MeasureUi {
    /// The popup is showing the last measurement.
    pub(crate) popup: bool,
}

impl Shell {
    /// Leaves the measure tool and drops the pair with it.
    ///
    /// The dashed line belongs to the tool: a point that outlived its tool would
    /// hang from a click the operator has already cancelled.
    pub(crate) fn leave_measure(&mut self) {
        self.tool_mode = ToolMode::Select;
        if !self.measure.is_empty() {
            self.measure.clear();
            self.ui.measure_ui.popup = false;
            self.refresh_overlay();
        }
    }

    /// The measure key and the two buttons: armed once, dropped on the next
    /// press.
    pub(crate) fn toggle_measure(&mut self) {
        if self.tool_mode == ToolMode::Measure {
            self.leave_measure();
            return;
        }
        // One owner of the clicks: the armed command and the drawing tools step
        // aside, the same way they do when one of them takes over.
        self.pending = None;
        self.leave_trace();
        self.leave_polygon();
        self.leave_round();
        self.leave_flash_place();
        self.leave_library_place();
        self.leave_trim();
        self.cancel_panel_tool();
        self.tool_mode = ToolMode::Measure;
    }

    /// The measure block of the third panel: distance, ΔX and ΔY.
    pub(crate) fn measure_readout(&self, ui: &mut egui::Ui) {
        if measured(&self.measure).is_none() {
            return;
        }
        egui::Frame::NONE
            .fill(self.theme.field())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("measure-title").to_uppercase())
                        .size(9.5)
                        .color(self.theme.text_tertiary()),
                );
                self.measure_values(ui);
            });
        ui.add_space(6.0);
    }

    /// The three numbers, in the current unit.
    fn measure_values(&self, ui: &mut egui::Ui) {
        let Some(measure) = measured(&self.measure) else {
            return;
        };
        let scale = crate::unit_scale(self.units_mil) as f32;
        let unit = if self.units_mil { "mil" } else { "mm" };
        let decimals = if self.units_mil { 3 } else { 4 };
        egui::Grid::new("measure-values")
            .num_columns(2)
            .spacing([12.0, 3.0])
            .show(ui, |ui| {
                for (label, value) in [
                    ("measure-distance", measure.distance),
                    ("measure-dx", measure.dx),
                    ("measure-dy", measure.dy),
                ] {
                    ui.label(
                        egui::RichText::new(self.localizer.tr(label))
                            .size(11.0)
                            .color(self.theme.text_secondary()),
                    );
                    ui.label(
                        egui::RichText::new(format!("{:.decimals$} {unit}", value * scale))
                            .size(12.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                    ui.end_row();
                }
            });
    }

    /// Panel mode shows the finished measurement as a popup.
    pub(crate) fn measure_popup(&mut self, ctx: &egui::Context) {
        if measured(&self.measure).is_none() {
            self.ui.measure_ui.popup = false;
            return;
        }
        let mut open = self.ui.measure_ui.popup;
        window_above_chrome(self.localizer.tr("measure-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(300.0)
            .resizable(false)
            .show(ctx, |ui| self.measure_values(ui));
        self.ui.measure_ui.popup = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diagonal_measurement_reports_both_components() {
        let measure = measured(&[[1.0, 2.0], [4.0, 6.0]]).unwrap();
        assert_eq!(measure.dx, 3.0);
        assert_eq!(measure.dy, 4.0);
        assert_eq!(measure.distance, 5.0, "a 3-4-5 triangle");
    }

    #[test]
    fn an_orthogonal_measurement_has_one_zero_component() {
        let measure = measured(&[[0.0, 0.0], [0.0, -2.5]]).unwrap();
        assert_eq!(measure.dx, 0.0);
        assert_eq!(measure.dy, -2.5);
        assert_eq!(measure.distance, 2.5);
    }

    #[test]
    fn an_incomplete_pair_measures_nothing() {
        assert!(measured(&[]).is_none());
        assert!(measured(&[[1.0, 1.0]]).is_none());
    }

    #[test]
    fn rules_mode_has_no_measure_tool() {
        assert!(!available(Mode::Dfm));
        assert!(available(Mode::Cam));
        assert!(available(Mode::Panelize));
    }
}
