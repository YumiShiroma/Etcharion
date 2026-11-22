//! Panel mode's settings: three steps, a live map and a pinned build.
//!
//! The eleven fields used to be one flat list; they are grouped by the question
//! they answer — what the array is, what is added to it, and what comes out —
//! and each step keeps its own summary in the header when it is folded. The map
//! and the numbers come from the same grid the build uses, so the panel shows
//! what will be made before it is made.

use crate::*;
use etcharion_ops::{FiducialSides, FrameAttachment, PanelMetrics, PanelSummary, RailSides};

mod result;
mod settings;
mod tabs;
mod tabs_actions;

pub(crate) use tabs::{PanelTool, TabSelection, TabTool};

/// What the last build produced, kept while the panel is the board.
///
/// The board is replaced by the panel, so the size, the seams and whether the
/// outline was boxed cannot be measured again: the numbers are frozen at the
/// build and dropped on Reset.
#[derive(Debug, Default)]
pub(crate) struct PanelBuild {
    /// The report shown in Info and the status line.
    pub(crate) summary: Option<PanelSummary>,
    /// The same build's size and feature counts, for the settings panel.
    pub(crate) metrics: Option<PanelMetrics>,
}

/// How tall the settings panel wants to be: the three steps and the footer.
pub(crate) const PANEL_HEIGHT: f32 = 480.0;

/// Panel mode's three steps, folded or open.
///
/// The array starts folded: its summary already says what the grid is, and the
/// map below is what the panel is opened for.
#[derive(Debug)]
pub(crate) struct PanelSteps(pub(crate) [bool; 3]);

impl Default for PanelSteps {
    fn default() -> Self {
        Self([true, false, false])
    }
}

impl Shell {
    /// The left panel in Panel mode.
    pub(crate) fn panelize_panel(&mut self, ui: &mut egui::Ui) {
        // After a build the board is the panel, so measuring it would array the
        // array; the numbers stay those of the build until Reset.
        let metrics = match self.editors.panel_build.summary {
            Some(_) => self.editors.panel_build.metrics,
            None => etcharion_ops::measure_panel(&self.board, &self.editors.panel_spec).ok(),
        };
        let quiet = self.theme.text_tertiary();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("mode-panelize"))
                    .size(11.5)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.help_link(ui, windows::HelpTopic::Panel);
                if let Some(metrics) = metrics {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} × {} · {:.2} × {:.2} mm",
                            self.editors.panel_spec.columns,
                            self.editors.panel_spec.rows,
                            Nm::new(metrics.panel_w_nm).to_mm(),
                            Nm::new(metrics.panel_h_nm).to_mm()
                        ))
                        .size(9.0)
                        .monospace()
                        .color(quiet),
                    );
                }
            });
        });
        ui.separator();

        // The footer never scrolls: Build is the one control that must stay
        // reachable whatever is unfolded above it.
        let body = (ui.available_height() - 42.0).max(160.0);
        egui::ScrollArea::vertical()
            .id_salt("panel-steps")
            .max_height(body)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.panel_array_step(ui, metrics);
                self.panel_feature_step(ui);
                self.panel_result_step(ui, metrics);
            });
        self.panel_build_footer(ui);
    }
}
