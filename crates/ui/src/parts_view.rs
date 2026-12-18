//! Part rectangles and their centre crosshairs, drawn in the board overlay.
//!
//! The arithmetic lives in [`crate::part_frame::part_frame`], which the
//! `parts --frames` command calls too, so a frame can be checked as numbers
//! instead of pixels. This module only turns the frame it returns into lines and
//! a filled polygon.

use etcharion_model::{Board, LayerColors, LayerSide};
use etcharion_render::{OverlayLine, PickIndex, linear};

use crate::part_frame::{PartFrame, part_frame};
use crate::shared::SharedBoard;
use crate::*;

/// Half the crosshair, millimetres.
const CROSS: f64 = 0.6;

/// How many part frames one overlay may draw.
///
/// This is the ceiling `view_labels.rs` puts on its labels: a dense board still
/// answers in bounded time, and the cap only bites where frames would overlap
/// into a wall anyway.
const MAX_FRAMES: usize = 400;

/// Whether part frames belong in `mode`'s canvas.
///
/// Stencil is about the paste: a part frame is a view of a component, not board
/// artwork, and outlining it over a stencil is noise. The mode keeps no parts
/// row, no parts toggle and no pickable part either.
pub(crate) fn parts_drawn(mode: Mode) -> bool {
    mode != Mode::Stencil
}

/// One part's frame and how far it reaches from its centroid.
#[derive(Clone, Copy, Debug)]
struct CachedPart {
    frame: PartFrame,
    radius: f32,
}

impl CachedPart {
    /// Measures the frame once, so culling costs a comparison rather than two
    /// square roots per part and frame.
    fn of(frame: PartFrame) -> Self {
        let mut radius = 0.0_f32;
        for corner in frame.corners {
            let dx = corner[0] - frame.centroid[0] as f32;
            let dy = corner[1] - frame.centroid[1] as f32;
            radius = radius.max(dx.hypot(dy));
        }
        Self { frame, radius }
    }
}

/// The part frames of one board, rebuilt only when the board moves.
///
/// The key is `(identity, revision, components_epoch)`. The identity separates
/// two boards alive at once, whose revisions both start at zero; the revision
/// moves on any mutable access, so a pad edit under a pin invalidates the
/// frames; the epoch moves on a component-only edit, which leaves the revision
/// alone by design. Adding a quick part therefore rebuilds the frames, and
/// panning over an unchanged board rebuilds none.
#[derive(Default)]
pub(crate) struct PartFrames {
    /// What the cached frames describe.
    key: Option<(usize, u64, u64)>,
    /// One entry per board component, in board order.
    parts: Vec<Option<CachedPart>>,
    /// Frames built by the last [`refresh`](Self::refresh), for tests.
    pub(crate) built: usize,
}

impl PartFrames {
    /// Builds the frames when the key moved, and does nothing when it did not.
    pub(crate) fn refresh(&mut self, board: &SharedBoard, index: Option<&PickIndex>) {
        let key = (board.identity(), board.revision(), board.components_epoch());
        self.built = 0;
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        self.parts.clear();
        self.parts.reserve(board.components.len());
        for component in 0..board.components.len() {
            let part = part_frame(board, component, index).map(CachedPart::of);
            self.built += usize::from(part.is_some());
            self.parts.push(part);
        }
    }

    /// The frames whose centroid and radius reach a world box, in board order.
    ///
    /// A part whose centroid is farther than its own radius from the box is one
    /// comparison and no frame work; the limit stops a dense cluster from
    /// drawing more than [`MAX_FRAMES`] rectangles. Each frame carries its side
    /// so the overlay can paint it in that side's own colours.
    pub(crate) fn visible(
        &self,
        board: &Board,
        min: [f32; 2],
        max: [f32; 2],
        top: bool,
        bottom: bool,
        limit: usize,
    ) -> Vec<(PartFrame, bool)> {
        let mut frames = Vec::new();
        for (component, cached) in board.components.iter().zip(&self.parts) {
            if frames.len() >= limit {
                break;
            }
            let top_side = component.side != LayerSide::Bottom;
            let side_visible = if top_side { top } else { bottom };
            if !side_visible {
                continue;
            }
            let Some(part) = cached else {
                continue;
            };
            let x = part.frame.centroid[0] as f32;
            let y = part.frame.centroid[1] as f32;
            if x + part.radius < min[0]
                || x - part.radius > max[0]
                || y + part.radius < min[1]
                || y - part.radius > max[1]
            {
                continue;
            }
            frames.push((part.frame, top_side));
        }
        frames
    }
}

