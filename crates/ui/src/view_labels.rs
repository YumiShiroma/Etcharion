//! Pin numbers, net names, part centroids, part references and pad stacks over
//! the board.
//!
//! These are annotations, not board geometry: egui paints them over the wgpu
//! pass in the same transform, which keeps their size constant in points and
//! lets a label carry a halo. The cost is one frame of lag while panning, the
//! same the DFM markers pay; the D-codes stay in the pass because they are dense
//! enough for the lag to read as a smear.
//!
//! Nothing here walks the whole board every frame: pins, centroids and
//! references are culled against the viewport and capped, and the pad stack only
//! asks the pick index about the holes it is already looking at.

use crate::pad_stack::PadRings;
use crate::view::View;
use crate::*;
use etcharion_model::{Board, LayerSide, Nm, Point};

/// How many labels one kind may put on the board.
const MAX_LABELS: usize = 400;
/// Below this zoom a label covers the board it describes.
const LABEL_ZOOM: f32 = 28.0;
/// Part designators read at the same one-board scale as D-code labels.
const PART_LABEL_ZOOM: f32 = 16.0;
/// Below this zoom the pad stack is a field of rings.
const STACK_ZOOM: f32 = 10.0;

/// A pin number or a net name that belongs on the board.
///
/// The text borrows the board's own pin and net strings: the label lives for
/// one frame, the strings for as long as the board, and copying up to
/// [`MAX_LABELS`] of each per frame measured 800 allocations on a full cap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PinLabel<'a> {
    /// Where the pin is, in world millimetres.
    pub(crate) at: [f32; 2],
    /// The text, borrowed from the pin.
    pub(crate) text: &'a str,
    /// Whether it is a net name rather than a pin number.
    pub(crate) net: bool,
}

/// A part designator that belongs on the board.
///
/// Like [`PinLabel`], the text borrows the component's designator rather than
/// copying it once per frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PartLabel<'a> {
    /// The part's centroid, in world millimetres.
    pub(crate) at: [f32; 2],
    /// Its reference designator, borrowed from the component.
    pub(crate) text: &'a str,
}

/// Every visible part whose centroid is inside a world box, capped.
///
/// `top` and `bottom` are the View menu's part-side switches: a designator on a
/// side whose view is off would label empty copper. An empty reference is not a
/// designator and is skipped, and a part with no pins falls back to its
/// placement position, which is the model's centroid.
#[must_use]
pub(crate) fn part_references(
    board: &Board,
    min: [f32; 2],
    max: [f32; 2],
    limit: usize,
    top: bool,
    bottom: bool,
) -> Vec<PartLabel<'_>> {
    let mut labels = Vec::new();
    for component in &board.components {
        if labels.len() >= limit {
            break;
        }
        let side_visible = match component.side {
            LayerSide::Bottom => bottom,
            _ => top,
        };
        if !side_visible || component.reference.is_empty() {
            continue;
        }
        let centroid = component.centroid();
        let x = centroid.x.get() as f32 / 1e6;
        let y = centroid.y.get() as f32 / 1e6;
        if x < min[0] || x > max[0] || y < min[1] || y > max[1] {
            continue;
        }
        labels.push(PartLabel {
            at: [x, y],
            text: &component.reference,
        });
    }
    labels
}

/// Every pin label inside a world box, capped.
///
/// A board with a thousand parts has tens of thousands of pins; the viewport
/// query keeps the cost proportional to what is on screen, and the cap keeps one
/// dense area from turning the view into a wall of text.
#[must_use]
pub(crate) fn pin_labels(
    board: &Board,
    min: [f32; 2],
    max: [f32; 2],
    limit: usize,
) -> Vec<PinLabel<'_>> {
    let mut labels = Vec::new();
    for component in &board.components {
        for pin in &component.pins {
            let x = pin.position.x.get() as f32 / 1e6;
            let y = pin.position.y.get() as f32 / 1e6;
            if x < min[0] || x > max[0] || y < min[1] || y > max[1] {
                continue;
            }
            if !pin.number.is_empty() {
                labels.push(PinLabel {
                    at: [x, y],
                    text: &pin.number,
                    net: false,
                });
            }
            if let Some(net) = &pin.net
                && !net.is_empty()
            {
                labels.push(PinLabel {
                    at: [x, y],
                    text: net,
                    net: true,
                });
            }
            if labels.len() >= limit {
                return labels;
            }
        }
    }
    labels
}

