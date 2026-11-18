//! Part rectangles and their centre crosshairs, drawn in the board overlay.
//!
//! The arithmetic lives in [`crate::part_frame::part_frame`], which the
//! `parts --frames` command calls too, so a frame can be checked as numbers
//! instead of pixels. This module only turns the frame it returns into lines and
//! a filled polygon.

use etcharion_model::LayerSide;

use crate::part_frame::{PartFrame, part_frame};
use crate::*;

/// Half the crosshair, millimetres.
const CROSS: f64 = 0.6;

/// Appends the rectangle and the centre crosshair of one part.
pub(crate) fn push_part(lines: &mut Vec<([f32; 2], [f32; 2])>, frame: &PartFrame) {
    let corners = frame.corners;
    for index in 0..4 {
        lines.push((corners[index], corners[(index + 1) % 4]));
    }
    let centre = [frame.centroid[0] as f32, frame.centroid[1] as f32];
    lines.push((
        [centre[0] - CROSS as f32, centre[1]],
        [centre[0] + CROSS as f32, centre[1]],
    ));
    lines.push((
        [centre[0], centre[1] - CROSS as f32],
        [centre[0], centre[1] + CROSS as f32],
    ));
}

impl Shell {
    /// Centres the view on a part.
    pub(crate) fn focus_part(&mut self, index: usize) {
        let Some(component) = self.board.components.get(index) else {
            return;
        };
        let centroid = component.centroid();
        self.camera.centre = [centroid.x.get() as f32 / 1e6, centroid.y.get() as f32 / 1e6];
    }

    /// The selected part's rectangle filled with the accent colour, drawn over
    /// the board in screen space: the overlay pass carries lines only.
    pub(crate) fn paint_part_fill(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        let Some(index) = self.editors.component_selection else {
            return;
        };
        let Some(component) = self.board.components.get(index) else {
            return;
        };
        // A hidden side keeps its selected part invisible too.
        let visible = match component.side {
            LayerSide::Bottom => self.layout.show_bottom_parts,
            _ => self.layout.show_top_parts,
        };
        if !visible {
            return;
        }
        let Some(frame) = part_frame(&self.board, index, Some(&self.index)) else {
            return;
        };
        let viewport = [
            rect.width() * pixels_per_point,
            rect.height() * pixels_per_point,
        ];
        let scale = self.camera.scale;
        let centre = self.camera.centre;
        let to_screen = |x: f32, y: f32| {
            egui::pos2(
                rect.min.x + ((x - centre[0]) * scale + viewport[0] * 0.5) / pixels_per_point,
                rect.min.y + (viewport[1] * 0.5 - (y - centre[1]) * scale) / pixels_per_point,
            )
        };
        let screen = frame.corners.map(|corner| to_screen(corner[0], corner[1]));
        painter.add(egui::Shape::convex_polygon(
            screen.to_vec(),
            self.theme.accent().gamma_multiply(0.3),
            egui::Stroke::new(1.5, self.theme.accent()),
        ));
    }

    /// The selected part, drawn where it sits.
    pub(crate) fn selected_part_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        let Some(index) = self.editors.component_selection else {
            return;
        };
        if let Some(frame) = part_frame(&self.board, index, Some(&self.index)) {
            push_part(lines, &frame);
        }
    }

    /// Every part of the sides whose view layer is on.
    pub(crate) fn parts_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        for (index, component) in self.board.components.iter().enumerate() {
            let visible = match component.side {
                LayerSide::Bottom => self.layout.show_bottom_parts,
                _ => self.layout.show_top_parts,
            };
            if !visible {
                continue;
            }
            if let Some(frame) = part_frame(&self.board, index, Some(&self.index)) {
                push_part(lines, &frame);
            }
        }
    }
}
