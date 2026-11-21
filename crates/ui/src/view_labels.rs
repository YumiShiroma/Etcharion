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

use std::collections::HashMap;

use crate::shared::SharedBoard;
use crate::view::View;
use crate::*;
use etcharion_model::{Board, LayerKind, LayerSide, Nm, ObjectKind, Point};
use etcharion_render::PickIndex;

/// How many labels one kind may put on the board.
const MAX_LABELS: usize = 400;
/// How many holes the pad stack draws.
const MAX_STACKS: usize = 300;
/// Below this zoom a label covers the board it describes.
const LABEL_ZOOM: f32 = 28.0;
/// Below this zoom the pad stack is a field of rings.
const STACK_ZOOM: f32 = 10.0;
/// How many hole outlines the pad stack keeps before it starts again.
///
/// Panning across a board would otherwise keep one entry per hole ever seen.
/// The cap is well above the hundred holes a screenful holds, so a normal pan
/// hits it only after crossing most of a large board, and the rebuild is the
/// one frame that asks the index again.
const MAX_CACHED_HOLES: usize = 4096;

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
        let wanted = self.layout.show_padstack
            || self.layout.show_pin_numbers
            || self.layout.show_net_names
            || self.layout.show_part_references;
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
        if self.layout.show_part_references && zoom >= LABEL_ZOOM {
            self.paint_part_references(painter, rect, view, &to_screen);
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
        for label in labels {
            let at = to_screen(label.at) + egui::vec2(0.0, -18.0);
            if !rect.contains(at) {
                continue;
            }
            plate(painter, at, label.text, self.theme.text(), 12.0);
        }
    }

    /// For every hole in view: the hole itself and the outline of the pad it
    /// sits in, so the stack reads as an annular ring at a glance.
    ///
    /// The outlines come from [`PadOutlines`]: they describe the board, not the
    /// camera, so a redraw costs one lookup per hole instead of an index query
    /// and a fresh aperture outline.
    fn paint_padstack(
        &mut self,
        painter: &egui::Painter,
        rect: egui::Rect,
        view: View,
        zoom: f32,
        to_screen: &impl Fn([f32; 2]) -> egui::Pos2,
    ) {
        let _ = view;
        let visible = self.visible_flags();
        let mut holes = Vec::new();
        for (index, layer) in self.board.layers.iter().enumerate() {
            if layer.kind() != LayerKind::Drill || !visible.get(index).copied().unwrap_or(true) {
                continue;
            }
            for object in &layer.objects {
                let Some(hit) = layer.object_points(object).first().copied() else {
                    continue;
                };
                let world = [hit.x.get() as f32 / 1e6, hit.y.get() as f32 / 1e6];
                if !rect.contains(to_screen(world)) {
                    continue;
                }
                let diameter = match layer.apertures.get(&object.aperture).map(|a| &a.shape) {
                    Some(etcharion_model::ApertureShape::Circle { diameter }) => diameter.get(),
                    _ => object.width.get(),
                };
                if diameter <= 0 {
                    continue;
                }
                holes.push((world, diameter as f32 / 1e6, hit));
                if holes.len() >= MAX_STACKS {
                    break;
                }
            }
            if holes.len() >= MAX_STACKS {
                break;
            }
        }
        let spots = holes.iter().map(|(_, _, hit)| *hit).collect::<Vec<_>>();
        self.pad_outlines
            .prepare(&self.board, &self.index, &visible, &spots);
        let outlines = &self.pad_outlines;
        let stacks = holes
            .iter()
            .map(|(world, diameter, hit)| {
                (*world, *diameter, outlines.rings(*hit).map(Vec::as_slice))
            })
            .collect::<Vec<_>>();
        let ring = egui::Stroke::new(1.0, self.theme.text_secondary());
        for (world, _, pad) in &stacks {
            if let Some(rings) = pad {
                for ring_points in *rings {
                    let mut points = ring_points
                        .iter()
                        .map(|point| {
                            to_screen([
                                world[0] + point.x.get() as f32 / 1e6,
                                world[1] + point.y.get() as f32 / 1e6,
                            ])
                        })
                        .collect::<Vec<_>>();
                    if let Some(first) = points.first().copied() {
                        points.push(first);
                    }
                    painter.add(egui::Shape::line(points, ring));
                }
            }
        }
        // Holes last, so a ring never covers one.
        for (world, diameter, _) in &stacks {
            painter.circle_filled(
                to_screen(*world),
                diameter * 0.5 * zoom,
                self.theme.background(),
            );
        }
    }
}

