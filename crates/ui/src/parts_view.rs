//! Part rectangles and their centre crosshairs, drawn in the board overlay.
//!
//! A component records a position and its pins, not an outline, so the rectangle
//! is the union of the pads those pins sit on; the crosshair sits on the middle
//! of those pins, which is the part's centroid — the position a file states is
//! the placement origin, often pin 1. The rectangle turns with the pads so that
//! a diamond-shaped part gets a frame along its pads instead of the upright box
//! around them. The same drawing serves the selected part and, when the view
//! toggles are on, every part of a side.

use etcharion_model::{ApertureShape, Component, LayerSide};

use crate::*;

/// Margin around pins whose pad size is unknown, millimetres.
///
/// It is only used for a part whose pins all sit on bare points: an aperture
/// under the pin states the pad exactly, and a stored outline states the pad
/// box, so the frame is their union and no margin is added.
const MARGIN: f64 = 0.4;
/// Half the crosshair, millimetres.
const CROSS: f64 = 0.6;

/// Bounds of a part in world millimetres, or `None` when it has no position.
///
/// The box is the union of the pads, edge to edge, at any rotation: a stored
/// `outline` (nanometres, `minx,miny,maxx,maxy`) is the pad rectangle a quick
/// part recorded, and a pin on an aperture is measured by that aperture's size.
/// The box is axis-aligned; `part_corners` is the one that turns with the part.
pub(crate) fn part_bounds(
    component: &Component,
    pads: &PadShapes<'_>,
) -> Option<([f32; 2], [f32; 2])> {
    let origin = [component.position.x.to_mm(), component.position.y.to_mm()];
    let (min, max) = local_box(component, pads, 0.0);
    Some((
        [(origin[0] + min.0) as f32, (origin[1] + min.1) as f32],
        [(origin[0] + max.0) as f32, (origin[1] + max.1) as f32],
    ))
}

/// The size a pad was drawn at and the rotation its aperture carries.
///
/// Both numbers are needed: the rotation says where the frame points, and the
/// un-rotated size says how wide the frame is there. Only the shapes that state
/// a rotation in the model are read; an outline or a macro says its size as
/// points, and a circle has no rotation to follow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PadShape {
    /// Aperture rotation, counter-clockwise degrees.
    rotation: f64,
    /// Un-rotated full width, millimetres.
    width: f64,
    /// Un-rotated full height, millimetres.
    height: f64,
}

impl PadShape {
    /// Reads the rotation and the un-rotated size of an aperture.
    fn of(shape: &ApertureShape) -> Option<Self> {
        let (width, height, rotation) = match shape {
            ApertureShape::Rectangle {
                width,
                height,
                rotation,
                ..
            }
            | ApertureShape::RoundedRectangle {
                width,
                height,
                rotation,
                ..
            }
            | ApertureShape::Obround {
                width,
                height,
                rotation,
            } => (width.to_mm(), height.to_mm(), rotation.get()),
            // A four-sided polygon states where its first vertex points, not
            // where its sides lie, and its diameter reaches that vertex rather
            // than a side. Its own rectangle is therefore the square of side
            // `diameter / √2` turned half a vertex step further: the 4-gon
            // `C247` draws is a diamond, and reading it as its diameter square
            // gave the upright box around the pair.
            ApertureShape::Polygon {
                diameter,
                vertices,
                rotation,
            } if *vertices == 4 => {
                let side = diameter.to_mm() * std::f64::consts::FRAC_1_SQRT_2;
                (side, side, rotation.get() + 45.0)
            }
            ApertureShape::Polygon {
                diameter, rotation, ..
            } => (diameter.to_mm(), diameter.to_mm(), rotation.get()),
            _ => return None,
        };
        Some(Self {
            rotation,
            width,
            height,
        })
    }
}

/// The pads a part's pins sit on, asked one pin at a time.
///
/// Picking already keeps a spatial index of every object, so a pin does not
/// walk the board: the flash under the pin is the pad. The ODB reader and a
/// quick part both leave that flash at the pin centre, which is why the frame
/// can be measured from the pins at all.
pub(crate) struct PadShapes<'a> {
    board: &'a Board,
    index: &'a PickIndex,
    visible: Vec<bool>,
}