impl Shell {
    /// Paints whichever annotations the View menu switched on.
    pub(crate) fn paint_view_labels(
        &mut self,
        painter: &egui::Painter,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        let references =
            crate::parts_view::parts_drawn(self.mode) && self.layout.show_part_references;
        let wanted = self.layout.show_padstack
            || self.layout.show_pin_numbers
            || self.layout.show_net_names
            || references;
        if !wanted {
            return;
        }
        let view = View::new(*self.camera, rect, pixels_per_point);
        let zoom = view.points_per_mm();
        let to_screen = |world: [f32; 2]| {
            let [x, y] = view.pixels(world);
            egui::pos2(
                rect.min.x + x / pixels_per_point.max(0.01),
                rect.min.y + y / pixels_per_point.max(0.01),
            )
        };
        if self.layout.show_padstack && zoom >= STACK_ZOOM {
            self.paint_padstack(painter, rect, view, zoom, &to_screen);
        }
        if (self.layout.show_pin_numbers || self.layout.show_net_names) && zoom >= LABEL_ZOOM {
            self.paint_pin_labels(painter, rect, view, &to_screen);
        }
        if references && zoom >= PART_LABEL_ZOOM {
            self.paint_part_references(painter, rect, view, &to_screen, pixels_per_point);
        }
    }

    /// The world box the canvas rectangle covers, in millimetres.
    fn world_box(&self, view: View, rect: egui::Rect) -> ([f32; 2], [f32; 2]) {
        let centre = [self.camera.centre[0], self.camera.centre[1]];
        let scale = view.points_per_mm();
        let half = [rect.width() * 0.5 / scale, rect.height() * 0.5 / scale];
        (
            [centre[0] - half[0], centre[1] - half[1]],
            [centre[0] + half[0], centre[1] + half[1]],
        )
    }

    /// Pin numbers and net names, each on its own plate.
    fn paint_pin_labels(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        view: View,
        to_screen: &impl Fn([f32; 2]) -> egui::Pos2,
    ) {
        let (min, max) = self.world_box(view, rect);
        let labels = pin_labels(&self.board, min, max, MAX_LABELS);
        for label in labels {
            let pin = !label.net;
            if pin && !self.layout.show_pin_numbers || !pin && !self.layout.show_net_names {
                continue;
            }
            let at = to_screen(label.at);
            if !rect.contains(at) {
                continue;
            }
            // A pin number sits on its pad, large enough to read against the
            // copper; a net name goes above it, where it does not cover the
            // hole.
            let offset = if pin {
                egui::Vec2::ZERO
            } else {
                egui::vec2(0.0, -13.0)
            };
            plate(
                painter,
                at + offset,
                label.text,
                self.theme.text(),
                if pin { 12.0 } else { 9.5 },
                self.theme,
            );
        }
    }

    /// Every visible part's designator, just above its centre crosshair.
    ///
    /// The crosshair marks the centroid too, so the plate is lifted by roughly
    /// its own height at the label threshold: the part is identified without
    /// covering the mark that locates it.
    fn paint_part_references(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        view: View,
        to_screen: &impl Fn([f32; 2]) -> egui::Pos2,
        pixels_per_point: f32,
    ) {
        let (min, max) = self.world_box(view, rect);
        let labels = part_references(
            &self.board,
            min,
            max,
            MAX_LABELS,
            self.layout.show_top_parts,
            self.layout.show_bottom_parts,
        );
        let size = etcharion_render::label_font_points(self.camera.scale, pixels_per_point);
        for label in labels {
            let at = to_screen(label.at) + egui::vec2(0.0, -size - 6.0);
            if !rect.contains(at) {
                continue;
            }
            plate(painter, at, label.text, self.theme.text(), size, self.theme);
        }
    }