/// The pad outline of every hole the stack has looked at, for one board.
///
/// A hole's pad is a property of the board: the pick index locates the flash
/// under it and the aperture states its rings, and neither moves while the
/// camera does. The stack asked for that on every frame, up to
/// [`MAX_STACKS`] index queries and twice as many `ApertureShape::outline`
/// builds. The key is the board's identity and revision plus the visible-layer
/// flags, because a hidden copper layer is a different answer for the same
/// hole, exactly as the query sees it.
#[derive(Default)]
pub(crate) struct PadOutlines {
    /// What the answers describe.
    key: Option<(usize, u64)>,
    /// The visible-layer flags they were computed under.
    visible: Vec<bool>,
    /// Rings per hole, in nanometres relative to the hole.
    outlines: HashMap<(i64, i64), Option<Vec<Vec<Point>>>>,
    /// Holes the last [`prepare`](Self::prepare) asked the index about.
    pub(crate) built: usize,
}

impl PadOutlines {
    /// Builds the outlines this frame's holes still need.
    pub(crate) fn prepare(
        &mut self,
        board: &SharedBoard,
        index: &PickIndex,
        visible: &[bool],
        holes: &[Point],
    ) {
        self.built = 0;
        let key = (board.identity(), board.revision());
        if self.key != Some(key) || self.visible != visible {
            self.key = Some(key);
            self.visible.clear();
            self.visible.extend_from_slice(visible);
            self.outlines.clear();
        }
        if self.outlines.len() > MAX_CACHED_HOLES {
            self.outlines.clear();
        }
        for hole in holes {
            let key = (hole.x.get(), hole.y.get());
            if self.outlines.contains_key(&key) {
                continue;
            }
            self.built += 1;
            let rings = pad_outline(board, index, visible, *hole);
            self.outlines.insert(key, rings);
        }
    }

    /// The rings of the pad a hole lands in, once they have been prepared.
    pub(crate) fn rings(&self, hole: Point) -> Option<&Vec<Vec<Point>>> {
        self.outlines
            .get(&(hole.x.get(), hole.y.get()))
            .and_then(|rings| rings.as_ref())
    }
}

/// The outline of the largest pad a hole lands in, in nanometres relative to
/// the hole.
///
/// A hole is exactly on its pad's centre; 50 µm of slack covers rounding. The
/// pads are ranked by their box, computed from the aperture outline once, so
/// the winner is the same shape the stack draws.
fn pad_outline(
    board: &Board,
    index: &PickIndex,
    visible: &[bool],
    hole: Point,
) -> Option<Vec<Vec<Point>>> {
    let slack = Nm::new(50_000);
    let min = Point::new(
        Nm::new(hole.x.get() - slack.get()),
        Nm::new(hole.y.get() - slack.get()),
    );
    let max = Point::new(
        Nm::new(hole.x.get() + slack.get()),
        Nm::new(hole.y.get() + slack.get()),
    );
    let hits = index.query(board, min, max, visible, Some(ObjectKind::Flash), 8);
    let mut best: Option<(i64, &etcharion_model::ApertureShape)> = None;
    for hit in hits {
        let Some(layer) = board.layers.get(hit.layer) else {
            continue;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            continue;
        };
        let Some(centre) = layer.object_points(object).first().copied() else {
            continue;
        };
        if (centre.x.get() - hole.x.get()).abs() > slack.get()
            || (centre.y.get() - hole.y.get()).abs() > slack.get()
        {
            continue;
        }
        let Some(aperture) = layer.apertures.get(&object.aperture) else {
            continue;
        };
        let area = centre_distance_area(aperture.shape.outline().as_deref());
        if best.is_none_or(|(size, _)| area > size) {
            best = Some((area, &aperture.shape));
        }
    }
    best.and_then(|(_, shape)| shape.outline())
}

/// The squared extent of a shape, which orders pads by size without a square root.
fn centre_distance_area(rings: Option<&[Vec<Point>]>) -> i64 {
    let Some(rings) = rings else {
        return 0;
    };
    let mut min = (i64::MAX, i64::MAX);
    let mut max = (i64::MIN, i64::MIN);
    for point in rings.iter().flatten() {
        min.0 = min.0.min(point.x.get());
        min.1 = min.1.min(point.y.get());
        max.0 = max.0.max(point.x.get());
        max.1 = max.1.max(point.y.get());
    }
    if min.0 > max.0 {
        return 0;
    }
    (max.0 - min.0).saturating_mul(max.1 - min.1)
}