impl<'a> PadShapes<'a> {
    /// Looks the pads up in a board and its pick index.
    pub(crate) fn new(board: &'a Board, index: &'a PickIndex) -> Self {
        // A frame follows its part whether or not the copper is shown, so every
        // layer answers here.
        Self {
            board,
            index,
            visible: vec![true; board.layers.len()],
        }
    }

    /// The pad under a pin, preferring copper on the part's own side.
    fn at(&self, pin: Point, side: LayerSide) -> Option<PadShape> {
        // One nanometre either way keeps a point query clear of a degenerate
        // envelope without reaching a neighbouring pad.
        let low = Point::new(Nm::new(pin.x.get() - 1), Nm::new(pin.y.get() - 1));
        let high = Point::new(Nm::new(pin.x.get() + 1), Nm::new(pin.y.get() + 1));
        let hits = self.index.query(
            self.board,
            low,
            high,
            &self.visible,
            Some(ObjectKind::Flash),
            32,
        );
        let mut other = None;
        for hit in hits {
            let Some(layer) = self.board.layers.get(hit.layer) else {
                continue;
            };
            let Some(object) = layer.objects.get(hit.object) else {
                continue;
            };
            let Some(shape) = layer
                .apertures
                .get(&object.aperture)
                .and_then(|aperture| PadShape::of(&aperture.shape))
            else {
                continue;
            };
            if layer.kind() != LayerKind::Copper {
                continue;
            }
            if layer.side == side {
                return Some(shape);
            }
            other.get_or_insert(shape);
        }
        other
    }
}

/// The angle the frame follows, in counter-clockwise degrees.
///
/// The placement angle wins because a pick-and-place file states it outright.
/// A part placed at zero still has pads, and a rotated aperture is where that
/// angle is written; only when no aperture says anything does the frame fall
/// back to the line through two pads, which is how a two-pad part laid on a
/// diagonal is still drawn on that diagonal. Anything else stays upright.
fn frame_angle(component: &Component, pads: &PadShapes<'_>) -> f64 {
    let placement = component.rotation.get();
    if placement != 0.0 && placement.is_finite() {
        return placement;
    }
    if let Some(rotation) = aperture_rotation(component, pads) {
        return rotation;
    }
    pin_line_angle(component).unwrap_or(0.0)
}

/// The rotation of the first pad aperture the part has, zero included.
///
/// Zero is an answer: pads drawn upright say the frame is upright, and the line
/// through their centres must not turn it. A non-zero pad is preferred when a
/// footprint mixes the two.
fn aperture_rotation(component: &Component, pads: &PadShapes<'_>) -> Option<f64> {
    let mut upright = None;
    for pin in &component.pins {
        let Some(shape) = pads.at(pin.position, component.side) else {
            continue;
        };
        if shape.rotation != 0.0 && shape.rotation.is_finite() {
            return Some(shape.rotation);
        }
        upright = upright.or(Some(shape.rotation));
    }
    upright
}

/// The angle of the line through the two pads of a two-pad part.
///
/// A part with more pads has a middle one off that line, so the line is not its
/// axis: a square would turn onto its diagonal. The answer is `None` then.
fn pin_line_angle(component: &Component) -> Option<f64> {
    if component.pins.len() != 2 {
        return None;
    }
    let start = component.pins.first()?.position;
    let end = component.pins.get(1)?.position;
    let dx = (end.x.get() - start.x.get()) as f64;
    let dy = (end.y.get() - start.y.get()) as f64;
    if dx == 0.0 && dy == 0.0 {
        return None;
    }
    let angle = dy.atan2(dx).to_degrees();
    angle.is_finite().then_some(angle)
}