/// Appends the rectangle and the centre crosshair of one part.
///
/// The frame takes the overlay's draw colour and the crosshair its flash
/// colour: both swatches on the part row change something the eye can see.
pub(crate) fn push_part(lines: &mut Vec<OverlayLine>, frame: &PartFrame, colours: LayerColors) {
    let draw = linear(colours.draw);
    let flash = linear(colours.flash);
    let corners = frame.corners;
    for index in 0..4 {
        lines.push(OverlayLine {
            a: corners[index],
            b: corners[(index + 1) % 4],
            colour: draw,
        });
    }
    let centre = [frame.centroid[0] as f32, frame.centroid[1] as f32];
    lines.push(OverlayLine {
        a: [centre[0] - CROSS as f32, centre[1]],
        b: [centre[0] + CROSS as f32, centre[1]],
        colour: flash,
    });
    lines.push(OverlayLine {
        a: [centre[0], centre[1] - CROSS as f32],
        b: [centre[0], centre[1] + CROSS as f32],
        colour: flash,
    });
}

impl Shell {
    /// The colours of a part overlay by side.
    ///
    /// The two sides keep separate sets, so a board can tell its top and bottom
    /// overlays apart without changing either from the other.
    pub(crate) fn part_colours(&self, top: bool) -> LayerColors {
        if top {
            self.layout.top_parts_colours
        } else {
            self.layout.bottom_parts_colours
        }
    }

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
        if !parts_drawn(self.mode) {
            return;
        }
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
        let colours = self.part_colours(component.side != LayerSide::Bottom);
        let colour = egui::Color32::from_rgba_unmultiplied(
            colours.draw[0],
            colours.draw[1],
            colours.draw[2],
            colours.draw[3],
        );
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
            colour.gamma_multiply(0.3),
            egui::Stroke::new(1.5, colour),
        ));
    }

    /// The selected part, drawn where it sits.
    pub(crate) fn selected_part_preview(&self, lines: &mut Vec<OverlayLine>) {
        if !parts_drawn(self.mode) {
            return;
        }
        let Some(index) = self.editors.component_selection else {
            return;
        };
        let Some(component) = self.board.components.get(index) else {
            return;
        };
        let top = component.side != LayerSide::Bottom;
        if let Some(frame) = part_frame(&self.board, index, Some(&self.index)) {
            push_part(lines, &frame, self.part_colours(top));
        }
    }

    /// Every part of the sides whose view layer is on, culled to the viewport.
    ///
    /// The frames come from [`PartFrames`], so panning and zooming over an
    /// unchanged board costs one comparison per component; the visible rect is
    /// the canvas the camera already describes. Each frame is painted in the
    /// colours of its own side.
    pub(crate) fn parts_preview(&mut self, lines: &mut Vec<OverlayLine>) {
        if !parts_drawn(self.mode) {
            return;
        }
        self.part_frames.refresh(&self.board, Some(&self.index));
        let scale = self.camera.scale;
        if scale <= 0.0 {
            return;
        }
        let half = [
            self.frame.viewport[0] * 0.5 / scale,
            self.frame.viewport[1] * 0.5 / scale,
        ];
        let centre = self.camera.centre;
        let frames = self.part_frames.visible(
            &self.board,
            [centre[0] - half[0], centre[1] - half[1]],
            [centre[0] + half[0], centre[1] + half[1]],
            self.layout.show_top_parts,
            self.layout.show_bottom_parts,
            MAX_FRAMES,
        );
        for (frame, top) in &frames {
            push_part(lines, frame, self.part_colours(*top));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{
        Aperture, ApertureShape, Component, ComponentPin, CornerStyle, Deg, Layer, LayerKind,
        Mirror, Nm, ObjectKind, Point,
    };

    #[test]
    fn stencil_draws_no_parts_and_the_other_modes_keep_the_default() {
        assert!(!parts_drawn(Mode::Stencil));
        for mode in [Mode::Cam, Mode::Dfm, Mode::Panelize] {
            assert!(parts_drawn(mode), "{mode:?} lost its parts overlay");
        }
    }

    /// A two-pin part centred on `x` millimetres.
    fn part(reference: &str, x: f64) -> Component {
        let mm = |value: f64| Nm::new((value * 1_000_000.0).round() as i64);
        let mut component = Component::new(
            reference,
            "",
            "",
            LayerSide::Top,
            Point::new(mm(x), Nm::ZERO),
            Deg::ZERO,
        );
        component.pins = vec![
            ComponentPin::new("1", Point::new(mm(x - 1.0), Nm::ZERO)),
            ComponentPin::new("2", Point::new(mm(x + 1.0), Nm::ZERO)),
        ];
        component
    }

    /// A board with one part standing on two 1 mm square copper pads.
    fn padded_board() -> SharedBoard {
        let pad = |width: i64| Aperture {
            code: 10,
            shape: ApertureShape::Rectangle {
                width: Nm::new(width),
                height: Nm::new(width),
                rotation: Deg::ZERO,
                corner: CornerStyle::Square,
                mirror: Mirror::None,
                corner_size: Nm::ZERO,
            },
        };
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(10, pad(1_000_000));
        for x in [-1_000_000, 1_000_000] {
            let point = Point::new(Nm::new(x), Nm::ZERO);
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point], &[]);
        }
        let mut board = Board::new();
        board.layers.push(layer);
        board.components.push(part("R1", 0.0));
        SharedBoard::new(board)
    }

    #[test]
    fn culling_keeps_only_the_parts_that_reach_the_viewport() {
        let mut board = Board::new();
        board.components.push(part("R1", 0.0));
        board.components.push(part("R2", 500.0));
        let shared = SharedBoard::new(board);
        let mut frames = PartFrames::default();

        frames.refresh(&shared, None);
        let visible = frames.visible(&shared, [-5.0, -5.0], [5.0, 5.0], true, true, MAX_FRAMES);

        assert_eq!(visible.len(), 1, "the far part is one comparison away");
        assert_eq!(visible[0].0.centroid[0], 0.0);
        assert_eq!(frames.built, 2, "a cold cache builds each frame once");
    }

    #[test]
    fn the_frame_cap_holds() {
        let mut board = Board::new();
        for index in 0..3 {
            board
                .components
                .push(part(&format!("R{index}"), index as f64));
        }
        let shared = SharedBoard::new(board);
        let mut frames = PartFrames::default();

        frames.refresh(&shared, None);
        let visible = frames.visible(&shared, [-50.0, -50.0], [50.0, 50.0], true, true, 2);

        assert_eq!(visible.len(), 2, "the cap, not the viewport, answers");
    }

    #[test]
    fn a_part_created_from_two_pads_enters_the_frame_cache() {
        let pad = || Aperture {
            code: 15,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        };
        let mut layer = Layer::new("B.CU", LayerKind::Copper, LayerSide::Bottom);
        layer.apertures.insert(15, pad());
        for x in [10_000_000, 12_000_000] {
            layer.add_object(
                ObjectKind::Flash,
                15,
                Nm::ZERO,
                &[Point::new(Nm::new(x), Nm::new(5_000_000))],
                &[],
            );
        }
        let mut board = Board::new();
        board.push(layer);
        let mut shared = SharedBoard::new(board);
        let index = etcharion_render::PickIndex::build(&shared);
        let mut frames = PartFrames::default();
        frames.refresh(&shared, Some(&index));
        assert!(frames.parts.is_empty(), "no parts before the click");

        let mut history = etcharion_ops::History::new(8);
        let created = shared
            .edit_components(|board| {
                etcharion_ops::quick_part(
                    board,
                    &mut history,
                    &[(0, 0), (0, 1)],
                    LayerSide::Bottom,
                    "R1",
                )
            })
            .expect("two pads make a part");
        frames.refresh(&shared, Some(&index));
        let visible = frames.visible(&shared, [0.0, 0.0], [20.0, 10.0], true, true, MAX_FRAMES);
        assert_eq!(created, 0);
        assert_eq!(frames.built, 1, "the new part frame is built");
        assert_eq!(visible.len(), 1, "the new part reaches the viewport");
        assert!((visible[0].0.centroid[0] - 11.0).abs() < 0.01);
        assert!((visible[0].0.centroid[1] - 5.0).abs() < 0.01);
    }

    #[test]
    fn the_cache_rebuilds_only_when_the_key_moves() {
        let mut shared = padded_board();
        let index = etcharion_render::PickIndex::build(&shared);
        let mut frames = PartFrames::default();

        frames.refresh(&shared, Some(&index));
        assert_eq!(frames.built, 1, "the first call fills the cache");
        frames.refresh(&shared, Some(&index));
        assert_eq!(frames.built, 0, "an unchanged board builds nothing");

        shared.edit_component(0, |component| component.reference = "R2".to_owned());
        frames.refresh(&shared, Some(&index));
        assert_eq!(frames.built, 1, "a component edit moves the epoch");

        if let Some(aperture) = shared.layers[0].apertures.get_mut(&10) {
            aperture.shape = ApertureShape::Rectangle {
                width: Nm::new(2_000_000),
                height: Nm::new(2_000_000),
                rotation: Deg::ZERO,
                corner: CornerStyle::Square,
                mirror: Mirror::None,
                corner_size: Nm::ZERO,
            };
        }
        frames.refresh(&shared, Some(&index));
        assert_eq!(frames.built, 1, "a pad edit moves the revision");
    }
}