/// Text on a dark plate, so a label reads over copper of any colour.
fn plate(
    painter: &egui::Painter,
    centre: egui::Pos2,
    text: &str,
    colour: egui::Color32,
    size: f32,
) {
    let galley = painter.layout_no_wrap(text.to_owned(), egui::FontId::proportional(size), colour);
    let rect = egui::Rect::from_center_size(centre, galley.size() + egui::vec2(6.0, 2.0));
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(2),
        egui::Color32::from_black_alpha(190),
    );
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

    /// One copper pad and one mask opening on every hole of a drill layer.
    fn padded_holes(count: i64) -> (Board, Vec<Point>) {
        let mut copper = etcharion_model::Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: etcharion_model::ApertureShape::Circle {
                    diameter: Nm::new(600_000),
                },
            },
        );
        let mut mask = etcharion_model::Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
        mask.apertures.insert(
            11,
            etcharion_model::Aperture {
                code: 11,
                shape: etcharion_model::ApertureShape::Rectangle {
                    width: Nm::new(700_000),
                    height: Nm::new(700_000),
                    rotation: Deg::ZERO,
                    corner: etcharion_model::CornerStyle::Square,
                    mirror: etcharion_model::Mirror::None,
                    corner_size: Nm::ZERO,
                },
            },
        );
        let mut drill = etcharion_model::Layer::new("board.drl", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            etcharion_model::Aperture {
                code: 1,
                shape: etcharion_model::ApertureShape::Circle {
                    diameter: Nm::new(300_000),
                },
            },
        );
        let mut holes = Vec::new();
        for index in 0..count {
            let point = Point::new(Nm::new(index * 2_000_000), Nm::new(0));
            holes.push(point);
            copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point], &[]);
            mask.add_object(ObjectKind::Flash, 11, Nm::ZERO, &[point], &[]);
            drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point], &[]);
        }
        let mut board = Board::new();
        board.push(copper);
        board.push(mask);
        board.push(drill);
        (board, holes)
    }

    #[test]
    fn the_pad_outlines_are_built_once_and_reused() {
        let (board, holes) = padded_holes(3);
        let shared = SharedBoard::new(board);
        let index = PickIndex::build(&shared);
        let visible = [true, true, true];
        let mut cache = PadOutlines::default();

        cache.prepare(&shared, &index, &visible, &holes);
        assert_eq!(cache.built, 3, "the first frame asks about three holes");
        let rings = cache.rings(holes[0]).expect("the copper pad").clone();
        assert_eq!(
            rings,
            pad_outline(&shared, &index, &visible, holes[0]).expect("the same pad"),
            "the cache keeps the outline the index gives"
        );

        cache.prepare(&shared, &index, &visible, &holes);
        assert_eq!(cache.built, 0, "an unchanged board builds nothing");
        assert_eq!(
            cache.rings(holes[0]).expect("the cached pad"),
            &rings,
            "the same rings come back"
        );

        // A hidden mask layer is a different answer for the same hole, so the
        // flags are part of the key.
        cache.prepare(&shared, &index, &[true, false, true], &holes);
        assert_eq!(cache.built, 3, "a visibility change rebuilds");
    }

    #[test]
    fn a_pad_edit_rebuilds_the_outlines() {
        let (board, holes) = padded_holes(1);
        let mut shared = SharedBoard::new(board);
        let index = PickIndex::build(&shared);
        let visible = [true, true, true];
        let mut cache = PadOutlines::default();
        cache.prepare(&shared, &index, &visible, &holes);
        assert_eq!(cache.built, 1);

        shared.layers[0]
            .apertures
            .get_mut(&10)
            .expect("the pad aperture")
            .shape = etcharion_model::ApertureShape::Circle {
            diameter: Nm::new(900_000),
        };
        cache.prepare(&shared, &index, &visible, &holes);
        assert_eq!(cache.built, 1, "the revision moved, so the answer did");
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

    /// The measurement behind `docs/metrics-log.md` 0.0.708.    /// The measurement behind `docs/metrics-log.md` 0.0.708.
    #[test]
    #[ignore]
    fn three_hundred_holes_measure_the_pad_stack_lookups() {
        let (board, holes) = padded_holes(300);
        let shared = SharedBoard::new(board);
        let index = PickIndex::build(&shared);
        let visible = [true, true, true];
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let mut outlines = Vec::new();
            for hole in &holes {
                outlines.push(pad_outline(&shared, &index, &visible, *hole));
            }
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(&outlines);
        }
        samples.sort_by(f64::total_cmp);
        println!("pad stack, 300 holes, cold: {:.3} ms", samples[5]);

        let mut cache = PadOutlines::default();
        cache.prepare(&shared, &index, &visible, &holes);
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let mut outlines = Vec::new();
            for hole in &holes {
                outlines.push(cache.rings(*hole).map(Vec::as_slice));
            }
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(&outlines);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "pad stack, 300 holes, warm: {:.3} ms, {} built",
            samples[5], cache.built
        );
    }
}
