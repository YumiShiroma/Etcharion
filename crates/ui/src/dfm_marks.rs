//! Arrows on the board for the findings of the checklist.
//!
//! The overlay the GPU draws carries one colour, so the pointers are painted by
//! egui over the canvas instead: each arrow keeps its severity colour, and its
//! size stays the same at every zoom because it is measured in points.
//!
//! Only the rule of the focused finding is marked: a board can hold thousands
//! of findings, and every one of them would turn the view into a field of
//! arrows. Findings outside the view get a marker on the edge of the canvas
//! pointing towards them, so a rule's other sites are not silently lost when
//! the camera is close.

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
        // Markers live in the stage, not the window: the window edges are under
        // the panels, and an arrow there would never be seen.
        let stage = self
            .layout
            .visible_rect(painter.ctx().content_rect())
            .shrink(2.0);
        let edge_rect = stage.shrink(16.0);
        let mut drawn = 0usize;
        for (other_index, finding) in report.findings.iter().enumerate() {
            if finding.rule != focused.rule || drawn >= MAX_MARKS {
                continue;
            }
            let [x, y] = view.pixels([
                finding.position_nm[0] as f32 / 1e6,
                finding.position_nm[1] as f32 / 1e6,
            ]);
            let point = egui::pos2(
                rect.min.x + x / pixels_per_point,
                rect.min.y + y / pixels_per_point,
            );
            let colour = match finding.severity {
                etcharion_dfm::Severity::Error => self.theme.danger(),
                etcharion_dfm::Severity::Warning => self.theme.warn(),
                etcharion_dfm::Severity::Info => self.theme.text_secondary(),
            };
            drawn += 1;
            if stage.contains(point) {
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
            } else if let Some(at) = edge_point(edge_rect, point) {
                // An arrow on the border, turned towards the site: the direction
                // matters, the distance does not.
                let angle = (point - edge_rect.center()).angle();
                let triangle = [
                    egui::vec2(8.0, 0.0),
                    egui::vec2(-5.0, 5.0),
                    egui::vec2(-5.0, -5.0),
                ]
                .map(|offset| at + rotate(offset, angle));
                painter.add(egui::Shape::convex_polygon(
                    triangle.to_vec(),
                    colour.gamma_multiply(0.85),
                    egui::Stroke::NONE,
                ));
            }
        }
    }
}

/// Where the ray from the centre towards `target` leaves `rect`.
fn edge_point(rect: egui::Rect, target: egui::Pos2) -> Option<egui::Pos2> {
    let centre = rect.center();
    let delta = target - centre;
    if delta.length_sq() < 1e-6 {
        return None;
    }
    let direction = delta.normalized();
    let half = rect.size() * 0.5;
    let horizontal = if direction.x.abs() > 1e-4 {
        half.x / direction.x.abs()
    } else {
        f32::INFINITY
    };
    let vertical = if direction.y.abs() > 1e-4 {
        half.y / direction.y.abs()
    } else {
        f32::INFINITY
    };
    let distance = horizontal.min(vertical);
    distance.is_finite().then(|| centre + direction * distance)
}

fn rotate(offset: egui::Vec2, angle: f32) -> egui::Vec2 {
    let (sin, cos) = angle.sin_cos();
    egui::vec2(
        offset.x * cos - offset.y * sin,
        offset.x * sin + offset.y * cos,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edge_marker_sits_on_the_border_towards_the_target() {
        let rect = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(100.0, 50.0));
        let right = edge_point(rect, egui::pos2(1000.0, 25.0)).expect("a point");
        assert!(
            (right.x - 100.0).abs() < 0.01,
            "the ray leaves on the right"
        );
        assert!((right.y - 25.0).abs() < 0.01);
        let above = edge_point(rect, egui::pos2(50.0, -500.0)).expect("a point");
        assert!((above.y - 0.0).abs() < 0.01, "the ray leaves at the top");
        assert!((above.x - 50.0).abs() < 0.01);
        assert!(
            edge_point(rect, rect.center()).is_none(),
            "a centred target has no edge"
        );
    }
}
