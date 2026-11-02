//! Part rectangles and their centre crosshairs, drawn in the board overlay.
//!
//! A component records a position and its pins, not an outline, so the rectangle
//! is the bounds of the pins with a margin; the crosshair sits on the component
//! position. The same drawing serves the selected part and, when the view
//! toggles are on, every part of a side.

use etcharion_model::{Component, LayerSide};

use crate::*;

/// Margin around the pin bounds, millimetres.
const MARGIN: f64 = 0.4;
/// Half the crosshair, millimetres.
const CROSS: f64 = 0.6;

/// Bounds of a part in world millimetres, or `None` when it has no position.
pub(crate) fn part_bounds(component: &Component) -> Option<([f32; 2], [f32; 2])> {
    let mut min = (f64::MAX, f64::MAX);
    let mut max = (f64::MIN, f64::MIN);
    for pin in &component.pins {
        min.0 = min.0.min(pin.position.x.get() as f64 / 1e6);
        min.1 = min.1.min(pin.position.y.get() as f64 / 1e6);
        max.0 = max.0.max(pin.position.x.get() as f64 / 1e6);
        max.1 = max.1.max(pin.position.y.get() as f64 / 1e6);
    }
    if min.0 <= max.0 {
        return Some((
            [(min.0 - MARGIN) as f32, (min.1 - MARGIN) as f32],
            [(max.0 + MARGIN) as f32, (max.1 + MARGIN) as f32],
        ));
    }
    let x = component.position.x.get() as f64 / 1e6;
    let y = component.position.y.get() as f64 / 1e6;
    Some((
        [(x - 0.5) as f32, (y - 0.5) as f32],
        [(x + 0.5) as f32, (y + 0.5) as f32],
    ))
}

/// Appends the rectangle and the centre crosshair of one part.
pub(crate) fn push_part(lines: &mut Vec<([f32; 2], [f32; 2])>, component: &Component) {
    let Some((low, high)) = part_bounds(component) else {
        return;
    };
    lines.push((low, [high[0], low[1]]));
    lines.push(([high[0], low[1]], high));
    lines.push((high, [low[0], high[1]]));
    lines.push(([low[0], high[1]], low));
    let x = component.position.x.get() as f64 / 1e6;
    let y = component.position.y.get() as f64 / 1e6;
    lines.push((
        [(x - CROSS) as f32, y as f32],
        [(x + CROSS) as f32, y as f32],
    ));
    lines.push((
        [x as f32, (y - CROSS) as f32],
        [x as f32, (y + CROSS) as f32],
    ));
}

impl Shell {
    /// The selected part, drawn where it sits.
    pub(crate) fn selected_part_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        let Some(index) = self.component_selection else {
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
