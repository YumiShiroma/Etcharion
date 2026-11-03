//! Arrows on the board for the findings of the checklist.
//!
//! The overlay the GPU draws carries one colour, so the pointers are painted by
//! egui over the canvas instead: each arrow keeps its severity colour, and its
//! size stays the same at every zoom because it is measured in points.
//!
//! Only the rule of the focused finding is marked: a board can hold thousands
//! of findings, and every one of them would turn the view into a field of
//! arrows. The focused one is drawn larger and with a ring.

use crate::view::View;
use crate::*;

/// How many arrows one rule may put on the board.
const MAX_MARKS: usize = 64;

impl Shell {
    /// Draws the pointers for the focused finding's rule.
    pub(crate) fn paint_finding_marks(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        let Some(index) = self.ui.dfm.locate else {
            return;
        };
        let Some(report) = self.dfm.as_ref() else {
            return;
        };
        let Some(focused) = report.findings.get(index) else {
            return;
        };
        let view = View::new(*self.camera, rect, pixels_per_point);
        let mut drawn = 0usize;
        for (other_index, finding) in report.findings.iter().enumerate() {
            if finding.rule != focused.rule || drawn >= MAX_MARKS {
                continue;
            }
            let point = egui::pos2(
                rect.min.x
                    + view.pixels([
                        finding.position_nm[0] as f32 / 1e6,
                        finding.position_nm[1] as f32 / 1e6,
                    ])[0]
                        / pixels_per_point,
                rect.min.y
                    + view.pixels([
                        finding.position_nm[0] as f32 / 1e6,
                        finding.position_nm[1] as f32 / 1e6,
                    ])[1]
                        / pixels_per_point,
            );
            if !rect.shrink(8.0).contains(point) {
                continue;
            }
            drawn += 1;
            let colour = match finding.severity {
                etcharion_dfm::Severity::Error => self.theme.danger(),
                etcharion_dfm::Severity::Warning => self.theme.warn(),
                etcharion_dfm::Severity::Info => self.theme.text_secondary(),
            };
            let focused_here = other_index == index;
            let stem = if focused_here { 34.0 } else { 22.0 };
            let width = if focused_here { 2.2 } else { 1.6 };
            painter.line_segment(
                [point - egui::vec2(0.0, stem), point - egui::vec2(0.0, 7.0)],
                egui::Stroke::new(width, colour),
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    point - egui::vec2(4.5, 8.0),
                    point - egui::vec2(-4.5, 8.0),
                    point,
                ],
                colour,
                egui::Stroke::NONE,
            ));
            painter.circle_stroke(point, 4.0, egui::Stroke::new(width, colour));
            if focused_here {
                painter.circle_stroke(point, 9.0, egui::Stroke::new(1.0, colour));
            }
        }
    }
}