    /// For every hole in view: the hole itself and the outline of the pad it
    /// sits in, so the stack reads as an annular ring at a glance.
    ///
    /// The holes come from the pick index over the canvas box instead of a walk
    /// of every drill layer, and both buffers are scratch on the frame: a ring
    /// is stroked segment by segment, so a frame allocates no `Vec` per hole.
    /// The outlines come from [`PadOutlines`]: they describe the board, not the
    /// camera, so a redraw costs one lookup per hole.
    fn paint_padstack(
        &mut self,
        painter: &egui::Painter,
        rect: egui::Rect,
        view: View,
        zoom: f32,
        to_screen: &impl Fn([f32; 2]) -> egui::Pos2,
    ) {
        let visible = self.visible_flags();
        let theme = self.theme;
        let (min, max) = self.world_box(view, rect);
        let on_screen = |world: [f32; 2]| rect.contains(to_screen(world));
        let Shell {
            frame,
            board,
            index,
            pad_outlines,
            ..
        } = self;
        let box_mm = (
            Point::new(
                Nm::new((f64::from(min[0]) * 1e6).floor() as i64 - 1),
                Nm::new((f64::from(min[1]) * 1e6).floor() as i64 - 1),
            ),
            Point::new(
                Nm::new((f64::from(max[0]) * 1e6).ceil() as i64 + 1),
                Nm::new((f64::from(max[1]) * 1e6).ceil() as i64 + 1),
            ),
        );
        let points_per_mm = view.points_per_mm();
        let holes = frame.pad_stack.holes(board, &visible, box_mm, on_screen);
        pad_outlines.prepare(board, index, &visible, holes.iter().map(|hole| hole.at));
        let ring = egui::Stroke::new(1.0, theme.text_secondary());
        for hole in holes {
            let Some(shape) = pad_outlines.shape(hole.at) else {
                continue;
            };
            let centre = to_screen(hole.world);
            if let PadRings::Circle { radius_mm } = shape {
                // A round pad is one circle: no sixty-four-point outline and no
                // `Vec` per ring. It was four fifths of the stack's frame.
                painter.circle_stroke(centre, radius_mm * points_per_mm, ring);
                continue;
            }
            let PadRings::Rings(rings) = shape else {
                continue;
            };
            // The other shapes are cached in millimetres relative to the hole,
            // so a frame scales them onto the hole instead of converting their
            // points from nanometres.
            for ring_points in rings {
                let mut points: Vec<egui::Pos2> = ring_points
                    .iter()
                    .map(|offset| {
                        egui::pos2(
                            centre.x + offset[0] * points_per_mm,
                            centre.y - offset[1] * points_per_mm,
                        )
                    })
                    .collect();
                if let Some(first) = points.first().copied() {
                    points.push(first);
                }
                painter.add(egui::Shape::line(points, ring));
            }
        }
        // Holes last, so a ring never covers one.
        for hole in holes {
            painter.circle_filled(
                to_screen(hole.world),
                hole.diameter_mm * 0.5 * zoom,
                theme.background(),
            );
        }
    }
}