/// The pads' box in the part's own frame, in millimetres.
///
/// Three sources answer, in this order, and exactly one of them is used. The
/// pads under the pins are the frame whenever any pin sits on an aperture: each
/// pad contributes the reach of its own oriented rectangle — its own rotation
/// measured against the frame's, and its un-rotated size — along the frame's two
/// axes, so the sides land on pad edges and the corners on pad corners. A pin
/// with no aperture behind it still holds the frame out to itself as a bare
/// point, and no margin is added, because the pads already state the width.
///
/// A stored `outline` is a rectangle around pads nobody measured — the
/// axis-aligned box a quick part or the ODB reader recorded — so it is the frame
/// only when no pin answered with an aperture, and then it is used exactly, with
/// no margin: a rectangle is all that is known.
///
/// Pins with neither are points, and a point has no width to draw the frame on,
/// so the 0.4 mm margin comes back for them alone.
fn local_box(component: &Component, pads: &PadShapes<'_>, angle: f64) -> ((f64, f64), (f64, f64)) {
    let origin = [component.position.x.to_mm(), component.position.y.to_mm()];
    let (sin, cos) = angle.to_radians().sin_cos();
    let unturn = |x: f64, y: f64| {
        let dx = x - origin[0];
        let dy = y - origin[1];
        (dx * cos + dy * sin, -dx * sin + dy * cos)
    };
    let mut pad = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    let mut point = pad;
    let mut any_pad = false;
    for pin in &component.pins {
        let (px, py) = unturn(pin.position.x.to_mm(), pin.position.y.to_mm());
        point.0 = (point.0.0.min(px - MARGIN), point.0.1.min(py - MARGIN));
        point.1 = (point.1.0.max(px + MARGIN), point.1.1.max(py + MARGIN));
        pad.0 = (pad.0.0.min(px), pad.0.1.min(py));
        pad.1 = (pad.1.0.max(px), pad.1.1.max(py));
        let Some(shape) = pads.at(pin.position, component.side) else {
            continue;
        };
        any_pad = true;
        let (sin, cos) = (shape.rotation - angle).to_radians().sin_cos();
        let (half_width, half_height) = (shape.width / 2.0, shape.height / 2.0);
        let reach_x = half_width * cos.abs() + half_height * sin.abs();
        let reach_y = half_width * sin.abs() + half_height * cos.abs();
        pad.0 = (pad.0.0.min(px - reach_x), pad.0.1.min(py - reach_y));
        pad.1 = (pad.1.0.max(px + reach_x), pad.1.1.max(py + reach_y));
    }
    if any_pad && pad.0.0 <= pad.1.0 {
        return pad;
    }
    if let Some((low, high)) = component
        .properties
        .get("outline")
        .and_then(|text| stored_outline(text))
    {
        let mut box_ = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for corner in [low, [high[0], low[1]], high, [low[0], high[1]]] {
            let (x, y) = unturn(f64::from(corner[0]), f64::from(corner[1]));
            box_.0 = (box_.0.0.min(x), box_.0.1.min(y));
            box_.1 = (box_.1.0.max(x), box_.1.1.max(y));
        }
        return box_;
    }
    if point.0.0 <= point.1.0 {
        return point;
    }
    // No pins and no outline: the half-millimetre box around the origin.
    ((-0.5, -0.5), (0.5, 0.5))
}

/// The four corners of a part's frame, turned with its pads.
///
/// The angle comes from the placement, the pad apertures or the line through two
/// pads, in that order. The pads are measured in the part's own frame — each one
/// with its own rotation and un-rotated size — and the box is turned back, so a
/// pair of diamonds gives a rectangle along the diagonal rather than the square
/// around it. The box is exactly the pads, so its corners are the outermost pad
/// corners; the crosshair still marks the centroid in the middle of the frame.
pub(crate) fn part_corners(component: &Component, pads: &PadShapes<'_>) -> Option<[[f32; 2]; 4]> {
    let angle = frame_angle(component, pads);
    // An upright frame is the axis-aligned box itself; a non-finite angle is
    // no turn at all, which is also what the box says.
    if angle == 0.0 || !angle.is_finite() {
        let (low, high) = part_bounds(component, pads)?;
        return Some([low, [high[0], low[1]], high, [low[0], high[1]]]);
    }
    let origin = [component.position.x.to_mm(), component.position.y.to_mm()];
    let (sin, cos) = angle.to_radians().sin_cos();
    let (min, max) = local_box(component, pads, angle);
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
pub(crate) fn push_part(
    lines: &mut Vec<([f32; 2], [f32; 2])>,
    component: &Component,
    pads: &PadShapes<'_>,
) {
    let Some(corners) = part_corners(component, pads) else {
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
        let Some(corners) = part_corners(component, &self.pad_shapes()) else {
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
        push_part(lines, component, &self.pad_shapes());
    }

    /// Every part of the sides whose view layer is on.
    pub(crate) fn parts_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        let pads = self.pad_shapes();
        for component in &self.board.components {
            let visible = match component.side {
                LayerSide::Bottom => self.layout.show_bottom_parts,
                _ => self.layout.show_top_parts,
            };
            if visible {
                push_part(lines, component, &pads);
            }
        }
    }

    /// The pads of this board, looked up through the pick index.
    fn pad_shapes(&self) -> PadShapes<'_> {
        PadShapes::new(&self.board, &self.index)
    }
}

