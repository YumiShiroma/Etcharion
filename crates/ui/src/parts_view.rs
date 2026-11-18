//! Part rectangles and their centre crosshairs, drawn in the board overlay.
//!
//! A component records a position and its pins, not an outline, so the rectangle
//! is the bounds of the pins with a margin; the crosshair sits on the middle of
//! those pins, which is the part's centroid — the position a file states is the
//! placement origin, often pin 1. The rectangle turns with the placement angle so
//! that a diamond-shaped part gets a frame that follows its pads instead of the
//! upright box around them. The same drawing serves the selected part and, when
//! the view toggles are on, every part of a side.

use etcharion_model::{Component, LayerSide};

use crate::*;

/// Margin around the pin bounds, millimetres.
const MARGIN: f64 = 0.4;
/// Half the crosshair, millimetres.
const CROSS: f64 = 0.6;

/// Bounds of a part in world millimetres, or `None` when it has no position.
///
/// A quick part stores the rectangle of its pads in `outline` (nanometres,
/// `minx,miny,maxx,maxy`), so the frame follows the pads that were picked; an
/// imported part has no such property and falls back to its pins plus a margin.
/// The box is axis-aligned; `part_corners` is the one that turns with the part.
pub(crate) fn part_bounds(component: &Component) -> Option<([f32; 2], [f32; 2])> {
    if let Some((low, high)) = component
        .properties
        .get("outline")
        .and_then(|text| stored_outline(text))
    {
        return Some((low, high));
    }
    let mut min = (f64::MAX, f64::MAX);
    let mut max = (f64::MIN, f64::MIN);
    for pin in &component.pins {
        min.0 = min.0.min(pin.position.x.to_mm());
        min.1 = min.1.min(pin.position.y.to_mm());
        max.0 = max.0.max(pin.position.x.to_mm());
        max.1 = max.1.max(pin.position.y.to_mm());
    }
    if min.0 <= max.0 {
        return Some((
            [(min.0 - MARGIN) as f32, (min.1 - MARGIN) as f32],
            [(max.0 + MARGIN) as f32, (max.1 + MARGIN) as f32],
        ));
    }
    let x = component.position.x.to_mm();
    let y = component.position.y.to_mm();
    Some((
        [(x - 0.5) as f32, (y - 0.5) as f32],
        [(x + 0.5) as f32, (y + 0.5) as f32],
    ))
}

/// The four corners of a part's frame, turned with its placement angle.
///
/// The pins are absolute, so the box of the pads is un-rotated about the
/// component's position into the part's own frame, measured there, and turned
/// back. The box centre does not move, so the crosshair still marks the middle
/// of the frame. At zero degrees the corners are the axis-aligned box itself,
/// unchanged.
pub(crate) fn part_corners(component: &Component) -> Option<[[f32; 2]; 4]> {
    let (low, high) = part_bounds(component)?;
    let boxed = [low, [high[0], low[1]], high, [low[0], high[1]]];
    let angle = component.rotation.get();
    if angle == 0.0 || !angle.is_finite() {
        return Some(boxed);
    }
    let origin = [component.position.x.to_mm(), component.position.y.to_mm()];
    let (sin, cos) = angle.to_radians().sin_cos();
    // Turn into the part's frame: the same corners measured as if it were flat.
    let unturned = |corner: [f32; 2]| {
        let x = f64::from(corner[0]) - origin[0];
        let y = f64::from(corner[1]) - origin[1];
        (x * cos + y * sin, -x * sin + y * cos)
    };
    let mut min = (f64::MAX, f64::MAX);
    let mut max = (f64::MIN, f64::MIN);
    for corner in boxed {
        let (x, y) = unturned(corner);
        min = (min.0.min(x), min.1.min(y));
        max = (max.0.max(x), max.1.max(y));
    }
    // Turn the local box back, so the frame is oriented with the pads.
    let turned = |x: f64, y: f64| {
        [
            (origin[0] + x * cos - y * sin) as f32,
            (origin[1] + x * sin + y * cos) as f32,
        ]
    };
    Some([
        turned(min.0, min.1),
        turned(max.0, min.1),
        turned(max.0, max.1),
        turned(min.0, max.1),
    ])
}

