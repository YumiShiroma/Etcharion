//! Panel mode's settings: three steps, a live map and a pinned build.
//!
//! The eleven fields used to be one flat list; they are grouped by the question
//! they answer — what the array is, what is added to it, and what comes out —
//! and each step keeps its own summary in the header when it is folded. The map
//! and the numbers come from the same grid the build uses, so the panel shows
//! what will be made before it is made.

use crate::*;
use etcharion_ops::{
    FiducialSides, FrameAttachment, InnerRails, PanelMetrics, PanelSummary, RailSides,
};

mod bridge;
pub(crate) mod bridge_actions;
mod footer;
mod result;
mod settings;
mod tabs;
pub(crate) mod tabs_actions;

pub(crate) use bridge::BridgeTool;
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
    /// The specification the build was made from.
    ///
    /// The footer says `Rebuild panel` once the settings move away from it;
    /// Reset drops it with the rest.
    pub(crate) spec: Option<etcharion_ops::PanelSpec>,
}

/// How tall the settings panel wants to be: the three steps and the footer.
pub(crate) const PANEL_HEIGHT: f32 = 480.0;

/// Panel mode's three steps, folded or open.
///
/// The flag is "collapsed", so `false` is an open step and `Default` gives three
/// of them: the array is the one a new panel needs first, and a step the owner
/// closes stays closed across frames and builds.
#[derive(Debug, Default)]
pub(crate) struct PanelSteps(pub(crate) [bool; 3]);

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

        // The footer never scrolls: Build is the one control that must stay
        // reachable whatever is unfolded above it. It takes its own height —
        // the Reset question wraps onto a second row at the panel's width — and
        // the steps get exactly what is left above it. The panel draws the
        // separator the old row needed.
        egui::Panel::bottom("panel-build-footer")
            .frame(egui::Frame::NONE)
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                self.panel_build_footer(ui);
            });
        egui::ScrollArea::vertical()
            .id_salt("panel-steps")
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.panel_array_step(ui, metrics);
                self.panel_feature_step(ui);
                self.panel_result_step(ui, metrics);
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::{DocumentId, panel_in_front};
    use crate::panels::panel_mode::tabs_actions::switch_cancels_panel_tool;

    #[test]
    fn every_step_starts_open() {
        // The flag is "collapsed": all three start unfolded, and the owner folds
        // the ones they do not need.
        let steps = PanelSteps::default();
        assert!(
            !steps.0[0] && !steps.0[1] && !steps.0[2],
            "a step starts collapsed"
        );
    }

    #[test]
    fn panel_keys_arm_the_board_tool_on_the_source_board() {
        // Before the first Build the document is the source, so the tab tools
        // must not own R or Delete even though the mode is Panel.
        assert!(!panel_in_front(DocumentId::Source));
        assert!(panel_in_front(DocumentId::Panel));
    }

    #[test]
    fn leaving_the_panel_cancels_its_tool() {
        // Panel → Source drops the arm before the boards swap.
        assert!(switch_cancels_panel_tool(
            DocumentId::Source,
            DocumentId::Panel
        ));
        // Source → Panel and a switch to the document already in front do not.
        assert!(!switch_cancels_panel_tool(
            DocumentId::Panel,
            DocumentId::Source
        ));
        assert!(!switch_cancels_panel_tool(
            DocumentId::Source,
            DocumentId::Source
        ));
        assert!(!switch_cancels_panel_tool(
            DocumentId::Panel,
            DocumentId::Panel
        ));
    }
}