#[cfg(test)]
mod tests {
    use etcharion_model::{Aperture, ComponentPin, CornerStyle, Deg, Layer, Mirror};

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
        let component = turned_two_pad_part(0.0);
        let board = Board::new();
        let index = PickIndex::build(&board);
        let corners = part_corners(&component, &PadShapes::new(&board, &index)).unwrap();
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
    fn a_part_at_45_turns_the_frame_along_the_pads() {
        let component = turned_two_pad_part(45.0);
        let board = Board::new();
        let index = PickIndex::build(&board);
        let corners = part_corners(&component, &PadShapes::new(&board, &index)).unwrap();
        // The pins are 2 mm apart; without a pad aperture the margin is the only
        // width the frame knows, so the band is 2.8 long and 0.8 wide on the
        // diagonal through the pads.
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let far = 1.8 * half;
        let expected = [
            [2.0 - half, -far],
            [2.0 + far, half],
            [2.0 + half, far],
            [2.0 - far, -half],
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
        let board = Board::new();
        let index = PickIndex::build(&board);
        let upright =
            part_corners(&turned_two_pad_part(0.0), &PadShapes::new(&board, &index)).unwrap();
        let turned =
            part_corners(&turned_two_pad_part(90.0), &PadShapes::new(&board, &index)).unwrap();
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

    /// Two 1 mm square pads on a copper layer, turned by `rotation`.
    ///
    /// The flash sits exactly at the pin centre, as the ODB reader and a quick
    /// part leave it, and the component stands on the middle of its pins.
    fn padded_pair(pins: [(i64, i64); 2], rotation: f64) -> (Board, Component) {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Rectangle {
                    width: Nm::new(1_000_000),
                    height: Nm::new(1_000_000),
                    rotation: Deg::new(rotation),
                    corner: CornerStyle::Square,
                    mirror: Mirror::None,
                    corner_size: Nm::ZERO,
                },
            },
        );
        let mut component = Component::new("C1", "", "", LayerSide::Top, Point::ORIGIN, Deg::ZERO);
        for (number, (x, y)) in pins.into_iter().enumerate() {
            let point = Point::new(Nm::new(x), Nm::new(y));
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point], &[]);
            component
                .pins
                .push(ComponentPin::new(format!("{}", number + 1), point));
        }
        component.position = component.centroid();
        let mut board = Board::new();
        board.layers.push(layer);
        board.components.push(component.clone());
        (board, component)
    }

    #[test]
    fn a_zero_degree_pad_pair_is_the_pads_edge_to_edge() {
        let (board, component) = padded_pair([(0, 0), (2_000_000, 0)], 0.0);
        let index = PickIndex::build(&board);
        let corners = part_corners(&component, &PadShapes::new(&board, &index)).unwrap();
        // Two 1 mm pads 2 mm apart: the frame is their union, so its sides sit on
        // the outer pad edges at ±1.5 and ±0.5 — no margin anywhere.
        let expected = [[-0.5, -0.5], [2.5, -0.5], [2.5, 0.5], [-0.5, 0.5]];
        for (corner, want) in corners.iter().zip(expected) {
            assert!(
                (f64::from(corner[0]) - want[0]).abs() < 1e-6
                    && (f64::from(corner[1]) - want[1]).abs() < 1e-6,
                "corner {corner:?} is not {want:?}"
            );
        }
        let (width, height) = frame_extent(&corners);
        assert!((width - 3.0).abs() < 1e-6, "the width is {width}, not 3");
        assert!((height - 1.0).abs() < 1e-6, "the height is {height}, not 1");
    }

    #[test]
    fn a_ninety_degree_pad_pair_is_the_same_pads_a_quarter_turn_round() {
        let (board, component) = padded_pair([(0, 0), (0, 2_000_000)], 90.0);
        let index = PickIndex::build(&board);
        let corners = part_corners(&component, &PadShapes::new(&board, &index)).unwrap();
        // The same pads now stand on the y axis: the union is 1 wide and 3 tall.
        let expected = [[0.5, -0.5], [0.5, 2.5], [-0.5, 2.5], [-0.5, -0.5]];
        for (corner, want) in corners.iter().zip(expected) {
            assert!(
                (f64::from(corner[0]) - want[0]).abs() < 1e-6
                    && (f64::from(corner[1]) - want[1]).abs() < 1e-6,
                "corner {corner:?} is not {want:?}"
            );
        }
        let (width, height) = frame_extent(&corners);
        assert!((width - 1.0).abs() < 1e-6, "the width is {width}, not 1");
        assert!((height - 3.0).abs() < 1e-6, "the height is {height}, not 3");
    }

    #[test]
    fn a_diamond_pair_is_the_pads_own_rectangle() {
        let (board, component) = padded_pair([(-1_000_000, 0), (1_000_000, 0)], 45.0);
        let index = PickIndex::build(&board);
        let corners = part_corners(&component, &PadShapes::new(&board, &index)).unwrap();
        // Each 1 mm diamond reaches only 1 mm along the 45° frame's axes, so the
        // union is a square of 1 + √2 = 2.414 mm whose left and right corners are
        // the diamonds' outer vertices at ±(1 + √2/2) = ±1.707, 2 + √2 apart.
        // Counting each diamond as its √2 bounding square would give 2.83 and
        // reach past those vertices.
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let reach = 1.0 + half;
        let expected = [[0.0, -reach], [reach, 0.0], [0.0, reach], [-reach, 0.0]];
        for (corner, want) in corners.iter().zip(expected) {
            assert!(
                (f64::from(corner[0]) - want[0]).abs() < 1e-6
                    && (f64::from(corner[1]) - want[1]).abs() < 1e-6,
                "corner {corner:?} is not {want:?}"
            );
        }
        for index in 0..4 {
            let start = corners[index];
            let end = corners[(index + 1) % 4];
            let side = f64::from(end[0] - start[0]).hypot(f64::from(end[1] - start[1]));
            assert!(
                (side - (1.0 + std::f64::consts::SQRT_2)).abs() < 1e-6,
                "a side is {side} mm, not the 2.414 mm of the pads' union"
            );
        }
    }

    #[test]
    fn a_diamond_pair_gets_a_rectangle_along_its_diagonal() {
        let (board, component) = padded_pair([(0, 0), (2_000_000, 2_000_000)], 45.0);
        let index = PickIndex::build(&board);
        let corners = part_corners(&component, &PadShapes::new(&board, &index)).unwrap();
        // Each pad turns to a flat 1 mm square in the part's frame, so the local
        // box is 2·√2 + 1 wide and 1 tall; turned back it is a rectangle on the
        // diagonal whose corners are the diamonds' outer vertices.
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let expected = [
            [0.0, -half],
            [2.0 + half, 2.0],
            [2.0, 2.0 + half],
            [-half, 0.0],
        ];
        for (corner, want) in corners.iter().zip(expected) {
            assert!(
                (f64::from(corner[0]) - want[0]).abs() < 1e-3
                    && (f64::from(corner[1]) - want[1]).abs() < 1e-3,
                "corner {corner:?} is not {want:?}"
            );
        }
    }

    #[test]
    fn upright_pads_keep_the_upright_frame_even_on_a_diagonal() {
        let (board, component) = padded_pair([(0, 0), (2_000_000, 2_000_000)], 0.0);
        let index = PickIndex::build(&board);
        let corners = part_corners(&component, &PadShapes::new(&board, &index)).unwrap();
        // Upright pads on a diagonal stay upright: the frame is their square
        // union, 3 mm across, not the band along the line through them.
        let expected = [[-0.5, -0.5], [2.5, -0.5], [2.5, 2.5], [-0.5, 2.5]];
        for (corner, want) in corners.iter().zip(expected) {
            assert!(
                (f64::from(corner[0]) - want[0]).abs() < 1e-6
                    && (f64::from(corner[1]) - want[1]).abs() < 1e-6,
                "corner {corner:?} is not {want:?}"
            );
        }
    }

    #[test]
    fn the_frame_is_centred_on_the_pads() {
        let (board, component) = padded_pair([(0, 0), (2_000_000, 2_000_000)], 45.0);
        let index = PickIndex::build(&board);
        let corners = part_corners(&component, &PadShapes::new(&board, &index)).unwrap();
        let centre = frame_centre(&corners);
        let centroid = component.centroid();
        assert!((centre[0] - centroid.x.to_mm()).abs() < 1e-3);
        assert!((centre[1] - centroid.y.to_mm()).abs() < 1e-3);
    }

    #[test]
    fn a_45_line_of_pads_puts_the_frame_on_that_line() {
        // No apertures answer here, which is how a part whose pads are outlines
        // or macros reaches the line rule.
        let mut component = Component::new(
            "C268",
            "",
            "",
            LayerSide::Top,
            Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
            Deg::ZERO,
        );
        component.pins = vec![
            ComponentPin::new("1", Point::new(Nm::ZERO, Nm::ZERO)),
            ComponentPin::new("2", Point::new(Nm::new(2_000_000), Nm::new(2_000_000))),
        ];
        let board = Board::new();
        let index = PickIndex::build(&board);
        let corners = part_corners(&component, &PadShapes::new(&board, &index)).unwrap();
        let edge = [
            f64::from(corners[1][0] - corners[0][0]),
            f64::from(corners[1][1] - corners[0][1]),
        ];
        assert!(
            (edge[0] - edge[1]).abs() < 1e-3,
            "the long edge {edge:?} is not on the diagonal"
        );
        assert!(
            (edge[0].hypot(edge[1]) - 3.628).abs() < 1e-3,
            "the long edge is {} mm, not the 3.628 mm band",
            edge[0].hypot(edge[1])
        );
        let centre = frame_centre(&corners);
        let centroid = component.centroid();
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
        let board = Board::new();
        let index = PickIndex::build(&board);
        let (low, high) = part_bounds(&component, &PadShapes::new(&board, &index)).unwrap();
        assert!(
            (low[0] + 2.0).abs() < 1e-4,
            "the pad rectangle is used as is"
        );
        assert!((high[1] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_stored_outline_never_overrides_the_pads_under_the_pins() {
        let (board, mut component) = padded_pair([(0, 0), (2_000_000, 2_000_000)], 45.0);
        // The box a quick part or the ODB reader records: the axis-aligned union
        // of the two diamonds, which is the square the old frame collapsed onto.
        let half = std::f64::consts::FRAC_1_SQRT_2;
        component.properties.insert(
            "outline".to_owned(),
            outline_property([-half, -half], [2.0 + half, 2.0 + half]),
        );
        let index = PickIndex::build(&board);
        let corners = part_corners(&component, &PadShapes::new(&board, &index)).unwrap();
        // The apertures are known, so the frame is their union along the
        // diagonal: 2√2 + 1 long and 1 wide, on the pads' outer vertices.
        let expected = [
            [0.0, -half],
            [2.0 + half, 2.0],
            [2.0, 2.0 + half],
            [-half, 0.0],
        ];
        for (corner, want) in corners.iter().zip(expected) {
            assert!(
                (f64::from(corner[0]) - want[0]).abs() < 1e-3
                    && (f64::from(corner[1]) - want[1]).abs() < 1e-3,
                "corner {corner:?} is not {want:?}, so the stored box answered"
            );
        }
        let (width, height) = frame_extent(&corners);
        let box_ = 2.0 + std::f64::consts::SQRT_2;
        assert!(
            (f64::from(width) - box_).abs() < 1e-3 && (f64::from(height) - box_).abs() < 1e-3,
            "the stored 3.41 square would be {width} x {height}"
        );
    }

    #[test]
    fn a_stored_outline_is_the_frame_exactly_when_no_pad_answers() {
        // A rectangle is all that is known about this part, so the frame is that
        // rectangle: no margin around the pins, which reach past it.
        let mut component = Component::new(
            "U2",
            "",
            "",
            LayerSide::Top,
            etcharion_model::Point::ORIGIN,
            etcharion_model::Deg::ZERO,
        );
        component.pins = vec![
            ComponentPin::new("1", Point::new(Nm::new(-2_400_000), Nm::ZERO)),
            ComponentPin::new("2", Point::new(Nm::new(2_400_000), Nm::ZERO)),
        ];
        component.properties.insert(
            "outline".to_owned(),
            outline_property([-2e6, -1e6], [2e6, 1e6]),
        );
        let board = Board::new();
        let index = PickIndex::build(&board);
        let corners = part_corners(&component, &PadShapes::new(&board, &index)).unwrap();
        let expected = [[-2.0, -1.0], [2.0, -1.0], [2.0, 1.0], [-2.0, 1.0]];
        for (corner, want) in corners.iter().zip(expected) {
            assert!(
                (f64::from(corner[0]) - want[0]).abs() < 1e-4
                    && (f64::from(corner[1]) - want[1]).abs() < 1e-4,
                "corner {corner:?} is not the stored rectangle's {want:?}"
            );
        }
    }

    #[test]
    fn a_polygon_diamond_pair_turns_the_frame_onto_its_edges() {
        // `C247` as the job states it: two pads 0.848 mm apart on a diagonal,
        // each a four-sided polygon of 1.06 mm whose first vertex points along
        // +x, so the pad is a diamond of side 1.06/√2. The stored outline is the
        // 1.908 square around the pair, and the frame has to sit on the diamonds
        // instead, with a corner on every outer vertex.
        let diameter = 1_060_000;
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Polygon {
                    diameter: Nm::new(diameter),
                    vertices: 4,
                    rotation: Deg::ZERO,
                },
            },
        );
        let pins = [(31_186_000, 77_306_000), (32_034_000, 78_154_000)];
        let mut component =
            Component::new("C247", "", "", LayerSide::Top, Point::ORIGIN, Deg::ZERO);
        for (number, (x, y)) in pins.into_iter().enumerate() {
            let point = Point::new(Nm::new(x), Nm::new(y));
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point], &[]);
            component
                .pins
                .push(ComponentPin::new(format!("{}", number + 1), point));
        }
        component.position = component.centroid();
        component.properties.insert(
            "outline".to_owned(),
            "30656000,76776000,32564000,78684000".to_owned(),
        );
        let mut board = Board::new();
        board.layers.push(layer);
        board.components.push(component.clone());
        let index = PickIndex::build(&board);
        let corners = part_corners(&component, &PadShapes::new(&board, &index)).unwrap();
        // The frame runs along the pin line: half the pin distance plus half the
        // pad's side each way, and half a side across. Turned back about the
        // centroid, its corners are the diamonds' outer vertices.
        let side = diameter as f64 / 1e6 * std::f64::consts::FRAC_1_SQRT_2;
        let along = 0.848 * std::f64::consts::FRAC_1_SQRT_2 + side / 2.0;
        let across = side / 2.0;
        let expected = [
            [31.186, 76.776],
            [32.564, 78.154],
            [32.034, 78.684],
            [30.656, 77.306],
        ];
        for (index, corner) in corners.iter().enumerate() {
            let want = expected[index];
            assert!(
                (f64::from(corner[0]) - want[0]).abs() < 1e-3
                    && (f64::from(corner[1]) - want[1]).abs() < 1e-3,
                "corner {corner:?} is not the pad vertex {want:?}"
            );
        }
        let start = corners[0];
        let next = corners[1];
        let long = f64::from(next[0] - start[0]).hypot(f64::from(next[1] - start[1]));
        let short = f64::from(corners[3][0] - start[0]).hypot(f64::from(corners[3][1] - start[1]));
        assert!((long - 2.0 * along).abs() < 1e-3, "the long side is {long}");
        assert!(
            (short - 2.0 * across).abs() < 1e-3,
            "the short side is {short}"
        );
        assert!(
            (long - 1.908).abs() > 1e-3,
            "the stored outline's 1.908 square came back"
        );
    }

    #[test]
    fn a_pin_only_part_keeps_the_margin() {
        // No copper and no outline answer for these pins, so their size is
        // unknown: a point cannot be the frame's edge, and the margin returns.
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
        let board = Board::new();
        let index = PickIndex::build(&board);
        let (low, high) = part_bounds(&component, &PadShapes::new(&board, &index)).unwrap();
        assert!((low[0] - 0.6).abs() < 1e-4, "a pin at 1 mm with the margin");
        assert!((high[0] - 3.4).abs() < 1e-4);
        assert!((low[1] + 0.4).abs() < 1e-4);
    }
}