/// Appends the rectangle and the centre crosshair of one part.
pub(crate) fn push_part(lines: &mut Vec<([f32; 2], [f32; 2])>, component: &Component) {
    let Some(corners) = part_corners(component) else {
        return;
    };
    for index in 0..4 {
        lines.push((corners[index], corners[(index + 1) % 4]));
    }
    let centroid = component.centroid();
    let centre = [centroid.x.get() as f32 / 1e6, centroid.y.get() as f32 / 1e6];
    lines.push((
        [centre[0] - CROSS as f32, centre[1]],
        [centre[0] + CROSS as f32, centre[1]],
    ));
    lines.push((
        [centre[0], centre[1] - CROSS as f32],
        [centre[0], centre[1] + CROSS as f32],
    ));
}

/// Parses the stored pad rectangle, in nanometres.
fn stored_outline(text: &str) -> Option<([f32; 2], [f32; 2])> {
    let parts = text
        .split(',')
        .map(str::trim)
        .map(str::parse::<f64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let [min_x, min_y, max_x, max_y] = parts.as_slice() else {
        return None;
    };
    Some((
        [(*min_x / 1e6) as f32, (*min_y / 1e6) as f32],
        [(*max_x / 1e6) as f32, (*max_y / 1e6) as f32],
    ))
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
        let Some(corners) = part_corners(component) else {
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
        let screen = corners.map(|corner| to_screen(corner[0], corner[1]));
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
        let Some(component) = self.board.components.get(index) else {
            return;
        };
        push_part(lines, component);
    }

    /// Every part of the sides whose view layer is on.
    pub(crate) fn parts_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        for component in &self.board.components {
            let visible = match component.side {
                LayerSide::Bottom => self.layout.show_bottom_parts,
                _ => self.layout.show_top_parts,
            };
            if visible {
                push_part(lines, component);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `outline` property a quick part writes from its pads.
    fn outline_property(low: [f64; 2], high: [f64; 2]) -> String {
        format!("{},{},{},{}", low[0], low[1], high[0], high[1])
    }

    /// A two-pad resistor of 2 mm pitch centred on 2 mm, turned by `angle`.
    ///
    /// The pads turn with the part, as a placed footprint does; the placement
    /// origin stays at `(2, 0)`.
    fn turned_two_pad_part(angle: f64) -> Component {
        let (sin, cos) = angle.to_radians().sin_cos();
        let place = |x: f64| {
            let dx = x - 2.0e6;
            etcharion_model::Point::new(
                etcharion_model::Nm::new((2.0e6 + dx * cos).round() as i64),
                etcharion_model::Nm::new((dx * sin).round() as i64),
            )
        };
        let mut component = Component::new(
            "R1",
            "",
            "",
            LayerSide::Top,
            etcharion_model::Point::new(
                etcharion_model::Nm::new(2_000_000),
                etcharion_model::Nm::new(0),
            ),
            etcharion_model::Deg::new(angle),
        );
        component.pins = vec![
            etcharion_model::ComponentPin::new("1", place(1.0e6)),
            etcharion_model::ComponentPin::new("2", place(3.0e6)),
        ];
        component
    }

    /// The centre of a frame, which the crosshair has to mark.
    fn frame_centre(corners: &[[f32; 2]; 4]) -> [f64; 2] {
        let sum = corners.iter().fold([0.0_f64; 2], |sum, corner| {
            [sum[0] + f64::from(corner[0]), sum[1] + f64::from(corner[1])]
        });
        [sum[0] / 4.0, sum[1] / 4.0]
    }

    /// Width and height of the box around a frame.
    fn frame_extent(corners: &[[f32; 2]; 4]) -> (f32, f32) {
        let mut min = [f32::MAX; 2];
        let mut max = [f32::MIN; 2];
        for corner in corners {
            for (axis, value) in corner.iter().enumerate() {
                min[axis] = min[axis].min(*value);
                max[axis] = max[axis].max(*value);
            }
        }
        (max[0] - min[0], max[1] - min[1])
    }

    #[test]
    fn a_part_at_zero_keeps_the_upright_frame() {
        let corners = part_corners(&turned_two_pad_part(0.0)).unwrap();
        let expected = [[0.6, -0.4], [3.4, -0.4], [3.4, 0.4], [0.6, 0.4]];
        for (corner, want) in corners.iter().zip(expected) {
            assert!(
                (f64::from(corner[0]) - want[0]).abs() < 1e-4
                    && (f64::from(corner[1]) - want[1]).abs() < 1e-4,
                "corner {corner:?} is not {want:?}"
            );
        }
    }

    #[test]
    fn a_part_at_45_turns_its_frame_into_a_diamond() {
        let component = turned_two_pad_part(45.0);
        let corners = part_corners(&component).unwrap();
        // Each pin is FRAC_1_SQRT_2 mm from the centre, so the box of the two
        // diagonal pins is a square; un-rotating it and turning the local box
        // back puts the diamond's vertices twice that half-side along the axes.
        let vertex = 2.0 * (std::f64::consts::FRAC_1_SQRT_2 + MARGIN);
        let expected = [
            [2.0, -vertex],
            [2.0 + vertex, 0.0],
            [2.0, vertex],
            [2.0 - vertex, 0.0],
        ];
        for (corner, want) in corners.iter().zip(expected) {
            assert!(
                (f64::from(corner[0]) - want[0]).abs() < 1e-3
                    && (f64::from(corner[1]) - want[1]).abs() < 1e-3,
                "corner {corner:?} is not {want:?}"
            );
        }
        let centre = frame_centre(&corners);
        let centroid = component.centroid();
        assert!((centre[0] - centroid.x.to_mm()).abs() < 1e-3);
        assert!((centre[1] - centroid.y.to_mm()).abs() < 1e-3);
    }

    #[test]
    fn a_part_at_90_turns_the_frame_instead_of_resizing_it() {
        let upright = part_corners(&turned_two_pad_part(0.0)).unwrap();
        let turned = part_corners(&turned_two_pad_part(90.0)).unwrap();
        let (upright_width, upright_height) = frame_extent(&upright);
        let (turned_width, turned_height) = frame_extent(&turned);
        assert!((upright_width - 2.8).abs() < 1e-3);
        assert!((upright_height - 0.8).abs() < 1e-3);
        assert!((turned_width - upright_height).abs() < 1e-3);
        assert!((turned_height - upright_width).abs() < 1e-3);
        let centre = frame_centre(&turned);
        let centroid = turned_two_pad_part(90.0).centroid();
        assert!((centre[0] - centroid.x.to_mm()).abs() < 1e-3);
        assert!((centre[1] - centroid.y.to_mm()).abs() < 1e-3);
    }

    #[test]
    fn a_stored_outline_wins_over_the_pin_margin() {
        let mut component = Component::new(
            "U1",
            "",
            "",
            LayerSide::Top,
            etcharion_model::Point::ORIGIN,
            etcharion_model::Deg::ZERO,
        );
        component.properties.insert(
            "outline".to_owned(),
            outline_property([-2e6, -1e6], [2e6, 1e6]),
        );
        let (low, high) = part_bounds(&component).unwrap();
        assert!(
            (low[0] + 2.0).abs() < 1e-4,
            "the pad rectangle is used as is"
        );
        assert!((high[1] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_part_rectangle_surrounds_its_pins() {
        let mut component = Component::new(
            "R1",
            "",
            "",
            LayerSide::Top,
            etcharion_model::Point::new(
                etcharion_model::Nm::new(2_000_000),
                etcharion_model::Nm::new(0),
            ),
            etcharion_model::Deg::ZERO,
        );
        component.pins = vec![
            etcharion_model::ComponentPin::new(
                "1",
                etcharion_model::Point::new(
                    etcharion_model::Nm::new(1_000_000),
                    etcharion_model::Nm::new(0),
                ),
            ),
            etcharion_model::ComponentPin::new(
                "2",
                etcharion_model::Point::new(
                    etcharion_model::Nm::new(3_000_000),
                    etcharion_model::Nm::new(0),
                ),
            ),
        ];
        let (low, high) = part_bounds(&component).unwrap();
        assert!((low[0] - 0.6).abs() < 1e-4, "a pin at 1 mm with the margin");
        assert!((high[0] - 3.4).abs() < 1e-4);
        assert!((low[1] + 0.4).abs() < 1e-4);
    }
}
