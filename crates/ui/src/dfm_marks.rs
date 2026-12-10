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
    /// Circles every paste opening below a release threshold.
    fn paint_stencil_marks(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        let Some(summary) = &self.editors.stencil else {
            return;
        };
        let view = View::new(*self.camera, rect, pixels_per_point);
        let stroke = egui::Stroke::new(1.2, self.theme.warn());
        for issue in summary.issues.iter().take(MAX_MARKS * 4) {
            let [x, y] = view.pixels([
                issue.point.x.get() as f32 / 1e6,
                issue.point.y.get() as f32 / 1e6,
            ]);
            let point = egui::pos2(
                rect.min.x + x / pixels_per_point,
                rect.min.y + y / pixels_per_point,
            );
            if rect.contains(point) {
                painter.circle_stroke(point, 6.0, stroke);
            }
        }
    }

    /// Draws the pointers for the focused finding's rule.
    pub(crate) fn paint_finding_marks(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        if self.mode == Mode::Stencil {
            self.paint_stencil_marks(painter, rect, pixels_per_point);
        }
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
        let colour = match focused.severity {
            etcharion_dfm::Severity::Error => self.theme.danger(),
            etcharion_dfm::Severity::Warning => self.theme.warn(),
            etcharion_dfm::Severity::Info => self.theme.text_secondary(),
        };
        // A rule that points at one object keeps no site list: the object's own
        // position is the site.
        let fallback = etcharion_dfm::Site {
            position_nm: focused.position_nm,
            measured_nm: focused.measured_nm,
            a_nm: None,
            b_nm: None,
        };
        let sites: &[etcharion_dfm::Site] = if focused.sites.is_empty() {
            std::slice::from_ref(&fallback)
        } else {
            &focused.sites
        };
        let site = sites.get(self.ui.dfm.site).or_else(|| sites.first());
        let to_point = |world: [i64; 2]| {
            let [x, y] = view.pixels([world[0] as f32 / 1e6, world[1] as f32 / 1e6]);
            egui::pos2(
                rect.min.x + x / pixels_per_point,
                rect.min.y + y / pixels_per_point,
            )
        };

        // The focused spot: a 45-degree arrow, and the measured line when the
        // rule compared a pair. A spot outside the view gets the same edge
        // marker its siblings do, so the finding is never silently lost.
        if let Some(site) = site {
            let point = to_point(site.position_nm);
            if stage.contains(point) {
                paint_site(
                    painter,
                    &view,
                    rect,
                    pixels_per_point,
                    colour,
                    site,
                    self.theme,
                );
            } else if let Some(at) = edge_point(edge_rect, point) {
                edge_marker(painter, at, point, colour);
            }
        }

        // The rule's other spots: small dots, or an arrow on the border when
        // they are outside the view.
        for (index, site) in sites.iter().enumerate().take(MAX_MARKS) {
            if index == self.ui.dfm.site {
                continue;
            }
            let point = to_point(site.position_nm);
            if stage.contains(point) {
                painter.circle_filled(point, 3.2, colour.gamma_multiply(0.85));
            } else if let Some(at) = edge_point(edge_rect, point) {
                edge_marker(painter, at, point, colour);
            }
        }
    }
}

/// The arrow and the measured line for the spot being looked at.
fn paint_site(
    painter: &egui::Painter,
    view: &View,
    rect: egui::Rect,
    pixels_per_point: f32,
    colour: egui::Color32,
    site: &etcharion_dfm::Site,
    theme: Theme,
) {
    let to_point = |world: [i64; 2]| {
        let [x, y] = view.pixels([world[0] as f32 / 1e6, world[1] as f32 / 1e6]);
        egui::pos2(
            rect.min.x + x / pixels_per_point,
            rect.min.y + y / pixels_per_point,
        )
    };
    let point = to_point(site.position_nm);

    let back = egui::vec2(-0.707, -0.707);
    painter.line_segment(
        [point + back * 40.0, point + back * 13.0],
        egui::Stroke::new(3.0, colour),
    );
    let side = egui::vec2(0.707, -0.707);
    painter.add(egui::Shape::convex_polygon(
        vec![
            point,
            point + back * 15.0 + side * 6.0,
            point + back * 15.0 - side * 6.0,
        ],
        colour,
        egui::Stroke::NONE,
    ));
    painter.circle_stroke(point, 7.0, egui::Stroke::new(1.8, colour));
    if let (Some([ax, ay]), Some([bx, by])) = (site.a_nm, site.b_nm) {
        let from = to_point([ax, ay]);
        let to = to_point([bx, by]);
        painter.line_segment([from, to], egui::Stroke::new(2.2, colour));
        let along = (to - from).normalized();
        let mut across = egui::vec2(-along.y, along.x);
        // The label goes beside the line, on the side away from the
        // arrow that points at it.
        if across.dot(egui::vec2(1.0, 1.0)) < 0.0 {
            across = -across;
        }
        let tick = 8.0;
        for end in [from, to] {
            painter.line_segment(
                [end - across * tick, end + across * tick],
                egui::Stroke::new(2.2, colour),
            );
        }
        let middle = from + (to - from) * 0.5 + across * 24.0;
        let text = format!("{:.4} mm", Nm::new(site.measured_nm).to_mm());
        let width = text.len() as f32 * 6.6 + 10.0;
        let box_rect = egui::Rect::from_center_size(middle, egui::vec2(width, 18.0));
        painter.rect_filled(box_rect, 4.0, theme.scrim());
        painter.text(
            middle,
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::monospace(10.5),
            colour,
        );
    }
}

/// A triangle on the edge, pointing towards a spot outside the view.
fn edge_marker(painter: &egui::Painter, at: egui::Pos2, target: egui::Pos2, colour: egui::Color32) {
    let angle = (target - at).angle();
    let triangle = [
        egui::vec2(8.0, 0.0),
        egui::vec2(-5.0, 5.0),
        egui::vec2(-5.0, -5.0),
    ]
    .map(|offset| at + rotate(offset, angle));
    painter.add(egui::Shape::convex_polygon(
        triangle.to_vec(),
        colour.gamma_multiply(0.8),
        egui::Stroke::NONE,
    ));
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