/// Text on a dark plate, so a label reads over copper of any colour.
fn plate(
    painter: &egui::Painter,
    centre: egui::Pos2,
    text: &str,
    colour: egui::Color32,
    size: f32,
    theme: Theme,
) {
    let galley = painter.layout_no_wrap(text.to_owned(), egui::FontId::proportional(size), colour);
    let rect = egui::Rect::from_center_size(centre, galley.size() + egui::vec2(6.0, 2.0));
    painter.rect_filled(rect, egui::CornerRadius::same(2), theme.scrim());
    painter.galley(rect.min + egui::vec2(3.0, 1.0), galley, colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Component, ComponentPin, Deg};

    fn board() -> Board {
        let mut board = Board::new();
        let mut ds1 = Component::new(
            "U1",
            "DS1",
            "SOIC",
            etcharion_model::LayerSide::Top,
            Point::new(Nm::new(10_000_000), Nm::new(10_000_000)),
            Deg::ZERO,
        );
        let mut pin = ComponentPin::new("1", Point::new(Nm::new(9_000_000), Nm::new(9_000_000)));
        pin.net = Some("GND".to_owned());
        ds1.pins.push(pin);
        let mut pin = ComponentPin::new("2", Point::new(Nm::new(11_000_000), Nm::new(9_000_000)));
        pin.net = Some(String::new());
        ds1.pins.push(pin);
        board.components.push(ds1);
        board
    }

    #[test]
    fn labels_keep_the_pins_inside_the_box_and_skip_an_empty_net() {
        let board = board();
        let labels = pin_labels(&board, [8.0, 8.0], [12.0, 12.0], 100);
        assert_eq!(labels.len(), 3, "two pin numbers and one net");
        assert!(labels.iter().any(|label| label.text == "GND" && label.net));
        assert!(labels.iter().any(|label| label.text == "2" && !label.net));
    }

    #[test]
    fn a_label_borrows_the_pins_own_text() {
        let board = board();
        let labels = pin_labels(&board, [8.0, 8.0], [12.0, 12.0], 100);
        let number = labels.iter().find(|label| !label.net).expect("a pin");
        assert_eq!(
            number.text.as_ptr(),
            board.components[0].pins[0].number.as_ptr(),
            "the label points at the pin's string, not a copy"
        );
        let net = labels.iter().find(|label| label.net).expect("a net");
        assert_eq!(
            net.text.as_ptr(),
            board.components[0].pins[0].net.as_ref().unwrap().as_ptr(),
            "the net label points at the pin's net"
        );
        let parts = part_references(&board, [0.0, 0.0], [20.0, 20.0], 100, true, true);
        assert_eq!(
            parts[0].text.as_ptr(),
            board.components[0].reference.as_ptr(),
            "the reference points at the component's string"
        );
    }

    #[test]
    fn pins_outside_the_view_are_not_labelled() {
        let board = board();
        let labels = pin_labels(&board, [0.0, 0.0], [5.0, 5.0], 100);
        assert!(labels.is_empty());
    }

    #[test]
    fn the_cap_stops_a_dense_board_flooding_the_view() {
        let board = board();
        let labels = pin_labels(&board, [8.0, 8.0], [12.0, 12.0], 2);
        assert_eq!(labels.len(), 2);
    }

    #[test]
    fn a_part_reference_sits_on_the_middle_of_its_pads() {
        let board = board();
        let labels = part_references(&board, [0.0, 0.0], [20.0, 20.0], 100, true, true);
        assert_eq!(labels.len(), 1);
        assert_eq!(labels[0].text, "U1");
        assert_eq!(labels[0].at, [10.0, 9.0], "the two pins average to 10, 9");
    }

    #[test]
    fn a_hidden_side_or_an_empty_reference_is_not_labelled() {
        let mut board = board();
        board.components[0].side = LayerSide::Bottom;
        let box_all = ([0.0, 0.0], [20.0, 20.0]);
        assert!(part_references(&board, box_all.0, box_all.1, 100, true, false).is_empty());
        assert_eq!(
            part_references(&board, box_all.0, box_all.1, 100, true, true).len(),
            1
        );
        board.components[0].reference.clear();
        assert!(part_references(&board, box_all.0, box_all.1, 100, true, true).is_empty());
    }

    #[test]
    fn parts_outside_the_view_are_not_labelled_and_the_cap_holds() {
        let mut board = board();
        for index in 0..4 {
            board.components.push(Component::new(
                format!("R{index}"),
                "10k",
                "0603",
                etcharion_model::LayerSide::Top,
                Point::new(Nm::new(15_000_000 + index * 1_000_000), Nm::new(15_000_000)),
                Deg::ZERO,
            ));
        }
        let labels = part_references(&board, [0.0, 0.0], [20.0, 20.0], 3, true, true);
        assert_eq!(labels.len(), 3, "five parts in view, the cap keeps three");
        let labels = part_references(&board, [0.0, 0.0], [5.0, 5.0], 100, true, true);
        assert!(labels.is_empty());
    }

    #[test]
    fn part_designators_grow_with_zoom_like_d_code_labels() {
        // Normal inspection keeps the screen minimum; a very strong zoom
        // follows the board at the D-code world height instead of shrinking.
        let normal = etcharion_render::label_font_points(10.0, 1.0);
        let strong = etcharion_render::label_font_points(200.0, 1.0);
        assert!(normal >= 11.0);
        assert!(strong > normal * 2.0, "{normal} -> {strong}");
        assert!((strong - 60.0).abs() < 0.01);
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.766.
    ///
    /// A board with enough labelled pins and parts to fill both caps: the two
    /// label walks with their per-label string clones. Debug figures are an
    /// upper bound; the test is ignored because the fixture is synthetic and
    /// the timing is a benchmark, not an invariant.
    #[test]
    #[ignore]
    fn a_full_label_cap_measures_its_clones() {
        let mut board = Board::new();
        for index in 0..400 {
            let x = Nm::new(index * 2_000_000);
            let mut component = Component::new(
                format!("R{index}"),
                "10k",
                "0603",
                etcharion_model::LayerSide::Top,
                Point::new(x, Nm::ZERO),
                Deg::ZERO,
            );
            let mut pin = ComponentPin::new(format!("{index}"), Point::new(x, Nm::ZERO));
            pin.net = Some(format!("N{index}"));
            component.pins.push(pin);
            board.components.push(component);
        }
        let (min, max) = ([0.0, 0.0], [1000.0, 10.0]);
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let pins = pin_labels(&board, min, max, MAX_LABELS);
            let parts = part_references(&board, min, max, MAX_LABELS, true, true);
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box((pins, parts));
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "{} pin labels and {} references: median {:.3} ms",
            MAX_LABELS, MAX_LABELS, samples[5]
        );
    }
}
